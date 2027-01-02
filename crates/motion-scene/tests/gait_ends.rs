//! A move starts and ends without any limb jumping, and seeking stays exact.
use motion_scene::{ActorPose, ValidatedScript, Vec2};

/// Samples per second: fine enough that real motion stays under `MAX_STEP`.
const RATE: u32 = 2400;
/// Largest accepted change of any joint between neighbouring samples, in pixels.
const MAX_STEP: f64 = 3.0;
/// Knees under `foot_lock` only: the IK plant bends both knees the same way, so
/// they shift about 3 px where it takes over from the splayed rest pose. That
/// is a property of the plant, not of the gait layer tested here.
const MAX_LOCKED_KNEE_STEP: f64 = 3.5;
const AT: f64 = 0.5;
/// Ends the walk mid-swing rather than on a contact pose.
const DURATION: f64 = 2.9;
const END: f64 = AT + DURATION;

const GAITS: [&str; 11] = [
    "walk",
    "jog",
    "run",
    "stroll",
    "sneak",
    "tiptoe",
    "limp",
    "sprint",
    "backwards",
    "leap",
    "carry",
];

/// SANNA walks right, with her own rig or as the built-in figure.
fn walking(rig: bool, extra: &str, lock: bool) -> ValidatedScript {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/stick-studio/cast/sanna.kilsat"
    );
    let project: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let mut script = motion_script::parse(project["source"].as_str().unwrap()).unwrap();
    let (_, y) = script.project.actor_start();
    if !rig {
        let sanna = script.characters.get_mut("SANNA").unwrap();
        sanna.rig = None;
        sanna.holds = None;
        sanna.acting = None;
        sanna.principles = None;
    }
    let scene = &mut script.scenes[0];
    scene.duration = 5.0;
    scene.composition = Default::default();
    scene.events = serde_yaml::from_str(&format!(
        "- {{type: move, actor: SANNA, at: {AT}, x: 700, y: {y}, duration: {DURATION}{extra}}}\n"
    ))
    .unwrap();
    if lock {
        scene.composition.foot_lock = vec!["SANNA".into()];
    }
    ValidatedScript::new(std::sync::Arc::new(script)).unwrap()
}

/// Every drawn joint in scene space.
fn joints(actor: &ActorPose) -> Vec<(String, Vec2)> {
    if actor.bones.is_empty() {
        actor
            .skeleton
            .iter()
            .enumerate()
            .map(|(i, p)| (format!("skeleton_{i}"), actor.local_to_world(*p)))
            .collect()
    } else {
        actor
            .bones
            .iter()
            .map(|(name, world)| {
                let point = world.point(Default::default());
                (name.clone(), actor.local_to_world(point))
            })
            .collect()
    }
}

/// The largest single-sample jumps around the start and the end of the move.
fn jumps(script: &ValidatedScript, locked: bool) -> Vec<String> {
    let mut found = Vec::new();
    for (label, from, to) in [
        ("start", AT - 0.05, AT + 0.6),
        ("end", END - 0.6, END + 0.1),
    ] {
        let mut previous: Option<Vec<(String, Vec2)>> = None;
        let mut worst = (0.0, String::new(), 0.0);
        for tick in (from * f64::from(RATE)) as u32..=(to * f64::from(RATE)) as u32 {
            let time = f64::from(tick) / f64::from(RATE);
            let now = joints(&script.evaluate(0, time).unwrap().actors[0]);
            if let Some(previous) = &previous {
                for ((name, a), (_, b)) in previous.iter().zip(&now) {
                    let step = (b.x - a.x).hypot(b.y - a.y);
                    let limit = if locked && name.starts_with("shin") {
                        MAX_LOCKED_KNEE_STEP
                    } else {
                        MAX_STEP
                    };
                    if step > limit && step > worst.0 {
                        worst = (step, name.clone(), time);
                    }
                }
            }
            previous = Some(now);
        }
        if worst.0 > 0.0 {
            let (step, name, time) = worst;
            found.push(format!("{label}: {name} jumps {step:.1} px at {time:.4} s"));
        }
    }
    found
}

#[test]
fn no_joint_jumps_when_a_move_starts_or_ends() {
    let mut failures = Vec::new();
    for rig in [false, true] {
        for gait in GAITS {
            for ease in ["linear", "in_out"] {
                let extra = format!(", gait: {gait}, ease: {ease}");
                for jump in jumps(&walking(rig, &extra, false), false) {
                    failures.push(format!("rig={rig} {gait} {ease}: {jump}"));
                }
            }
        }
    }
    for gait in ["walk", "stroll"] {
        let extra = format!(", gait: {gait}");
        for rig in [false, true] {
            for jump in jumps(&walking(rig, &extra, true), true) {
                failures.push(format!("rig={rig} {gait} foot_lock: {jump}"));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_end_of_a_move_seeks_the_same_as_it_plays() {
    for rig in [false, true] {
        let script = walking(rig, ", gait: run", false);
        let times: Vec<f64> = (0..=24).map(|i| END - 0.5 + f64::from(i) / 40.0).collect();
        let played: Vec<_> = times
            .iter()
            .map(|&t| script.evaluate(0, t).unwrap())
            .collect();
        for (&time, expected) in times.iter().zip(&played).rev() {
            assert_eq!(&script.evaluate(0, time).unwrap(), expected, "{time}");
        }
    }
}
