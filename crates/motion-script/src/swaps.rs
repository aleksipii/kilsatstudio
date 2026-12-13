//! Swap sets and trigger keys of a character.
//!
//! A swap set is a named group of mutually exclusive variants of one
//! "channel" of a character: its expression, what one hand holds, its body
//! pose, the drawn shape of one hand, or a group of rig parts (a hat, an
//! outfit part, a prop drawn on the body). A trigger binds a key to one
//! variant or to a library gesture.
//!
//! Pressing a trigger while the stage plays records ordinary MotionScript
//! events, so a recorded take stays editable on the timeline and replays
//! exactly like an export: there is no live input at evaluation time.
//!
//! | Set kind | Recorded event |
//! | --- | --- |
//! | `expression` | `emotion` |
//! | `prop` | `hold` (that hand) |
//! | `pose` | `pose` |
//! | `hand_shape` | `swap` (the rig's `hands` part) |
//! | `parts` | `swap` |
//! | gesture trigger | `gesture` |
//!
//! ```yaml
//! characters:
//!   EMMA:
//!     asset: characters/emma
//!     rig: { ... }
//!     swaps:
//!       version: 1
//!       sets:
//!         ilme: {kind: expression, variants: {ilo: happy, suru: sad}}
//!         hattu: {kind: parts, variants: {ei: {hat: hidden}, lippis: {hat: ~}}}
//!         oikea_kasi: {kind: hand_shape, hand: right, variants: {nyrkki: fist}}
//!       triggers:
//!         - {key: "1", set: ilme, variant: ilo}
//!         - {key: h, set: hattu, variant: lippis}
//!         - {key: w, gesture: wave, duration: 1.2}
//! ```
//!
//! A `swap` event holds its set's variant until the next `swap` of the same
//! set; ties at one time go to the later authored event. Before the first
//! one the parts show their usual drawing.
use crate::{gesture_joint, Character, Event, Script};
use motion_rig::{HandShape, HandSide, RigDefinition};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The only `swaps.version` this build reads and writes.
pub const SWAPS_VERSION: u32 = 1;
/// Most swap sets per character.
pub const MAX_SWAP_SETS: usize = 32;
/// Most variants per swap set.
pub const MAX_SWAP_VARIANTS: usize = 32;
/// Most triggers per character.
pub const MAX_TRIGGERS: usize = 64;
/// Most characters of a parts variant.
pub const MAX_SWAP_PARTS: usize = 16;
/// Longest set or variant name, in characters.
pub const MAX_SWAP_NAME: usize = 32;
/// Longest gesture a trigger records, in seconds.
pub const MAX_TRIGGER_DURATION: f64 = 30.0;
/// Gesture length when a trigger sets none.
pub const DEFAULT_TRIGGER_DURATION: f64 = 1.0;
/// Most presses one recorded take may add.
pub const MAX_TAKE_PRESSES: usize = 1024;
/// Keys a trigger may use: one lowercase ASCII letter or digit, so a key
/// never collides with the editor's arrow, space, delete or Cmd shortcuts.
pub const TRIGGER_KEYS: &str = "abcdefghijklmnopqrstuvwxyz0123456789";

/// A character's swap sets and triggers (`characters.<id>.swaps`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SwapSets {
    pub version: u32,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub sets: BTreeMap<String, SwapSet>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub triggers: Vec<Trigger>,
}
impl Default for SwapSets {
    fn default() -> Self {
        Self {
            version: SWAPS_VERSION,
            sets: BTreeMap::new(),
            triggers: Vec::new(),
        }
    }
}

