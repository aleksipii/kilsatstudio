use super::*;

/// Two stick figures at canvas x positions in a 4 s scene per entry of
/// `scenes`: `(events, extra composition YAML)`.
fn source(size: (u32, u32), xs: (f64, f64), scenes: &[(&str, &str)], head: &str) -> String {
    let (width, height) = size;
    let y = f64::from(height) * 0.7;
    let actor = |id: &str| {
        format!("{id}: {{asset: characters/x, voice: {{provider: kokoro, preset: af_heart, language: en-us, speed: 1.0}}}}")
    };
    let mut text = format!(
        "project: {{title: t, fps: 24, width: {width}, height: {height}}}\ncharacters: {{{}, {}}}\n{head}scenes:\n",
        actor("ANNA"),
        actor("BERT"),
    );
    for (index, (events, composition)) in scenes.iter().enumerate() {
        text.push_str(&format!(
            "  - id: s{index}\n    duration: 4\n    events:\n      \
             - {{type: move, actor: ANNA, at: 0, x: {}, y: {y}, duration: 0.01}}\n      \
             - {{type: move, actor: BERT, at: 0, x: {}, y: {y}, duration: 0.01}}\n",
            xs.0, xs.1
        ));
        for event in events.lines() {
            text.push_str(&format!("      - {event}\n"));
        }
        if !composition.is_empty() {
            text.push_str(&format!("    composition:\n      {composition}\n"));
        }
    }
    motion_script::to_source(&motion_script::parse(&text).unwrap()).unwrap()
}

const TALL: (u32, u32) = (1080, 1920);
const DIALOGUE: &str = "{type: speak, at: 1.0, actor: ANNA, text: Hi}\n\
                        {type: speak, at: 2.0, actor: BERT, text: Ho}";

fn frames(source: &str, scene: usize) -> Vec<EvaluatedScene> {
    let script = motion_script::parse(source).unwrap();
    (0..96)
        .map(|f| motion_scene::evaluate(&script, scene, f64::from(f) / 24.0).unwrap())
        .collect()
}

fn assert_speaker_visible(frames: &[EvaluatedScene], first: usize, last: usize, actor: &str) {
    for (index, frame) in frames.iter().enumerate().take(last).skip(first) {
        assert_eq!(cut(frame, actor), Some(false), "{actor} frame {index}");
    }
}

#[test]
fn only_the_stretch_with_an_offscreen_speaker_is_reframed() {
    let original = source(TALL, (300.0, 1700.0), &[(DIALOGUE, "")], "");
    assert_eq!(cut(&frames(&original, 0)[60], "BERT"), Some(true));
    let result = reframe(&original).unwrap();
    assert_eq!(result.problems, Vec::<String>::new());
    assert_eq!(result.changed, 1);
    let updated = result.source.unwrap();
    let after = frames(&updated, 0);
    assert_speaker_visible(&after, 24, 48, "ANNA");
    assert_speaker_visible(&after, 48, 96, "BERT");
    // Before BERT's line the picture is what it was, then it cuts.
    for (old, new) in frames(&original, 0).iter().zip(&after).take(48) {
        assert_eq!(old.camera, new.camera, "{}", new.time);
    }
    // One still framing, centred on the speaker.
    assert_eq!(after[48].camera, after[95].camera);
    let (_, head) = face(&after[60], "BERT").unwrap();
    let on_canvas = project(&after[60], head);
    assert!(((on_canvas.min.x + on_canvas.max.x) / 2.0 - 540.0).abs() < 1e-6);
    // Only the camera changed, and running again changes nothing.
    let (old, new) = (
        motion_script::parse(&original).unwrap(),
        motion_script::parse(&updated).unwrap(),
    );
    assert_eq!(old.scenes[0].events, new.scenes[0].events);
    assert_eq!(
        reframe(&updated).unwrap(),
        Reframed {
            source: None,
            changed: 0,
            problems: Vec::new()
        }
    );
    assert_eq!(reframe(&original).unwrap().source, Some(updated));
}

#[test]
fn a_return_to_a_framed_speaker_shows_the_authored_camera_again() {
    let events = "{type: speak, at: 0.5, actor: BERT, text: Ho}\n\
                  {type: speak, at: 2.0, actor: ANNA, text: Hi}";
    let original = source(TALL, (300.0, 1700.0), &[(events, "")], "");
    let after = frames(&reframe(&original).unwrap().source.unwrap(), 0);
    assert_speaker_visible(&after, 12, 48, "BERT");
    for (old, new) in frames(&original, 0).iter().zip(&after) {
        if new.time < 0.45 || new.time >= 2.0 {
            assert_eq!(old.camera, new.camera, "{}", new.time);
        }
    }
}

