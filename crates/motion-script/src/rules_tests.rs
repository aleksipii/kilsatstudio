use crate::{
    parse, to_source, Anchor, Error, Origin, Provenance, ReasonCode, RuleError, RuleTrigger,
    Script, Status, Suppression,
};

const BASE: &str = "
animation_clips:
  wave_head:
    duration: 2
    bone_tracks: {head: [{at: 0, x: 2}, {at: 2, x: 4}]}
characters:
  A: {asset: a}
  B: {asset: b}
  C: {asset: c, rig: {version: 1, id: c, joints: [{id: root, parent: null}, {id: arm, parent: root, x: 5}], parts: [{id: a, joint: arm, points: [[0, 0], [2, 0], [0, 2]], color: [1, 2, 3, 255]}]}}
scenes:
  - id: one
    duration: 10
    events:
      - {type: emotion, at: 3, actor: B, value: sad}
      - {type: emotion, at: 1, actor: A, value: happy}
      - {type: emotion, at: 6, actor: A, value: sad}
      - {type: gesture, at: 2, actor: A, value: wave, duration: 1}
      - {type: gesture, at: 7, actor: A, value: nod, duration: 1}
  - id: two
    duration: 10
    events:
      - {type: emotion, at: 1, actor: A, value: happy}
";

fn with_rules(rules: &str) -> String {
    format!("{BASE}rules:\n{rules}")
}
fn expand(rules: &str) -> Result<Script, Error> {
    parse(&with_rules(rules))?
        .expand_rules()
        .map_err(Error::from)
}
const HAPPY: &str = "  smile:\n    on: emotion\n    value: happy\n    then: {type: clip, clip: wave_head, offset: 0.5, duration: 1, weight: 0.5}\n";

#[test]
fn expansion_is_deterministic_ordered_and_idempotent() {
    let rules = format!("{HAPPY}  aaa:\n    on: gesture\n    then: {{type: clip, clip: wave_head, duration: 1, blend_mode: additive}}\n");
    let a = expand(&rules).unwrap();
    let b = expand(&rules).unwrap();
    assert_eq!(to_source(&a).unwrap(), to_source(&b).unwrap());
    let ids: Vec<_> = a.scenes[0]
        .composition
        .clip_instances
        .iter()
        .map(|i| (i.id.as_str(), i.at))
        .collect();
    // Rule names ascend; firings ascend by trigger time regardless of event order.
    assert_eq!(
        ids,
        [("r_aaa_1", 2.0), ("r_aaa_2", 7.0), ("r_smile_1", 1.5)]
    );
    assert_eq!(a.scenes[1].composition.clip_instances.len(), 1);
    assert!(a.rules.is_empty());
    assert_eq!(
        a.expand_rules().unwrap().scenes[0].composition,
        a.scenes[0].composition
    );
}

#[test]
fn conditions_true_and_false() {
    let count = |extra: &str| {
        let rules = format!("  r:\n    on: gesture\n    when: {extra}\n    then: {{type: clip, clip: wave_head, duration: 1}}\n");
        expand(&rules)
            .unwrap()
            .scenes
            .iter()
            .map(|s| s.composition.clip_instances.len())
            .sum::<usize>()
    };
    assert_eq!(count("{}"), 2);
    assert_eq!(count("{emotion: happy}"), 1); // gesture at 2 only; at 7 A is sad
    assert_eq!(count("{emotion: sad}"), 1);
    assert_eq!(count("{emotion: angry}"), 0);
    assert_eq!(count("{scenes: [two]}"), 0);
    assert_eq!(count("{scenes: [one]}"), 2);
    assert_eq!(count("{actor: B}"), 0);
    assert_eq!(count("{actor: A, from: 2, until: 7}"), 1);
    assert_eq!(count("{from: 2, until: 2.5}"), 1);
}

#[test]
fn time_trigger_and_neutral_default() {
    let rules = "  t:\n    on: time\n    at: 0.5\n    when: {actor: B, emotion: neutral}\n    then: {type: clip, clip: wave_head, duration: 1}\n";
    let script = expand(rules).unwrap();
    assert_eq!(script.scenes[0].composition.clip_instances[0].actor, "B");
    assert_eq!(script.scenes[1].composition.clip_instances.len(), 1);
    // B turned sad at 3 in scene one only.
    let script = expand(&rules.replace("at: 0.5", "at: 4")).unwrap();
    assert!(script.scenes[0].composition.clip_instances.is_empty());
    assert_eq!(script.scenes[1].composition.clip_instances.len(), 1);
}

