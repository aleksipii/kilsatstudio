//! Controlled English prose to a story (`kilsat_story: 1`) — V3 slice.
//!
//! A small, rule-based interpreter: a fixed header, then one clause per sentence from a
//! closed vocabulary. It writes story YAML that the existing [`crate::story`] parser and
//! compiler validate, so there is no second parser or compiler. Sentences it cannot
//! interpret are returned as [`Unresolved`] with a reason; nothing is guessed. No language
//! model is used and the result depends only on the input text.
//!
//! Limits of this slice: English only, one scene, the verbs listed in `interpret_clause`,
//! no plural subjects, no camera/lighting/sound sentences.

use crate::story::{EMOTIONS, POSITIONS};
use serde_yaml::{Mapping, Value};

pub const MAX_SOURCE_BYTES: usize = 64 * 1024;
pub const MAX_CLAUSES: usize = 200;

/// A header or structure error that stops interpretation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    /// One-based source line, 0 when the error concerns the whole input.
    pub line: usize,
    pub message: String,
}

/// A clause turned into a story beat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolved {
    pub line: usize,
    pub clause: String,
    /// Words of the clause that were understood but not applied or only approximated.
    pub note: Option<String>,
}

/// A clause that was not interpreted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unresolved {
    pub line: usize,
    pub clause: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Interpretation {
    /// Story YAML for [`crate::story::compile_story`].
    pub story_yaml: String,
    pub resolved: Vec<Resolved>,
    pub unresolved: Vec<Unresolved>,
}

impl Interpretation {
    /// Interpreted clauses divided by all clauses (1.0 when there are none).
    pub fn coverage(&self) -> f64 {
        let total = self.resolved.len() + self.unresolved.len();
        if total == 0 {
            1.0
        } else {
            self.resolved.len() as f64 / total as f64
        }
    }
}

struct Header {
    title: String,
    set: String,
    language: String,
    time: Option<String>,
    cast: Vec<String>,
    positions: Vec<(String, String)>,
}

fn diag(line: usize, message: impl Into<String>) -> Diagnostic {
    Diagnostic {
        line,
        message: message.into(),
    }
}

/// Interpret controlled English. The header (before a `---` line) holds
/// `Title:`, `Set:`, `Language:` (`en` or `en-gb`), optional `Time:`, `Cast:` (character ids)
/// and `Start:` (`ID position, ID position`).
pub fn interpret_en(source: &str) -> Result<Interpretation, Vec<Diagnostic>> {
    if source.len() > MAX_SOURCE_BYTES {
        return Err(vec![diag(
            0,
            format!("source exceeds {MAX_SOURCE_BYTES} bytes"),
        )]);
    }
    let source = source.trim_start_matches('\u{feff}');
    let mut header_lines = Vec::new();
    let mut body = Vec::new();
    let mut in_body = false;
    for (index, raw) in source.lines().enumerate() {
        let number = index + 1;
        if !in_body && raw.trim() == "---" {
            in_body = true;
        } else if in_body {
            body.push((number, raw));
        } else {
            header_lines.push((number, raw));
        }
    }
    if !in_body {
        return Err(vec![diag(
            0,
            "missing `---` line between the header and the story",
        )]);
    }
    let header = parse_header(&header_lines)?;

    let mut resolved = Vec::new();
    let mut unresolved = Vec::new();
    let mut beats: Vec<Value> = Vec::new();
    let mut clause_count = 0;
    for (number, raw) in body {
        for sentence in split_sentences(raw) {
            for clause in split_clauses(&sentence, &header.cast) {
                clause_count += 1;
                if clause_count > MAX_CLAUSES {
                    return Err(vec![diag(
                        number,
                        format!("more than {MAX_CLAUSES} clauses"),
                    )]);
                }
                match interpret_clause(&clause, &header.cast) {
                    Ok((beat, note)) => {
                        beats.push(Value::Mapping(beat));
                        resolved.push(Resolved {
                            line: number,
                            clause,
                            note,
                        });
                    }
                    Err(reason) => unresolved.push(Unresolved {
                        line: number,
                        clause,
                        reason,
                    }),
                }
            }
        }
    }
    if beats.is_empty() {
        return Err(vec![diag(0, "no clause could be interpreted")]);
    }
    let story_yaml = build_yaml(&header, beats).map_err(|e| vec![diag(0, e)])?;
    Ok(Interpretation {
        story_yaml,
        resolved,
        unresolved,
    })
}

