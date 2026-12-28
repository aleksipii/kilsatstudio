use crate::controlled_language::*;
use crate::story::{compile_story, CatalogCharacter, CatalogSet, StoryCatalog};
use crate::Script;

const STARTER: &str = include_str!("../../../examples/stick-studio/stick-studio.kilsat");

fn catalog() -> StoryCatalog {
    let document: serde_json::Value = serde_json::from_str(STARTER).unwrap();
    let script: Script = crate::parse(document["source"].as_str().unwrap()).unwrap();
    let characters = script
        .characters
        .iter()
        .map(|(id, character)| {
            (
                id.clone(),
                CatalogCharacter {
                    name: id.to_lowercase(),
                    description: "test character".into(),
                    character: character.clone(),
                    accent: "#5e91ae".into(),
                    english_voice: "am_michael".into(),
                    finnish_voice: "piper_harri".into(),
                    speed: 1.0,
                },
            )
        })
        .collect();
    let sets = ["toimisto"]
        .into_iter()
        .map(|id| {
            (
                id.to_string(),
                CatalogSet {
                    name: id.into(),
                    description: "test set".into(),
                    background_color: "#eddec9".into(),
                    angles: vec!["front".into()],
                },
            )
        })
        .collect();
    StoryCatalog { characters, sets }
}

const HEADER: &str = "Title: Server Room Noise\nSet: toimisto\nLanguage: en\nTime: night\nCast: Veikko, Sisu\nStart: Veikko left, Sisu far_right\n---\n";

fn story(body: &str) -> String {
    format!("{HEADER}{body}")
}

const K1_LIKE: &str = "Veikko walks to the center.
Suddenly a strange noise comes from the cabinet.
Veikko stops and is startled.
Sisu approaches Veikko carefully.
Veikko whispers: \"Did you hear that? Really.\"
Sisu turns slowly to look at Veikko.
Pause 1.5 seconds.
";

#[test]
fn k1_like_prose_is_interpreted_and_compiles_through_the_existing_story_path() {
    let result = interpret_en(&story(K1_LIKE)).unwrap();
    // 8 clauses: "stops and is startled" is two.
    assert_eq!(result.resolved.len(), 7);
    assert_eq!(result.unresolved.len(), 1);
    assert_eq!(result.unresolved[0].line, HEADER.lines().count() + 2);
    assert!(result.unresolved[0]
        .reason
        .contains("does not start with a character"));
    assert!((result.coverage() - 7.0 / 8.0).abs() < 1e-9);

    let compiled = compile_story(&result.story_yaml, &catalog(), None)
        .unwrap_or_else(|e| panic!("{e:?}\n{}", result.story_yaml));
    assert_eq!(compiled.lines.len(), 1);
    assert_eq!(compiled.lines[0].text, "Did you hear that? Really.");
    assert!(compiled.duration > 0.0);
}

#[test]
fn interpretation_is_deterministic() {
    let a = interpret_en(&story(K1_LIKE)).unwrap();
    let b = interpret_en(&story(K1_LIKE)).unwrap();
    assert_eq!(a, b);
    let first = compile_story(&a.story_yaml, &catalog(), None).unwrap();
    let second = compile_story(&b.story_yaml, &catalog(), None).unwrap();
    assert_eq!(
        crate::to_source(&first.script).unwrap(),
        crate::to_source(&second.script).unwrap()
    );
}

#[test]
fn approximations_and_dropped_manner_are_reported_not_hidden() {
    let result = interpret_en(&story(K1_LIKE)).unwrap();
    let note_for = |needle: &str| {
        result
            .resolved
            .iter()
            .find(|r| r.clause.contains(needle))
            .and_then(|r| r.note.clone())
    };
    assert!(note_for("startled").unwrap().contains("surprised"));
    assert!(note_for("whispers").unwrap().contains("not rendered"));
    // `slowly` on a look is understood but not applied.
    assert!(note_for("turns slowly").unwrap().contains("slowly"));
    // `carefully` on an approach is applied (gait), so it has no note.
    assert_eq!(note_for("approaches"), None);
    assert!(result.story_yaml.contains("gait: sneak"));
}

#[test]
fn fear_has_no_emotion_in_the_story_format_and_says_so() {
    let result = interpret_en(&story("Veikko is scared.\n")).unwrap();
    let note = result.resolved[0].note.as_deref().unwrap();
    assert!(note.contains("no fear emotion"));
}

#[test]
fn unknown_words_are_unresolved_with_a_reason() {
    let result = interpret_en(&story(
        "Veikko dances wildly.\nVeikko walks to the moon.\nVeikko stops.\n",
    ))
    .unwrap();
    assert_eq!(result.resolved.len(), 1);
    assert_eq!(result.unresolved.len(), 2);
    assert!(result.unresolved[0].reason.contains("vocabulary"));
    assert!(result.unresolved[1].reason.contains("not a known position"));
}

#[test]
fn plural_subjects_are_not_guessed() {
    let result = interpret_en(&story(
        "Veikko and Sisu walk to the center.\nVeikko stops.\n",
    ))
    .unwrap();
    assert_eq!(result.unresolved.len(), 1);
}

#[test]
fn header_errors_are_reported_together() {
    let source = "Title: X\nSet: toimisto\nLanguage: fi\nCast: Veikko\nStart: Sisu left\n---\nVeikko stops.\n";
    let errors = interpret_en(source).unwrap_err();
    let text: String = errors
        .iter()
        .map(|e| e.message.clone())
        .collect::<Vec<_>>()
        .join("|");
    assert!(text.contains("`en` or `en-gb`"));
    assert!(text.contains("not in `Cast:`"));
    assert!(text.contains("needs a position for VEIKKO"));
}

#[test]
fn missing_separator_and_empty_story_are_errors() {
    assert!(interpret_en("Title: X\n").is_err());
    let errors = interpret_en(&story("Nothing here makes sense.\n")).unwrap_err();
    assert!(errors[0].message.contains("no clause"));
}

#[test]
fn unknown_character_in_the_header_is_caught_by_the_story_compiler() {
    let source = story("Veikko stops.\n")
        .replace("Cast: Veikko, Sisu", "Cast: Veikko, Nobody")
        .replace("Sisu far_right", "Nobody far_right");
    let result = interpret_en(&source).unwrap();
    let errors = compile_story(&result.story_yaml, &catalog(), None).unwrap_err();
    assert!(!errors.is_empty());
}

#[test]
fn quoted_text_keeps_its_punctuation_and_decimals_are_not_sentence_ends() {
    let result = interpret_en(&story(
        "Veikko says: \"Wait. Stop! Now?\"\nPause 0.5 seconds.\n",
    ))
    .unwrap();
    assert_eq!(result.resolved.len(), 2);
    assert!(result.story_yaml.contains("Wait. Stop! Now?"));
}

#[test]
fn extra_words_around_dialogue_and_pauses_are_not_dropped() {
    let header = "Title: T\nSet: toimisto\nLanguage: en\nCast: SISU\nStart: SISU left\n---\n";
    let body = "Sisu says: \"Hi\" and stops.\nSisu says angrily: \"Hi\".\n\
                Pause 1 second and wave.\nPause 2 seconds.";
    let report = interpret_en(&format!("{header}{body}")).unwrap();
    assert_eq!(report.unresolved.len(), 3, "{:?}", report.unresolved);
    assert_eq!(report.resolved.len(), 1);
}
