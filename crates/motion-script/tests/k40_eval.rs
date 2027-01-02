//! K40: the same free-form screenplay texts through the existing rule parsers
//! and through recorded answers of a local language model.
//!
//! No model is needed here: `examples/k40/model/` holds the raw answers written
//! by `examples/k40/run_model.py`. Both sides are compared with
//! `examples/k40/cases.json` and compiled by the existing story compiler and
//! MotionScript validator. The committed `examples/k40/results.md` must match;
//! rewrite it with `K40_WRITE=1 cargo test -p motion-script --test k40_eval`.
use motion_script::controlled_language::interpret_en;
use motion_script::dialogue::{parse_rows, Row};
use motion_script::story::{compile_story, CatalogCharacter, CatalogSet, StoryCatalog};
use motion_script::Script;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::PathBuf;

const STARTER: &str = include_str!("../../../examples/stick-studio/stick-studio.kilsat");
const SETS: [&str; 13] = [
    "kahvila",
    "toimisto",
    "pysakki",
    "hautausmaa",
    "keskusta",
    "asuinalue",
    "tori",
    "lahikauppa",
    "huoltoasema",
    "puisto",
    "katto",
    "kuja",
    "metroasema",
];
const SLOTS: [&str; 5] = ["left", "right", "center", "far_left", "far_right"];
const FIELDS: [&str; 8] = [
    "speaker", "text", "emotion", "set", "seconds", "actor", "move_to", "look",
];

#[derive(Deserialize)]
struct Corpus {
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    id: String,
    language: String,
    cast: Vec<String>,
    default_set: String,
    text: String,
    expected: Vec<Value>,
}

#[derive(Deserialize)]
struct Answer {
    id: String,
    finish_reason: String,
    content: String,
    seconds: f64,
    prompt_tokens: u64,
    output_tokens: u64,
}

#[derive(Deserialize)]
struct Reply {
    items: Vec<Value>,
}

fn folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/k40")
}