/// One group of mutually exclusive variants.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum SwapSet {
    /// Variant name → emotion (`neutral`, `happy`, `sad`, `surprised`, `angry`).
    Expression { variants: BTreeMap<String, String> },
    /// Variant name → hand prop catalog item, or `~` for an empty hand.
    Prop {
        hand: HandSide,
        variants: BTreeMap<String, Option<String>>,
    },
    /// Variant name → body pose (`stand`, `sit`, ...).
    Pose { variants: BTreeMap<String, String> },
    /// Variant name → hand shape (`fist`, `open`, `point`, `grip`,
    /// `thumbs_up`) drawn by the rig's `hands` definition.
    HandShape {
        hand: HandSide,
        variants: BTreeMap<String, String>,
    },
    /// Variant name → rig part → part variant, or `~` for the base drawing.
    Parts {
        variants: BTreeMap<String, BTreeMap<String, Option<String>>>,
    },
}
impl SwapSet {
    /// Stable kind name, as written in YAML.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Expression { .. } => "expression",
            Self::Prop { .. } => "prop",
            Self::Pose { .. } => "pose",
            Self::HandShape { .. } => "hand_shape",
            Self::Parts { .. } => "parts",
        }
    }
    /// Variant names in order.
    pub fn variant_names(&self) -> Vec<&str> {
        fn keys<V>(map: &BTreeMap<String, V>) -> Vec<&str> {
            map.keys().map(String::as_str).collect()
        }
        match self {
            Self::Expression { variants } | Self::Pose { variants } => keys(variants),
            Self::HandShape { variants, .. } => keys(variants),
            Self::Prop { variants, .. } => keys(variants),
            Self::Parts { variants } => keys(variants),
        }
    }
    /// True when this set records `swap` events (rather than an existing type).
    pub fn records_swaps(&self) -> bool {
        matches!(self, Self::HandShape { .. } | Self::Parts { .. })
    }
}

/// A key bound to a set variant (`set` + `variant`) or to a gesture
/// (`gesture`, optional `duration`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Trigger {
    pub key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gesture: Option<String>,
    /// Seconds a gesture trigger records; default 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration: Option<f64>,
}
/// What a trigger does, after validation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TriggerAction<'a> {
    Variant { set: &'a str, variant: &'a str },
    Gesture { value: &'a str, duration: f64 },
}
impl Trigger {
    /// The trigger's action, or `None` when its fields are inconsistent.
    pub fn action(&self) -> Option<TriggerAction<'_>> {
        match (&self.set, &self.variant, &self.gesture) {
            (Some(set), Some(variant), None) if self.duration.is_none() => {
                Some(TriggerAction::Variant { set, variant })
            }
            (None, None, Some(value)) => Some(TriggerAction::Gesture {
                value,
                duration: self.duration.unwrap_or(DEFAULT_TRIGGER_DURATION),
            }),
            _ => None,
        }
    }
}

/// A typed swap set, trigger or recording error. `Display` is English for
/// logs; editors present their own translation of each variant.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum SwapError {
    #[error("{actor}: swaps version {found} is not supported (expected {SWAPS_VERSION})")]
    UnsupportedVersion { actor: String, found: u32 },
    #[error("{actor}: {what} {name:?} must be 1..{MAX_SWAP_NAME} characters without control characters or surrounding spaces")]
    BadName {
        actor: String,
        what: &'static str,
        name: String,
    },
    #[error("{actor}: {what} exceeds the limit of {limit}")]
    Bound {
        actor: String,
        what: &'static str,
        limit: usize,
    },
    #[error("{actor}: swap set {set} has no variants")]
    EmptySet { actor: String, set: String },
    #[error("{actor}: swap set {set} ({kind}) needs a custom rig: {reason}")]
    NeedsRig {
        actor: String,
        set: String,
        kind: &'static str,
        reason: String,
    },
    #[error("{actor}: swap set {set}, variant {variant}: {reason}")]
    BadVariant {
        actor: String,
        set: String,
        variant: String,
        reason: String,
    },
    #[error("{actor}: swap sets {first} and {second} both control {channel}; one channel belongs to one set")]
    Conflict {
        actor: String,
        first: String,
        second: String,
        channel: String,
    },
    #[error("{actor}: trigger key {key:?} must be one lowercase letter a–z or digit 0–9")]
    BadKey { actor: String, key: String },
    #[error("{actor}: trigger key {key} is bound twice")]
    DuplicateKey { actor: String, key: String },
    #[error("trigger key {key} is bound on several characters ({}); with one selected only that character records it, otherwise all of them do", .actors.join(", "))]
    SharedKey { key: String, actors: Vec<String> },
    #[error("{actor}: trigger {key} must name either set and variant, or gesture (with an optional duration)")]
    BadTrigger { actor: String, key: String },
    #[error("{actor}: trigger {key} names unknown swap set {set}")]
    UnknownSet {
        actor: String,
        key: String,
        set: String,
    },
    #[error("{actor}: trigger {key}: swap set {set} has no variant {variant}")]
    UnknownVariant {
        actor: String,
        key: String,
        set: String,
        variant: String,
    },
    #[error("{actor}: trigger {key}: {reason}")]
    BadGesture {
        actor: String,
        key: String,
        reason: String,
    },
    #[error("{actor}: no trigger is bound to key {key}")]
    UnboundKey { actor: String, key: String },
    #[error("unknown actor {0}")]
    UnknownActor(String),
    #[error("scene {0} does not exist")]
    UnknownScene(usize),
    #[error("press at {at} s is outside the scene (0..{duration} s)")]
    OutsideScene { at: f64, duration: f64 },
    #[error("a gesture pressed at {at} s has no time left before the scene ends")]
    NoTimeLeft { at: f64 },
    #[error("a take may add at most {MAX_TAKE_PRESSES} events")]
    TakeTooLong,
    #[error("{actor}: swap event names unknown swap set {set}")]
    EventUnknownSet { actor: String, set: String },
    #[error("{actor}: swap set {set} is a {kind} set; it is recorded with {event} events, not swap events")]
    EventWrongKind {
        actor: String,
        set: String,
        kind: &'static str,
        event: &'static str,
    },
    #[error("{actor}: swap set {set} has no variant {variant}")]
    EventUnknownVariant {
        actor: String,
        set: String,
        variant: String,
    },
}
impl From<SwapError> for crate::Error {
    fn from(error: SwapError) -> Self {
        match error {
            SwapError::UnsupportedVersion { .. } | SwapError::NeedsRig { .. } => {
                crate::Error::Unsupported(error.to_string())
            }
            _ => crate::Error::Validation(error.to_string()),
        }
    }
}

