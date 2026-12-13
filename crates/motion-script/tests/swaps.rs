//! Swap sets, trigger keys and recorded takes (`motion_script::swaps`).
use motion_script::{
    parse, record_take, take_events, to_source, Error, Event, Script, SwapError, SwapSet,
    TriggerPress,
};

fn demo_source() -> String {
    std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/swap-triggers/swap-demo.yaml"
    ))
    .unwrap()
}

/// The demo with an empty scene, ready for a take.
fn empty_demo() -> (Script, String) {
    let mut script = parse(&demo_source()).unwrap();
    script.scenes[0].events.clear();
    let source = to_source(&script).unwrap();
    (script, source)
}

fn press(key: &str, at: f64) -> TriggerPress {
    TriggerPress {
        actor: "SANNA".into(),
        key: key.into(),
        at,
    }
}

fn swap_error(script: &Script) -> SwapError {
    let (id, character) = script.characters.iter().next().unwrap();
    character
        .swaps
        .as_ref()
        .unwrap()
        .validate_for(id, character)
        .unwrap_err()
}

#[test]
fn demo_parses_and_round_trips() {
    let script = parse(&demo_source()).unwrap();
    let swaps = script.characters["SANNA"].swaps.as_ref().unwrap();
    assert_eq!(swaps.version, 1);
    assert_eq!(swaps.sets.len(), 5);
    assert_eq!(swaps.triggers.len(), 14);
    let again = parse(&to_source(&script).unwrap()).unwrap();
    assert_eq!(
        again.characters["SANNA"].swaps,
        script.characters["SANNA"].swaps
    );
    assert_eq!(again.scenes[0].events, script.scenes[0].events);
}

#[test]
fn screenplays_without_swaps_are_unchanged() {
    let source = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/acting-rig.yaml"
    ))
    .unwrap();
    let script = parse(&source).unwrap();
    assert!(script.characters.values().all(|c| c.swaps.is_none()));
    assert!(!to_source(&script).unwrap().contains("swaps"));
}

#[test]
fn a_take_records_existing_event_types_and_swaps_at_frames() {
    let (script, source) = empty_demo();
    // Presses land between frames; each records the start of the frame on
    // screen when it was pressed.
    let presses = [
        press("h", 0.51),
        press("2", 1.0),
        press("w", 1.26),
        press("p", 2.49),
        press("c", 3.0),
        press("o", 3.54),
    ];
    let events = take_events(&script, 0, &presses).unwrap();
    assert_eq!(events.len(), 6);
    let frame = |at: f64| (at * 24.0).floor() / 24.0;
    let times: Vec<f64> = events.iter().map(|e| e.actor_time().0).collect();
    assert_eq!(
        times,
        presses.iter().map(|p| frame(p.at)).collect::<Vec<_>>()
    );
    for t in &times {
        assert_eq!((t * 24.0).fract(), 0.0, "{t} is on a frame");
    }
    assert!(
        matches!(&events[0], Event::Swap { set, variant, .. } if set == "hattu" && variant == "lippis")
    );
    assert!(matches!(&events[1], Event::Emotion { value, .. } if value == "happy"));
    assert!(
        matches!(&events[2], Event::Gesture { value, duration, .. } if value == "wave" && *duration == 1.2)
    );
    assert!(matches!(&events[4], Event::Pose { value, .. } if value == "crouch"));
    assert!(matches!(&events[5], Event::Swap { set, .. } if set == "oikea_kasi"));

    let (recorded, added) = record_take(&source, 0, &presses).unwrap();
    assert_eq!(added, 6);
    let recorded = parse(&recorded).unwrap();
    assert_eq!(recorded.scenes[0].events, events);
}

#[test]
fn same_set_on_one_frame_keeps_the_last_press_and_gestures_end_with_the_scene() {
    let (script, _) = empty_demo();
    let events = take_events(
        &script,
        0,
        &[press("h", 1.0), press("k", 1.01), press("w", 4.9)],
    )
    .unwrap();
    assert_eq!(events.len(), 2);
    assert!(matches!(&events[0], Event::Swap { variant, .. } if variant == "kruunu"));
    let Event::Gesture { at, duration, .. } = &events[1] else {
        panic!("gesture expected");
    };
    assert!(
        (at + duration - 5.0).abs() < 1e-9,
        "gesture ends with the scene"
    );
    // A press at the very end snaps to the last frame inside the scene.
    let last = take_events(&script, 0, &[press("h", 4.999)]).unwrap();
    assert_eq!(last[0].actor_time().0, 119.0 / 24.0);
    let last = take_events(&script, 0, &[press("h", 5.0 - 1e-7)]).unwrap();
    assert_eq!(last[0].actor_time().0, 119.0 / 24.0);
}

