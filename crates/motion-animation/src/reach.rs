//! Contact points of rig gestures. A facepalm puts the hand on the face, a
//! thinker's fist goes to the chin, clapping hands meet and crossed arms rest
//! on each other. Fixed joint angles only land there for one body shape, so
//! the gesture names the contact and scene evaluation reaches it with two-bone
//! IK on the actual rig: wide shoulders, big heads and tall bodies all land.
//!
//! Targets are wrist positions in the local frame of a standard joint, in rig
//! units of the standard proportions (head radius 42, shoulders about 60
//! above the torso joint). Like the rest of the gesture they are pure
//! functions of progress.
use crate::rig_motion::follower;
use crate::{Gesture, Principles, Vec2};
use std::f64::consts::TAU;

/// The standard joint whose frame holds a reach target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReachAnchor {
    Head,
    Torso,
    UpperArmL,
    UpperArmR,
}
impl ReachAnchor {
    pub fn joint(self) -> &'static str {
        match self {
            Self::Head => "head",
            Self::Torso => "torso",
            Self::UpperArmL => "upper_arm_l",
            Self::UpperArmR => "upper_arm_r",
        }
    }
}

/// Where one wrist should be, and how much of the way there (`0..=1`) the arm
/// goes from the gesture's own joint angles.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HandReach {
    pub anchor: ReachAnchor,
    pub point: Vec2,
    pub weight: f64,
}

/// Wrist targets `[left, right]` of `gesture` at `progress`, for the layer
/// `weight` in `0..=1`. Gestures without a contact return `[None, None]`.
pub fn rig_gesture_reach(
    gesture: Gesture,
    progress: f64,
    weight: f64,
    principles: &Principles,
) -> [Option<HandReach>; 2] {
    if !progress.is_finite() || !weight.is_finite() || weight <= 0.0 {
        return [None, None];
    }
    let principles = if principles.validate().is_ok() {
        principles
    } else {
        &Principles::DEFAULT
    };
    let p = progress.clamp(0.0, 1.0);
    // The contact follows the forearm: it arrives after the arm has lifted
    // and lets go before the arm drops.
    let reach = (follower(p, principles) * weight.min(1.0)).clamp(0.0, 1.0);
    if reach == 0.0 {
        return [None, None];
    }
    let at = |anchor, x: f64, y: f64| {
        Some(HandReach {
            anchor,
            point: Vec2::new(x, y),
            weight: reach,
        })
    };
    match gesture {
        // Palm over the eyes; the elbow folds across the chest.
        Gesture::Facepalm => [None, at(ReachAnchor::Head, 12.0, 8.0)],
        // Fist under the chin.
        Gesture::Think => [None, at(ReachAnchor::Head, 10.0, 58.0)],
        Gesture::Clap => {
            // Four claps: the hands part and meet in front of the chest.
            let beat = 0.5 * (1.0 - (TAU * 4.0 * p).cos());
            let x = 14.0 + 10.0 * (1.0 - beat);
            [
                at(ReachAnchor::Torso, -x, -24.0),
                at(ReachAnchor::Torso, x, -24.0),
            ]
        }
        // Each hand rests on the other arm above the elbow.
        Gesture::ArmsCrossed => [
            at(ReachAnchor::UpperArmR, 0.0, 44.0),
            at(ReachAnchor::UpperArmL, 0.0, 44.0),
        ],
        // Hands to the belly.
        Gesture::Laugh => [
            at(ReachAnchor::Torso, -12.0, 16.0),
            at(ReachAnchor::Torso, 12.0, 16.0),
        ],
        _ => [None, None],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::GESTURES;

    #[test]
    fn reaches_follow_the_gesture_and_vanish_at_rest() {
        let d = Principles::DEFAULT;
        for name in GESTURES {
            let g = Gesture::parse(name).unwrap();
            assert_eq!(rig_gesture_reach(g, 0.0, 1.0, &d), [None, None], "{name}");
            assert_eq!(rig_gesture_reach(g, 1.0, 1.0, &d), [None, None], "{name}");
            assert_eq!(rig_gesture_reach(g, 0.5, 0.0, &d), [None, None], "{name}");
            for i in 0..=100 {
                for reach in rig_gesture_reach(g, i as f64 / 100.0, 1.0, &d)
                    .into_iter()
                    .flatten()
                {
                    assert!((0.0..=1.0).contains(&reach.weight));
                }
            }
        }
        let held = rig_gesture_reach(Gesture::Facepalm, 0.5, 1.0, &d);
        assert_eq!(held[1].unwrap().weight, 1.0);
        assert_eq!(held[1].unwrap().anchor, ReachAnchor::Head);
        assert!(rig_gesture_reach(Gesture::Wave, 0.5, 1.0, &d) == [None, None]);
    }
}