fn valid_name(name: &str) -> bool {
    let count = name.chars().count();
    (1..=MAX_SWAP_NAME).contains(&count)
        && name.trim() == name
        && !name.chars().any(char::is_control)
}
/// True for a key a trigger may use; see [`TRIGGER_KEYS`].
pub fn valid_trigger_key(key: &str) -> bool {
    key.len() == 1 && TRIGGER_KEYS.contains(key)
}

/// The parts one variant of a `parts` or `hand_shape` set shows: part id and
/// part variant (`None` = base drawing). Hand shapes resolve through the
/// rig's `hands` definition.
pub fn variant_parts<'a>(
    set: &'a SwapSet,
    variant: &str,
    rig: &'a RigDefinition,
) -> Option<Vec<(&'a str, Option<&'a str>)>> {
    match set {
        SwapSet::Parts { variants } => Some(
            variants
                .get(variant)?
                .iter()
                .map(|(part, v)| (part.as_str(), v.as_deref()))
                .collect(),
        ),
        SwapSet::HandShape { hand, variants } => {
            let shape = variants.get(variant)?;
            let hands = rig.hands.as_ref()?;
            let side = match hand {
                HandSide::Left => hands.left.as_ref(),
                HandSide::Right => hands.right.as_ref(),
            }?;
            let drawn = side.shapes.get(shape)?;
            Some(vec![(side.part.as_str(), Some(drawn.as_str()))])
        }
        _ => None,
    }
}

