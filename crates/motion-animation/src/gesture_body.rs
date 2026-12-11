//! Whole-body support for rig gestures: the hips shift their weight, the knees
//! give, the chest and head follow, so a gesture reads with the whole body and
//! not only with the arms. Added on top of the arm layer of
//! [`crate::rig_gesture_with`] with the same timing curves, so it is a pure
//! function of progress like the rest of the gesture.
//!
//! Leg moves keep the feet where they stand: a hip shift turns both thighs
//! back under the moved hips, and a knee bend drops the hips exactly as far as
//! the bent legs shorten (thigh 70 + shin 62 rig units, the standard legs).
use crate::rig_motion::{RigMotion, HEAD, ROOT, SHIN_L, SHIN_R, THIGH_L, THIGH_R, TORSO};
use crate::Gesture;
use std::f64::consts::TAU;

/// Thigh and shin of the standard legs, and the hip-to-sole length.
const THIGH: f64 = 70.0;
const SHIN: f64 = 62.0;
const LEG: f64 = THIGH + SHIN;

/// Move the hips `dx` sideways while the feet stay planted.
pub(crate) fn hip_shift(motion: &mut RigMotion, dx: f64) {
    if dx == 0.0 || !dx.is_finite() {
        return;
    }
    // A positive thigh rotation swings the foot toward -x.
    let angle = (dx / LEG).clamp(-0.5, 0.5).asin();
    motion[ROOT].translation.x += dx;
    motion[THIGH_L].rotation += angle;
    motion[THIGH_R].rotation += angle;
}

/// Bend both knees outward (front view) so the hips drop by `depth` and the
/// soles stay where they were. Non-positive depths do nothing.
pub(crate) fn knees(motion: &mut RigMotion, depth: f64) {
    if depth.is_nan() || depth <= 0.0 {
        return;
    }
    let depth = depth.min(0.4 * LEG);
    // Thigh out by `a`, shin back in by `b` so the sole stays under the hip:
    // 70 sin a = 62 sin b, and the leg is `LEG - depth` tall. Bisection on
    // the monotonic height keeps this exact and deterministic.
    let shin_angle = |a: f64| (THIGH / SHIN * a.sin()).clamp(-1.0, 1.0).asin();
    let height = |a: f64| THIGH * a.cos() + SHIN * shin_angle(a).cos();
    let (mut lo, mut hi) = (0.0, (SHIN / THIGH).asin());
    for _ in 0..60 {
        let mid = 0.5 * (lo + hi);
        if height(mid) > LEG - depth {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let a = 0.5 * (lo + hi);
    let b = shin_angle(a);
    motion[ROOT].translation.y += depth;
    motion[THIGH_L].rotation += a;
    motion[SHIN_L].rotation -= a + b;
    motion[THIGH_R].rotation -= a;
    motion[SHIN_R].rotation += a + b;
}

/// Add the body part of `gesture` at progress `p`. `lead` and `trail` are the
/// driver and follower curves already scaled by the layer weight.
pub(crate) fn add_body(motion: &mut RigMotion, gesture: Gesture, p: f64, lead: f64, trail: f64) {
    let settled = trail.max(0.0);
    let add = |motion: &mut RigMotion, joint: usize, value: f64| {
        motion[joint].rotation += value;
    };
    match gesture {
        Gesture::Wave => {
            // Weight onto the far leg, head tipped toward the raised hand.
            hip_shift(motion, -4.0 * lead);
            add(motion, HEAD, -0.06 * trail);
        }
        Gesture::Point => {
            // Lean into the point.
            hip_shift(motion, 3.5 * lead);
            add(motion, TORSO, -0.03 * lead);
        }
        Gesture::Nod => {
            // The knees give a little with each dip.
            let dip = (TAU * p).sin().powi(2);
            knees(motion, 1.0 * dip * lead);
        }
        Gesture::Shrug => {
            // Chest lifts with the shoulders, head tilts.
            motion[TORSO].translation.y -= 2.0 * lead;
            add(motion, HEAD, 0.1 * trail);
        }
        Gesture::ShakeHead => {
            let turn = (TAU * 3.0 * p).sin() * settled;
            hip_shift(motion, -1.5 * turn);
        }
        Gesture::Facepalm => {
            // Slumps: knees soften, weight drops to one side.
            knees(motion, 1.0 * settled);
            hip_shift(motion, -3.0 * lead);
        }
        Gesture::ArmsCrossed => {
            // Contrapposto: hip out, chest and head counter it.
            hip_shift(motion, 5.0 * lead);
            add(motion, TORSO, -0.03 * lead);
        }
        Gesture::ThumbsUp => {
            hip_shift(motion, 3.0 * lead);
        }
        Gesture::Bow => {
            // Knees give while head and shoulders dip.
            knees(motion, 2.0 * lead);
        }
        Gesture::Jump => {
            // Chin down in the crouch, up in the air.
            let rise = if (0.2..0.8).contains(&p) { 1.0 } else { -1.0 };
            add(motion, HEAD, -0.06 * rise * settled);
        }
        Gesture::Clap => {
            // A small bounce on every clap.
            let beat = 0.5 * (1.0 - (TAU * 4.0 * p).cos()) * settled;
            knees(motion, 1.0 * beat);
            motion[HEAD].translation.y += 1.5 * beat;
        }
        Gesture::Think => {
            // Weight on one hip, chest turned toward the raised hand.
            hip_shift(motion, -4.0 * lead);
            add(motion, TORSO, 0.03 * lead);
        }
        Gesture::Stumble => {}
        Gesture::Laugh => {
            // The whole body shakes with the laugh.
            let shake = (TAU * 4.0 * p).sin() * settled;
            knees(motion, 0.5 * (1.0 + shake) * settled);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rig_motion::rest;

    /// Sole position of one leg (hip at the origin) for thigh and shin
    /// rotations, with the rig convention (positive swings toward -x).
    fn sole(thigh: f64, shin: f64) -> (f64, f64) {
        let knee = (-70.0 * thigh.sin(), 70.0 * thigh.cos());
        let world = thigh + shin;
        (knee.0 - 62.0 * world.sin(), knee.1 + 62.0 * world.cos())
    }

    #[test]
    fn hip_shift_and_knees_keep_the_feet_planted() {
        for (dx, depth) in [(5.0, 0.0), (-4.0, 0.0), (0.0, 6.0), (3.0, 2.5)] {
            let mut m = rest();
            hip_shift(&mut m, dx);
            knees(&mut m, depth);
            for (thigh, shin) in [(THIGH_L, SHIN_L), (THIGH_R, SHIN_R)] {
                let (x, y) = sole(m[thigh].rotation, m[shin].rotation);
                let world = (x + m[ROOT].translation.x, y + m[ROOT].translation.y);
                // Within half a rig unit of the rest sole (0, 132).
                assert!(world.0.abs() < 0.5, "{dx} {depth}: x {}", world.0);
                assert!((world.1 - LEG).abs() < 0.5, "{dx} {depth}: y {}", world.1);
            }
        }
        let mut m = rest();
        knees(&mut m, -3.0);
        hip_shift(&mut m, f64::NAN);
        assert_eq!(m, rest());
    }
}