#[test]
fn presses_snap_to_the_sample_clock_frame_start_at_any_frame_rate() {
    use motion_script::swaps::snap_to_frame;
    for fps in [24u32, 25, 29, 30, 60, 7] {
        for frame in [0u64, 1, 17, 59, 100] {
            // The time preview and export evaluate this frame at.
            let start = (frame * 24_000 / u64::from(fps)) as f64 / 24_000.0;
            let next = ((frame + 1) * 24_000 / u64::from(fps)) as f64 / 24_000.0;
            for at in [start, start + 0.3 * (next - start), next - 1.0 / 24_000.0] {
                assert_eq!(
                    snap_to_frame(at, fps, 100.0).unwrap(),
                    start,
                    "{fps} fps frame {frame} at {at}"
                );
            }
        }
    }
}

#[test]
fn record_errors_are_typed() {
    let (script, source) = empty_demo();
    assert!(matches!(
        take_events(&script, 0, &[press("x", 1.0)]),
        Err(SwapError::UnboundKey { .. })
    ));
    assert!(matches!(
        take_events(&script, 0, &[press("h", 5.0)]),
        Err(SwapError::OutsideScene { .. })
    ));
    assert!(matches!(
        take_events(&script, 0, &[press("h", f64::NAN)]),
        Err(SwapError::OutsideScene { .. })
    ));
    assert!(matches!(
        take_events(&script, 3, &[press("h", 1.0)]),
        Err(SwapError::UnknownScene(3))
    ));
    let mut ghost = press("h", 1.0);
    ghost.actor = "NOBODY".into();
    assert!(matches!(
        take_events(&script, 0, &[ghost]),
        Err(SwapError::UnknownActor(_))
    ));
    // The source is not changed by a failed take.
    assert!(record_take(&source, 0, &[press("h", 1.0), press("x", 2.0)]).is_err());
}

#[test]
fn conflicting_sets_and_triggers_are_rejected() {
    let base = parse(&demo_source()).unwrap();
    let swaps = |script: &mut Script| {
        script
            .characters
            .get_mut("SANNA")
            .unwrap()
            .swaps
            .as_mut()
            .unwrap()
            .clone()
    };
    let with = |edit: &dyn Fn(&mut motion_script::SwapSets)| {
        let mut script = base.clone();
        let mut sets = swaps(&mut script);
        edit(&mut sets);
        script.characters.get_mut("SANNA").unwrap().swaps = Some(sets);
        script
    };

    // Two sets driving the same part.
    let script = with(&|s| {
        let hattu = s.sets["hattu"].clone();
        s.sets.insert("toinen_hattu".into(), hattu);
    });
    let error = swap_error(&script);
    assert!(
        matches!(&error, SwapError::Conflict { channel, .. } if channel == "part:hat"),
        "{error}"
    );
    assert!(
        matches!(script.validate(), Err(Error::Validation(m)) if m.contains("both control part:hat"))
    );

    // A hand-shape set and a parts set on the same hand part.
    let script = with(&|s| {
        s.sets.insert(
            "kasi_osat".into(),
            serde_yaml::from_str("{kind: parts, variants: {auki: {hand_r: open}}}").unwrap(),
        );
    });
    assert!(
        matches!(swap_error(&script), SwapError::Conflict { channel, .. } if channel == "part:hand_r")
    );

    // Two expression sets.
    let script = with(&|s| {
        let ilme = s.sets["ilme"].clone();
        s.sets.insert("ilme2".into(), ilme);
    });
    assert!(matches!(swap_error(&script), SwapError::Conflict { .. }));

    // A key bound twice.
    let script = with(&|s| {
        let mut again = s.triggers[0].clone();
        again.variant = Some("ilo".into());
        s.triggers.push(again);
    });
    assert!(matches!(swap_error(&script), SwapError::DuplicateKey { key, .. } if key == "1"));

    // Keys outside a–z / 0–9.
    for key in [" ", "A", "ä", "10", ""] {
        let script = with(&|s| s.triggers[0].key = key.into());
        assert!(
            matches!(swap_error(&script), SwapError::BadKey { .. }),
            "{key:?}"
        );
    }

    // Unknown references.
    let script = with(&|s| s.triggers[0].set = Some("puuttuu".into()));
    assert!(matches!(swap_error(&script), SwapError::UnknownSet { .. }));
    let script = with(&|s| s.triggers[0].variant = Some("puuttuu".into()));
    assert!(matches!(
        swap_error(&script),
        SwapError::UnknownVariant { .. }
    ));
    let script = with(&|s| {
        s.sets.insert(
            "rikki".into(),
            serde_yaml::from_str("{kind: parts, variants: {x: {hat: tiara}}}").unwrap(),
        );
    });
    assert!(matches!(swap_error(&script), SwapError::BadVariant { .. }));
    let script = with(&|s| {
        s.sets.insert(
            "rikki".into(),
            serde_yaml::from_str("{kind: parts, variants: {x: {siipi: ~}}}").unwrap(),
        );
    });
    assert!(matches!(swap_error(&script), SwapError::BadVariant { .. }));

    // A trigger with both a variant and a gesture.
    let script = with(&|s| s.triggers[0].gesture = Some("wave".into()));
    assert!(matches!(swap_error(&script), SwapError::BadTrigger { .. }));

    // Library walking needs a destination, so it is no trigger gesture.
    let script = with(&|s| {
        let t = s.triggers.last_mut().unwrap();
        t.gesture = Some("walk".into());
    });
    let error = swap_error(&script);
    assert!(
        matches!(&error, SwapError::BadGesture { reason, .. } if reason.contains("Kävely")),
        "{error}"
    );
    let script = with(&|s| s.triggers.last_mut().unwrap().duration = Some(0.0));
    assert!(matches!(swap_error(&script), SwapError::BadGesture { .. }));

    // An empty set and an unknown version.
    let script = with(&|s| {
        s.sets.insert(
            "tyhja".into(),
            SwapSet::Expression {
                variants: Default::default(),
            },
        );
    });
    assert!(matches!(swap_error(&script), SwapError::EmptySet { .. }));
    let script = with(&|s| s.version = 2);
    assert!(matches!(
        swap_error(&script),
        SwapError::UnsupportedVersion { found: 2, .. }
    ));
    assert!(matches!(script.validate(), Err(Error::Unsupported(_))));
}