impl SwapSets {
    /// Validate the sets and triggers of character `actor`. Does not need
    /// any scene: references are to the character's own rig and catalogs.
    pub fn validate_for(&self, actor: &str, character: &Character) -> Result<(), SwapError> {
        let actor_s = || actor.to_owned();
        if self.version != SWAPS_VERSION {
            return Err(SwapError::UnsupportedVersion {
                actor: actor_s(),
                found: self.version,
            });
        }
        if self.sets.len() > MAX_SWAP_SETS {
            return Err(SwapError::Bound {
                actor: actor_s(),
                what: "swap set count",
                limit: MAX_SWAP_SETS,
            });
        }
        if self.triggers.len() > MAX_TRIGGERS {
            return Err(SwapError::Bound {
                actor: actor_s(),
                what: "trigger count",
                limit: MAX_TRIGGERS,
            });
        }
        // Channel → the set that owns it, to report two sets fighting over one.
        let mut channels: BTreeMap<String, &str> = BTreeMap::new();
        for (name, set) in &self.sets {
            if !valid_name(name) {
                return Err(SwapError::BadName {
                    actor: actor_s(),
                    what: "swap set",
                    name: name.clone(),
                });
            }
            let names = set.variant_names();
            if names.is_empty() {
                return Err(SwapError::EmptySet {
                    actor: actor_s(),
                    set: name.clone(),
                });
            }
            if names.len() > MAX_SWAP_VARIANTS {
                return Err(SwapError::Bound {
                    actor: actor_s(),
                    what: "variants of one swap set",
                    limit: MAX_SWAP_VARIANTS,
                });
            }
            if let Some(bad) = names.iter().find(|n| !valid_name(n)) {
                return Err(SwapError::BadName {
                    actor: actor_s(),
                    what: "variant",
                    name: (*bad).to_owned(),
                });
            }
            for channel in self.check_set(actor, character, name, set)? {
                if let Some(first) = channels.insert(channel.clone(), name) {
                    return Err(SwapError::Conflict {
                        actor: actor_s(),
                        first: first.to_owned(),
                        second: name.clone(),
                        channel,
                    });
                }
            }
        }
        let mut keys = std::collections::BTreeSet::new();
        for trigger in &self.triggers {
            let key = || trigger.key.clone();
            if !valid_trigger_key(&trigger.key) {
                return Err(SwapError::BadKey {
                    actor: actor_s(),
                    key: key(),
                });
            }
            if !keys.insert(trigger.key.as_str()) {
                return Err(SwapError::DuplicateKey {
                    actor: actor_s(),
                    key: key(),
                });
            }
            match trigger.action() {
                None => {
                    return Err(SwapError::BadTrigger {
                        actor: actor_s(),
                        key: key(),
                    })
                }
                Some(TriggerAction::Variant { set, variant }) => {
                    let found = self.sets.get(set).ok_or_else(|| SwapError::UnknownSet {
                        actor: actor_s(),
                        key: key(),
                        set: set.into(),
                    })?;
                    if !found.variant_names().contains(&variant) {
                        return Err(SwapError::UnknownVariant {
                            actor: actor_s(),
                            key: key(),
                            set: set.into(),
                            variant: variant.into(),
                        });
                    }
                }
                Some(TriggerAction::Gesture { value, duration }) => {
                    check_gesture(character, value, duration).map_err(|reason| {
                        SwapError::BadGesture {
                            actor: actor_s(),
                            key: key(),
                            reason,
                        }
                    })?;
                }
            }
        }
        Ok(())
    }