fn parse_header(lines: &[(usize, &str)]) -> Result<Header, Vec<Diagnostic>> {
    let mut errors = Vec::new();
    let (mut title, mut set, mut language, mut time) = (None, None, None, None);
    let mut cast: Vec<String> = Vec::new();
    let mut positions: Vec<(String, String)> = Vec::new();
    for &(number, raw) in lines {
        let text = raw.trim();
        if text.is_empty() {
            continue;
        }
        let Some((key, value)) = text.split_once(':') else {
            errors.push(diag(number, "header lines look like `Key: value`"));
            continue;
        };
        let value = value.trim().to_string();
        match key.trim().to_ascii_lowercase().as_str() {
            "title" => title = Some(value),
            "set" => set = Some(value),
            "language" => language = Some(value.to_ascii_lowercase()),
            "time" => time = Some(value.to_ascii_lowercase()),
            "cast" => {
                cast = value
                    .split(',')
                    .map(|id| id.trim().to_ascii_uppercase())
                    .filter(|id| !id.is_empty())
                    .collect()
            }
            "start" => {
                for part in value.split(',') {
                    let mut words = part.split_whitespace();
                    match (words.next(), words.next(), words.next()) {
                        (Some(id), Some(position), None) => {
                            positions.push((id.to_ascii_uppercase(), position.to_ascii_lowercase()))
                        }
                        _ => errors.push(diag(number, "`Start:` is `ID position, ID position`")),
                    }
                }
            }
            other => errors.push(diag(number, format!("unknown header key `{other}`"))),
        }
    }
    let need = |value: &Option<String>, name: &str, errors: &mut Vec<Diagnostic>| {
        if value.as_deref().map(str::trim).unwrap_or("").is_empty() {
            errors.push(diag(0, format!("header needs `{name}:`")));
        }
    };
    need(&title, "Title", &mut errors);
    need(&set, "Set", &mut errors);
    need(&language, "Language", &mut errors);
    if cast.is_empty() {
        errors.push(diag(0, "header needs `Cast:` with at least one character"));
    }
    if let Some(language) = &language {
        if language != "en" && language != "en-gb" {
            errors.push(diag(0, "`Language:` must be `en` or `en-gb` in this slice"));
        }
    }
    for (id, position) in &positions {
        if !cast.contains(id) {
            errors.push(diag(
                0,
                format!("`Start:` names {id}, who is not in `Cast:`"),
            ));
        }
        if !POSITIONS.iter().any(|(name, _)| name == position) {
            errors.push(diag(
                0,
                format!("`Start:` position `{position}` is unknown"),
            ));
        }
    }
    for id in &cast {
        if !positions.iter().any(|(who, _)| who == id) {
            errors.push(diag(0, format!("`Start:` needs a position for {id}")));
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    Ok(Header {
        title: title.unwrap_or_default(),
        set: set.unwrap_or_default(),
        language: language.unwrap_or_default(),
        time,
        cast,
        positions,
    })
}

fn is_quote(c: char) -> bool {
    matches!(c, '"' | '\u{201c}' | '\u{201d}')
}

/// Split a line at `.`, `!` or `?` outside quotes when followed by whitespace or the end
/// (so `1.5` and dialogue punctuation stay intact).
fn split_sentences(line: &str) -> Vec<String> {
    let chars: Vec<char> = line.chars().collect();
    let mut out = Vec::new();
    let mut current = String::new();
    let mut in_quote = false;
    for (i, &c) in chars.iter().enumerate() {
        current.push(c);
        if is_quote(c) {
            in_quote = !in_quote;
        }
        let ends = matches!(c, '.' | '!' | '?')
            && !in_quote
            && chars.get(i + 1).is_none_or(|next| next.is_whitespace());
        if ends {
            let sentence = current.trim().to_string();
            if !sentence.is_empty() {
                out.push(sentence);
            }
            current.clear();
        }
    }
    let rest = current.trim();
    if !rest.is_empty() {
        out.push(rest.to_string());
    }
    out
}

const CLAUSE_VERBS: [&str; 8] = [
    "stops",
    "is",
    "looks",
    "walks",
    "approaches",
    "turns",
    "runs",
    "says",
];

/// `X stops and is startled` becomes two clauses with the same subject. Quoted text is not split.
fn split_clauses(sentence: &str, cast: &[String]) -> Vec<String> {
    if sentence.chars().any(is_quote) {
        return vec![sentence.to_string()];
    }
    let trimmed = sentence.trim_end_matches(['.', '!', '?']).trim();
    let words: Vec<&str> = trimmed.split_whitespace().collect();
    let Some(subject) = words.first() else {
        return vec![sentence.to_string()];
    };
    if !cast.contains(&subject.to_ascii_uppercase()) {
        return vec![sentence.to_string()];
    }
    let mut clauses = Vec::new();
    let mut current: Vec<&str> = vec![subject];
    let mut i = 1;
    while i < words.len() {
        let is_split = words[i].eq_ignore_ascii_case("and")
            && words
                .get(i + 1)
                .is_some_and(|next| CLAUSE_VERBS.contains(&next.to_ascii_lowercase().as_str()));
        if is_split {
            clauses.push(current.join(" "));
            current = vec![subject];
        } else {
            current.push(words[i]);
        }
        i += 1;
    }
    clauses.push(current.join(" "));
    clauses
}

fn strip_word(word: &str) -> String {
    word.trim_matches(|c: char| !c.is_alphanumeric() && c != '_')
        .to_ascii_lowercase()
}

/// Manner adverbs: the beat field they set, or `None` when only noted.
fn adverb(word: &str) -> Option<(&'static str, Option<(&'static str, Value)>)> {
    match word {
        "carefully" => Some(("carefully", Some(("gait", "sneak".into())))),
        "quietly" => Some(("quietly", Some(("gait", "tiptoe".into())))),
        "slowly" => Some(("slowly", Some(("pace", 0.6.into())))),
        "quickly" => Some(("quickly", Some(("pace", 1.4.into())))),
        "suddenly" => Some(("suddenly", None)),
        _ => None,
    }
}

fn emotion_for(word: &str) -> Option<(&'static str, Option<&'static str>)> {
    for known in EMOTIONS {
        if word == known {
            return Some((known, None));
        }
    }
    match word {
        "calm" => Some(("neutral", None)),
        "startled" => Some(("surprised", Some("`startled` shown as `surprised`"))),
        "scared" | "frightened" | "afraid" => Some((
            "surprised",
            Some("the story format has no fear emotion; shown as `surprised`"),
        )),
        _ => None,
    }
}

fn mapping(pairs: Vec<(&str, Value)>) -> Mapping {
    let mut map = Mapping::new();
    for (key, value) in pairs {
        map.insert(Value::String(key.into()), value);
    }
    map
}

/// Interpret one clause. `Ok` holds the beat and an optional note; `Err` the reason.
fn interpret_clause(clause: &str, cast: &[String]) -> Result<(Mapping, Option<String>), String> {
    let text = clause.trim().trim_end_matches(['.', '!', '?']).trim();
    let lowered = text.to_ascii_lowercase();
    if lowered == "pause" || lowered.starts_with("pause ") {
        let words: Vec<String> = lowered.split_whitespace().map(strip_word).collect();
        if words.len() > 3
            || words
                .get(2)
                .is_some_and(|unit| !matches!(unit.as_str(), "s" | "second" | "seconds"))
        {
            return Err("a pause is `Pause` or `Pause N seconds`".into());
        }
        let seconds = match words.get(1) {
            None => 1.0,
            Some(number) => number
                .parse::<f64>()
                .ok()
                .filter(|s| s.is_finite() && *s > 0.0 && *s <= 30.0)
                .ok_or_else(|| "pause length must be 0–30 seconds".to_string())?,
        };
        return Ok((mapping(vec![("pause", seconds.into())]), None));
    }
    let mut parts = text.split_whitespace();
    let subject = parts
        .next()
        .map(|w| {
            w.trim_matches(|c: char| !c.is_alphanumeric())
                .to_ascii_uppercase()
        })
        .unwrap_or_default();
    if !cast.contains(&subject) {
        return Err("the sentence does not start with a character from `Cast:`".into());
    }
    let rest_text = text[text.find(char::is_whitespace).unwrap_or(text.len())..].trim();

    // Dialogue: `X says: "..."` or `X whispers: "..."`.
    let verb = rest_text
        .split(|c: char| c.is_whitespace() || c == ':' || c == ',')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if verb == "says" || verb == "whispers" {
        let first = rest_text.find(is_quote);
        let last = rest_text.rfind(is_quote);
        return match (first, last) {
            // Nothing around or between the quotes may be dropped silently.
            (Some(a), Some(b))
                if b > a
                    && (!rest_text[verb.len()..a]
                        .trim_matches(|c: char| c.is_whitespace() || c == ':' || c == ',')
                        .is_empty()
                        || rest_text[b..].chars().skip(1).any(|c| !c.is_whitespace())
                        || rest_text[a..b].chars().filter(|c| is_quote(*c)).count() != 1) =>
            {
                Err("a dialogue sentence is only `X says: \"...\"`".into())
            }
            (Some(a), Some(b)) if b > a => {
                let line = rest_text[a..b]
                    .trim_start_matches(is_quote)
                    .trim()
                    .to_string();
                if line.is_empty() {
                    return Err("empty dialogue".into());
                }
                let note = (verb == "whispers").then(|| {
                    "whisper is not rendered as a speech style; spoken normally".to_string()
                });
                Ok((
                    mapping(vec![("say", subject.into()), ("line", line.into())]),
                    note,
                ))
            }
            _ => Err("dialogue must be in double quotes".into()),
        };
    }

    // Words without quotes; pull manner adverbs out first.
    let mut words: Vec<String> = Vec::new();
    let mut adverbs: Vec<(&'static str, Option<(&'static str, Value)>)> = Vec::new();
    for raw in rest_text.split_whitespace() {
        let word = strip_word(raw);
        if let Some(found) = adverb(&word) {
            adverbs.push(found);
        } else if !word.is_empty() {
            words.push(word);
        }
    }
    let slices: Vec<&str> = words.iter().map(String::as_str).collect();
    let as_target = |name: &[&str]| -> Result<String, String> {
        let name: Vec<&str> = name.iter().copied().filter(|w| *w != "the").collect();
        if name.is_empty() {
            return Err("missing target".into());
        }
        let id = name.join("_");
        if cast.contains(&id.to_ascii_uppercase()) {
            return Ok(id.to_ascii_uppercase());
        }
        if POSITIONS.iter().any(|(position, _)| *position == id) {
            return Ok(id);
        }
        Err(format!(
            "`{}` is not a known position or character",
            name.join(" ")
        ))
    };

    let mut beat: Vec<(&str, Value)> = vec![("do", subject.clone().into())];
    let mut dropped: Vec<String> = Vec::new();
    let mut apply_move_adverbs = false;
    let mut note: Option<String> = None;
    match slices.as_slice() {
        ["stops"] => beat.push(("hold", 0.5.into())),
        ["is" | "looks" | "feels" | "becomes", word] => {
            let (emotion, emotion_note) =
                emotion_for(word).ok_or_else(|| format!("`{word}` is not a known emotion"))?;
            beat.push(("emotion", emotion.into()));
            beat.push(("hold", 0.5.into()));
            note = emotion_note.map(str::to_string);
        }
        ["looks", "at", target @ ..] | ["turns", "to", "look", "at", target @ ..] => {
            let who = as_target(target)?;
            if POSITIONS
                .iter()
                .any(|(position, _)| *position == who.to_ascii_lowercase())
            {
                return Err("looks at a character, not a position".into());
            }
            beat.push(("look", who.into()));
        }
        [verb @ ("walks" | "moves" | "goes" | "runs"), "to", target @ ..] => {
            beat.push(("move_to", as_target(target)?.into()));
            if *verb == "runs" {
                beat.push(("gait", "run".into()));
            }
            apply_move_adverbs = true;
        }
        ["approaches", target @ ..] => {
            let who = as_target(target)?;
            if POSITIONS
                .iter()
                .any(|(position, _)| *position == who.to_ascii_lowercase())
            {
                return Err("approaches a character, not a position".into());
            }
            beat.push(("move_to", who.into()));
            apply_move_adverbs = true;
        }
        _ => return Err("sentence shape is not in the vocabulary".into()),
    }
    for (name, effect) in adverbs {
        match effect {
            Some((field, value)) if apply_move_adverbs => {
                if let Some(existing) = beat.iter_mut().find(|(key, _)| *key == field) {
                    existing.1 = value;
                } else {
                    beat.push((field, value));
                }
            }
            _ => dropped.push(name.to_string()),
        }
    }
    if !dropped.is_empty() {
        let extra = format!("manner not applied: {}", dropped.join(", "));
        note = Some(match note {
            Some(existing) => format!("{existing}; {extra}"),
            None => extra,
        });
    }
    Ok((mapping(beat), note))
}

