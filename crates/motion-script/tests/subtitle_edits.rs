use motion_script::{
    apply_audio_cues, apply_subtitle_edits, parse, remove_character, SceneSubtitles,
};
use std::collections::BTreeMap;

const SOURCE: &str = "project: {title: Testi, fps: 24, width: 320, height: 180}\ncharacters:\n  EMMA: {asset: characters/emma}\n  OTTO: {asset: characters/otto}\nscenes:\n  - id: intro\n    duration: 8\n    composition:\n      audio_cues:\n        - {id: door, asset: audio/door.wav, at: 4}\n    events:\n      - {type: speak, actor: EMMA, at: 0, text: 'Hei, mitä kuuluu?', audio: a.wav}\n";

fn names(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect()
}

fn edits(line: &str, sound: &str) -> SceneSubtitles {
    SceneSubtitles {
        lines: vec![line.into()],
        sounds: names(&[("door", sound)]),
    }
}

#[test]
fn edits_round_trip_and_blank_or_stale_entries_are_dropped() {
    let edited = apply_subtitle_edits(
        SOURCE,
        0,
        &names(&[("EMMA", " Emma "), ("OTTO", "  ")]),
        &edits("  Hei, \n\n mitä   kuuluu? ", "[Ovi paukahtaa]"),
    )
    .unwrap();
    let script = parse(&edited).unwrap();
    assert_eq!(script.project.speaker_names, names(&[("EMMA", "Emma")]));
    let scene = &script.scenes[0].composition.subtitles;
    assert_eq!(*scene, edits("Hei,\nmitä kuuluu?", "[Ovi paukahtaa]"));
    assert_eq!(
        scene.caption_for("Hei,  mitä kuuluu?"),
        "Hei,\nmitä kuuluu?"
    );
    assert_eq!(scene.caption_for("Hei taas"), "Hei taas");
    // A newline in the spoken text is not an authored break.
    assert_eq!(scene.caption_for("Hei\ntaas"), "Hei taas");

    // No break, other words and a blank sound leave nothing behind.
    for line in ["Hei, mitä kuuluu?", "Aivan\nmuuta"] {
        let cleared = apply_subtitle_edits(&edited, 0, &names(&[]), &edits(line, " ")).unwrap();
        assert!(!cleared.contains("subtitles"), "{cleared}");
        assert!(!cleared.contains("speaker_names"), "{cleared}");
    }
}

#[test]
fn removed_cues_and_characters_take_their_entries_with_them() {
    let edited = apply_subtitle_edits(
        SOURCE,
        0,
        &names(&[("OTTO", "Otto")]),
        &edits("Hei,\nmitä kuuluu?", "[Ovi]"),
    )
    .unwrap();
    let silent = apply_audio_cues(&edited, 0, &[]).unwrap();
    assert!(parse(&silent).unwrap().scenes[0]
        .composition
        .subtitles
        .sounds
        .is_empty());
    let alone = remove_character(&edited, "OTTO").unwrap();
    assert!(parse(&alone).unwrap().project.speaker_names.is_empty());
}

#[test]
fn invalid_references_and_texts_are_rejected() {
    let apply =
        |n: &BTreeMap<String, String>, s: &SceneSubtitles| apply_subtitle_edits(SOURCE, 0, n, s);
    let none = SceneSubtitles::default();
    assert!(apply(&names(&[("NOBODY", "x")]), &none).is_err());
    assert!(apply(&names(&[("EMMA", &"x".repeat(65))]), &none).is_err());
    let unknown = SceneSubtitles {
        sounds: names(&[("window", "[Ikkuna]")]),
        ..SceneSubtitles::default()
    };
    let error = apply(&names(&[]), &unknown).unwrap_err().to_string();
    assert!(error.contains("unknown audio cue window"), "{error}");
    assert!(apply(&names(&[]), &edits("Hei,\nmitä kuuluu?", &"x".repeat(1025))).is_err());
}