    /// Check one set against the character and return the channels it controls.
    fn check_set(
        &self,
        actor: &str,
        character: &Character,
        name: &str,
        set: &SwapSet,
    ) -> Result<Vec<String>, SwapError> {
        let bad = |variant: &str, reason: String| SwapError::BadVariant {
            actor: actor.into(),
            set: name.into(),
            variant: variant.into(),
            reason,
        };
        let needs_rig = |reason: &str| SwapError::NeedsRig {
            actor: actor.into(),
            set: name.into(),
            kind: set.kind(),
            reason: reason.into(),
        };
        match set {
            SwapSet::Expression { variants } => {
                for (variant, emotion) in variants {
                    crate::validate_emotion(emotion).map_err(|e| bad(variant, e.to_string()))?;
                }
                Ok(vec!["expression".into()])
            }
            SwapSet::Pose { variants } => {
                let legs = character.rig.as_ref().is_some_and(|rig| {
                    ["root", "thigh_l", "shin_l", "thigh_r", "shin_r"]
                        .iter()
                        .all(|joint| rig.joints.iter().any(|j| j.id == *joint))
                });
                if !legs {
                    return Err(needs_rig(
                        "body poses need root, thigh_l, shin_l, thigh_r and shin_r joints",
                    ));
                }
                for (variant, pose) in variants {
                    if !crate::POSES.contains(&pose.as_str()) {
                        return Err(bad(
                            variant,
                            format!(
                                "pose {pose}: supported poses are {}",
                                crate::POSES.join(", ")
                            ),
                        ));
                    }
                }
                Ok(vec!["pose".into()])
            }
            SwapSet::Prop { hand, variants } => {
                if character.rig.is_none() {
                    return Err(needs_rig("hand props need hand_l / hand_r joints"));
                }
                for (variant, item) in variants {
                    crate::holds::validate_hold(actor, character, *hand, item.as_deref())
                        .map_err(|e| bad(variant, e.to_string()))?;
                }
                Ok(vec![format!("hold:{}", hand.joint())])
            }
            SwapSet::HandShape { hand, variants } => {
                let rig = character
                    .rig
                    .as_ref()
                    .ok_or_else(|| needs_rig("hand shapes are drawn variants of rig hand parts"))?;
                let side = rig.hands.as_ref().and_then(|h| match hand {
                    HandSide::Left => h.left.as_ref(),
                    HandSide::Right => h.right.as_ref(),
                });
                let Some(side) = side else {
                    return Err(needs_rig(&format!(
                        "the rig's hands definition draws no shapes for the {} hand",
                        hand.joint()
                    )));
                };
                for (variant, shape) in variants {
                    if HandShape::parse(shape).is_none() {
                        return Err(bad(
                            variant,
                            format!(
                                "hand shape {shape}: supported shapes are {}",
                                motion_rig::HAND_SHAPE_NAMES.join(", ")
                            ),
                        ));
                    }
                    if !side.shapes.contains_key(shape) {
                        return Err(bad(
                            variant,
                            format!("the rig draws no {shape} shape for part {}", side.part),
                        ));
                    }
                }
                Ok(vec![format!("part:{}", side.part)])
            }
            SwapSet::Parts { variants } => {
                let rig = character
                    .rig
                    .as_ref()
                    .ok_or_else(|| needs_rig("part swaps choose variants of rig parts"))?;
                let mut parts = std::collections::BTreeSet::new();
                for (variant, picks) in variants {
                    if picks.is_empty() {
                        return Err(bad(variant, "names no parts".into()));
                    }
                    if picks.len() > MAX_SWAP_PARTS {
                        return Err(SwapError::Bound {
                            actor: actor.into(),
                            what: "parts of one variant",
                            limit: MAX_SWAP_PARTS,
                        });
                    }
                    for (part, drawn) in picks {
                        let definition =
                            rig.parts.iter().find(|p| p.id == *part).ok_or_else(|| {
                                bad(variant, format!("the rig has no part {part}"))
                            })?;
                        if let Some(drawn) = drawn {
                            if !definition.variants.contains_key(drawn) {
                                return Err(bad(
                                    variant,
                                    format!("part {part} has no variant {drawn}"),
                                ));
                            }
                        }
                        parts.insert(part.as_str());
                    }
                }
                Ok(parts.into_iter().map(|p| format!("part:{p}")).collect())
            }
        }
    }

    /// The trigger bound to `key`, if any.
    pub fn trigger(&self, key: &str) -> Option<&Trigger> {
        self.triggers.iter().find(|t| t.key == key)
    }
}

/// A gesture trigger may name any gesture the screenplay accepts (the named
/// library's gestures included); walking and running need a destination
/// and body poses belong to a pose set.
fn check_gesture(character: &Character, value: &str, duration: f64) -> Result<(), String> {
    if !duration.is_finite() || duration <= 0.0 || duration > MAX_TRIGGER_DURATION {
        return Err(format!(
            "gesture duration must be above 0 and at most {MAX_TRIGGER_DURATION} s"
        ));
    }
    let Some(gesture) = motion_animation::Gesture::parse(value) else {
        if let Some(motion) = crate::named_motion(value) {
            return Err(format!(
                "library motion {} ({}) is not a gesture: {}",
                motion.id,
                motion.label,
                match motion.kind {
                    crate::MotionKind::Gait(_) => "a gait needs a destination; add a move event",
                    _ => "body poses are recorded with a pose swap set",
                }
            ));
        }
        return Err(format!(
            "gesture {value}: supported gestures are {}",
            motion_animation::GESTURES.join(", ")
        ));
    };
    if let Some(rig) = &character.rig {
        let joint = gesture_joint(gesture);
        if !rig.joints.iter().any(|j| j.id == joint) {
            return Err(format!("gesture {value} needs a rig joint named {joint}"));
        }
    }
    Ok(())
}

/// Validate a `swap` event against its actor's sets.
pub(crate) fn validate_swap_event(
    actor: &str,
    character: &Character,
    set: &str,
    variant: &str,
) -> Result<(), SwapError> {
    let found = character
        .swaps
        .as_ref()
        .and_then(|s| s.sets.get(set))
        .ok_or_else(|| SwapError::EventUnknownSet {
            actor: actor.into(),
            set: set.into(),
        })?;
    if !found.records_swaps() {
        return Err(SwapError::EventWrongKind {
            actor: actor.into(),
            set: set.into(),
            kind: found.kind(),
            event: match found {
                SwapSet::Expression { .. } => "emotion",
                SwapSet::Prop { .. } => "hold",
                _ => "pose",
            },
        });
    }
    if !found.variant_names().contains(&variant) {
        return Err(SwapError::EventUnknownVariant {
            actor: actor.into(),
            set: set.into(),
            variant: variant.into(),
        });
    }
    Ok(())
}