#[test]
fn camera_rules_merge_with_authored_keys() {
    let script = expand(CAMERA).unwrap();
    let keys = &script.scenes[0].composition.camera;
    assert_eq!(
        (keys[0].at, keys[0].zoom, keys[1].at, keys[1].zoom),
        (1.0, 1.0, 3.0, 1.25)
    );
    // Beyond the scene end is rejected by composition validation.
    assert!(expand(&CAMERA.replace("duration: 2", "duration: 20")).is_err());
}

const CAMERA: &str = "  cam:\n    on: emotion\n    value: happy\n    when: {scenes: [one]}\n    then: {type: camera, preset: push_in, duration: 2}\n";

fn with_camera_key(rules: &str, at: f64) -> String {
    let authored = BASE.replace(
        "- id: one\n    duration: 10",
        &format!("- id: one\n    duration: 10\n    composition: {{camera: [{{at: {at}, x: 0, y: 0, zoom: 1}}]}}"),
    );
    format!("{authored}rules:\n{rules}")
}

fn statuses(script: &Script) -> Vec<(String, f64, Status)> {
    script
        .expand_rules_with_provenance()
        .unwrap()
        .firings
        .into_iter()
        .map(|f| (f.rule, f.time, f.provenance.status))
        .collect()
}

fn by_rule(name: &str) -> Status {
    Status::Suppressed {
        by: Suppression::Rule { name: name.into() },
    }
}

#[test]
fn manual_camera_key_suppresses_the_rule_and_keeps_the_script_valid() {
    // On both ends of the closed span and inside it.
    for at in [1.0, 2.0, 3.0] {
        let script = parse(&with_camera_key(CAMERA, at)).unwrap();
        let expansion = script.expand_rules_with_provenance().unwrap();
        assert_eq!(
            expansion.script.scenes[0].composition.camera,
            script.scenes[0].composition.camera
        );
        assert_eq!(expansion.firings.len(), 1);
        assert_eq!(
            expansion.firings[0].provenance,
            Provenance {
                origin: Origin::UserRule("cam".into()),
                anchor: Anchor {
                    scene: "one".into(),
                    actor: Some("A".into()),
                    trigger: RuleTrigger::Emotion,
                    frame: 24,
                    ordinal: 0,
                },
                reason: ReasonCode::EmotionChange,
                status: Status::Suppressed {
                    by: Suppression::AuthoredCameraKey { at }
                },
            }
        );
        let again = script.expand_rules_with_provenance().unwrap();
        assert_eq!(again.script, expansion.script);
        assert_eq!(again.firings, expansion.firings);
    }
    let clear = parse(&with_camera_key(CAMERA, 3.5)).unwrap();
    assert_eq!(statuses(&clear)[0].2, Status::Applied);
}

#[test]
fn overlapping_camera_outputs_keep_the_higher_ranked_one() {
    // Same rule: the earlier firing holds (A turns happy at 1 s in each scene).
    let every = CAMERA
        .replace("    value: happy\n", "")
        .replace(
            "    when: {scenes: [one]}\n",
            "    when: {scenes: [one], actor: A}\n",
        )
        .replace("duration: 2", "duration: 6");
    let script = parse(&with_rules(
        &every.replace("duration: 6", "duration: 6, offset: 0"),
    ))
    .unwrap();
    assert_eq!(
        statuses(&script),
        [
            ("cam".into(), 1.0, Status::Applied),
            ("cam".into(), 6.0, by_rule("cam")),
        ]
    );
    // Equal priority: name order. Higher priority: wins whatever its name.
    let two = format!("{CAMERA}{}", CAMERA.replace("cam:", "zoom:"));
    let script = parse(&with_rules(&two)).unwrap();
    assert_eq!(
        statuses(&script),
        [
            ("cam".into(), 1.0, Status::Applied),
            ("zoom".into(), 1.0, by_rule("cam")),
        ]
    );
    let script = parse(&with_rules(&format!("{two}    priority: 1\n"))).unwrap();
    assert_eq!(
        statuses(&script),
        [
            ("zoom".into(), 1.0, Status::Applied),
            ("cam".into(), 1.0, by_rule("zoom")),
        ]
    );
    assert_eq!(
        script.expand_rules().unwrap().scenes[0]
            .composition
            .camera
            .len(),
        2
    );
    // A suppressed output blocks nothing.
    let lost = parse(&with_camera_key(&two, 2.0)).unwrap();
    for (_, _, status) in statuses(&lost) {
        assert!(matches!(
            status,
            Status::Suppressed {
                by: Suppression::AuthoredCameraKey { .. }
            }
        ));
    }
}

