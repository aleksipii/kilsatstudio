//! The named gesture and motion library: ready-made actions that map onto
//! existing gestures, gaits and body poses, with a rig compatibility check.
use crate::{gesture_joint, Error, Script};

/// The MotionScript value a library entry writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MotionKind {
    /// `{type: gesture, value}`
    Gesture(&'static str),
    /// `{type: move, gait}`
    Gait(&'static str),
    /// `{type: pose, value}`
    Pose(&'static str),
}

/// One library entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NamedMotion {
    /// Stable identifier.
    pub id: &'static str,
    /// Finnish editor label.
    pub label: &'static str,
    pub kind: MotionKind,
}

const fn entry(id: &'static str, label: &'static str, kind: MotionKind) -> NamedMotion {
    NamedMotion { id, label, kind }
}

/// The library, in the order editors should present it.
pub const NAMED_MOTIONS: [NamedMotion; 8] = [
    entry("point", "Osoitus", MotionKind::Gesture("point")),
    entry("shrug", "Olankohautus", MotionKind::Gesture("shrug")),
    entry("wave", "Vilkutus", MotionKind::Gesture("wave")),
    entry("nod", "Nyökkäys", MotionKind::Gesture("nod")),
    entry("laugh", "Naurahdus", MotionKind::Gesture("laugh")),
    entry("walk", "Kävely", MotionKind::Gait("walk")),
    entry("run", "Juoksu", MotionKind::Gait("run")),
    entry("sit", "Istuminen", MotionKind::Pose("sit")),
];

pub fn named_motion(id: &str) -> Option<NamedMotion> {
    NAMED_MOTIONS.into_iter().find(|m| m.id == id)
}

/// Check that `actor` can perform the library motion `id`. Gaits are checked
/// too: a rig without legs would otherwise slide across the floor silently.
pub fn check_named_motion(script: &Script, actor: &str, id: &str) -> Result<NamedMotion, Error> {
    let motion = named_motion(id).ok_or_else(|| {
        Error::Unsupported(format!(
            "motion {id}: the library has {}",
            NAMED_MOTIONS.map(|m| m.id).join(", ")
        ))
    })?;
    let character = script
        .characters
        .get(actor)
        .ok_or_else(|| Error::Validation(format!("unknown actor {actor}")))?;
    let Some(rig) = &character.rig else {
        // The built-in figure performs every gesture and gait, but no poses.
        return match motion.kind {
            MotionKind::Pose(_) => Err(Error::Unsupported(format!(
                "motion {id} for {actor}: body poses need a custom rig with legs"
            ))),
            _ => Ok(motion),
        };
    };
    let required = match motion.kind {
        MotionKind::Gesture(value) => motion_animation::Gesture::parse(value)
            .map(|g| vec![gesture_joint(g)])
            .unwrap_or_default(),
        MotionKind::Gait(_) | MotionKind::Pose(_) => {
            vec!["root", "thigh_l", "shin_l", "thigh_r", "shin_r"]
        }
    };
    let missing: Vec<_> = required
        .into_iter()
        .filter(|joint| !rig.joints.iter().any(|j| j.id == *joint))
        .collect();
    if missing.is_empty() {
        Ok(motion)
    } else {
        Err(Error::Unsupported(format!(
            "motion {id} for {actor}: the rig is missing the joints {}",
            missing.join(", ")
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCE: &str = "characters:\n  BUILTIN:\n    asset: characters/a\n  ARMLESS:\n    asset: characters/r\n    rig:\n      version: 1\n      id: r\n      joints:\n        - {id: root, parent: null}\n        - {id: head, parent: root, y: -20}\n      parts:\n        - {id: body, joint: root, points: [[-5, 0], [5, 0], [0, -10]], color: [1, 2, 3, 255]}\nscenes:\n  - id: s\n    duration: 2\n    events: []\n";

    #[test]
    fn every_entry_names_a_supported_value() {
        for motion in NAMED_MOTIONS {
            match motion.kind {
                MotionKind::Gesture(v) => assert!(motion_animation::Gesture::parse(v).is_some()),
                MotionKind::Gait(v) => assert!(motion_animation::Gait::parse(v).is_some()),
                MotionKind::Pose(v) => assert!(motion_animation::BodyPose::parse(v).is_some()),
            }
        }
    }

    #[test]
    fn an_incompatible_rig_is_explained() {
        let script = crate::parse(SOURCE).unwrap();
        let error = |actor, id| {
            check_named_motion(&script, actor, id)
                .unwrap_err()
                .to_string()
        };
        assert!(check_named_motion(&script, "ARMLESS", "nod").is_ok());
        assert!(error("ARMLESS", "wave").contains("upper_arm_r"));
        assert!(error("ARMLESS", "walk").contains("thigh_l"));
        assert!(error("ARMLESS", "sit").contains("shin_r"));
        assert!(error("BUILTIN", "sit").contains("custom rig"));
        assert!(error("BUILTIN", "dance").contains("laugh"));
        assert!(check_named_motion(&script, "BUILTIN", "walk").is_ok());
    }
}