fn read(name: &str) -> String {
    std::fs::read_to_string(folder().join(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn corpus() -> Vec<Case> {
    serde_json::from_str::<Corpus>(&read("cases.json"))
        .unwrap()
        .cases
}

fn catalog() -> StoryCatalog {
    let document: Value = serde_json::from_str(STARTER).unwrap();
    let script: Script = motion_script::parse(document["source"].as_str().unwrap()).unwrap();
    let characters = script
        .characters
        .iter()
        .map(|(id, character)| {
            let entry = CatalogCharacter {
                name: id.to_lowercase(),
                description: "evaluation character".into(),
                character: character.clone(),
                accent: "#5e91ae".into(),
                english_voice: "am_michael".into(),
                finnish_voice: "piper_harri".into(),
                speed: 1.0,
            };
            (id.clone(), entry)
        })
        .collect();
    let sets = SETS
        .iter()
        .map(|id| {
            let set = CatalogSet {
                name: (*id).into(),
                description: "evaluation set".into(),
                background_color: "#eddec9".into(),
                angles: vec!["front".into()],
            };
            ((*id).to_string(), set)
        })
        .collect();
    StoryCatalog { characters, sets }
}

/// Same spelling for both sides: upper-case names, no neutral emotion, no final
/// comma or full stop in dialogue, no opening scene that only repeats the default.
fn normalize(items: &[Value], default_set: &str) -> Vec<Value> {
    let mut out: Vec<Value> = items
        .iter()
        .map(|item| {
            let mut item = item.clone();
            let object = item.as_object_mut().expect("item is an object");
            for key in ["speaker", "actor", "look"] {
                if let Some(name) = object.get(key).and_then(Value::as_str) {
                    let name = name.trim().to_uppercase();
                    object.insert(key.into(), name.into());
                }
            }
            if let Some(text) = object.get("text").and_then(Value::as_str) {
                let text = text.trim().trim_end_matches(['.', ',']).to_string();
                object.insert("text".into(), text.into());
            }
            if let Some(seconds) = object.get("seconds").and_then(Value::as_f64) {
                object.insert("seconds".into(), seconds.into());
            }
            if let Some(target) = object.get("move_to").and_then(Value::as_str) {
                let lower = target.trim().to_lowercase();
                let target = if SLOTS.contains(&lower.as_str()) {
                    lower
                } else {
                    lower.to_uppercase()
                };
                object.insert("move_to".into(), target.into());
            }
            if object.get("emotion") == Some(&json!("neutral")) {
                object.remove("emotion");
            }
            item
        })
        .collect();
    if out
        .first()
        .is_some_and(|i| i["kind"] == "scene" && i["set"] == default_set)
    {
        out.remove(0);
    }
    out
}

/// Fields that differ between two items of the same kind.
fn field_differences(a: &Value, b: &Value) -> usize {
    FIELDS.iter().filter(|f| a.get(**f) != b.get(**f)).count()
}

/// Item edits needed to turn `actual` into `expected`: a missing item, an extra
/// item and a wrong field each count one.
fn edits(expected: &[Value], actual: &[Value]) -> usize {
    let mut row: Vec<usize> = (0..=actual.len()).collect();
    for (i, want) in expected.iter().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, got) in actual.iter().enumerate() {
            let above = row[j + 1];
            let mut best = above.min(row[j]) + 1;
            if want["kind"] == got["kind"] {
                best = best.min(diagonal + field_differences(want, got));
            }
            row[j + 1] = best;
            diagonal = above;
        }
    }
    row[actual.len()]
}

/// Items as story input, then the existing story compiler and MotionScript
/// validator. Nothing here interprets free text.
fn validate(case: &Case, items: &[Value], catalog: &StoryCatalog) -> Result<(), String> {
    let mut scenes: Vec<(String, Vec<&Value>)> = Vec::new();
    for item in items {
        if item["kind"] == "scene" {
            let set = item["set"].as_str().ok_or("scene without set")?;
            scenes.push((set.into(), Vec::new()));
        } else {
            if scenes.is_empty() {
                scenes.push((case.default_set.clone(), Vec::new()));
            }
            scenes.last_mut().expect("scene").1.push(item);
        }
    }
    let mut cast = serde_json::Map::new();
    let mut story_scenes = Vec::new();
    for (number, (set, items)) in scenes.iter().enumerate() {
        let mut positions = serde_json::Map::new();
        let mut beats = Vec::new();
        for item in items {
            let mut beat = serde_json::Map::new();
            let who = match item["kind"].as_str() {
                Some("line") => {
                    beat.insert("say".into(), item["speaker"].clone());
                    beat.insert("line".into(), item["text"].clone());
                    item["speaker"].as_str()
                }
                Some("action") => {
                    beat.insert("do".into(), item["actor"].clone());
                    for key in ["move_to", "look"] {
                        if let Some(value) = item.get(key) {
                            beat.insert(key.into(), value.clone());
                        }
                    }
                    item["actor"].as_str()
                }
                Some("pause") => {
                    beat.insert("pause".into(), item["seconds"].clone());
                    None
                }
                _ => return Err("unknown item kind".into()),
            };
            if let Some(emotion) = item.get("emotion") {
                beat.insert("emotion".into(), emotion.clone());
            }
            if let Some(who) = who {
                cast.insert(who.into(), json!({}));
                if !positions.contains_key(who) {
                    let slot = SLOTS.get(positions.len()).ok_or("too many characters")?;
                    positions.insert(who.into(), json!(slot));
                }
            }
            beats.push(Value::Object(beat));
        }
        story_scenes.push(json!({
            "id": format!("scene_{}", number + 1),
            "set": set,
            "positions": positions,
            "beats": beats,
        }));
    }
    let story = json!({
        "kilsat_story": 1,
        "title": case.id,
        "language": case.language,
        "cast": cast,
        "scenes": story_scenes,
    });
    let compiled = compile_story(&story.to_string(), catalog, None)
        .map_err(|issues| format!("{}: {}", issues[0].path, issues[0].message))?;
    let source = motion_script::to_source(&compiled.script).map_err(|e| e.to_string())?;
    motion_script::parse(&source).map_err(|e| e.to_string())?;
    Ok(())
}

fn row_item(row: &Row) -> Value {
    match row {
        Row::Scene { set } => json!({"kind": "scene", "set": set}),
        Row::Pause { seconds } => json!({"kind": "pause", "seconds": seconds}),
        Row::Line {
            speaker,
            text,
            emotion,
        } => {
            let mut item = json!({"kind": "line", "speaker": speaker, "text": text});
            if let Some(emotion) = emotion {
                item["emotion"] = json!(emotion);
            }
            item
        }
    }
}

/// One English sentence line through the controlled-English interpreter; `None`
/// unless every clause of it was understood.
fn controlled(case: &Case, line: &str) -> Option<Vec<Value>> {
    let start: Vec<String> = case
        .cast
        .iter()
        .zip(SLOTS)
        .map(|(who, slot)| format!("{who} {slot}"))
        .collect();
    let source = format!(
        "Title: {}\nSet: {}\nLanguage: en\nCast: {}\nStart: {}\n---\n{line}\n",
        case.id,
        case.default_set,
        case.cast.join(", "),
        start.join(", "),
    );
    let read = interpret_en(&source).ok()?;
    if !read.unresolved.is_empty() {
        return None;
    }
    let story: serde_yaml::Value = serde_yaml::from_str(&read.story_yaml).ok()?;
    let story = serde_json::to_value(story).ok()?;
    let beats = story["scenes"][0]["beats"].as_array()?;
    Some(
        beats
            .iter()
            .map(|beat| {
                let mut item = serde_json::Map::new();
                let kind = if beat.get("say").is_some() {
                    item.insert("speaker".into(), beat["say"].clone());
                    item.insert("text".into(), beat["line"].clone());
                    "line"
                } else if beat.get("do").is_some() {
                    item.insert("actor".into(), beat["do"].clone());
                    "action"
                } else {
                    item.insert("seconds".into(), beat["pause"].clone());
                    "pause"
                };
                item.insert("kind".into(), kind.into());
                for key in ["emotion", "move_to", "look"] {
                    if let Some(value) = beat.get(key) {
                        item.insert(key.into(), value.clone());
                    }
                }
                Value::Object(item)
            })
            .collect(),
    )
}

/// The existing rule parsers on the whole text. The pasted-dialogue reader takes
/// all lines or none, so lines it names are blanked until it accepts the rest;
/// those are shown to the user. An English line it names is first offered to
/// controlled English. Returns items and the number of lines neither could read.
fn rules(case: &Case) -> (Vec<Value>, usize) {
    let characters: Vec<String> = case.cast.clone();
    let sets: Vec<String> = SETS.iter().map(|s| s.to_string()).collect();
    let lines: Vec<&str> = case.text.lines().collect();
    let mut rejected: BTreeMap<usize, Option<Vec<Value>>> = BTreeMap::new();
    loop {
        let mut text = lines.clone();
        for index in rejected.keys() {
            text[*index] = "";
        }
        let Err(errors) = parse_rows(&text.join("\n"), &characters, &sets) else {
            break;
        };
        for index in errors.iter().filter_map(|e| e.row) {
            rejected.entry(index).or_insert_with(|| {
                (case.language == "en")
                    .then(|| controlled(case, lines[index]))
                    .flatten()
            });
        }
    }
    let flagged = rejected.values().filter(|r| r.is_none()).count();
    let mut items = Vec::new();
    let mut from = 0;
    let ends = rejected.iter().map(|(i, more)| (*i, more.clone()));
    for (end, more) in ends.chain([(lines.len(), None)]) {
        let rows = parse_rows(&lines[from..end].join("\n"), &characters, &sets).unwrap();
        items.extend(rows.iter().map(row_item));
        items.extend(more.into_iter().flatten());
        from = end + 1;
    }
    (items, flagged)
}

struct Score {
    edits: usize,
    /// Dialogue whose words are not found in the input text.
    altered: usize,
    rejected: Option<String>,
}

fn score(case: &Case, items: &[Value], catalog: &StoryCatalog) -> Score {
    let expected = normalize(&case.expected, &case.default_set);
    let actual = normalize(items, &case.default_set);
    Score {
        edits: edits(&expected, &actual),
        altered: actual
            .iter()
            .filter_map(|i| i["text"].as_str())
            .filter(|text| !case.text.contains(text))
            .count(),
        rejected: validate(case, &actual, catalog).err(),
    }
}

fn model_items(answer: &Answer) -> Result<Vec<Value>, String> {
    if answer.finish_reason != "stop" {
        return Err(format!("answer ended by {}", answer.finish_reason));
    }
    let reply: Reply = serde_json::from_str(&answer.content).map_err(|e| e.to_string())?;
    if reply.items.iter().any(|i| !i.is_object()) {
        return Err("item is not an object".into());
    }
    Ok(reply.items)
}

fn validity(score: &Score) -> &'static str {
    if score.rejected.is_some() {
        "rejected"
    } else {
        "ok"
    }
}

