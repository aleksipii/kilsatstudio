//! Authoring rules for `composition.foot_lock`.
//!
//! A locked walk keeps the supporting foot still in scene pixels. That only
//! works on level, straight moves of a body with two jointed legs, so every
//! other combination is rejected here with the reason instead of sliding.
use crate::{edit_source, Error, Event, Scene, Script};

/// Gaits a foot lock applies to; other gaits of a listed actor are unchanged.
pub const FOOT_LOCK_GAITS: [&str; 2] = ["walk", "stroll"];
/// Joints a custom rig needs, as `thigh → shin → foot` chains.
pub const FOOT_LOCK_JOINTS: [&str; 7] = [
    "root", "thigh_l", "shin_l", "foot_l", "thigh_r", "shin_r", "foot_r",
];

/// Turn foot locking on for `actor` in one scene.
pub fn set_foot_lock(source: &str, scene_index: usize, actor: &str) -> Result<String, Error> {
    edit_source(source, |script| {
        let scene = script
            .scenes
            .get_mut(scene_index)
            .ok_or_else(|| Error::Validation(format!("scene {scene_index} does not exist")))?;
        if !scene.composition.foot_lock.iter().any(|a| a == actor) {
            scene.composition.foot_lock.push(actor.to_owned());
        }
        Ok(())
    })
}

impl Script {
    pub(crate) fn validate_foot_lock(&self, scene: &Scene) -> Result<(), Error> {
        for actor in &scene.composition.foot_lock {
            let fail = |reason: &str| {
                Error::Unsupported(format!("{}: foot_lock for {actor}: {reason}", scene.id))
            };
            let character = self.characters.get(actor).ok_or_else(|| {
                Error::Validation(format!("{}: foot_lock: unknown actor {actor}", scene.id))
            })?;
            if let Some(rig) = &character.rig {
                let parent = |id: &str| {
                    rig.joints
                        .iter()
                        .find(|j| j.id == id)
                        .map(|j| j.parent.as_deref())
                };
                let missing: Vec<_> = FOOT_LOCK_JOINTS
                    .into_iter()
                    .filter(|id| parent(id).is_none())
                    .collect();
                if !missing.is_empty() {
                    return Err(fail(&format!(
                        "the rig is missing the joints {}",
                        missing.join(", ")
                    )));
                }
                for side in ["l", "r"] {
                    for (child, expected) in [("shin", "thigh"), ("foot", "shin")] {
                        let (child, expected) =
                            (format!("{child}_{side}"), format!("{expected}_{side}"));
                        if parent(&child).flatten() != Some(expected.as_str()) {
                            return Err(fail(&format!(
                                "joint {child} must be a child of {expected}"
                            )));
                        }
                    }
                }
            }
            if scene.composition.actor_tracks.contains_key(actor) {
                return Err(fail(
                    "actor keyframes move the whole body and would drag the feet",
                ));
            }
            self.validate_locked_moves(scene, actor, &fail)?;
        }
        Ok(())
    }

    fn validate_locked_moves(
        &self,
        scene: &Scene,
        actor: &str,
        fail: &dyn Fn(&str) -> Error,
    ) -> Result<(), Error> {
        let mut events: Vec<_> = scene
            .events
            .iter()
            .filter(|e| e.actor_time().1 == actor)
            .collect();
        events.sort_by(|a, b| a.actor_time().0.total_cmp(&b.actor_time().0));
        let mut floor = self.project.actor_start().1;
        for event in &events {
            let Event::Move {
                at,
                y,
                duration,
                gait,
                arc,
                bezier,
                ..
            } = event
            else {
                continue;
            };
            let from = floor;
            floor = *y;
            if !FOOT_LOCK_GAITS.contains(&gait.as_deref().unwrap_or("walk")) {
                continue;
            }
            if arc.is_some() || bezier.is_some() || (*y - from).abs() > 0.5 {
                return Err(fail(&format!(
                    "the move at {at} s must be straight and level (from y {from} to y {y})"
                )));
            }
            let end = at + duration;
            let mut posed = "stand";
            for other in &events {
                match other {
                    Event::Face { at: t, .. } if t > at && *t < end => {
                        return Err(fail(&format!(
                            "cannot turn at {t} s in the middle of a walk"
                        )));
                    }
                    Event::Pose { at: t, value, .. } if *t < end => {
                        posed = value;
                        if t > at && value != "stand" {
                            return Err(fail(&format!("cannot {value} in the middle of a walk")));
                        }
                    }
                    Event::Gesture {
                        at: t,
                        value,
                        duration,
                        ..
                    } if matches!(value.as_str(), "jump" | "stumble")
                        && *t < end
                        && t + duration > *at =>
                    {
                        return Err(fail(&format!(
                            "gesture {value} lifts the feet during a walk"
                        )));
                    }
                    _ => {}
                }
            }
            if posed != "stand" {
                return Err(fail(&format!("the actor must stand to walk, not {posed}")));
            }
        }
        Ok(())
    }
}
