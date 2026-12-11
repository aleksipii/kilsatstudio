//! Gesture contacts on the actual rig: the wrist targets of
//! `motion_animation::rig_gesture_reach` are placed on the posed head, torso or
//! arm and reached with two-bone IK, blended over the gesture's own arm angles.
//! Arms or anchors a rig does not have keep the plain gesture. Elbows bend
//! outward, away from the body.
use motion_animation::{HandReach, Transform2, Vec2};
use motion_rig::{BendDirection, LimbJoints, PreparedRig};

fn wrap(angle: f64) -> f64 {
    motion_rig::ik::wrap_angle(angle)
}

/// Append blended arm offsets for the `[left, right]` reaches.
pub(crate) fn apply(
    rig: &PreparedRig,
    reaches: [Option<HandReach>; 2],
    offsets: &mut Vec<(usize, Transform2)>,
) {
    for (side, reach) in ["l", "r"].into_iter().zip(reaches) {
        let Some(reach) = reach else { continue };
        let joint = |name: &str| rig.joint_index(&format!("{name}_{side}"));
        let (Some(upper), Some(lower), Some(end), Some(torso), Some(anchor)) = (
            joint("upper_arm"),
            joint("forearm"),
            joint("hand"),
            rig.joint_index("torso"),
            rig.joint_index(reach.anchor.joint()),
        ) else {
            continue;
        };
        let Ok(world) = rig.world_transforms(offsets) else {
            return;
        };
        let target = world[anchor].point(reach.point);
        let limb = LimbJoints {
            anchor: torso,
            upper,
            lower,
            end,
        };
        // Outward is +x in the torso frame for the right arm, -x for the left.
        let outward = if side == "r" { 1.0 } else { -1.0 };
        let to_torso = world[torso].inverse();
        let best = [BendDirection::Positive, BendDirection::Negative]
            .into_iter()
            .filter_map(|bend| rig.solve_limb_ik(limb, target, bend, offsets).ok())
            .max_by(|a, b| {
                let out = |ik: &motion_rig::LimbIk| {
                    let elbow =
                        to_torso.point(Vec2::new(ik.solution.middle.x, ik.solution.middle.y));
                    // Prefer elbows down (in front of the chest), then out.
                    elbow.y + 0.3 * outward * elbow.x
                };
                out(a).total_cmp(&out(b))
            });
        let Some(ik) = best else { continue };
        for (joint, solved) in ik.offsets {
            let current = offsets
                .iter()
                .rev()
                .find(|(j, _)| *j == joint)
                .map_or_else(Transform2::default, |(_, o)| *o);
            let rotation =
                current.rotation + reach.weight * wrap(solved.rotation - current.rotation);
            offsets.push((
                joint,
                Transform2 {
                    rotation,
                    ..current
                },
            ));
        }
    }
}