#[test]
fn rigless_characters_get_a_clear_error_for_rig_sets() {
    let source = r#"
project: {title: t, fps: 24, width: 320, height: 240}
characters:
  A:
    asset: a
    swaps:
      version: 1
      sets:
        hattu: {kind: parts, variants: {lippis: {hat: cap}}}
scenes: [{id: s, duration: 2, events: []}]
"#;
    let error = parse(source).unwrap_err();
    assert!(
        matches!(&error, Error::Unsupported(m) if m.contains("needs a custom rig")),
        "{error}"
    );
    // Expressions and gestures need no rig.
    let ok = source.replace(
        "hattu: {kind: parts, variants: {lippis: {hat: cap}}}",
        "ilme: {kind: expression, variants: {ilo: happy}}\n      triggers: [{key: \"1\", set: ilme, variant: ilo}, {key: w, gesture: wave}]",
    );
    let script = parse(&ok).unwrap();
    let events = take_events(
        &script,
        0,
        &[
            TriggerPress {
                actor: "A".into(),
                key: "1".into(),
                at: 0.2,
            },
            TriggerPress {
                actor: "A".into(),
                key: "w".into(),
                at: 0.4,
            },
        ],
    )
    .unwrap();
    assert!(matches!(&events[1], Event::Gesture { duration, .. } if *duration == 1.0));
}

#[test]
fn swap_events_are_validated_against_the_sets() {
    let mut script = parse(&demo_source()).unwrap();
    let push = |script: &mut Script, set: &str, variant: &str| {
        script.scenes[0].events.push(Event::Swap {
            at: 1.0,
            actor: "SANNA".into(),
            set: set.into(),
            variant: variant.into(),
        });
    };
    push(&mut script, "hattu", "ei");
    script.validate().unwrap();
    let mut bad = script.clone();
    push(&mut bad, "puuttuu", "ei");
    assert!(matches!(bad.validate(), Err(Error::Validation(m)) if m.contains("unknown swap set")));
    let mut bad = script.clone();
    push(&mut bad, "hattu", "puuttuu");
    assert!(matches!(bad.validate(), Err(Error::Validation(m)) if m.contains("no variant")));
    let mut bad = script.clone();
    push(&mut bad, "ilme", "ilo");
    assert!(
        matches!(bad.validate(), Err(Error::Validation(m)) if m.contains("recorded with emotion events"))
    );
    // Unknown fields in the swaps block are syntax errors.
    let source = demo_source().replace(
        "version: 1\n      sets:",
        "version: 1\n      extra: 1\n      sets:",
    );
    assert!(matches!(parse(&source), Err(Error::Syntax(_))));
}

fn events_of(source: &str) -> Vec<Event> {
    parse(source).unwrap().scenes[0].events.clone()
}