#[derive(Default)]
struct Total {
    cases: usize,
    items: usize,
    rules: usize,
    flagged: usize,
    model: usize,
    altered: usize,
    rejected: usize,
    hybrid: usize,
    rules_exact: usize,
    model_exact: usize,
    seconds: f64,
}

fn report() -> String {
    let catalog = catalog();
    let answers: BTreeMap<String, Answer> =
        serde_json::from_str::<Vec<Answer>>(&read("model/answers.json"))
            .unwrap()
            .into_iter()
            .map(|a| (a.id.clone(), a))
            .collect();
    let run: Value = serde_json::from_str(&read("model/run.json")).unwrap();
    let mut out = String::from(
        "# K40 results\n\nGenerated by `crates/motion-script/tests/k40_eval.rs` from the recorded answers; do not edit.\n\n\
         Edits: missing items + extra items + wrong fields against `cases.json` (a proxy for correction work, not measured time).\n\n\
         | Case | Items | Rule edits | Rule flagged lines | Model edits | Model altered lines | Model validation | Model s | Tokens in/out |\n\
         |---|---|---|---|---|---|---|---|---|\n",
    );
    let mut totals: BTreeMap<String, Total> = BTreeMap::new();
    let mut notes = String::new();
    for case in corpus() {
        let (items, flagged) = rules(&case);
        let rule = score(&case, &items, &catalog);
        let answer = &answers[&case.id];
        let model = match model_items(answer) {
            Ok(items) => score(&case, &items, &catalog),
            Err(reason) => Score {
                edits: case.expected.len(),
                altered: 0,
                rejected: Some(reason),
            },
        };
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} | {} | {} | {} | {:.1} | {}/{} |",
            case.id,
            case.expected.len(),
            rule.edits,
            flagged,
            model.edits,
            model.altered,
            validity(&model),
            answer.seconds,
            answer.prompt_tokens,
            answer.output_tokens,
        );
        if let Some(reason) = &model.rejected {
            let _ = writeln!(notes, "- {} model: {reason}", case.id);
        }
        if let (Some(reason), false) = (&rule.rejected, items.is_empty()) {
            let _ = writeln!(notes, "- {} rules: {reason}", case.id);
        }
        for key in [case.language.clone(), "all".into()] {
            let total = totals.entry(key).or_default();
            total.cases += 1;
            total.items += case.expected.len();
            total.rules += rule.edits;
            total.flagged += flagged;
            total.model += model.edits;
            total.altered += model.altered;
            total.rejected += usize::from(model.rejected.is_some());
            // Rules first; the model only when the rules flagged something.
            total.hybrid += if flagged == 0 {
                rule.edits
            } else {
                model.edits
            };
            total.rules_exact += usize::from(rule.edits == 0);
            total.model_exact += usize::from(model.edits == 0);
            total.seconds += answer.seconds;
        }
    }
    out.push_str(
        "\n| Language | Cases | Items | Rule edits | Rule flagged lines | Rule exact cases | Model edits | Model altered lines | Model rejected | Model exact cases | Hybrid edits | Model s |\n\
         |---|---|---|---|---|---|---|---|---|---|---|---|\n",
    );
    for (language, t) in &totals {
        let _ = writeln!(
            out,
            "| {language} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {:.1} |",
            t.cases,
            t.items,
            t.rules,
            t.flagged,
            t.rules_exact,
            t.model,
            t.altered,
            t.rejected,
            t.model_exact,
            t.hybrid,
            t.seconds,
        );
    }
    out.push_str("\n## Validator messages\n\n");
    out.push_str(if notes.is_empty() { "None.\n" } else { &notes });
    let _ = write!(
        out,
        "\n## Recorded run\n\n```json\n{}\n```\n",
        serde_json::to_string_pretty(&run).unwrap()
    );
    out
}

