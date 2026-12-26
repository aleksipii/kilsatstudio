//! A screenplay with rules that uses neither `priority` nor `enabled` must save
//! and draw as it did before those keys existed. The two golden files were
//! written by the build preceding them.
use motion_scene::ValidatedScript;
use std::sync::Arc;

const SOURCE: &str = include_str!("fixtures/rules_compat.yaml");
const GOLDEN_SOURCE: &str = include_str!("fixtures/rules_compat.source.yaml");
const GOLDEN_EXPANDED: &str = include_str!("fixtures/rules_compat.expanded.yaml");

#[test]
fn saved_text_and_frames_are_unchanged() {
    let script = motion_script::parse(SOURCE).unwrap();
    assert_eq!(motion_script::to_source(&script).unwrap(), GOLDEN_SOURCE);
    let expanded = script.expand_rules().unwrap();
    assert_eq!(
        motion_script::to_source(&expanded).unwrap(),
        GOLDEN_EXPANDED
    );

    // The golden text is rule-free, so it goes through no rule code.
    let golden = motion_script::parse(GOLDEN_EXPANDED).unwrap();
    let golden = ValidatedScript::new(Arc::new(golden)).unwrap();
    let prepared = ValidatedScript::new(Arc::new(script.clone())).unwrap();
    for (index, scene) in script.scenes.iter().enumerate() {
        for frame in 0..(scene.duration * 24.0) as u32 {
            let time = f64::from(frame) / 24.0;
            let expected = golden.evaluate(index, time).unwrap();
            assert_eq!(prepared.evaluate(index, time).unwrap(), expected);
            assert_eq!(
                motion_scene::evaluate(&script, index, time).unwrap(),
                expected
            );
        }
    }
}
