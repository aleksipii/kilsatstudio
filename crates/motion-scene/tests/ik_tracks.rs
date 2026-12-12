//! Keyed IK targets (`composition.ik_tracks`) on built characters and custom
//! rigs: the hand or foot reaches the sampled target, between keys the target
//! interpolates, weight 0 leaves the animated limb, and evaluation is a pure
//! function of the time (seek equals playback, the shared validated script
//! equals a fresh evaluation).
use motion_library::character_builder::{build_character, Recipe};
use motion_scene::{evaluate, limb_ends, ValidatedScript, Vec2};
use motion_script::{IkKey, Script};
use std::sync::Arc;

fn built(events: &str) -> Script {
    let mut script = motion_script::parse(
        "project: {fps: 24, width: 800, height: 900}\ncharacters: {}\nscenes: [{id: s, duration: 4, events: []}]\n",
    )
    .unwrap();
    let mut character: motion_script::Character =
        serde_yaml::from_str("{asset: characters/a-built-original}").unwrap();
    character.rig = Some(build_character("A", &Recipe::default()).unwrap());
    script.characters.insert("A".into(), character);
    script.scenes[0].events = serde_yaml::from_str(&format!("[{events}]")).unwrap();
    motion_script::parse(&motion_script::to_source(&script).unwrap()).unwrap()
}

fn with_keys(script: &Script, actor: &str, effector: &str, keys: &[IkKey]) -> Script {
    let mut source = motion_script::to_source(script).unwrap();
    for key in keys {
        source = motion_script::set_ik_key(&source, 0, actor, effector, *key).unwrap();
    }
    motion_script::parse(&source).unwrap()
}

fn end(script: &Script, actor: &str, effector: &str, time: f64) -> Vec2 {
    limb_ends(script, 0, time).unwrap()[actor]
        .iter()
        .find(|end| end.effector == effector)
        .unwrap_or_else(|| panic!("{actor} has no {effector}"))
        .position
}

fn distance(a: Vec2, b: Vec2) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

#[test]
fn built_character_hand_reaches_keys_and_interpolates_between_them() {
    let script = built("");
    let rest = end(&script, "A", "hand_r", 0.0);
    let (a, b) = (
        Vec2::new(rest.x + 25.0, rest.y - 40.0),
        Vec2::new(rest.x - 10.0, rest.y - 60.0),
    );
    let keyed = with_keys(
        &script,
        "A",
        "hand_r",
        &[IkKey::new(1.0, a.x, a.y), IkKey::new(3.0, b.x, b.y)],
    );
    assert!(distance(end(&keyed, "A", "hand_r", 1.0), a) < 0.5);
    assert!(distance(end(&keyed, "A", "hand_r", 3.0), b) < 0.5);
    // Before the first key and after the last the nearest key holds.
    assert!(distance(end(&keyed, "A", "hand_r", 0.0), a) < 0.5);
    assert!(distance(end(&keyed, "A", "hand_r", 4.0), b) < 0.5);
    let middle = Vec2::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
    assert!(distance(end(&keyed, "A", "hand_r", 2.0), middle) < 0.5);
    // The other hand is untouched.
    assert_eq!(
        end(&keyed, "A", "hand_l", 2.0),
        end(&script, "A", "hand_l", 2.0)
    );
}

#[test]
fn foot_target_overrides_the_walk_and_weight_zero_releases_it() {
    let script = built("{type: move, actor: A, at: 0.5, x: 600, y: 700, duration: 3}");
    let rest = end(&script, "A", "foot_l", 0.0);
    let target = Vec2::new(rest.x + 15.0, rest.y - 30.0);
    let pinned = with_keys(
        &script,
        "A",
        "foot_l",
        &[IkKey::new(0.0, target.x, target.y)],
    );
    for time in [0.6, 1.3, 2.1, 3.4] {
        assert!(
            distance(end(&pinned, "A", "foot_l", time), target) < 0.5,
            "{time}"
        );
    }
    let released = with_keys(
        &script,
        "A",
        "foot_l",
        &[IkKey {
            weight: 0.0,
            ..IkKey::new(0.0, target.x, target.y)
        }],
    );
    for time in [0.6, 1.3, 2.1] {
        let a = evaluate(&released, 0, time).unwrap();
        let b = evaluate(&script, 0, time).unwrap();
        assert_eq!(a.actors[0].rigid_parts, b.actors[0].rigid_parts, "{time}");
    }
}