#[test]
fn priority_layers_clips_and_disabled_rules_produce_nothing() {
    let aaa = "  aaa:\n    on: emotion\n    value: happy\n    when: {scenes: [one]}\n    then: {type: clip, clip: wave_head, duration: 1}\n";
    let both = format!("{aaa}{}", aaa.replace("aaa", "bbb"));
    let ids = |rules: &str| {
        expand(rules).unwrap().scenes[0]
            .composition
            .clip_instances
            .iter()
            .map(|i| i.id.clone())
            .collect::<Vec<_>>()
    };
    // The later instance overrides: name order, unless priority says otherwise.
    assert_eq!(ids(&both), ["r_aaa_1", "r_bbb_1"]);
    assert_eq!(
        ids(&both.replace("  bbb:\n", "  bbb:\n    priority: -1\n")),
        ["r_bbb_1", "r_aaa_1"]
    );
    assert_eq!(
        ids(&both.replace("  aaa:\n", "  aaa:\n    priority: 5\n")),
        ["r_bbb_1", "r_aaa_1"]
    );
    let off = both.replace("  aaa:\n", "  aaa:\n    enabled: false\n");
    assert_eq!(ids(&off), ["r_bbb_1"]);
    assert_eq!(statuses(&parse(&with_rules(&off)).unwrap()).len(), 1);
    // A disabled rule is still checked.
    assert!(
        expand(&off.replace("clip: wave_head, duration: 1", "clip: nope, duration: 1")).is_err()
    );
}

#[test]
fn priority_and_enabled_are_optional_and_round_trip() {
    let plain = parse(&with_rules(HAPPY)).unwrap();
    let yaml = to_source(&plain).unwrap();
    assert!(!yaml.contains("priority") && !yaml.contains("enabled"));
    let defaults = format!("{HAPPY}    priority: 0\n    enabled: true\n");
    assert_eq!(
        to_source(&parse(&with_rules(&defaults)).unwrap()).unwrap(),
        yaml
    );

    let set = format!("{HAPPY}    priority: -3\n    enabled: false\n");
    let script = parse(&with_rules(&set)).unwrap();
    let rule = &script.rules["smile"];
    assert_eq!((rule.priority(), rule.enabled()), (-3, false));
    assert!(rule.uses_precedence_keys() && !plain.rules["smile"].uses_precedence_keys());
    let again = parse(&to_source(&script).unwrap()).unwrap();
    assert_eq!(again.rules, script.rules);
    // They are rule keys, not conditions.
    let misplaced = format!("{HAPPY}    when: {{priority: 1}}\n");
    assert!(matches!(expand(&misplaced), Err(Error::Syntax(_))));
}

#[test]
fn anchors_follow_the_trigger_not_the_output_number() {
    let rules = "  r:\n    on: gesture\n    then: {type: clip, clip: wave_head, duration: 1}\n";
    let anchors = |source: &str| {
        parse(source)
            .unwrap()
            .expand_rules_with_provenance()
            .unwrap()
            .firings
            .into_iter()
            .map(|f| {
                (
                    f.clip_instance.unwrap(),
                    f.provenance.anchor.frame,
                    f.provenance.anchor.ordinal,
                )
            })
            .collect::<Vec<_>>()
    };
    let before = anchors(&with_rules(rules));
    assert_eq!(before, [("r_r_1".into(), 48, 0), ("r_r_2".into(), 168, 0)]);
    let inserted = BASE.replace(
        "      - {type: gesture, at: 2,",
        "      - {type: gesture, at: 0.5, actor: A, value: nod, duration: 1}\n      - {type: gesture, at: 7, actor: A, value: wave, duration: 1}\n      - {type: gesture, at: 2,",
    );
    assert_eq!(
        anchors(&format!("{inserted}rules:\n{rules}")),
        [
            ("r_r_1".into(), 12, 0),
            ("r_r_2".into(), 48, 0),
            ("r_r_3".into(), 168, 0),
            ("r_r_4".into(), 168, 1),
        ]
    );
}

