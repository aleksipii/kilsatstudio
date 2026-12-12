//! Secondary motion (dangles) on built characters: a pure function of scene
//! time (seek equals play, any query order), zero at rest, bounded by the
//! limit, settling after the body stops, and absent from older rigs.
use motion_library::character_builder::*;
use motion_rig::Affine2;
use motion_scene::{ActorPose, EvaluatedScene, ValidatedScript};
use motion_script::Script;
use std::sync::Arc;

const EVENTS: &str = "{type: move, at: 0.5, actor: A, x: 700, y: 630, duration: 1.5, gait: run}, \
                      {type: gesture, at: 2.2, actor: A, value: wave, duration: 1.0}";

fn recipe(version: u32) -> Recipe {
    Recipe {
        version,
        hair: Hair::Long,
        neckwear: if version >= 2 {
            Neckwear::Scarf
        } else {
            Neckwear::None
        },
        legs: Legs::Skirt,
        top: Top::Tee,
        ..Recipe::default()
    }
}

fn script_with(recipe: &Recipe, events: &str) -> Script {
    let mut script = motion_script::parse(
        "project: {fps: 24, width: 900, height: 900}\ncharacters: {}\nscenes: [{id: s, duration: 6, events: []}]\n",
    )
    .unwrap();
    let mut character: motion_script::Character =
        serde_yaml::from_str("{asset: characters/a-built-original, default_pose: idle}").unwrap();
    character.rig = Some(build_character("A", recipe).unwrap());
    script.characters.insert("A".into(), character);
    script.scenes[0].events = serde_yaml::from_str(&format!("[{events}]")).unwrap();
    motion_script::parse(&motion_script::to_source(&script).unwrap()).unwrap()
}

fn actor(scene: &EvaluatedScene) -> &ActorPose {
    scene.actors.iter().find(|a| a.id == "A").unwrap()
}

fn bone(actor: &ActorPose, id: &str) -> Affine2 {
    actor
        .bones
        .iter()
        .find(|(name, _)| name == id)
        .unwrap_or_else(|| panic!("{id}"))
        .1
}

/// Rotation of `child` relative to `parent` beyond their rest relation.
fn swing(actor: &ActorPose, child: &str, parent: &str) -> f64 {
    let (c, p) = (bone(actor, child), bone(actor, parent));
    (c.b.atan2(c.a) - p.b.atan2(p.a) + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU)
        - std::f64::consts::PI
}

fn frames() -> Vec<f64> {
    (0..=144).map(|f| f as f64 / 24.0).collect()
}

#[test]
fn seeking_equals_playing_in_any_order() {
    let script = Arc::new(script_with(&recipe(3), EVENTS));
    let played = ValidatedScript::new(script.clone()).unwrap();
    let sequence: Vec<_> = frames()
        .into_iter()
        .map(|t| played.evaluate(0, t).unwrap())
        .collect();
    // A fresh snapshot queried backwards and with jumps: no cache or history.
    let seeking = ValidatedScript::new(script.clone()).unwrap();
    for index in (0..sequence.len()).rev().step_by(7) {
        assert_eq!(
            seeking.evaluate(0, frames()[index]).unwrap(),
            sequence[index]
        );
    }
    for index in [100, 3, 57, 31, 144, 0, 72] {
        let fresh = ValidatedScript::new(script.clone()).unwrap();
        assert_eq!(fresh.evaluate(0, frames()[index]).unwrap(), sequence[index]);
        // The one-shot evaluator (no prepared snapshot) agrees too.
        assert_eq!(
            motion_scene::evaluate(&script, 0, frames()[index]).unwrap(),
            sequence[index]
        );
    }
}

#[test]
fn dangles_swing_within_limits_and_settle() {
    let mut script = script_with(&recipe(3), EVENTS);
    // Without the idle sway the body is perfectly still after the wave.
    script
        .characters
        .get_mut("A")
        .unwrap()
        .rig
        .as_mut()
        .unwrap()
        .idle = None;
    let script = Arc::new(script);
    let rig = script.characters["A"].rig.clone().unwrap();
    let limit = |joint: &str| rig.dangles.iter().find(|d| d.joint == joint).unwrap().limit;
    let validated = ValidatedScript::new(script).unwrap();
    let at = |t: f64| validated.evaluate(0, t).unwrap();
    // At the scene start the dangles hang exactly at rest (the idle sway moves
    // them a little afterwards).
    let rest = at(0.0);
    for (joint, parent) in [("hair", "head"), ("scarf_tail", "torso"), ("skirt", "root")] {
        assert_eq!(swing(actor(&rest), joint, parent), 0.0, "{joint}");
    }
    let mut peak = [0.0f64; 3];
    for t in frames() {
        let scene = at(t);
        for (i, (joint, parent)) in [("hair", "head"), ("scarf_tail", "torso"), ("skirt", "root")]
            .into_iter()
            .enumerate()
        {
            let angle = swing(actor(&scene), joint, parent);
            assert!(angle.abs() <= limit(joint) + 1e-9, "{joint} {angle} at {t}");
            peak[i] = peak[i].max(angle.abs());
        }
    }
    for (i, joint) in ["hair", "scarf_tail", "skirt"].iter().enumerate() {
        assert!(peak[i] > 0.01, "{joint} never swings: {}", peak[i]);
    }
    // Two seconds after the wave ends the hair and skirt have settled.
    let settled = at(5.9);
    for (joint, parent) in [("hair", "head"), ("skirt", "root")] {
        assert!(
            swing(actor(&settled), joint, parent).abs() < 1e-3,
            "{joint}"
        );
    }
}

#[test]
fn version_2_rigs_and_rest_poses_are_unchanged() {
    // An older built character has no dangle joints, so nothing is added.
    let old = script_with(&recipe(2), EVENTS);
    assert!(old.characters["A"].rig.as_ref().unwrap().dangles.is_empty());
    // At rest a version 3 character draws its parts where version 2 does.
    let new = script_with(
        &Recipe {
            version: 3,
            ..recipe(2)
        },
        "",
    );
    let old = script_with(&recipe(2), "");
    let (a, b) = (
        motion_scene::evaluate(&old, 0, 0.0).unwrap(),
        motion_scene::evaluate(&new, 0, 0.0).unwrap(),
    );
    let (a, b) = (actor(&a), actor(&b));
    assert_eq!(a.rigid_parts.len(), b.rigid_parts.len());
    for (p, q) in a.rigid_parts.iter().zip(&b.rigid_parts) {
        assert_eq!(p.id, q.id);
        for (u, v) in p.points.iter().zip(&q.points) {
            assert!(
                (u.x - v.x).abs() < 1e-9 && (u.y - v.y).abs() < 1e-9,
                "{}",
                p.id
            );
        }
    }
}

#[test]
fn reserved_joints_cannot_dangle() {
    let mut script = script_with(&recipe(3), "");
    let rig = script
        .characters
        .get_mut("A")
        .unwrap()
        .rig
        .as_mut()
        .unwrap();
    rig.dangles[0].joint = "forearm_l".into();
    let error = ValidatedScript::new(Arc::new(script)).err().unwrap();
    assert!(error.to_string().contains("forearm_l"), "{error}");
}
