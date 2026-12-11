//! Authored IK targets: `composition.ik_tracks`.
//!
//! An IK track keys where one hand or foot of a rig should be, in the actor's
//! own (unmirrored, unrotated) coordinates: the space the rig's joints and
//! parts are defined in. Scene evaluation solves the limb's two-bone chain
//! (`upper → lower → end`) to reach the sampled target after every procedural
//! layer, so the same key gives the same pose in preview and export.
//!
//! Only rigs whose limb has the stick-character chain (`STICK_LIMBS`) support
//! a track for it; every other combination is reported as unsupported.
use crate::{edit_source, ActorEasing, Error, Scene, Script};
use serde::{Deserialize, Serialize};

/// End effectors a track may target, in evaluation order.
pub const IK_EFFECTORS: [&str; 4] = ["hand_l", "hand_r", "foot_l", "foot_r"];
/// Most keys one IK track may hold.
pub const MAX_IK_KEYS: usize = 1024;
/// Largest accepted target coordinate, matching the IK solver's bounds.
pub const MAX_IK_COORDINATE: f64 = 100_000.0;
/// Keys closer than this in time are the same key.
const SAME_TIME: f64 = 1e-6;

/// Keys for one hand or foot of one actor in one scene.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IkTrack {
    /// Bend the elbow or knee to the other side than the rig's default.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub flip_bend: bool,
    pub keys: Vec<IkKey>,
}

/// A target for the limb's end joint at scene time `at`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IkKey {
    pub at: f64,
    /// Actor-local target, in rig units.
    pub x: f64,
    pub y: f64,
    /// How strongly IK overrides the animated limb: `1` reaches the target,
    /// `0` leaves the limb as the other layers posed it.
    #[serde(default = "full_weight", skip_serializing_if = "is_full_weight")]
    pub weight: f64,
    /// Shape of the interval from this key to the next one.
    #[serde(default, skip_serializing_if = "is_linear")]
    pub easing: ActorEasing,
}

fn full_weight() -> f64 {
    1.0
}
fn is_full_weight(weight: &f64) -> bool {
    *weight == 1.0
}
fn is_linear(easing: &ActorEasing) -> bool {
    *easing == ActorEasing::Linear
}

impl IkKey {
    /// A full-weight linear key.
    pub fn new(at: f64, x: f64, y: f64) -> Self {
        Self {
            at,
            x,
            y,
            weight: 1.0,
            easing: ActorEasing::Linear,
        }
    }
}

/// A sampled target: actor-local point and IK weight in `0..=1`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IkSample {
    pub x: f64,
    pub y: f64,
    pub weight: f64,
}