/// One key press during a take, at scene-local seconds on the playback clock.
#[derive(Debug, Clone, PartialEq)]
pub struct TriggerPress {
    pub actor: String,
    pub key: String,
    pub at: f64,
}

/// Snap a press at scene seconds `at` to the start of the frame on screen at
/// that moment, on the shared 24 kHz sample clock: the press's sample is
/// `round(at * 24000)`, the frame showing it is the last `f` with
/// `floor(f * 24000 / fps) <= sample`, and the result is that frame's first
/// sample in seconds, which is exactly the time preview and export evaluate
/// frame `f` at (`motion_audio::clock::frame_to_seconds`). The frame always
/// starts before `duration` because the press does.
pub fn snap_to_frame(at: f64, fps: u32, duration: f64) -> Result<f64, SwapError> {
    const RATE: u128 = crate::event_log::EVENT_LOG_SAMPLE_RATE as u128;
    if !at.is_finite() || at < 0.0 || at >= duration || fps == 0 || at > 86_400.0 {
        return Err(SwapError::OutsideScene { at, duration });
    }
    let sample = (at * RATE as f64).round() as u128;
    let fps = u128::from(fps);
    let mut frame = ((sample + 1) * fps - 1) / RATE;
    // Rounding to a sample may reach the scene end itself; stay inside.
    while frame > 0 && (frame * RATE / fps) as f64 / RATE as f64 >= duration {
        frame -= 1;
    }
    Ok((frame * RATE / fps) as f64 / RATE as f64)
}

/// The event a press of `key` by `actor` at scene seconds `at` records:
/// frame-snapped and validated against the character's triggers. Gestures
/// are shortened to end with the scene.
pub fn trigger_event(
    script: &Script,
    scene_index: usize,
    actor: &str,
    key: &str,
    at: f64,
) -> Result<Event, SwapError> {
    let scene = script
        .scenes
        .get(scene_index)
        .ok_or(SwapError::UnknownScene(scene_index))?;
    let character = script
        .characters
        .get(actor)
        .ok_or_else(|| SwapError::UnknownActor(actor.into()))?;
    let unbound = || SwapError::UnboundKey {
        actor: actor.into(),
        key: key.into(),
    };
    let swaps = character.swaps.as_ref().ok_or_else(unbound)?;
    let trigger = swaps.trigger(key).ok_or_else(unbound)?;
    let at = snap_to_frame(at, script.project.fps, scene.duration)?;
    let actor_s = actor.to_owned();
    match trigger.action().ok_or_else(|| SwapError::BadTrigger {
        actor: actor.into(),
        key: key.into(),
    })? {
        TriggerAction::Gesture { value, duration } => {
            let left = scene.duration - at;
            if left <= crate::TIME_EPSILON {
                return Err(SwapError::NoTimeLeft { at });
            }
            Ok(Event::Gesture {
                at,
                actor: actor_s,
                value: value.into(),
                duration: duration.min(left),
                principles: None,
            })
        }
        TriggerAction::Variant { set, variant } => {
            let found = swaps.sets.get(set).ok_or_else(|| SwapError::UnknownSet {
                actor: actor.into(),
                key: key.into(),
                set: set.into(),
            })?;
            let missing = || SwapError::UnknownVariant {
                actor: actor.into(),
                key: key.into(),
                set: set.into(),
                variant: variant.into(),
            };
            Ok(match found {
                SwapSet::Expression { variants } => Event::Emotion {
                    at,
                    actor: actor_s,
                    value: variants.get(variant).ok_or_else(missing)?.clone(),
                    intensity: None,
                },
                SwapSet::Pose { variants } => Event::Pose {
                    at,
                    actor: actor_s,
                    value: variants.get(variant).ok_or_else(missing)?.clone(),
                },
                SwapSet::Prop { hand, variants } => Event::Hold {
                    at,
                    actor: actor_s,
                    hand: *hand,
                    item: variants.get(variant).ok_or_else(missing)?.clone(),
                },
                SwapSet::HandShape { .. } | SwapSet::Parts { .. } => {
                    if !found.variant_names().contains(&variant) {
                        return Err(missing());
                    }
                    Event::Swap {
                        at,
                        actor: actor_s,
                        set: set.into(),
                        variant: variant.into(),
                    }
                }
            })
        }
    }
}

