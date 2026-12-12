//! Swap events pick rig part variants deterministically at every frame.
use motion_scene::{evaluate, EvaluatedScene, ValidatedScript};
use motion_script::{parse, record_take, to_source, TriggerPress};

fn demo() -> motion_script::Script {
    parse(
        &std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../examples/swap-triggers/swap-demo.yaml"
        ))
        .unwrap(),
    )
    .unwrap()
}

fn part<'a>(
    script: &motion_script::Script,
    scene: &'a EvaluatedScene,
    id: &str,
) -> &'a motion_rig::EvaluatedPart {
    let rig = script.characters["SANNA"].rig.as_ref().unwrap();
    let index = rig.parts.iter().position(|p| p.id == id).unwrap();
    &scene.actors[0].rigid_parts[index]
}

#[test]
fn hat_shirt_and_hand_follow_the_swap_events() {
    let script = demo();
    let at = |t: f64| evaluate(&script, 0, t).unwrap();
    // Before the first swap the hat is its hidden base drawing.
    let start = at(0.25);
    assert_eq!(part(&script, &start, "hat").color[3], 0);
    assert_eq!(part(&script, &start, "top").color, [185, 138, 106, 255]);
    // 0.5 s: cap.
    let cap = at(0.5);
    assert_eq!(part(&script, &cap, "hat").color, [52, 96, 170, 255]);
    // 2.5 s: red shirt; the hat keeps its cap.
    let red = at(2.75);
    assert_eq!(part(&script, &red, "top").color, [176, 68, 64, 255]);
    assert_eq!(part(&script, &red, "hat").color, [52, 96, 170, 255]);
    // 3 s: crown (a different outline), 3.5 s: pointing right hand.
    let crown = at(3.0);
    assert_eq!(part(&script, &crown, "hat").color, [226, 184, 58, 255]);
    assert_ne!(
        part(&script, &crown, "hat").points,
        part(&script, &cap, "hat").points
    );
    // The hand swap draws the rig's point variant; without it the same frame
    // shows the relaxed hand.
    let pointing = at(3.5);
    let mut relaxed = script.clone();
    relaxed.scenes[0]
        .events
        .retain(|e| !matches!(e, motion_script::Event::Swap { set, .. } if set == "oikea_kasi"));
    let relaxed = evaluate(&relaxed, 0, 3.5).unwrap();
    assert_ne!(
        part(&script, &pointing, "hand_r").points,
        part(&script, &relaxed, "hand_r").points
    );
    assert_eq!(
        part(&script, &pointing, "hat"),
        part(&script, &relaxed, "hat")
    );
}

#[test]
fn seeking_in_any_order_gives_the_same_frames() {
    let script = demo();
    let validated = ValidatedScript::new(std::sync::Arc::new(script.clone())).unwrap();
    let frames: Vec<u32> = (0..120).collect();
    let forward: Vec<_> = frames
        .iter()
        .map(|f| validated.evaluate(0, f64::from(*f) / 24.0).unwrap())
        .collect();
    for f in frames.iter().rev().step_by(7) {
        let again = evaluate(&script, 0, f64::from(*f) / 24.0).unwrap();
        assert_eq!(again, forward[*f as usize], "frame {f}");
    }
}

#[test]
fn a_recorded_take_replays_like_the_authored_events() {
    // Record the demo's swaps with keys and compare against the authored demo.
    let authored = demo();
    let mut empty = authored.clone();
    empty.scenes[0].events.clear();
    let source = to_source(&empty).unwrap();
    let press = |key: &str, at: f64| TriggerPress {
        actor: "SANNA".into(),
        key: key.into(),
        at,
    };
    let (recorded, _) = record_take(
        &source,
        0,
        &[
            // Presses during a frame record that frame's start.
            press("h", 0.5 + 0.01),
            press("2", 1.0 + 0.01),
            press("w", 1.25),
            press("p", 2.5 + 0.015),
            press("k", 3.0),
            press("o", 3.5 + 0.02),
        ],
    )
    .unwrap();
    let recorded = parse(&recorded).unwrap();
    assert_eq!(recorded.scenes[0].events, authored.scenes[0].events);
    for frame in 0..120 {
        let t = f64::from(frame) / 24.0;
        assert_eq!(
            evaluate(&recorded, 0, t).unwrap(),
            evaluate(&authored, 0, t).unwrap(),
            "frame {frame}"
        );
    }
}
