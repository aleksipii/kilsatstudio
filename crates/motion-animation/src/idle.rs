//! Idle layer for rigs that ask for one (`idle:` in the rig): a slow breath
//! (chest rise, shoulders lift) and a slower weight shift (hips sway over
//! planted feet, the head drifts). Every value is a pure function of scene
//! time, the actor's phase and the weights, so seeking equals playback and
//! preview equals export. No randomness.
use crate::gesture_body::hip_shift;
use crate::rig_motion::{rest, RigMotion, HEAD, TORSO, UPPER_ARM_L, UPPER_ARM_R};
use std::f64::consts::TAU;

/// Seconds over which the idle layer fades out before an action and back in
/// after it, so it never pops.
pub const IDLE_FADE_SECONDS: f64 = 0.6;
/// One breath.
const BREATH_SECONDS: f64 = 4.2;
/// One full sway, left and back.
const SWAY_SECONDS: f64 = 9.4;
/// Head drift, out of step with the sway.
const DRIFT_SECONDS: f64 = 6.7;

/// Idle offsets at scene time `seconds`. `phase` in `0..1` staggers actors so
/// a cast does not breathe in unison; `breath` and `sway` (each `0..=2`,
/// already multiplied by any fade) scale the two parts.
pub fn rig_idle(seconds: f64, phase: f64, breath: f64, sway: f64) -> RigMotion {
    let mut motion = rest();
    let finite = [seconds, phase, breath, sway].iter().all(|v| v.is_finite());
    if !finite {
        return motion;
    }
    let (breath, sway) = (breath.clamp(0.0, 2.0), sway.clamp(0.0, 2.0));
    if breath > 0.0 {
        // 0 at exhale, 1 at full inhale.
        let b = 0.5 * (1.0 - (TAU * (seconds / BREATH_SECONDS + phase)).cos()) * breath;
        motion[TORSO].translation.y = -2.2 * b;
        motion[UPPER_ARM_L].rotation = 0.03 * b;
        motion[UPPER_ARM_R].rotation = -0.03 * b;
        motion[HEAD].translation.y = 0.5 * b;
    }
    if sway > 0.0 {
        let s = (TAU * (seconds / SWAY_SECONDS + 1.7 * phase)).sin() * sway;
        hip_shift(&mut motion, 3.0 * s);
        motion[TORSO].rotation -= 0.012 * s;
        motion[HEAD].rotation +=
            0.025 * (TAU * (seconds / DRIFT_SECONDS + 2.3 * phase)).sin() * sway;
    }
    motion
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rig_motion::{ROOT, THIGH_L};

    #[test]
    fn idle_breathes_and_sways_deterministically_and_stays_small() {
        assert_eq!(rig_idle(3.0, 0.2, 0.0, 0.0), rest());
        assert_eq!(rig_idle(f64::NAN, 0.2, 1.0, 1.0), rest());
        let a = rig_idle(5.3, 0.25, 1.0, 1.0);
        assert_eq!(a, rig_idle(5.3, 0.25, 1.0, 1.0));
        assert_ne!(a, rest());
        assert_ne!(a, rig_idle(5.3, 0.6, 1.0, 1.0), "phase staggers actors");
        let mut moved = (false, false);
        for i in 0..2000 {
            let (t, u) = (i as f64 / 100.0, (i + 1) as f64 / 100.0);
            let (m, n) = (rig_idle(t, 0.1, 1.0, 1.0), rig_idle(u, 0.1, 1.0, 1.0));
            assert!(m.iter().all(|o| o.is_valid() && o.rotation.abs() < 0.08));
            assert!(m[TORSO].translation.y.abs() <= 2.2 + 1e-9);
            assert!(m[ROOT].translation.x.abs() <= 3.0 + 1e-9);
            // Continuous: small steps between 10 ms samples.
            assert!((m[TORSO].translation.y - n[TORSO].translation.y).abs() < 0.05);
            assert!((m[ROOT].translation.x - n[ROOT].translation.x).abs() < 0.05);
            moved.0 |= m[TORSO].translation.y < -2.0;
            moved.1 |= m[THIGH_L].rotation.abs() > 0.02;
        }
        assert!(moved.0 && moved.1, "breathes and shifts its weight");
        let half = rig_idle(5.3, 0.25, 0.5, 0.0);
        let full = rig_idle(5.3, 0.25, 1.0, 0.0);
        assert!((half[TORSO].translation.y - 0.5 * full[TORSO].translation.y).abs() < 1e-12);
    }
}
