//! A locked walk keeps the supporting foot within one scene pixel.
use motion_scene::{evaluate, EvaluatedScene, Vec2};

const FPS: f64 = 24.0;

fn stick_rig_source() -> String {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/stick-studio/cast/sanna.kilsat"
    );
    let project: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    project["source"].as_str().unwrap().to_owned()
}

/// The stick-studio rig walking `to_x`, with `lock` listing the actor.
fn walking(to_x: f64, facing: &str, extra: &str, lock: bool) -> motion_script::Script {
    let mut script = motion_script::parse(&stick_rig_source()).unwrap();
    let (_, y) = script.project.actor_start();
    let scene = &mut script.scenes[0];
    scene.duration = 5.0;
    scene.composition = Default::default();
    scene.events = serde_yaml::from_str(&format!(
        "- {{type: face, actor: SANNA, at: 0.5, value: {facing}}}\n- {{type: move, actor: SANNA, at: 0.5, x: {to_x}, y: {y}, duration: 3{extra}}}\n"
    ))
    .unwrap();
    if lock {
        scene.composition.foot_lock = vec!["SANNA".into()];
    }
    script.validate().unwrap();
    script
}

/// Scene-space centre of a named rig part.
fn part_centre(script: &motion_script::Script, scene: &EvaluatedScene, id: &str) -> Vec2 {
    let rig = script.characters["SANNA"].rig.as_ref().unwrap();
    let index = rig.parts.iter().position(|p| p.id == id).unwrap();
    let actor = &scene.actors[0];
    let points = &actor.rigid_parts[index].points;
    let n = points.len() as f64;
    let x: f64 = points.iter().map(|p| p.x).sum::<f64>() / n;
    let y: f64 = points.iter().map(|p| p.y).sum::<f64>() / n;
    Vec2::new(actor.x + actor.scale.x * x, actor.y + actor.scale.y * y)
}

/// Check the walk frame by frame: whenever a foot is on the floor it has not
/// moved since it landed. Returns the number of steps seen.
fn assert_planted(feet_at: impl Fn(f64) -> [Vec2; 2]) -> usize {
    let rest = feet_at(0.5);
    let floor = [rest[0].y, rest[1].y];
    let mut planted: [Option<Vec2>; 2] = [Some(rest[0]), Some(rest[1])];
    let mut lifts = 0;
    // Four samples per frame also catches slips between frames.
    for tick in (0.5 * FPS * 4.0) as u32..=(3.5 * FPS * 4.0) as u32 {
        let feet = feet_at(f64::from(tick) / (FPS * 4.0));
        let down: [bool; 2] = std::array::from_fn(|i| (feet[i].y - floor[i]).abs() < 0.05);
        assert!(down[0] || down[1], "one foot always supports the body");
        for i in 0..2 {
            if !down[i] {
                lifts += usize::from(planted[i].is_some());
                planted[i] = None;
                continue;
            }
            let start = *planted[i].get_or_insert(feet[i]);
            let slip = (feet[i].x - start.x).hypot(feet[i].y - start.y);
            assert!(slip <= 1.0, "foot {i} slipped {slip} px at tick {tick}");
        }
    }
    lifts
}

#[test]
fn custom_rig_support_foot_does_not_slide() {
    for (to_x, facing, extra) in [
        (700.0, "right", ""),
        (60.0, "left", ""),
        (700.0, "right", ", ease: in_out"),
        (700.0, "front", ", gait: stroll, pace: 2"),
        (60.0, "right", ""),
    ] {
        let script = walking(to_x, facing, extra, true);
        let steps = assert_planted(|time| {
            let scene = evaluate(&script, 0, time).unwrap();
            ["foot_l", "foot_r"].map(|id| part_centre(&script, &scene, id))
        });
        assert!(steps >= 4, "{to_x} {facing} {extra}: {steps} steps");
    }
}

#[test]
fn unlocked_walk_slides_so_the_test_can_see_it() {
    let script = walking(700.0, "right", "", false);
    let x = |time| {
        let scene = evaluate(&script, 0, time).unwrap();
        part_centre(&script, &scene, "foot_l").x
    };
    assert!((x(1.5) - x(1.5 + 1.0 / FPS)).abs() > 1.0);
}

#[test]
fn feet_finish_under_the_body_without_a_jump() {
    let script = walking(700.0, "right", "", true);
    for id in ["foot_l", "foot_r"] {
        let at = |time| part_centre(&script, &evaluate(&script, 0, time).unwrap(), id);
        for edge in [0.5, 3.5] {
            let (a, b) = (at(edge - 1e-4), at(edge + 1e-4));
            assert!((a.x - b.x).hypot(a.y - b.y) < 1.0, "{id} jumps at {edge}");
        }
    }
}

#[test]
fn built_in_figure_support_foot_does_not_slide() {
    let source = "project: {title: T, width: 1000, height: 500, fps: 24}\ncharacters:\n  A:\n    asset: characters/a\nscenes:\n  - id: s\n    duration: 5\n    composition: {foot_lock: [A]}\n    events:\n      - {type: move, actor: A, at: 0.5, x: 900, y: 350, duration: 3}\n";
    let mut script = motion_script::parse(source).unwrap();
    let (_, y) = script.project.actor_start();
    if let motion_script::Event::Move { y: to, .. } = &mut script.scenes[0].events[0] {
        *to = y;
    }
    let steps = assert_planted(|time| {
        let actor = evaluate(&script, 0, time).unwrap().actors.remove(0);
        [5, 6].map(|joint: usize| {
            let p = actor.skeleton[joint];
            Vec2::new(actor.x + actor.scale.x * p.x, actor.y + actor.scale.y * p.y)
        })
    });
    assert!(steps >= 4);
}

#[test]
fn conflicting_rigs_and_moves_are_explained() {
    let rejected = |change: &dyn Fn(&mut motion_script::Script)| {
        let mut script = walking(700.0, "right", "", true);
        change(&mut script);
        script.validate().unwrap_err().to_string()
    };
    let missing = rejected(&|script| {
        let rig = script.characters["SANNA"].rig.clone().unwrap();
        let mut rig = rig;
        rig.joints.retain(|j| j.id != "foot_l");
        rig.parts.retain(|p| p.joint != "foot_l");
        script.characters.get_mut("SANNA").unwrap().rig = Some(rig);
    });
    assert!(missing.contains("foot_l"), "{missing}");
    let climbing = rejected(&|script| {
        if let motion_script::Event::Move { y, .. } = &mut script.scenes[0].events[1] {
            *y -= 40.0;
        }
    });
    assert!(climbing.contains("straight and level"), "{climbing}");
    let sitting = rejected(&|script| {
        script.scenes[0].events.push(motion_script::Event::Pose {
            at: 0.0,
            actor: "SANNA".into(),
            value: "sit".into(),
        });
    });
    assert!(sitting.contains("must stand"), "{sitting}");
}