#[test]
fn evaluation_is_deterministic_for_seek_playback_and_the_shared_script() {
    let script = built("{type: gesture, actor: A, at: 0.5, value: wave, duration: 2}");
    let rest = end(&script, "A", "hand_l", 0.0);
    let keyed = with_keys(
        &script,
        "A",
        "hand_l",
        &[
            IkKey::new(0.25, rest.x - 30.0, rest.y - 20.0),
            IkKey {
                easing: motion_script::ActorEasing::EaseInOut,
                ..IkKey::new(1.5, rest.x - 5.0, rest.y - 80.0)
            },
            IkKey::new(3.5, rest.x + 400.0, rest.y),
        ],
    );
    let shared = ValidatedScript::new(Arc::new(keyed.clone())).unwrap();
    let frames: Vec<_> = (0..=96)
        .map(|frame| shared.evaluate(0, f64::from(frame) / 24.0).unwrap())
        .collect();
    for frame in [0u32, 7, 30, 61, 84, 96] {
        let time = f64::from(frame) / 24.0;
        let fresh = evaluate(&keyed, 0, time).unwrap();
        assert_eq!(fresh, frames[frame as usize], "frame {frame}");
        assert_eq!(fresh, shared.evaluate(0, time).unwrap(), "frame {frame}");
        for part in &fresh.actors[0].rigid_parts {
            assert!(part
                .points
                .iter()
                .all(|p| p.x.is_finite() && p.y.is_finite()));
        }
    }
    // A target out of reach straightens the arm toward it without NaN.
    let far = end(&keyed, "A", "hand_l", 4.0);
    assert!(far.x.is_finite() && far.y.is_finite());
    assert!(far.x > rest.x);
}

#[test]
fn flipping_the_bend_moves_the_elbow_but_not_the_hand() {
    let script = built("");
    let rest = end(&script, "A", "hand_r", 0.0);
    let target = Vec2::new(rest.x + 10.0, rest.y - 50.0);
    let keyed = with_keys(
        &script,
        "A",
        "hand_r",
        &[IkKey::new(0.0, target.x, target.y)],
    );
    let source = motion_script::to_source(&keyed).unwrap();
    let flipped = motion_script::parse(
        &motion_script::set_ik_flip_bend(&source, 0, "A", "hand_r", true).unwrap(),
    )
    .unwrap();
    assert!(distance(end(&flipped, "A", "hand_r", 0.0), target) < 0.5);
    let parts = |script: &Script| {
        evaluate(script, 0, 0.0).unwrap().actors[0]
            .rigid_parts
            .clone()
    };
    assert_ne!(parts(&keyed), parts(&flipped));
}

#[test]
fn custom_stick_rig_foot_and_hand_reach_their_targets() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/stick-studio/cast/sanna.kilsat"
    );
    let project: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let mut script = motion_script::parse(project["source"].as_str().unwrap()).unwrap();
    script.scenes[0].composition = Default::default();
    script.scenes[0].events.clear();
    script.scenes.truncate(1);
    let script = motion_script::parse(&motion_script::to_source(&script).unwrap()).unwrap();
    let actor = script.characters.keys().next().unwrap().clone();
    let foot = end(&script, &actor, "foot_r", 0.0);
    let hand = end(&script, &actor, "hand_l", 0.0);
    let foot_target = Vec2::new(foot.x + 20.0, foot.y - 35.0);
    let hand_target = Vec2::new(hand.x - 20.0, hand.y - 50.0);
    let keyed = with_keys(
        &script,
        &actor,
        "foot_r",
        &[IkKey::new(0.0, foot_target.x, foot_target.y)],
    );
    let keyed = with_keys(
        &keyed,
        &actor,
        "hand_l",
        &[IkKey::new(0.0, hand_target.x, hand_target.y)],
    );
    assert!(distance(end(&keyed, &actor, "foot_r", 0.0), foot_target) < 0.5);
    assert!(distance(end(&keyed, &actor, "hand_l", 0.0), hand_target) < 0.5);
}

#[test]
fn rigs_without_limb_chains_report_no_ends_and_reject_tracks() {
    let mut script = built("");
    script.characters.get_mut("A").unwrap().rig = None;
    let script = motion_script::parse(&motion_script::to_source(&script).unwrap()).unwrap();
    assert!(!limb_ends(&script, 0, 0.0).unwrap().contains_key("A"));
    let source = motion_script::to_source(&script).unwrap();
    assert!(matches!(
        motion_script::set_ik_key(&source, 0, "A", "hand_r", IkKey::new(0.0, 1.0, 1.0)),
        Err(motion_script::Error::Unsupported(_))
    ));
}