impl IkTrack {
    /// The target at `time`. Before the first key and after the last the
    /// nearest key holds. `stepped` holds every key until the next one
    /// (blocking), like other tracks. A pure function of its inputs.
    pub fn sample(&self, time: f64, stepped: bool) -> Option<IkSample> {
        let next = self.keys.partition_point(|key| key.at <= time);
        let at = |key: &IkKey| IkSample {
            x: key.x,
            y: key.y,
            weight: key.weight,
        };
        let (a, b) = match (next.checked_sub(1), self.keys.get(next)) {
            (None, Some(first)) => return Some(at(first)),
            (Some(last), None) => return Some(at(&self.keys[last])),
            (None, None) => return None,
            (Some(previous), Some(b)) => (&self.keys[previous], b),
        };
        let span = b.at - a.at;
        let t = if span > 0.0 {
            ((time - a.at) / span).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let eased = if stepped {
            0.0
        } else {
            a.easing.apply(t)
        };
        let mix = |from: f64, to: f64| from + (to - from) * eased;
        Some(IkSample {
            x: mix(a.x, b.x),
            y: mix(a.y, b.y),
            // Overshooting easings must not push the weight outside 0..1.
            weight: mix(a.weight, b.weight).clamp(0.0, 1.0),
        })
    }
}

/// The limb chain an effector name ends, if it is one of [`IK_EFFECTORS`].
pub fn ik_chain(effector: &str) -> Option<motion_rig::LimbChain> {
    motion_rig::STICK_LIMBS
        .into_iter()
        .find(|chain| chain.end == effector)
}

/// Why a rig cannot take an IK track for an effector.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IkSupport {
    /// The chain exists with the right parent links.
    Supported,
    /// The character has no rig: the built-in figure has no two-bone limbs.
    NoRig,
    /// Joints of the chain the rig does not define.
    MissingJoints(Vec<&'static str>),
    /// `joint` is not a child of `parent`.
    WrongParent {
        joint: &'static str,
        parent: &'static str,
    },
    /// Not one of [`IK_EFFECTORS`].
    UnknownEffector,
}

/// Whether `rig` has the two-bone chain that ends in `effector`.
pub fn ik_support(rig: Option<&motion_rig::RigDefinition>, effector: &str) -> IkSupport {
    let Some(chain) = ik_chain(effector) else {
        return IkSupport::UnknownEffector;
    };
    let Some(rig) = rig else {
        return IkSupport::NoRig;
    };
    let parent = |id: &str| {
        rig.joints
            .iter()
            .find(|joint| joint.id == id)
            .map(|joint| joint.parent.as_deref())
    };
    let missing: Vec<_> = [chain.anchor, chain.upper, chain.lower, chain.end]
        .into_iter()
        .filter(|id| parent(id).is_none())
        .collect();
    if !missing.is_empty() {
        return IkSupport::MissingJoints(missing);
    }
    for (joint, expected) in [
        (chain.upper, chain.anchor),
        (chain.lower, chain.upper),
        (chain.end, chain.lower),
    ] {
        if parent(joint).flatten() != Some(expected) {
            return IkSupport::WrongParent {
                joint,
                parent: expected,
            };
        }
    }
    IkSupport::Supported
}

impl Script {
    pub(crate) fn validate_ik_tracks(&self, scene: &Scene) -> Result<(), Error> {
        for (actor, tracks) in &scene.composition.ik_tracks {
            let character = self.characters.get(actor).ok_or_else(|| {
                Error::Validation(format!("{}: ik_tracks: unknown actor {actor}", scene.id))
            })?;
            if tracks.is_empty() {
                return Err(Error::Validation(format!(
                    "{}: ik_tracks for {actor} needs at least one hand or foot",
                    scene.id
                )));
            }
            for (effector, track) in tracks {
                let unsupported = |reason: String| {
                    Error::Unsupported(format!(
                        "{}: ik_tracks for {actor}.{effector}: {reason}",
                        scene.id
                    ))
                };
                match ik_support(character.rig.as_ref(), effector) {
                    IkSupport::Supported => {}
                    IkSupport::UnknownEffector => {
                        return Err(Error::Validation(format!(
                            "{}: ik_tracks for {actor}: unknown hand or foot {effector}; use one of {}",
                            scene.id,
                            IK_EFFECTORS.join(", ")
                        )))
                    }
                    IkSupport::NoRig => {
                        return Err(unsupported(
                            "the built-in figure has no two-bone limbs; give the character a rig"
                                .into(),
                        ))
                    }
                    IkSupport::MissingJoints(missing) => {
                        return Err(unsupported(format!(
                            "the rig is missing the joints {}",
                            missing.join(", ")
                        )))
                    }
                    IkSupport::WrongParent { joint, parent } => {
                        return Err(unsupported(format!(
                            "joint {joint} must be a child of {parent}"
                        )))
                    }
                }
                let fail = |reason: &str| {
                    Error::Validation(format!(
                        "{}: ik_tracks for {actor}.{effector}: {reason}",
                        scene.id
                    ))
                };
                if track.keys.is_empty() || track.keys.len() > MAX_IK_KEYS {
                    return Err(fail(&format!("needs 1..={MAX_IK_KEYS} keys")));
                }
                let mut previous: Option<f64> = None;
                for key in &track.keys {
                    if !key.at.is_finite() || key.at < 0.0 || key.at > scene.duration {
                        return Err(fail(&format!(
                            "key time {} must be finite and within the scene",
                            key.at
                        )));
                    }
                    if previous.is_some_and(|time| key.at <= time) {
                        return Err(fail("key times must be strictly increasing"));
                    }
                    previous = Some(key.at);
                    let coordinate =
                        |v: f64| v.is_finite() && v.abs() <= MAX_IK_COORDINATE;
                    if !coordinate(key.x) || !coordinate(key.y) {
                        return Err(fail(&format!(
                            "key at {} needs finite x and y within ±{MAX_IK_COORDINATE}",
                            key.at
                        )));
                    }
                    if !(0.0..=1.0).contains(&key.weight) {
                        return Err(fail(&format!(
                            "key at {} needs a weight within 0..1",
                            key.at
                        )));
                    }
                    if !key.easing.is_valid() {
                        return Err(fail(&format!("key at {} has an invalid easing", key.at)));
                    }
                }
            }
        }
        Ok(())
    }
}

fn track_mut<'a>(
    script: &'a mut Script,
    scene_index: usize,
    actor: &str,
    effector: &str,
) -> Result<&'a mut IkTrack, Error> {
    let scene = script
        .scenes
        .get_mut(scene_index)
        .ok_or_else(|| Error::Validation(format!("scene {scene_index} does not exist")))?;
    scene
        .composition
        .ik_tracks
        .get_mut(actor)
        .and_then(|tracks| tracks.get_mut(effector))
        .ok_or_else(|| Error::Validation(format!("{actor} has no IK track for {effector}")))
}