/// The events a take records, in press order. A later press of a key that
/// controls the same channel on the same frame replaces the earlier one.
pub fn take_events(
    script: &Script,
    scene_index: usize,
    presses: &[TriggerPress],
) -> Result<Vec<Event>, SwapError> {
    if presses.len() > MAX_TAKE_PRESSES {
        return Err(SwapError::TakeTooLong);
    }
    let mut events: Vec<(Option<String>, Event)> = Vec::with_capacity(presses.len());
    for press in presses {
        let event = trigger_event(script, scene_index, &press.actor, &press.key, press.at)?;
        let channel = script
            .characters
            .get(&press.actor)
            .and_then(|c| c.swaps.as_ref())
            .and_then(|s| s.trigger(&press.key))
            .and_then(Trigger::action)
            .and_then(|action| match action {
                TriggerAction::Variant { set, .. } => Some(format!("{}:{set}", press.actor)),
                TriggerAction::Gesture { .. } => None,
            });
        let at = event.actor_time().0;
        if let Some(channel) = &channel {
            events.retain(|(c, e)| !(c.as_ref() == Some(channel) && e.actor_time().0 == at));
        }
        events.push((channel, event));
    }
    Ok(events.into_iter().map(|(_, e)| e).collect())
}

/// What recording a take changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TakeReport {
    /// Events the take added.
    pub added: usize,
    /// Earlier recorded events the take replaced; see [`superseded_events`].
    pub replaced: usize,
}

/// The actor and channel an event controls, for take replacement: the event
/// types a trigger can record. Two expression sets (or two prop sets for one
/// hand, or two pose sets) cannot coexist, so the event type names the channel.
fn event_channel(event: &Event) -> Option<(&str, String)> {
    Some(match event {
        Event::Emotion { actor, .. } => (actor, "expression".into()),
        Event::Pose { actor, .. } => (actor, "pose".into()),
        Event::Hold { actor, hand, .. } => (actor, format!("hold:{hand:?}")),
        Event::Swap { actor, set, .. } => (actor, format!("swap:{set}")),
        Event::Gesture { actor, .. } => (actor, "gesture".into()),
        _ => return None,
    })
}

/// True when some trigger of the event's actor records exactly this event
/// (same type, value and frame-start time; a gesture also the same length).
fn is_trigger_recording(script: &Script, scene_index: usize, event: &Event) -> bool {
    let (at, actor) = event.actor_time();
    let Some(swaps) = script.characters.get(actor).and_then(|c| c.swaps.as_ref()) else {
        return false;
    };
    swaps
        .triggers
        .iter()
        .any(|t| trigger_event(script, scene_index, actor, &t.key, at).as_ref() == Ok(event))
}

/// Indices into `script.scenes[scene_index].events` that a take recording
/// `new_events` replaces. For every (actor, channel) the take touches, the
/// span is first to last new event time of that channel, ends included. An
/// existing event in a span goes only if a trigger of its actor would record
/// exactly that event, so events authored by hand (other values, times off the
/// frame grid, other event types) stay. Hand-authored events that are
/// identical to a trigger's recording cannot be told apart and are replaced.
pub fn superseded_events(script: &Script, scene_index: usize, new_events: &[Event]) -> Vec<usize> {
    let Some(scene) = script.scenes.get(scene_index) else {
        return Vec::new();
    };
    let mut spans: BTreeMap<(String, String), (f64, f64)> = BTreeMap::new();
    for event in new_events {
        if let Some((actor, channel)) = event_channel(event) {
            let at = event.actor_time().0;
            let span = spans.entry((actor.to_owned(), channel)).or_insert((at, at));
            span.0 = span.0.min(at);
            span.1 = span.1.max(at);
        }
    }
    scene
        .events
        .iter()
        .enumerate()
        .filter(|(_, event)| {
            let Some((actor, channel)) = event_channel(event) else {
                return false;
            };
            let at = event.actor_time().0;
            spans
                .get(&(actor.to_owned(), channel))
                .is_some_and(|(lo, hi)| at >= *lo && at <= *hi)
                && is_trigger_recording(script, scene_index, event)
        })
        .map(|(index, _)| index)
        .collect()
}