#[test]
fn expected_structures_compile_except_unknown_speakers() {
    let catalog = catalog();
    for case in corpus() {
        let expected = normalize(&case.expected, &case.default_set);
        assert_eq!(edits(&expected, &expected), 0, "{}", case.id);
        let result = validate(&case, &expected, &catalog);
        if case.id.ends_with("-unknown") {
            assert!(result.unwrap_err().contains("MIKKO"), "{}", case.id);
        } else {
            assert_eq!(result, Ok(()), "{}", case.id);
        }
    }
}

#[test]
fn edit_counting() {
    let line = |s: &str, t: &str| json!({"kind": "line", "speaker": s, "text": t});
    let pause = json!({"kind": "pause", "seconds": 1.0});
    let want = [line("A", "x"), pause.clone(), line("B", "y")];
    assert_eq!(edits(&want, &want), 0);
    assert_eq!(edits(&want, &[]), 3);
    assert_eq!(edits(&[], &want), 3);
    assert_eq!(edits(&want, &[line("A", "x"), line("B", "y")]), 1);
    assert_eq!(edits(&want, &[line("B", "x"), pause, line("B", "z")]), 2);
}

#[test]
fn tidy_input_needs_no_model() {
    for case in corpus().iter().filter(|c| c.id.ends_with("-tidy")) {
        let (items, flagged) = rules(case);
        let result = score(case, &items, &catalog());
        assert_eq!((flagged, result.edits), (0, 0), "{}", case.id);
        assert_eq!(result.rejected, None, "{}", case.id);
    }
}

#[test]
fn committed_results_match_the_recorded_answers() {
    let report = report();
    if std::env::var_os("K40_WRITE").is_some() {
        std::fs::write(folder().join("results.md"), &report).unwrap();
    }
    assert_eq!(read("results.md"), report);
}