fn key_index(track: &IkTrack, at: f64) -> Result<usize, Error> {
    track
        .keys
        .iter()
        .position(|key| (key.at - at).abs() < SAME_TIME)
        .ok_or_else(|| Error::Validation(format!("no IK key at {at} s")))
}

/// Drop empty tracks and actors so removing the last key leaves no trace.
fn prune(script: &mut Script, scene_index: usize) {
    if let Some(scene) = script.scenes.get_mut(scene_index) {
        let tracks = &mut scene.composition.ik_tracks;
        for effectors in tracks.values_mut() {
            effectors.retain(|_, track| !track.keys.is_empty());
        }
        tracks.retain(|_, effectors| !effectors.is_empty());
    }
}

/// Add `key` to the actor's track for `effector`, creating the track, or
/// replace the position and weight of the key already at that time (its
/// easing stays).
pub fn set_ik_key(
    source: &str,
    scene_index: usize,
    actor: &str,
    effector: &str,
    key: IkKey,
) -> Result<String, Error> {
    edit_source(source, |script| {
        let scene = script
            .scenes
            .get_mut(scene_index)
            .ok_or_else(|| Error::Validation(format!("scene {scene_index} does not exist")))?;
        let track = scene
            .composition
            .ik_tracks
            .entry(actor.to_owned())
            .or_default()
            .entry(effector.to_owned())
            .or_default();
        match track
            .keys
            .iter_mut()
            .find(|k| (k.at - key.at).abs() < SAME_TIME)
        {
            Some(existing) => {
                existing.x = key.x;
                existing.y = key.y;
                existing.weight = key.weight;
            }
            None => {
                let index = track.keys.partition_point(|k| k.at < key.at);
                track.keys.insert(index, key);
            }
        }
        Ok(())
    })
}

/// Remove the key at `at`; the track goes with its last key.
pub fn remove_ik_key(
    source: &str,
    scene_index: usize,
    actor: &str,
    effector: &str,
    at: f64,
) -> Result<String, Error> {
    edit_source(source, |script| {
        let track = track_mut(script, scene_index, actor, effector)?;
        let index = key_index(track, at)?;
        track.keys.remove(index);
        prune(script, scene_index);
        Ok(())
    })
}

/// Move the key at `from` to time `to`, keeping its target, weight and easing.
pub fn move_ik_key(
    source: &str,
    scene_index: usize,
    actor: &str,
    effector: &str,
    from: f64,
    to: f64,
) -> Result<String, Error> {
    edit_source(source, |script| {
        let track = track_mut(script, scene_index, actor, effector)?;
        let index = key_index(track, from)?;
        if track
            .keys
            .iter()
            .enumerate()
            .any(|(i, key)| i != index && (key.at - to).abs() < SAME_TIME)
        {
            return Err(Error::Validation(format!(
                "another IK key is already at {to} s"
            )));
        }
        let mut key = track.keys.remove(index);
        key.at = to;
        let index = track.keys.partition_point(|k| k.at < to);
        track.keys.insert(index, key);
        Ok(())
    })
}

/// Change the easing and weight of the key at `at`.
pub fn set_ik_key_shape(
    source: &str,
    scene_index: usize,
    actor: &str,
    effector: &str,
    at: f64,
    easing: ActorEasing,
    weight: f64,
) -> Result<String, Error> {
    edit_source(source, |script| {
        let track = track_mut(script, scene_index, actor, effector)?;
        let index = key_index(track, at)?;
        track.keys[index].easing = easing;
        track.keys[index].weight = weight;
        Ok(())
    })
}