fn slug(title: &str) -> String {
    let mut out = String::new();
    for c in title.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('_') && !out.is_empty() {
            out.push('_');
        }
    }
    let out = out.trim_end_matches('_').to_string();
    if out.is_empty() {
        "scene".into()
    } else {
        out
    }
}

fn build_yaml(header: &Header, beats: Vec<Value>) -> Result<String, String> {
    let cast: Mapping = header
        .cast
        .iter()
        .map(|id| (Value::String(id.clone()), Value::Mapping(Mapping::new())))
        .collect();
    let positions: Mapping = header
        .positions
        .iter()
        .map(|(id, place)| (Value::String(id.clone()), Value::String(place.clone())))
        .collect();
    let mut scene = vec![
        ("id", Value::String(slug(&header.title))),
        ("set", Value::String(header.set.clone())),
    ];
    if let Some(time) = &header.time {
        scene.push(("time", Value::String(time.clone())));
    }
    scene.push(("positions", Value::Mapping(positions)));
    scene.push(("beats", Value::Sequence(beats)));
    let root = mapping(vec![
        ("kilsat_story", 1.into()),
        ("title", Value::String(header.title.clone())),
        ("language", Value::String(header.language.clone())),
        ("cast", Value::Mapping(cast)),
        (
            "scenes",
            Value::Sequence(vec![Value::Mapping(mapping(scene))]),
        ),
    ]);
    serde_yaml::to_string(&Value::Mapping(root)).map_err(|e| e.to_string())
}