#[test]
fn error_classes() {
    let clip = |body: &str| format!("  r:\n    on: emotion\n    {body}\n");
    let msg = |rules: String| match expand(&rules) {
        Err(Error::Validation(m)) => m,
        Err(Error::Unsupported(m)) => format!("UNSUPPORTED {m}"),
        other => panic!("{other:?}"),
    };
    let then = "then: {type: clip, clip: wave_head, duration: 1}";
    assert!(msg(clip("then: {type: clip, clip: nope, duration: 1}")).contains("unknown clip nope"));
    assert!(msg(clip(
        "then: {type: clip, clip: wave_head, actor: Z, duration: 1}"
    ))
    .contains("unknown actor Z"));
    assert!(
        msg(clip(&format!("when: {{scenes: [zzz]}}\n    {then}"))).contains("unknown scene zzz")
    );
    assert!(msg(clip(&format!("when: {{actor: Q}}\n    {then}"))).contains("unknown actor Q"));
    assert!(msg(clip("then: {type: clip, clip: wave_head, duration: 0}")).contains("duration"));
    assert!(msg(clip("then: {type: clip, clip: wave_head, duration: .nan}")).contains("finite"));
    assert!(msg(clip(
        "then: {type: clip, clip: wave_head, duration: 1, actor: C}"
    ))
    .contains("custom-rig"));
    assert!(msg(clip(&format!("at: 1\n    {then}"))).contains("only time"));
    assert!(msg(clip(&format!("when: {{from: 5, until: 5}}\n    {then}"))).contains("until"));
    assert!(msg(
        "  r:\n    on: time\n    then: {type: camera, preset: pan_left, duration: 1}\n".into()
    )
    .contains("at"));
    // Unsupported: explicit, not ignored.
    assert!(msg(clip("then: {type: shake, duration: 1}")).starts_with("UNSUPPORTED"));
    assert!(msg(
        "  r:\n    on: blink\n    then: {type: camera, preset: pan_left, duration: 1}\n".into()
    )
    .starts_with("UNSUPPORTED"));
    assert!(msg(
        "  r:\n    on: emotion\n    then: {type: camera, preset: spin, duration: 1}\n".into()
    )
    .starts_with("UNSUPPORTED"));
    assert!(msg(clip(&format!("value: furious\n    {then}"))).starts_with("UNSUPPORTED"));
    assert!(
        msg(clip(&format!("when: {{emotion: furious}}\n    {then}"))).starts_with("UNSUPPORTED")
    );
    // Strict schema: unknown fields are syntax errors.
    assert!(matches!(
        expand(&clip(&format!("script: rm\n    {then}"))),
        Err(Error::Syntax(_))
    ));
    // The typed error is available directly.
    let mut script = parse(&with_rules(&clip(then))).unwrap();
    script.rules.get_mut("r").unwrap().condition.actor = Some("X".into());
    assert!(matches!(
        script.expand_rules(),
        Err(RuleError::UnknownReference { .. })
    ));
}

#[test]
fn bounds_and_id_conflicts() {
    let events: String = (0..60)
        .map(|i| {
            format!(
                "{{type: emotion, at: {}, actor: A, value: happy}},",
                i as f64 * 0.1
            )
        })
        .collect();
    let rule =
        |n: &str| format!("  {n}: {{on: emotion, then: {{type: clip, clip: c, duration: 1}}}}\n");
    let source = |rules: &str| {
        format!("animation_clips: {{c: {{duration: 1, bone_tracks: {{head: [{{at: 0, x: 1}}]}}}}}}\ncharacters: {{A: {{asset: a}}}}\nscenes: [{{id: s, duration: 20, events: [{events}]}}]\nrules:\n{rules}")
    };
    // 180 outputs exceed the per-scene bound.
    let three = format!("{}{}{}", rule("a"), rule("b"), rule("c"));
    assert!(matches!(parse(&source(&three)), Err(Error::Validation(m)) if m.contains("exceed")));
    // 60 outputs fit the rule bound but hit the existing 32-per-actor clip instance limit.
    assert!(
        matches!(parse(&source(&rule("a"))), Err(Error::Validation(m)) if m.contains("32 clip instances"))
    );
    // Rule count bound.
    let many: String = (0..65)
        .map(|i| {
            format!("  r{i}: {{on: time, at: 1, when: {{actor: A}}, then: {{type: camera, preset: pan_left, duration: 0.1, offset: {i}}}}}\n")
        })
        .collect();
    let m = format!("characters: {{A: {{asset: a}}}}\nscenes: [{{id: s, duration: 80, events: []}}]\nrules:\n{many}");
    assert!(matches!(parse(&m), Err(Error::Validation(m)) if m.contains("more than")));
    // Name bound and authored ID collision.
    assert!(expand(&HAPPY.replace("smile", &"x".repeat(41))).is_err());
    let collide = BASE.replace(
        "- id: two",
        "- id: two\n    composition: {clip_instances: [{id: r_smile_1, clip: wave_head, actor: A, at: 0, duration: 1}]}",
    );
    // The authored instance stays and the rule output gives way.
    let script = parse(&format!("{collide}rules:\n{HAPPY}")).unwrap();
    let expansion = script.expand_rules_with_provenance().unwrap();
    assert_eq!(
        expansion.script.scenes[1].composition,
        script.scenes[1].composition
    );
    let suppressed = expansion.firings.iter().find(|f| f.scene == "two").unwrap();
    assert_eq!(suppressed.clip_instance, None);
    assert_eq!(
        suppressed.provenance.status,
        Status::Suppressed {
            by: Suppression::AuthoredClipId {
                id: "r_smile_1".into()
            }
        }
    );
}