/// Append a recorded take to scene `scene_index` of `source` as one edit.
/// Returns the validated, normalized YAML and the number of events added.
/// Like [`record_take_report`], the take replaces earlier recorded events it
/// covers.
pub fn record_take(
    source: &str,
    scene_index: usize,
    presses: &[TriggerPress],
) -> Result<(String, usize), crate::Error> {
    let (source, report) = record_take_report(source, scene_index, presses)?;
    Ok((source, report.added))
}

/// Record a take as one edit: the take's events replace the earlier recorded
/// events of the same actor and channel inside the take's time span (see
/// [`superseded_events`]) and are appended to the scene. Replacement and
/// addition are one source edit, so one undo restores both.
pub fn record_take_report(
    source: &str,
    scene_index: usize,
    presses: &[TriggerPress],
) -> Result<(String, TakeReport), crate::Error> {
    let script = crate::parse(source)?;
    let events = take_events(&script, scene_index, presses)?;
    let old = superseded_events(&script, scene_index, &events);
    let report = TakeReport {
        added: events.len(),
        replaced: old.len(),
    };
    let source = crate::edit_source(source, |candidate| {
        let scene = candidate
            .scenes
            .get_mut(scene_index)
            .ok_or(crate::Error::from(SwapError::UnknownScene(scene_index)))?;
        let mut index = 0;
        scene.events.retain(|_| {
            index += 1;
            !old.contains(&(index - 1))
        });
        scene.events.extend(events);
        Ok(())
    })?;
    Ok((source, report))
}

/// Characters a press of `key` records for. A key bound on several characters
/// records only for `selected` when that character binds it; with no selection
/// (or a selection that does not bind the key) every binding records.
pub fn press_actors<'a>(script: &'a Script, key: &str, selected: Option<&str>) -> Vec<&'a str> {
    let bound: Vec<&str> = script
        .characters
        .iter()
        .filter(|(_, c)| c.swaps.as_ref().is_some_and(|s| s.trigger(key).is_some()))
        .map(|(id, _)| id.as_str())
        .collect();
    match selected.and_then(|sel| bound.iter().find(|a| **a == sel)) {
        Some(only) if bound.len() > 1 => vec![*only],
        _ => bound,
    }
}

/// One non-blocking [`SwapError::SharedKey`] for every key bound on more than
/// one character, in key order. Shared keys stay valid (a group gesture is a
/// legitimate use); editors show these as warnings.
pub fn shared_keys(script: &Script) -> Vec<SwapError> {
    let mut by_key: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for (id, character) in &script.characters {
        for trigger in character.swaps.iter().flat_map(|s| &s.triggers) {
            by_key.entry(&trigger.key).or_default().push(id.clone());
        }
    }
    by_key
        .into_iter()
        .filter(|(_, actors)| actors.len() > 1)
        .map(|(key, actors)| SwapError::SharedKey {
            key: key.to_owned(),
            actors,
        })
        .collect()
}

/// Replace character `actor`'s swap sets and triggers (`None` removes them)
/// after validating the whole screenplay.
pub fn apply_swaps(
    source: &str,
    actor: &str,
    swaps: Option<SwapSets>,
) -> Result<String, crate::Error> {
    crate::edit_source(source, |candidate| {
        let character = candidate
            .characters
            .get_mut(actor)
            .ok_or_else(|| crate::Error::from(SwapError::UnknownActor(actor.into())))?;
        character.swaps = swaps;
        Ok(())
    })
}

/// At scene time `time`, the variant each swap set of `actor` shows:
/// the latest `swap` event of that set at or before `time` (ties: the later
/// authored event). `events` must be sorted by time with a stable sort.
pub fn active_swaps<'a>(
    events: impl IntoIterator<Item = &'a Event>,
    actor: &str,
    time: f64,
) -> BTreeMap<&'a str, &'a str> {
    let mut active = BTreeMap::new();
    for event in events {
        if let Event::Swap {
            at,
            actor: a,
            set,
            variant,
        } = event
        {
            if a == actor && *at <= time {
                active.insert(set.as_str(), variant.as_str());
            }
        }
    }
    active
}