#[test]
fn square_works_and_landscape_is_refused() {
    let square = source((1080, 1080), (300.0, 1700.0), &[(DIALOGUE, "")], "");
    let result = reframe(&square).unwrap();
    assert_eq!(result.problems, Vec::<String>::new());
    assert_speaker_visible(&frames(&result.source.unwrap(), 0), 48, 96, "BERT");
    let wide = source((1920, 1080), (300.0, 2500.0), &[(DIALOGUE, "")], "");
    assert!(reframe(&wide).unwrap_err().contains("9:16"));
}

#[test]
fn a_locked_camera_is_never_written_and_is_reported() {
    let locked = "camera_lock: true\n      camera: [{at: 0, x: 5, y: 0, zoom: 1}]";
    let original = source(
        TALL,
        (300.0, 1700.0),
        &[(DIALOGUE, locked), (DIALOGUE, "")],
        "",
    );
    let result = reframe(&original).unwrap();
    assert_eq!(result.changed, 1);
    assert_eq!(result.problems.len(), 1, "{:?}", result.problems);
    assert!(result.problems[0].starts_with("s0: BERT"));
    assert!(result.problems[0].contains("lukittu"));
    let updated = motion_script::parse(&result.source.unwrap()).unwrap();
    assert_eq!(
        updated.scenes[0].composition,
        motion_script::parse(&original).unwrap().scenes[0].composition
    );
}

#[test]
fn a_walking_speaker_is_followed_on_every_frame() {
    let events = "{type: speak, at: 0.5, actor: ANNA, text: Hi}\n\
                  {type: move, actor: ANNA, at: 0.5, x: 2100, y: 1344, duration: 3.0}";
    let original = source(TALL, (300.0, 900.0), &[(events, "")], "");
    let result = reframe(&original).unwrap();
    assert_eq!(result.problems, Vec::<String>::new());
    let after = frames(&result.source.unwrap(), 0);
    assert_speaker_visible(&after, 12, 96, "ANNA");
    assert!(after[90].camera.x > after[30].camera.x);
}

#[test]
fn a_face_that_jumps_away_between_keys_is_reported_not_hidden() {
    // A move far quicker than the key spacing cannot be followed smoothly.
    let events = "{type: speak, at: 0.5, actor: ANNA, text: Hi}\n\
                  {type: move, actor: ANNA, at: 1.3, x: 2100, y: 1344, duration: 0.05}";
    let original = source(TALL, (300.0, 900.0), &[(events, "")], "");
    let result = reframe(&original).unwrap();
    assert_eq!(result.problems.len(), 1, "{:?}", result.problems);
    assert!(result.problems[0].contains("ei saatu sovitettua"));
}

#[test]
fn the_reverse_angle_and_rule_cameras_are_kept_in_the_result() {
    let reverse = "camera: [{at: 0, x: 0, y: 0, zoom: 1, angle: reverse}]";
    let original = source(TALL, (300.0, 1700.0), &[(DIALOGUE, reverse)], "");
    let result = reframe(&original).unwrap();
    assert_eq!(result.problems, Vec::<String>::new());
    let after = frames(&result.source.unwrap(), 0);
    assert!(after.iter().all(|f| f.camera.angle == CameraAngle::Reverse));
    assert_speaker_visible(&after, 24, 48, "ANNA");
    assert_speaker_visible(&after, 48, 96, "BERT");

    let rules =
        "rules:\n  push: {on: time, at: 2.5, then: {type: camera, preset: push_in, duration: 1}}\n";
    let original = source(TALL, (300.0, 1700.0), &[(DIALOGUE, "")], rules);
    let result = reframe(&original).unwrap();
    assert_eq!(result.problems, Vec::<String>::new());
    assert_speaker_visible(&frames(&result.source.unwrap(), 0), 48, 96, "BERT");
}

#[test]
fn the_button_is_one_undo_step_and_preview_matches_export() {
    let mut studio = crate::Studio::default();
    studio.source = source(TALL, (300.0, 1700.0), &[(DIALOGUE, ""), (DIALOGUE, "")], "");
    studio.validate();
    let before = studio.source.clone();
    assert_eq!(studio.keep_speaker_in_frame(), Vec::<String>::new());
    let after = studio.source.clone();
    assert_ne!(after, before, "{}", studio.status);
    assert!(studio.status.contains("2 kohtaukseen"), "{}", studio.status);
    // Export evaluates through ValidatedScript, preview through `evaluate`.
    let script = studio.script.clone().unwrap();
    let export = validated(&script).unwrap();
    for f in [0, 47, 48, 95] {
        let at = f64::from(f) / 24.0;
        assert_eq!(
            export.evaluate(1, at).unwrap().camera,
            motion_scene::evaluate(&script, 1, at).unwrap().camera
        );
    }
    studio.undo_edit(false);
    assert_eq!(studio.source, before);
    assert!(!studio.history.can_undo());
    studio.undo_edit(true);
    assert_eq!(studio.source, after);
}