/// Bend the track's elbow or knee to the other side.
pub fn set_ik_flip_bend(
    source: &str,
    scene_index: usize,
    actor: &str,
    effector: &str,
    flip: bool,
) -> Result<String, Error> {
    edit_source(source, |script| {
        track_mut(script, scene_index, actor, effector)?.flip_bend = flip;
        Ok(())
    })
}

/// Remove the whole track for `effector`.
pub fn remove_ik_track(
    source: &str,
    scene_index: usize,
    actor: &str,
    effector: &str,
) -> Result<String, Error> {
    edit_source(source, |script| {
        track_mut(script, scene_index, actor, effector)?.keys.clear();
        prune(script, scene_index);
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse;

    const RIGGED: &str = "characters:
  P:
    asset: custom
    rig:
      version: 1
      id: p
      joints:
        - {id: root, parent: null}
        - {id: torso, parent: root, y: -40}
        - {id: upper_arm_r, parent: torso, x: 10}
        - {id: forearm_r, parent: upper_arm_r, y: 20}
        - {id: hand_r, parent: forearm_r, y: 20}
      parts:
        - {id: body, joint: root, points: [[0, 0], [4, 0], [0, 4]], color: [1, 2, 3, 255]}
  B:
    asset: builtin
scenes:
  - {id: s, duration: 2, events: []}
";

    fn track(script: &str, actor: &str, effector: &str) -> IkTrack {
        parse(script).unwrap().scenes[0].composition.ik_tracks[actor][effector].clone()
    }

    #[test]
    fn old_documents_without_ik_tracks_parse_and_round_trip_unchanged() {
        let script = parse(RIGGED).unwrap();
        assert!(script.scenes[0].composition.ik_tracks.is_empty());
        let encoded = crate::to_source(&script).unwrap();
        assert!(!encoded.contains("ik_tracks"));
        assert_eq!(parse(&encoded).unwrap().scenes[0].composition, script.scenes[0].composition);
    }

    #[test]
    fn keys_are_added_replaced_moved_reshaped_and_removed() {
        let one = set_ik_key(RIGGED, 0, "P", "hand_r", IkKey::new(1.0, 5.0, -3.0)).unwrap();
        let two = set_ik_key(&one, 0, "P", "hand_r", IkKey::new(0.5, 1.0, 2.0)).unwrap();
        let keys = track(&two, "P", "hand_r").keys;
        assert_eq!(keys.iter().map(|k| k.at).collect::<Vec<_>>(), [0.5, 1.0]);
        // Same time replaces the target and keeps the easing.
        let shaped =
            set_ik_key_shape(&two, 0, "P", "hand_r", 1.0, ActorEasing::EaseInOut, 0.5).unwrap();
        let replaced = set_ik_key(&shaped, 0, "P", "hand_r", IkKey::new(1.0, 9.0, 9.0)).unwrap();
        let key = track(&replaced, "P", "hand_r").keys[1];
        assert_eq!((key.x, key.y, key.weight), (9.0, 9.0, 1.0));
        assert_eq!(key.easing, ActorEasing::EaseInOut);
        let moved = move_ik_key(&replaced, 0, "P", "hand_r", 1.0, 0.25).unwrap();
        let keys = track(&moved, "P", "hand_r").keys;
        assert_eq!(keys.iter().map(|k| k.at).collect::<Vec<_>>(), [0.25, 0.5]);
        assert_eq!(keys[0].x, 9.0);
        assert!(move_ik_key(&moved, 0, "P", "hand_r", 0.25, 0.5).is_err());
        assert!(move_ik_key(&moved, 0, "P", "hand_r", 0.25, 3.0).is_err());
        let flipped = set_ik_flip_bend(&moved, 0, "P", "hand_r", true).unwrap();
        assert!(track(&flipped, "P", "hand_r").flip_bend);
        let fewer = remove_ik_key(&flipped, 0, "P", "hand_r", 0.25).unwrap();
        assert_eq!(track(&fewer, "P", "hand_r").keys.len(), 1);
        let none = remove_ik_key(&fewer, 0, "P", "hand_r", 0.5).unwrap();
        assert!(parse(&none).unwrap().scenes[0]
            .composition
            .ik_tracks
            .is_empty());
        assert!(!none.contains("ik_tracks"));
        let removed = remove_ik_track(&flipped, 0, "P", "hand_r").unwrap();
        assert!(!removed.contains("ik_tracks"));
    }

    #[test]
    fn unsupported_actors_and_effectors_are_reported_with_the_reason() {
        let builtin = set_ik_key(RIGGED, 0, "B", "hand_r", IkKey::new(0.0, 1.0, 1.0));
        assert!(
            matches!(&builtin, Err(Error::Unsupported(m)) if m.contains("built-in figure")),
            "{builtin:?}"
        );
        let missing = set_ik_key(RIGGED, 0, "P", "foot_l", IkKey::new(0.0, 1.0, 1.0));
        assert!(
            matches!(&missing, Err(Error::Unsupported(m)) if m.contains("thigh_l")),
            "{missing:?}"
        );
        let unknown = set_ik_key(RIGGED, 0, "P", "tail", IkKey::new(0.0, 1.0, 1.0));
        assert!(matches!(unknown, Err(Error::Validation(_))));
        let nobody = set_ik_key(RIGGED, 0, "Q", "hand_r", IkKey::new(0.0, 1.0, 1.0));
        assert!(matches!(nobody, Err(Error::Validation(_))));
        let rewired = RIGGED.replace(
            "{id: hand_r, parent: forearm_r, y: 20}",
            "{id: hand_r, parent: torso, y: 20}",
        );
        let wrong = set_ik_key(&rewired, 0, "P", "hand_r", IkKey::new(0.0, 1.0, 1.0));
        assert!(matches!(&wrong, Err(Error::Unsupported(m)) if m.contains("child of forearm_r")));
    }

    #[test]
    fn invalid_keys_are_rejected_at_the_boundary() {
        for key in [
            IkKey::new(-0.1, 0.0, 0.0),
            IkKey::new(2.5, 0.0, 0.0),
            IkKey::new(f64::NAN, 0.0, 0.0),
            IkKey::new(0.0, f64::INFINITY, 0.0),
            IkKey::new(0.0, 0.0, 1e9),
            IkKey {
                weight: 1.5,
                ..IkKey::new(0.0, 0.0, 0.0)
            },
        ] {
            assert!(
                set_ik_key(RIGGED, 0, "P", "hand_r", key).is_err(),
                "{key:?}"
            );
        }
        let unordered = RIGGED.replace(
            "events: []}",
            "events: [], composition: {ik_tracks: {P: {hand_r: {keys: [{at: 1, x: 0, y: 0}, {at: 0.5, x: 0, y: 0}]}}}}}",
        );
        assert!(parse(&unordered).is_err());
        let empty = RIGGED.replace(
            "events: []}",
            "events: [], composition: {ik_tracks: {P: {hand_r: {keys: []}}}}}",
        );
        assert!(parse(&empty).is_err());
    }

    #[test]
    fn sampling_interpolates_eases_steps_and_holds_the_ends() {
        let track = IkTrack {
            flip_bend: false,
            keys: vec![
                IkKey {
                    weight: 0.0,
                    ..IkKey::new(1.0, 0.0, 10.0)
                },
                IkKey {
                    easing: ActorEasing::Hold,
                    ..IkKey::new(2.0, 10.0, 20.0)
                },
                IkKey::new(3.0, 30.0, 40.0),
            ],
        };
        let at = |time, stepped| track.sample(time, stepped).unwrap();
        assert_eq!(at(0.0, false), at(1.0, false));
        assert_eq!(
            at(1.5, false),
            IkSample {
                x: 5.0,
                y: 15.0,
                weight: 0.5
            }
        );
        assert_eq!(at(1.5, true), at(1.0, false));
        // A hold key keeps its value until the next key.
        assert_eq!(at(2.9, false).x, 10.0);
        assert_eq!(at(3.0, false).x, 30.0);
        assert_eq!(at(9.0, false).x, 30.0);
        assert!(IkTrack::default().sample(1.0, false).is_none());
        // Same input, same bits.
        assert_eq!(
            at(1.234, false).x.to_bits(),
            track.sample(1.234, false).unwrap().x.to_bits()
        );
    }
}