#[test]
fn a_new_take_replaces_earlier_recorded_events_of_the_same_channel_in_its_span() {
    let (_, source) = empty_demo();
    // First take: hat swaps at 1, 2, 4 s; an expression at 2 s; a gesture at 1 s.
    let (first, _) = record_take(
        &source,
        0,
        &[
            press("h", 1.0),
            press("w", 1.0),
            press("k", 2.0),
            press("2", 2.0),
            press("h", 4.0),
        ],
    )
    .unwrap();
    // A hand-authored event inside the span: same type and set, but a time off
    // the frame grid, so no trigger would have recorded it.
    let mut script = parse(&first).unwrap();
    script.scenes[0].events.push(Event::Swap {
        at: 2.5001,
        actor: "SANNA".into(),
        set: "hattu".into(),
        variant: "lippis".into(),
    });
    let first = to_source(&script).unwrap();
    assert_eq!(events_of(&first).len(), 6);
    // Second take re-records the hat between 1.5 and 3 s only.
    let (second, report) =
        motion_script::record_take_report(&first, 0, &[press("h", 1.5), press("k", 3.0)]).unwrap();
    // The 2 s hat swap is replaced; the 1 s and 4 s swaps are outside the span;
    // the expression, gesture and hand-authored swap are other channels or
    // not trigger recordings.
    assert_eq!(report.added, 2);
    assert_eq!(report.replaced, 1);
    let events = events_of(&second);
    assert_eq!(events.len(), 7);
    let hat_times: Vec<f64> = events
        .iter()
        .filter(|e| matches!(e, Event::Swap { set, .. } if set == "hattu"))
        .map(|e| e.actor_time().0)
        .collect();
    assert!(!hat_times.contains(&2.0));
    assert!(hat_times.contains(&1.5) && hat_times.contains(&3.0));
    assert!(hat_times.contains(&1.0) && hat_times.contains(&4.0));
    assert!(hat_times.contains(&2.5001), "hand-authored event is kept");
    assert!(events.iter().any(|e| matches!(e, Event::Emotion { .. })));
    assert!(events.iter().any(|e| matches!(e, Event::Gesture { .. })));
    // Replacing is deterministic: the same take over the result changes nothing.
    let (again, report) =
        motion_script::record_take_report(&second, 0, &[press("h", 1.5), press("k", 3.0)]).unwrap();
    assert_eq!(report.replaced, 2);
    assert_eq!(events_of(&again).len(), 7);
}

#[test]
fn a_take_touching_one_channel_leaves_other_channels_alone() {
    let (_, source) = empty_demo();
    let (first, _) = record_take(&source, 0, &[press("2", 1.0), press("h", 1.0)]).unwrap();
    let (second, report) =
        motion_script::record_take_report(&first, 0, &[press("3", 1.0)]).unwrap();
    assert_eq!(report.replaced, 1, "only the expression");
    let events = events_of(&second);
    assert!(events.iter().any(|e| matches!(e, Event::Swap { .. })));
    assert_eq!(
        events
            .iter()
            .filter(|e| matches!(e, Event::Emotion { .. }))
            .count(),
        1
    );
}

fn two_characters() -> Script {
    let mut script = parse(&demo_source()).unwrap();
    script.scenes[0].events.clear();
    let mut other = script.characters["SANNA"].clone();
    // The second character keeps only `h` and `2`; `w` stays SANNA-only.
    other
        .swaps
        .as_mut()
        .unwrap()
        .triggers
        .retain(|t| t.key == "h" || t.key == "2");
    script.characters.insert("EMMA".into(), other);
    parse(&to_source(&script).unwrap()).unwrap()
}

#[test]
fn a_key_bound_on_two_characters_records_for_the_selected_one() {
    use motion_script::{press_actors, shared_keys};
    let script = two_characters();
    // Without a selection every binding records (the group use stays possible).
    assert_eq!(press_actors(&script, "h", None), vec!["EMMA", "SANNA"]);
    assert_eq!(press_actors(&script, "h", Some("SANNA")), vec!["SANNA"]);
    assert_eq!(press_actors(&script, "h", Some("EMMA")), vec!["EMMA"]);
    // A selection that does not bind the key does not silence it.
    assert_eq!(press_actors(&script, "w", Some("EMMA")), vec!["SANNA"]);
    assert_eq!(press_actors(&script, "x", None), Vec::<&str>::new());
    // The binding-time warning is typed, names every key and its characters,
    // and does not make the screenplay invalid.
    let warnings = shared_keys(&script);
    assert_eq!(warnings.len(), 2);
    assert!(matches!(
        &warnings[0],
        SwapError::SharedKey { key, actors } if key == "2" && actors == &["EMMA", "SANNA"]
    ));
    assert!(matches!(&warnings[1], SwapError::SharedKey { key, .. } if key == "h"));
    assert!(shared_keys(&parse(&demo_source()).unwrap()).is_empty());
}