#[test]
fn round_trip_keeps_rules_and_existing_instances() {
    let authored = BASE.replace(
        "- id: two",
        "- id: two\n    composition: {clip_instances: [{id: hand, clip: wave_head, actor: B, at: 0, duration: 1}]}",
    );
    let script = parse(&format!("{authored}rules:\n{HAPPY}")).unwrap();
    let yaml = to_source(&script).unwrap();
    let again = parse(&yaml).unwrap();
    assert_eq!(again.rules, script.rules);
    assert_eq!(to_source(&again).unwrap(), yaml);
    let expanded = script.expand_rules().unwrap();
    let ids: Vec<_> = expanded.scenes[1]
        .composition
        .clip_instances
        .iter()
        .map(|i| i.id.as_str())
        .collect();
    assert_eq!(ids, ["hand", "r_smile_1"]);
    // Authored data in the unexpanded script is untouched.
    assert_eq!(script.scenes[1].composition.clip_instances.len(), 1);
    // Expansion output is a plain rule-free screenplay that round-trips.
    let flat = to_source(&expanded).unwrap();
    assert!(!flat.contains("rules"));
    assert_eq!(
        parse(&flat).unwrap().scenes[1].composition,
        expanded.scenes[1].composition
    );
}

#[test]
fn apply_rules_and_audio_cues_are_atomic_and_validated() {
    let source = to_source(&parse(BASE).unwrap()).unwrap();
    let mut rules = parse(&with_rules(HAPPY)).unwrap().rules;
    let updated = crate::apply_rules(&source, rules.clone()).unwrap();
    assert_eq!(parse(&updated).unwrap().rules, rules);
    assert!(
        parse(&crate::apply_rules(&updated, Default::default()).unwrap())
            .unwrap()
            .rules
            .is_empty()
    );
    // An unknown clip is rejected and the input source is untouched.
    if let crate::RuleEffect::Clip { clip, .. } = &mut rules.get_mut("smile").unwrap().effect {
        *clip = "missing".into();
    }
    assert!(crate::apply_rules(&source, rules).is_err());

    let cue = |id: &str, at: f64| crate::AudioCue {
        id: id.into(),
        asset: "audio/door.wav".into(),
        at,
        gain: 1.0,
        trim_start: 0.0,
        duration: None,
        track: Default::default(),
        pan: 0.0,
        fade_in: 0.0,
        fade_out: 0.0,
    };
    let with = crate::apply_audio_cues(&source, 0, &[cue("door", 1.5)]).unwrap();
    assert_eq!(
        parse(&with).unwrap().scenes[0].composition.audio_cues,
        vec![cue("door", 1.5)]
    );
    assert!(parse(&with).unwrap().scenes[1]
        .composition
        .audio_cues
        .is_empty());
    for bad in [
        vec![cue("door", 10.0)],
        vec![cue("a", 1.0), cue("a", 2.0)],
        vec![crate::AudioCue {
            asset: "../x.wav".into(),
            ..cue("b", 1.0)
        }],
        vec![crate::AudioCue {
            gain: 9.0,
            ..cue("b", 1.0)
        }],
    ] {
        assert!(crate::apply_audio_cues(&source, 0, &bad).is_err());
    }
    assert!(crate::apply_audio_cues(&source, 9, &[]).is_err());
    let cleared = crate::apply_audio_cues(&with, 0, &[]).unwrap();
    assert!(parse(&cleared).unwrap().scenes[0]
        .composition
        .audio_cues
        .is_empty());
}
