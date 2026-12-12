//! Keyed IK targets (`composition.ik_tracks`) on the actual rig.
//!
//! Each sampled target is reached with the analytic two-bone solver after the
//! procedural layers, gesture contacts and foot lock, and before screen taps.
//! The result is blended over the animated limb by the key weight. The elbow
//! or knee keeps one side for the whole track (the rig's rest bend, or a
//! convention when the rest limb is straight), so it never flips mid-move.
use motion_animation::{Transform2, Vec2};
use motion_rig::{BendDirection, LimbJoints, PreparedRig};
use motion_script::{IkTrack, IK_EFFECTORS};
use std::collections::BTreeMap;

/// Actor-local position of one hand or foot after evaluation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LimbEnd {
    /// One of `motion_script::IK_EFFECTORS`.
    pub effector: &'static str,
    pub position: Vec2,
}

fn limb(rig: &PreparedRig, effector: &str) -> Option<LimbJoints> {
    rig.limb(&motion_script::ik_chain(effector)?).ok()
}

/// The side the elbow or knee bends to without `flip_bend`.
fn default_bend(rig: &PreparedRig, limb: LimbJoints, effector: &str) -> BendDirection {
    if let Ok(world) = rig.world_transforms(&[]) {
        let [root, middle, end] =
            [limb.upper, limb.lower, limb.end].map(|j| world[j].point(Vec2::default()));
        let cross = (end.x - root.x) * (middle.y - root.y) - (end.y - root.y) * (middle.x - root.x);
        let length = (end.x - root.x).hypot(end.y - root.y).max(1e-9);
        // A visibly bent rest limb keeps its bend.
        if cross.abs() > 1e-3 * length * length {
            return if cross > 0.0 {
                BendDirection::Positive
            } else {
                BendDirection::Negative
            };
        }
    }
    // Straight rest limbs: knees forward (local +x), elbows back.
    if effector.starts_with("foot") {
        BendDirection::Negative
    } else {
        BendDirection::Positive
    }
}

fn flipped(bend: BendDirection) -> BendDirection {
    match bend {
        BendDirection::Positive => BendDirection::Negative,
        BendDirection::Negative => BendDirection::Positive,
    }
}

/// Append blended limb offsets for every track at `time`. Validation already
/// accepted the tracks and the rig's chains; a solver failure is an error.
pub(crate) fn apply(
    rig: &PreparedRig,
    tracks: &BTreeMap<String, IkTrack>,
    time: f64,
    stepped: bool,
    offsets: &mut Vec<(usize, Transform2)>,
) -> Result<(), String> {
    for effector in IK_EFFECTORS {
        let Some(track) = tracks.get(effector) else {
            continue;
        };
        let Some(sample) = track.sample(time, stepped) else {
            continue;
        };
        if sample.weight <= 0.0 {
            continue;
        }
        let limb = limb(rig, effector)
            .ok_or_else(|| format!("the rig has no two-bone chain ending in {effector}"))?;
        let mut bend = default_bend(rig, limb, effector);
        if track.flip_bend {
            bend = flipped(bend);
        }
        let solved = rig
            .solve_limb_ik(limb, Vec2::new(sample.x, sample.y), bend, offsets)
            .map_err(|error| format!("{effector}: {error}"))?;
        for (joint, target) in solved.offsets {
            let current = offsets
                .iter()
                .rev()
                .find(|(j, _)| *j == joint)
                .map_or_else(Transform2::default, |(_, o)| *o);
            let rotation = if sample.weight >= 1.0 {
                target.rotation
            } else {
                current.rotation
                    + sample.weight * motion_rig::ik::wrap_angle(target.rotation - current.rotation)
            };
            offsets.push((
                joint,
                Transform2 {
                    rotation,
                    ..current
                },
            ));
        }
    }
    Ok(())
}

/// Hands and feet with a two-bone chain, where the final offsets put them.
pub(crate) fn ends(rig: &PreparedRig, offsets: &[(usize, Transform2)]) -> Vec<LimbEnd> {
    let Ok(world) = rig.world_transforms(offsets) else {
        return Vec::new();
    };
    IK_EFFECTORS
        .into_iter()
        .filter_map(|effector| {
            let limb = limb(rig, effector)?;
            Some(LimbEnd {
                effector,
                position: world[limb.end].point(Vec2::default()),
            })
        })
        .collect()
}
