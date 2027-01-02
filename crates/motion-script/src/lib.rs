//! Strict MotionScript scene and dialogue schema.
mod acting;
mod audio_mix;
pub mod auto_direction;
mod camera_lock;
mod camera_presets;
mod cast_continuity;
pub mod compiler;
mod continuity;
pub mod controlled_language;
#[cfg(test)]
mod controlled_language_tests;
pub mod dialogue;
pub mod event_log;
mod foot_lock;
pub mod format;
mod holds;
mod ik_tracks;
pub mod intent;
mod listener;
mod motion_catalog;
mod principles;
mod prop_cues;
mod rules;
mod screens;
mod shot_list;
mod shots;
mod staging;
pub mod story;
#[cfg(test)]
mod story_tests;
mod subtitle_edits;
pub mod swaps;
pub mod timing;
pub mod version_diff;
pub use acting::{
    character_acting, validate_intensity, ActingProfile, ActingSpec, ACTING_PRESETS,
    DEFAULT_INTENSITY,
};
pub use audio_mix::{
    apply_audio_mix, AudioMix, AudioTrack, Ducking, TrackSettings, MAX_DUCK_RAMP_SECONDS,
};
pub use camera_lock::{keep_locked_cameras, set_camera_lock, LockedCameraError};
pub use camera_presets::{apply_camera_preset, camera_preset_keys, CameraPreset};
pub use cast_continuity::{
    allow_cast_difference, compare_cast, keep_cast_exceptions, withdraw_cast_exception, CastAspect,
    CastDifference,
};
pub use continuity::{
    check_continuity, ContinuityCheck, ContinuityNote, ContinuityRules, ContinuitySeverity,
    AXIS_NEUTRAL_TOLERANCE, CUT_ON_ACTION_WINDOW, JUMP_CUT_MAX_SHIFT, JUMP_CUT_MAX_ZOOM_RATIO,
};
pub use event_log::{EventLog, EventLogError, EventSource, ExternalEvent, LoggedEvent};
pub use foot_lock::{set_foot_lock, FOOT_LOCK_GAITS, FOOT_LOCK_JOINTS};
pub use holds::{held_rig, HeldProp, HoldsError};
pub use ik_tracks::{
    ik_chain, ik_support, move_ik_key, remove_ik_key, remove_ik_track, set_ik_flip_bend,
    set_ik_key, set_ik_key_shape, IkKey, IkSample, IkSupport, IkTrack, IK_EFFECTORS,
    MAX_IK_COORDINATE, MAX_IK_KEYS,
};
pub use motion_animation::{ClipWeights, HUMANOID_BONES};
pub use motion_catalog::{
    check_named_motion, named_motion, MotionKind, NamedMotion, NAMED_MOTIONS,
};
pub use motion_lipsync::finnish_text::spoken_form as finnish_spoken_form;
pub use motion_lipsync::respell::{respell, respelling, valid_spoken, valid_word, SAY_PREFIX};
pub use principles::{
    anticipation_fits, character_principles, gesture_principles, timed_gesture_principles,
    PrinciplesSpec,
};
pub use prop_cues::{
    HandOff, PropAction, PropAnchor, PropCue, PropCueError, ResolvedPropCue, SetDown,
    MAX_PROP_ACTIONS, MAX_PROP_ANCHORS, MAX_PROP_ANCHOR_COORD, MAX_PROP_CUES,
};
pub use rules::{
    Anchor, FiringSource, Origin, Provenance, ReasonCode, Rule, RuleCameraPreset, RuleCondition,
    RuleEffect, RuleError, RuleExpansion, RuleFiring, RuleTrigger, Rules, Status, Suppression,
    MAX_RULES, MAX_RULE_NAME, MAX_RULE_OUTPUTS, MAX_RULE_OUTPUTS_PER_SCENE,
};
pub use screens::{
    video_frame_asset, ScreenCue, ScreenSource, MAX_SCREEN_CUES, MAX_SCREEN_FPS,
    MAX_SCREEN_SEQUENCE_FRAMES, MAX_SCREEN_SPEED, MAX_SCREEN_TAPS, MAX_SCREEN_VIDEO_SECONDS,
    SCREEN_VIDEO_EXTENSIONS,
};
use serde::{Deserialize, Serialize};
pub use shot_list::{
    shot_list, ShotAction, ShotDialogue, ShotInfo, ShotSize, MAX_LISTED_SHOTS, SHOT_DIGEST_PREFIX,
};
pub use shots::{
    expand_shots, CutRules, PlannedKind, PlannedShot, ReactionShot, ShotError, ShotExpansion,
    ShotLine, ShotList, ShotPreset, ShotSpec, ShoulderSide, MAX_HOLD, MAX_LEAD_IN,
    MAX_LINE_SECONDS, MAX_SHOTS, MAX_SHOT_EVENTS, MAX_SHOT_SECONDS, MAX_TAIL,
    OVER_THE_SHOULDER_SHIFT,
};
pub use staging::{
    check_staging, StagedAction, StagingCheck, StagingNote, GROUNDED_ARC_LIFT, STAGGER_HINT_FRAMES,
};
use std::collections::BTreeMap;
pub use subtitle_edits::{
    apply_subtitle_edits, caption_lines, caption_words, SceneSubtitles, MAX_SPEAKER_NAME_CHARS,
    MAX_SUBTITLE_BYTES, MAX_SUBTITLE_EDITS, MAX_SUBTITLE_LINES,
};
pub use swaps::{
    apply_swaps, press_actors, record_take, record_take_report, shared_keys, superseded_events,
    take_events, trigger_event, SwapError, SwapSet, SwapSets, TakeReport, Trigger, TriggerAction,
    TriggerPress, SWAPS_VERSION,
};
pub use timing::{ActorEasing, ResolvedTiming, Timing, EASINGS};
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VoiceConfig {
    pub provider: String,
    pub preset: String,
    pub language: String,
    pub speed: f32,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Character {
    #[serde(default)]
    pub default_pose: Option<String>,
    pub asset: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rig: Option<motion_rig::RigDefinition>,
    pub voice: Option<VoiceConfig>,
    /// Shorthand for a hand-held catalog prop, attached to `rig` when the
    /// script is evaluated (`holds: {item: puhelin, hand: right}`); see
    /// `Character::resolved_rig`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub holds: Option<HeldProp>,
    /// Exposure and blocking for this character; overrides the scene's.
    #[serde(default, skip_serializing_if = "Timing::is_unset")]
    pub timing: Timing,
    /// Animation principles for the rig layer (`principles: cartoon`); see
    /// `principles.rs`. Requires a custom rig.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub principles: Option<PrinciplesSpec>,
    /// Acting profile (`acting: proud`): posture, gesture energy, emotional
    /// expressiveness and tempo; see `acting.rs`. Requires a custom rig.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub acting: Option<ActingSpec>,
    /// Swap sets (mutually exclusive variants) and trigger keys; see `swaps`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub swaps: Option<SwapSets>,
}
/// A point on the canvas in pixels, such as a Bézier control point.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PathPoint {
    pub x: f64,
    pub y: f64,
}

/// Largest arc bulge of a move, as a fraction of its straight distance.
pub const MAX_MOVE_ARC: f64 = motion_animation::MAX_ARC;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Event {
    Move {
        at: f64,
        actor: String,
        x: f64,
        y: f64,
        duration: f64,
        /// `walk` (default), `jog`, `run` or another of
        /// `motion_animation::GAITS`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        gait: Option<String>,
        /// Speed profile: `linear` (default), `in`, `out` or `in_out`; see
        /// `motion_animation::MOVE_EASES`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ease: Option<String>,
        /// Step-rate factor, 0.25–4: a move authored slower or faster than the
        /// gait's natural speed steps proportionally slower or faster, so the
        /// feet keep pace with the ground. Default 1.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pace: Option<f64>,
        /// Travel along a circular arc instead of a straight line: the bulge
        /// (sagitta) as a fraction of the straight distance, -0.5–0.5.
        /// Positive bulges up on screen (right for a vertical move); 0.5 is a
        /// half circle. Exclusive with `bezier`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        arc: Option<f64>,
        /// Travel along a Bézier curve: one control point (quadratic) or two
        /// (cubic), in canvas pixels. Exclusive with `arc`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bezier: Option<Vec<PathPoint>>,
    },
    Emotion {
        at: f64,
        actor: String,
        value: String,
        /// How strongly the emotion shows, 0–1 (default 1, the full
        /// expression). Below 0.3 only the body shows it, not the face.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        intensity: Option<f64>,
    },
    Gesture {
        at: f64,
        actor: String,
        value: String,
        duration: f64,
        /// Principles for this gesture only, over the character's.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        principles: Option<PrinciplesSpec>,
    },
    Speak {
        at: f64,
        actor: String,
        text: String,
        emotion: Option<String>,
        audio: Option<String>,
        /// Intensity of `emotion`, 0–1 (default 1); see `Event::Emotion`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        intensity: Option<f64>,
    },
    /// Turn the character to face the viewer (`front`), away (`back`), or in
    /// profile toward screen `left` or `right`. Holds until the next face event.
    Face {
        at: f64,
        actor: String,
        value: String,
    },
    /// From `at`, the `hand` holds `item` from the stick-studio hand prop
    /// catalog, or nothing when `item` is omitted (the prop is put down).
    /// Holds until the next hold event for that hand. Needs a custom rig.
    Hold {
        at: f64,
        actor: String,
        hand: motion_rig::HandSide,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        item: Option<String>,
    },
    /// Body pose that lasts until the next pose event: `stand`, `sit`,
    /// `crouch`, `kneel` or `lie`.
    Pose {
        at: f64,
        actor: String,
        value: String,
    },
    /// From `at`, the character's swap set `set` shows `variant` (a `parts`
    /// or `hand_shape` set of `characters.<actor>.swaps`), until the next
    /// swap of that set. Usually recorded with trigger keys.
    Swap {
        at: f64,
        actor: String,
        set: String,
        variant: String,
    },
}
/// MotionScript facing names, in the order editors should present them.
/// Camera angles: `front` (the set as drawn), `reverse` (the opposite side:
/// actors swap sides and turn around, the set shows its reverse drawing), and
/// `high` / `low` (looking down or up, which need art drawn for that angle).
pub const CAMERA_ANGLES: [&str; 4] = ["front", "reverse", "high", "low"];
pub const FACINGS: [&str; 6] = [
    "front",
    "three_quarter_left",
    "three_quarter_right",
    "left",
    "right",
    "back",
];
/// MotionScript body poses.
pub const POSES: [&str; motion_animation::BODY_POSES.len()] = motion_animation::BODY_POSES;
/// Scene-local composition; camera coordinates are offsets from the canvas center.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Composition {
    #[serde(default)]
    pub transition: Transition,
    pub background_color: String,
    pub background_keys: Vec<BackgroundKey>,
    pub camera: Vec<CameraKey>,
    /// The scene's camera is locked: shot buttons, camera edits, rule cameras
    /// and a new story build keep `camera` as it is (see `camera_lock`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub camera_lock: bool,
    pub layers: BTreeMap<String, Layer>,
    /// Draw actors on the same `layers.z` by depth: the one standing lower
    /// on screen (nearer the camera) is painted in front. Off by default, so
    /// equal z keeps the character-id order.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub depth_sort: bool,
    pub actor_tracks: BTreeMap<String, Vec<ActorKey>>,
    pub clip_weights: BTreeMap<String, ClipWeights>,
    pub clip_weight_tracks: BTreeMap<String, Vec<ClipWeightKeyframe>>,
    pub clip_instances: Vec<ClipInstance>,
    pub bone_tracks: BTreeMap<String, BTreeMap<String, Vec<ActorKey>>>,
    /// Custom-rig joint offsets by actor, then joint id. Added to the rest pose:
    /// translation and rotation add, scale multiplies.
    pub joint_tracks: BTreeMap<String, BTreeMap<String, Vec<ActorKey>>>,
    /// Where a custom-rig actor with `eyes` looks over scene time.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub gaze_tracks: BTreeMap<String, Vec<GazeKey>>,
    pub fade_in: f64,
    pub fade_out: f64,
    /// Non-speech audio placed on the scene's shared 24 kHz sample clock.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub audio_cues: Vec<AudioCue>,
    /// Mixer settings for the dialogue, effects and music tracks.
    #[serde(skip_serializing_if = "AudioMix::is_default")]
    pub audio_mix: AudioMix,
    /// What actors' rig screen slots show over scene time.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub screens: Vec<ScreenCue>,
    /// Exposure (`on: 2`) and blocking (`interpolation: stepped`) for the
    /// scene's characters; see `timing`.
    #[serde(skip_serializing_if = "Timing::is_unset")]
    pub timing: Timing,
    /// Named scene points props can be set down on (see `prop_cues`).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub anchors: BTreeMap<String, PropAnchor>,
    /// Timed hand-offs, set-downs and state changes of held props.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub props: Vec<PropCue>,
    /// Actors whose `walk` and `stroll` moves plant each foot on the floor
    /// instead of sliding it (see `foot_lock`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub foot_lock: Vec<String>,
    /// Keyed hand and foot targets by actor, then effector (`hand_l`, `hand_r`,
    /// `foot_l`, `foot_r`), reached with two-bone IK (see `ik_tracks`).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub ik_tracks: BTreeMap<String, BTreeMap<String, IkTrack>>,
    /// Hand-edited caption line breaks and sound captions (see `subtitle_edits`).
    #[serde(skip_serializing_if = "SceneSubtitles::is_empty")]
    pub subtitles: SceneSubtitles,
}
/// Maximum gaze keys per actor and scene.
pub const MAX_GAZE_KEYS: usize = 256;
/// One gaze target: either a screen point (`x` and `y`, scene pixels) or another
/// actor (`target`). Between keys the look direction blends linearly.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GazeKey {
    pub at: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
}
/// Maximum cues per scene; bounds mixer work and decoded memory.
pub const MAX_AUDIO_CUES: usize = 64;
/// Linear gain ceiling for a cue (about +12 dB).
pub const MAX_AUDIO_CUE_GAIN: f64 = 4.0;
/// A sound effect or sting from a project-relative 24 kHz mono PCM16 WAV asset.
/// Times are scene seconds, rounded to the nearest sample like dialogue.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AudioCue {
    pub id: String,
    pub asset: String,
    pub at: f64,
    #[serde(default = "full_clip_instance_weight")]
    pub gain: f64,
    /// Source seconds skipped before playback.
    #[serde(default)]
    pub trim_start: f64,
    /// Playback length; omitted plays the remaining source, truncated at scene end.
    #[serde(default)]
    pub duration: Option<f64>,
    /// Mixer track; omitted is the effects track.
    #[serde(default, skip_serializing_if = "AudioTrack::is_effects")]
    pub track: AudioTrack,
    /// `-1` is left, `0` centre, `1` right.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub pan: f64,
    /// Linear fade from silence, in seconds from the cue start.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub fade_in: f64,
    /// Linear fade to silence, in seconds before the cue's played end.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub fade_out: f64,
}
fn is_zero(value: &f64) -> bool {
    *value == 0.0
}
impl AudioCue {
    fn validate(&self, scene: &str, scene_duration: f64) -> Result<(), Error> {
        let fail = |m: &str| Error::Validation(format!("{scene}: audio cue {}: {m}", self.id));
        if !valid_clip_name(&self.id) {
            return Err(fail("id must be 1..64 letters, digits, '_' or '-'"));
        }
        let path = std::path::Path::new(&self.asset);
        if self.asset.trim().is_empty()
            || self.asset.len() > 512
            || self.asset.contains(['\\', '\0'])
            || !path
                .components()
                .all(|c| matches!(c, std::path::Component::Normal(_)))
        {
            return Err(fail(
                "invalid asset reference: use a project-relative path without '..'",
            ));
        }
        if !self.asset.to_ascii_lowercase().ends_with(".wav") {
            return Err(Error::Unsupported(format!(
                "{scene}: audio cue {}: only 24 kHz mono PCM16 .wav assets are supported",
                self.id
            )));
        }
        if !self.at.is_finite() || self.at < 0.0 || self.at >= scene_duration {
            return Err(fail("at must be finite and within the scene"));
        }
        if !self.gain.is_finite() || !(0.0..=MAX_AUDIO_CUE_GAIN).contains(&self.gain) {
            return Err(fail("gain must be finite within 0..4"));
        }
        if !self.trim_start.is_finite() || self.trim_start < 0.0 {
            return Err(fail("trim_start must be finite and non-negative"));
        }
        if let Some(d) = self.duration {
            if !d.is_finite() || d <= 0.0 || self.at + d > scene_duration {
                return Err(fail("duration must be positive and end within the scene"));
            }
        }
        if !(-1.0..=1.0).contains(&self.pan) {
            return Err(fail("pan must be finite within -1..1"));
        }
        let longest = self.duration.unwrap_or(scene_duration - self.at);
        for fade in [self.fade_in, self.fade_out] {
            if !(0.0..=longest).contains(&fade) {
                return Err(fail(
                    "fade_in and fade_out must be finite, non-negative and no longer than the cue",
                ));
            }
        }
        Ok(())
    }
}
impl Default for Composition {
    fn default() -> Self {
        Self {
            transition: Transition::Cut,
            background_color: "#181f2c".into(),
            background_keys: vec![],
            camera: vec![],
            camera_lock: false,
            layers: BTreeMap::new(),
            depth_sort: false,
            actor_tracks: BTreeMap::new(),
            clip_weights: BTreeMap::new(),
            clip_weight_tracks: BTreeMap::new(),
            clip_instances: Vec::new(),
            bone_tracks: BTreeMap::new(),
            joint_tracks: BTreeMap::new(),
            gaze_tracks: BTreeMap::new(),
            fade_in: 0.0,
            fade_out: 0.0,
            audio_cues: Vec::new(),
            audio_mix: AudioMix::default(),
            screens: Vec::new(),
            timing: Timing::default(),
            anchors: BTreeMap::new(),
            props: Vec::new(),
            foot_lock: Vec::new(),
            ik_tracks: BTreeMap::new(),
            subtitles: SceneSubtitles::default(),
        }
    }
}
/// How a live clip combines with the accumulated original-rig authored offset.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClipBlendMode {
    #[default]
    Override,
    Additive,
}
impl ClipBlendMode {
    fn is_override(&self) -> bool {
        *self == Self::Override
    }
}
/// Ordered scene-local layer referencing a project animation clip.
/// Mixed modes retain saved row order; additive then override can differ from
/// override then additive.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClipInstance {
    pub id: String,
    pub clip: String,
    pub actor: String,
    pub at: f64,
    pub duration: f64,
    #[serde(default = "full_clip_instance_weight")]
    pub weight: f64,
    #[serde(default, skip_serializing_if = "ClipBlendMode::is_override")]
    pub blend_mode: ClipBlendMode,
    /// Contiguous, same-actor override block evaluated at its saved stack position.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub normalized_group: Option<String>,
    #[serde(default)]
    pub fade_in: f64,
    #[serde(default)]
    pub fade_out: f64,
    #[serde(default)]
    pub weight_keys: Vec<InstanceWeightKey>,
    /// Repeat at the library clip's original speed; otherwise stretch once.
    #[serde(default)]
    pub looping: bool,
    /// Empty selects all authored joints; names do not include descendants.
    #[serde(default)]
    pub joint_mask: Vec<String>,
}
/// Instance-local scalar multiplier; outgoing easing controls the next interval.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InstanceWeightKey {
    pub time: f64,
    pub weight: f64,
    #[serde(default)]
    pub easing: ActorEasing,
}
impl ClipInstance {
    /// Sample a validated instance on the scene clock, with a half-open active
    /// interval. Keys use local seconds, endpoint clamping and outgoing easing.
    /// This allocation-free sampler assumes source validation has succeeded.
    pub fn sample_weight(&self, scene_time: f64) -> f64 {
        if !scene_time.is_finite() || scene_time < self.at || scene_time >= self.at + self.duration
        {
            return 0.0;
        }
        let local = scene_time - self.at;
        let upper = self.weight_keys.partition_point(|key| key.time <= local);
        let multiplier = if self.weight_keys.is_empty() {
            1.0
        } else if upper == 0 {
            self.weight_keys[0].weight
        } else {
            let left = &self.weight_keys[upper - 1];
            if let Some(right) = self.weight_keys.get(upper) {
                let t = (local - left.time) / (right.time - left.time);
                let t = left.easing.apply(t);
                left.weight + (right.weight - left.weight) * t
            } else {
                left.weight
            }
        };
        let fade_in = if self.fade_in > 0.0 {
            (local / self.fade_in).min(1.0)
        } else {
            1.0
        };
        let fade_out = if self.fade_out > 0.0 {
            ((self.duration - local) / self.fade_out).min(1.0)
        } else {
            1.0
        };
        self.weight * multiplier * fade_in * fade_out
    }
}
fn full_clip_instance_weight() -> f64 {
    1.0
}
/// Scene-local animation of all three procedural layer strengths.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClipWeightKeyframe {
    pub time: f64,
    pub weights: ClipWeights,
    #[serde(default)]
    pub easing: ActorEasing,
}
impl Composition {
    /// Sample a validated track using the outgoing key's easing. An absent track
    /// uses the static actor override; before/after endpoints clamp to that key.
    pub fn sample_clip_weights(&self, actor: &str, time: f64) -> ClipWeights {
        let fallback = self.clip_weights.get(actor).copied().unwrap_or_default();
        let Some(keys) = self
            .clip_weight_tracks
            .get(actor)
            .filter(|keys| !keys.is_empty())
        else {
            return fallback;
        };
        if !time.is_finite() {
            return fallback;
        }
        let upper = keys.partition_point(|key| key.time <= time);
        if upper == 0 {
            return keys[0].weights;
        }
        let left = &keys[upper - 1];
        let Some(right) = keys.get(upper) else {
            return left.weights;
        };
        let t = (time - left.time) / (right.time - left.time);
        let t = left.easing.apply(t);
        let blend = |a: f64, b: f64| a + (b - a) * t;
        ClipWeights {
            posture: blend(left.weights.posture, right.weights.posture),
            walk: blend(left.weights.walk, right.weights.walk),
            gesture: blend(left.weights.gesture, right.weights.gesture),
        }
    }
}

/// Outgoing transition to the next scene on the 24 kHz sequence clock.
#[derive(Debug, Default, Clone, Copy, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Transition {
    #[default]
    Cut,
    Crossfade {
        duration: f64,
    },
}
impl<'de> Deserialize<'de> for Transition {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        // Unlike tagged unit variants, an empty struct rejects extra fields.
        #[derive(Deserialize)]
        #[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
        enum Repr {
            Cut {},
            Crossfade { duration: f64 },
        }
        Ok(match Repr::deserialize(deserializer)? {
            Repr::Cut {} => Self::Cut,
            Repr::Crossfade { duration } => Self::Crossfade { duration },
        })
    }
}

/// A scene-local step change, effective at and after its timestamp.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BackgroundKey {
    pub at: f64,
    pub color: String,
}
fn safe_background_color(color: &str) -> bool {
    let bytes = color.as_bytes();
    bytes.len() == 7 && bytes[0] == b'#' && bytes[1..].iter().all(u8::is_ascii_hexdigit)
}
/// Root offsets layered over movement events; rotation is in radians.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ActorKey {
    pub at: f64,
    pub x: f64,
    pub y: f64,
    pub rotation: f64,
    pub scale_x: f64,
    pub scale_y: f64,
    pub easing: ActorEasing,
}
impl Default for ActorKey {
    fn default() -> Self {
        Self {
            at: 0.0,
            x: 0.0,
            y: 0.0,
            rotation: 0.0,
            scale_x: 1.0,
            scale_y: 1.0,
            easing: ActorEasing::Linear,
        }
    }
}
impl ActorKey {
    pub fn animation_key(&self) -> motion_animation::Keyframe {
        motion_animation::Keyframe {
            time: self.at,
            value: motion_animation::Transform2 {
                translation: motion_animation::Vec2::new(self.x, self.y),
                rotation: self.rotation,
                scale: motion_animation::Vec2::new(self.scale_x, self.scale_y),
            },
            easing: self.easing.animation_easing(),
        }
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CameraKey {
    pub at: f64,
    pub x: f64,
    pub y: f64,
    pub zoom: f64,
    /// Camera angle from this key until the next key (a cut, never blended);
    /// omitted means `front`. See [`CAMERA_ANGLES`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub angle: Option<String>,
}
impl CameraKey {
    /// This key's camera angle (`front` when omitted).
    pub fn angle(&self) -> &str {
        self.angle.as_deref().unwrap_or(CAMERA_ANGLES[0])
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Layer {
    pub z: i32,
    pub visible: bool,
}
impl Default for Layer {
    fn default() -> Self {
        Self {
            z: 0,
            visible: true,
        }
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scene {
    #[serde(default)]
    pub composition: Composition,
    #[serde(default)]
    pub background: Option<String>,
    pub id: String,
    pub duration: f64,
    pub events: Vec<Event>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Project {
    pub title: String,
    pub fps: u32,
    pub width: u32,
    pub height: u32,
    /// Opt-in captions derived from `speak` events. Absent: no captions.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub captions: Option<CaptionStyle>,
    /// Display names of speakers in subtitle files, by character id.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub speaker_names: BTreeMap<String, String>,
}
impl Project {
    /// Where every actor stands before its first move: centred, at 70 % of
    /// the height.
    pub fn actor_start(&self) -> (f64, f64) {
        (self.width as f64 / 2.0, self.height as f64 * 0.7)
    }
}
impl Default for Project {
    fn default() -> Self {
        Self {
            title: "Untitled".into(),
            fps: 24,
            width: 1920,
            height: 1080,
            captions: None,
            speaker_names: BTreeMap::new(),
        }
    }
}
/// Project-level caption style. Captions are derived from `speak` events (text and
/// speaker) and drawn with the bundled caption font on the shared SVG path.
/// Present means opted in; `enabled: false` keeps the style but draws nothing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CaptionStyle {
    pub enabled: bool,
    /// Font size in project pixels (at the project height).
    pub font_size: f64,
    /// Default fill colour, `#rrggbb`.
    pub fill: String,
    /// Explicit fill per speaker (character id). Unlisted speakers use `fill`.
    pub speaker_fill: BTreeMap<String, String>,
    pub outline: String,
    /// Visible outline thickness in project pixels; 0 draws no outline.
    pub outline_width: f64,
    /// Distance from the bottom of the frame to the last line's box, as a
    /// fraction of the project height.
    pub bottom_margin: f64,
    /// Maximum line width as a fraction of the project width.
    pub max_width: f64,
    /// Line pitch as a multiple of `font_size`.
    pub line_height: f64,
    pub uppercase: bool,
    /// Optional opaque full-width backing below active captions, in screen space.
    /// Absent preserves the original transparent caption rendering.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub background: Option<String>,
}
impl Default for CaptionStyle {
    fn default() -> Self {
        Self {
            enabled: true,
            font_size: 64.0,
            fill: "#ffffff".into(),
            speaker_fill: BTreeMap::new(),
            outline: "#000000".into(),
            outline_width: 6.0,
            bottom_margin: 0.08,
            max_width: 0.8,
            line_height: 1.15,
            uppercase: true,
            background: None,
        }
    }
}
/// User-level caption choice layered over the screenplay's `project.captions`.
/// It is never written into the screenplay; the shared render path resolves it
/// wherever the caption plan is built, so preview and export cannot diverge.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CaptionMode {
    /// Use `project.captions` exactly as authored (absent or `enabled: false`: none).
    #[default]
    Follow,
    /// Draw captions using the screenplay's style, even when it says `enabled: false`.
    /// Requires a `project.captions` style; there is no hidden default style.
    Show,
    /// Draw no captions.
    Hide,
}
impl CaptionMode {
    pub fn is_follow(&self) -> bool {
        *self == Self::Follow
    }
    /// The style to draw with, or `None` for no captions. `Show` without a
    /// screenplay style is an explicit error rather than a silent omission.
    pub fn resolve(
        self,
        style: Option<&CaptionStyle>,
    ) -> Result<Option<std::borrow::Cow<'_, CaptionStyle>>, String> {
        use std::borrow::Cow;
        match (self, style) {
            (Self::Hide, _) => Ok(None),
            (Self::Follow, Some(s)) | (Self::Show, Some(s)) if s.enabled => {
                Ok(Some(Cow::Borrowed(s)))
            }
            (Self::Follow, _) => Ok(None),
            (Self::Show, Some(s)) => Ok(Some(Cow::Owned(CaptionStyle {
                enabled: true,
                ..s.clone()
            }))),
            (Self::Show, None) => Err("captions are set to Show but the screenplay has no project.captions style; add `captions: {}` under `project` or choose Follow screenplay".into()),
        }
    }
}
impl CaptionStyle {
    /// Fill colour for a speaker: explicit map entry, else the default fill.
    pub fn fill_for(&self, speaker: &str) -> &str {
        self.speaker_fill.get(speaker).unwrap_or(&self.fill)
    }
    fn validate(&self, characters: &BTreeMap<String, Character>) -> Result<(), Error> {
        let fail = |m: String| Error::Validation(format!("project.captions: {m}"));
        let in_range = |v: f64, lo: f64, hi: f64| v.is_finite() && (lo..=hi).contains(&v);
        if !in_range(self.font_size, 4.0, 1024.0)
            || !in_range(self.outline_width, 0.0, 64.0)
            || !in_range(self.bottom_margin, 0.0, 0.5)
            || !in_range(self.max_width, 0.1, 1.0)
            || !in_range(self.line_height, 0.5, 4.0)
        {
            return Err(fail("font_size 4..1024, outline_width 0..64, bottom_margin 0..0.5, max_width 0.1..1 and line_height 0.5..4 must be finite and in range".into()));
        }
        for color in [&self.fill, &self.outline]
            .into_iter()
            .chain(self.speaker_fill.values())
            .chain(self.background.iter())
        {
            if !safe_background_color(color) {
                return Err(fail(format!("colour {color:?} must be #rrggbb")));
            }
        }
        if let Some(unknown) = self
            .speaker_fill
            .keys()
            .find(|speaker| !characters.contains_key(*speaker))
        {
            return Err(fail(format!(
                "speaker_fill names unknown character {unknown}"
            )));
        }
        Ok(())
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Script {
    #[serde(default)]
    pub animation_clips: BTreeMap<String, AnimationClip>,
    /// Project-local joint-track clips for custom rigs, copied onto actors with
    /// explicit joint retargeting. Independent of the original-rig library above.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub rig_clips: BTreeMap<String, RigClip>,
    /// Named reusable animation rules; see `Script::expand_rules`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub rules: Rules,
    /// Spoken-word overrides: lowercase word to space-separated ARPAbet phonemes
    /// (for example `looksmaxxing: "L UH K S M AE K S IH NG"`), used by lip-sync,
    /// or a respelling the voice reads instead (`aino: "say: Eye no"`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub pronunciations: BTreeMap<String, String>,
    #[serde(default)]
    pub project: Project,
    pub characters: BTreeMap<String, Character>,
    pub scenes: Vec<Scene>,
}
/// Project-local authored parent-local offsets for the original seven-bone rig.
/// Copying tracks is independent; live instances retain a reference to this definition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnimationClip {
    pub duration: f64,
    pub bone_tracks: BTreeMap<String, Vec<ActorKey>>,
}
/// Reusable custom-rig joint offsets keyed by joint id; times are clip-local seconds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RigClip {
    pub duration: f64,
    pub joint_tracks: BTreeMap<String, Vec<ActorKey>>,
}
fn valid_clip_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("MotionScript syntax: {0}")]
    Syntax(#[from] serde_yaml::Error),
    #[error("MotionScript unsupported: {0}")]
    Unsupported(String),
    #[error("MotionScript validation: {0}")]
    Validation(String),
}
/// MotionScript event `type` values.
pub const EVENT_TYPES: [&str; 8] = [
    "speak", "move", "emotion", "gesture", "face", "hold", "pose", "swap",
];
/// Parse a MotionScript document. Sources over `compiler::MAX_SOURCE_BYTES`
/// are rejected before any YAML parsing.
pub fn parse(source: &str) -> Result<Script, Error> {
    if source.len() > compiler::MAX_SOURCE_BYTES {
        return Err(Error::Validation(format!(
            "source is {} bytes; the limit is {} bytes",
            source.len(),
            compiler::MAX_SOURCE_BYTES
        )));
    }
    let document: serde_yaml::Value = serde_yaml::from_str(source)?;
    if let Some(scenes) = document
        .get("scenes")
        .and_then(serde_yaml::Value::as_sequence)
    {
        for scene in scenes {
            if let Some(events) = scene.get("events").and_then(serde_yaml::Value::as_sequence) {
                for event in events {
                    if let Some(kind) = event.get("type").and_then(serde_yaml::Value::as_str) {
                        if !EVENT_TYPES.contains(&kind) {
                            return Err(Error::Unsupported(format!(
                                "event {kind}: supported commands are {}",
                                EVENT_TYPES.join(", ")
                            )));
                        }
                    }
                }
            }
        }
    }
    rules::precheck(&document)?;
    timing::precheck(&document)?;
    let script: Script = serde_yaml::from_value(document)?;
    script.validate()?;
    Ok(script)
}
/// Replace one event atomically after validating the entire candidate screenplay.
///
/// YAML is reserialized: formatting is normalized and comments are not preserved.
/// Input and output are limited to one MiB. This function has no file side effects.
pub fn apply_event(
    source: &str,
    scene_index: usize,
    event_index: usize,
    replacement: Event,
) -> Result<String, Error> {
    edit_source(source, |candidate| {
        let event = candidate
            .scenes
            .get_mut(scene_index)
            .and_then(|scene| scene.events.get_mut(event_index))
            .ok_or_else(missing_event)?;
        *event = replacement;
        Ok(())
    })
}

/// Insert an event before `event_index`, or append when it equals the event count.
///
/// The entire candidate screenplay is validated before returning normalized YAML.
/// Comments are not preserved. Input/output are bounded to one MiB; no files change.
pub fn insert_event(
    source: &str,
    scene_index: usize,
    event_index: usize,
    event: Event,
) -> Result<String, Error> {
    edit_source(source, |candidate| {
        let scene = candidate
            .scenes
            .get_mut(scene_index)
            .ok_or_else(missing_event)?;
        if event_index > scene.events.len() {
            return Err(missing_event());
        }
        scene.events.insert(event_index, event);
        Ok(())
    })
}

/// Remove an event atomically, returning validated, normalized YAML.
///
/// Empty scenes remain valid. Comments are not preserved; input/output are bounded
/// to one MiB. This function has no file side effects.
pub fn remove_event(source: &str, scene_index: usize, event_index: usize) -> Result<String, Error> {
    edit_source(source, |candidate| {
        let scene = candidate
            .scenes
            .get_mut(scene_index)
            .ok_or_else(missing_event)?;
        if event_index >= scene.events.len() {
            return Err(missing_event());
        }
        scene.events.remove(event_index);
        Ok(())
    })
}

/// Set or remove a character's voice atomically after validating the whole script.
///
/// Removing a voice requires imported audio for every spoken line of that actor.
/// YAML formatting is normalized and comments are not preserved. Input/output are
/// bounded to one MiB; this function has no file side effects.
pub fn apply_voice(source: &str, actor: &str, voice: Option<VoiceConfig>) -> Result<String, Error> {
    edit_source(source, |candidate| {
        let character = candidate
            .characters
            .get_mut(actor)
            .ok_or_else(|| Error::Validation(format!("unknown actor {actor}")))?;
        character.voice = voice;
        Ok(())
    })
}

/// Set (`Some`) or remove (`None`) one `pronunciations:` entry as one validated
/// edit, keeping the file header and section comments.
pub fn apply_pronunciation(source: &str, word: &str, value: Option<&str>) -> Result<String, Error> {
    edit_source(source, |candidate| {
        match value {
            Some(value) => candidate.pronunciations.insert(word.into(), value.into()),
            None => candidate.pronunciations.remove(word),
        };
        Ok(())
    })
}

fn missing_event() -> Error {
    Error::Validation("selected scene or event no longer exists".into())
}

/// Update project settings and one scene's identity/duration as one transaction.
///
/// The whole candidate screenplay is validated, including events in other scenes
/// affected by project dimensions. Imported audio is not loaded or measured.
/// YAML formatting is normalized and comments are not preserved. Input/output
/// are bounded to one MiB; this function has no file side effects.
pub fn apply_scene_settings(
    source: &str,
    scene_index: usize,
    project: Project,
    scene_id: &str,
    duration_seconds: f64,
) -> Result<String, Error> {
    edit_source(source, |candidate| {
        let scene = candidate
            .scenes
            .get_mut(scene_index)
            .ok_or_else(|| Error::Validation("selected scene no longer exists".into()))?;
        scene.id = scene_id.into();
        scene.duration = duration_seconds;
        candidate.project = project;
        Ok(())
    })
}

/// Update scene settings and composition together, validating only the final candidate.
/// This permits duration edits accompanied by retiming keys in the same transaction.
/// Input/output bounds and YAML normalization match `apply_scene_settings`.
pub fn apply_scene_settings_with_composition(
    source: &str,
    scene_index: usize,
    project: Project,
    scene_id: &str,
    duration_seconds: f64,
    composition: Composition,
) -> Result<String, Error> {
    edit_source(source, |candidate| {
        let scene = candidate
            .scenes
            .get_mut(scene_index)
            .ok_or_else(missing_event)?;
        camera_lock::guard(&scene.id, &scene.composition, &composition)?;
        scene.id = scene_id.into();
        scene.duration = duration_seconds;
        scene.composition = composition;
        candidate.project = project;
        Ok(())
    })
}

/// Replace scene composition atomically; validate all camera keys and actor references.
/// YAML formatting is normalized and comments are removed; no files are changed.
pub fn apply_composition(
    source: &str,
    scene_index: usize,
    composition: Composition,
) -> Result<String, Error> {
    edit_source(source, |candidate| {
        let scene = candidate
            .scenes
            .get_mut(scene_index)
            .ok_or_else(missing_event)?;
        camera_lock::guard(&scene.id, &scene.composition, &composition)?;
        scene.composition = composition;
        Ok(())
    })
}

/// Atomically change an actor's procedural layer intensities. Defaults remove the override.
pub fn apply_clip_weights(
    source: &str,
    scene_index: usize,
    actor: &str,
    weights: ClipWeights,
) -> Result<String, Error> {
    edit_source(source, |candidate| {
        if !candidate.characters.contains_key(actor) || !weights.is_valid() {
            return Err(Error::Validation(
                "clip weights require a known actor and finite intensities 0..1".into(),
            ));
        }
        let scene = candidate
            .scenes
            .get_mut(scene_index)
            .ok_or_else(missing_event)?;
        if weights == ClipWeights::default() {
            scene.composition.clip_weights.remove(actor);
        } else {
            scene.composition.clip_weights.insert(actor.into(), weights);
        }
        Ok(())
    })
}

/// Replace an actor's procedural weight track atomically; empty removes it.
pub fn apply_clip_weight_track(
    source: &str,
    scene_index: usize,
    actor: &str,
    keys: Vec<ClipWeightKeyframe>,
) -> Result<String, Error> {
    edit_source(source, |candidate| {
        if !candidate.characters.contains_key(actor) {
            return Err(Error::Validation(format!(
                "unknown clip weight track actor {actor}"
            )));
        }
        let scene = candidate
            .scenes
            .get_mut(scene_index)
            .ok_or_else(missing_event)?;
        if keys.is_empty() {
            scene.composition.clip_weight_tracks.remove(actor);
        } else {
            scene
                .composition
                .clip_weight_tracks
                .insert(actor.into(), keys);
        }
        Ok(())
    })
}

/// Replace or remove one actor's root track atomically, validating the entire script.
pub fn apply_actor_track(
    source: &str,
    scene_index: usize,
    actor: &str,
    keys: &[ActorKey],
) -> Result<String, Error> {
    edit_source(source, |candidate| {
        if !candidate.characters.contains_key(actor) {
            return Err(Error::Validation(format!("unknown track actor {actor}")));
        }
        let scene = candidate
            .scenes
            .get_mut(scene_index)
            .ok_or_else(missing_event)?;
        if keys.is_empty() {
            scene.composition.actor_tracks.remove(actor);
        } else {
            scene
                .composition
                .actor_tracks
                .insert(actor.into(), keys.to_vec());
        }
        Ok(())
    })
}

/// Atomically replace one actor's parent-local bone track. Empty keys remove it.
pub fn apply_bone_track(
    source: &str,
    scene_index: usize,
    actor: &str,
    bone: &str,
    keys: &[ActorKey],
) -> Result<String, Error> {
    edit_source(source, |candidate| {
        if !candidate.characters.contains_key(actor) {
            return Err(Error::Validation(format!(
                "unknown bone-track actor {actor}"
            )));
        }
        if !motion_animation::HUMANOID_BONES.contains(&bone) {
            return Err(Error::Validation(format!("unknown humanoid bone {bone}")));
        }
        let scene = candidate
            .scenes
            .get_mut(scene_index)
            .ok_or_else(missing_event)?;
        if keys.is_empty() {
            if let Some(tracks) = scene.composition.bone_tracks.get_mut(actor) {
                tracks.remove(bone);
                if tracks.is_empty() {
                    scene.composition.bone_tracks.remove(actor);
                }
            }
        } else {
            scene
                .composition
                .bone_tracks
                .entry(actor.into())
                .or_default()
                .insert(bone.into(), keys.to_vec());
        }
        Ok(())
    })
}

/// Atomically replace one custom-rig joint track. Empty keys remove it.
pub fn apply_joint_track(
    source: &str,
    scene_index: usize,
    actor: &str,
    joint: &str,
    keys: &[ActorKey],
) -> Result<String, Error> {
    edit_source(source, |candidate| {
        let scene = candidate
            .scenes
            .get_mut(scene_index)
            .ok_or_else(missing_event)?;
        if keys.is_empty() {
            if let Some(tracks) = scene.composition.joint_tracks.get_mut(actor) {
                tracks.remove(joint);
                if tracks.is_empty() {
                    scene.composition.joint_tracks.remove(actor);
                }
            }
        } else {
            scene
                .composition
                .joint_tracks
                .entry(actor.into())
                .or_default()
                .insert(joint.into(), keys.to_vec());
        }
        Ok(())
    })
}

/// Atomically replace one scene's audio cues. Empty removes them. All cue
/// fields (ids, asset paths, times, gain) are validated against the scene.
pub fn apply_audio_cues(
    source: &str,
    scene_index: usize,
    cues: &[AudioCue],
) -> Result<String, Error> {
    edit_source(source, |candidate| {
        let composition = &mut candidate
            .scenes
            .get_mut(scene_index)
            .ok_or_else(missing_event)?
            .composition;
        composition.audio_cues = cues.to_vec();
        // A removed cue takes its sound caption with it.
        composition
            .subtitles
            .sounds
            .retain(|id, _| cues.iter().any(|cue| cue.id == *id));
        Ok(())
    })
}

/// Atomically replace the screenplay's named animation rules. Empty removes
/// them. The full expansion (references, bounds, conflicts) is validated.
pub fn apply_rules(source: &str, rules: Rules) -> Result<String, Error> {
    edit_source(source, |candidate| {
        candidate.rules = rules;
        Ok(())
    })
}

/// Capture all authored bone tracks for one actor. Existing names require explicit replacement.
pub fn capture_animation_clip(
    source: &str,
    scene_index: usize,
    actor: &str,
    name: &str,
    replace: bool,
) -> Result<String, Error> {
    edit_source(source, |candidate| {
        if !valid_clip_name(name) {
            return Err(Error::Validation(
                "clip name requires 1..64 ASCII letters, digits, underscores or hyphens".into(),
            ));
        }
        if candidate.animation_clips.contains_key(name) && !replace {
            return Err(Error::Validation(format!(
                "clip {name} already exists; explicitly enable replacement"
            )));
        }
        if !candidate.characters.contains_key(actor) {
            return Err(Error::Validation(format!("unknown clip actor {actor}")));
        }
        let scene = candidate
            .scenes
            .get(scene_index)
            .ok_or_else(missing_event)?;
        let tracks = scene
            .composition
            .bone_tracks
            .get(actor)
            .filter(|tracks| !tracks.is_empty())
            .ok_or_else(|| {
                Error::Validation(format!(
                    "{actor}: author at least one bone track before capturing a clip"
                ))
            })?;
        candidate.animation_clips.insert(
            name.into(),
            AnimationClip {
                duration: scene.duration,
                bone_tracks: tracks.clone(),
            },
        );
        Ok(())
    })
}

/// Replace every target actor bone track with an independent copy, without retiming.
pub fn apply_animation_clip(
    source: &str,
    scene_index: usize,
    actor: &str,
    name: &str,
) -> Result<String, Error> {
    edit_source(source, |candidate| {
        if !candidate.characters.contains_key(actor) {
            return Err(Error::Validation(format!("unknown clip actor {actor}")));
        }
        let clip = candidate
            .animation_clips
            .get(name)
            .ok_or_else(|| Error::Validation(format!("unknown animation clip {name}")))?;
        let scene = candidate
            .scenes
            .get_mut(scene_index)
            .ok_or_else(missing_event)?;
        if clip.duration > scene.duration {
            return Err(Error::Validation(format!(
                "clip {name} duration {} exceeds target scene duration {}; clips are not retimed",
                clip.duration, scene.duration
            )));
        }
        scene
            .composition
            .bone_tracks
            .insert(actor.into(), clip.bone_tracks.clone());
        Ok(())
    })
}

/// Copy every clip bone track into an explicit scene-local interval, replacing target tracks.
/// Only key times change; the library entry and other scene stages remain independent.
pub fn apply_animation_clip_retimed(
    source: &str,
    scene_index: usize,
    actor: &str,
    name: &str,
    at: f64,
    duration: f64,
) -> Result<String, Error> {
    edit_source(source, |candidate| {
        let end = at + duration;
        if !at.is_finite() || at < 0.0 || !duration.is_finite() || duration <= 0.0 {
            return Err(Error::Validation(
                "retimed clip requires a finite nonnegative start and finite positive duration"
                    .into(),
            ));
        }
        if !end.is_finite() || end <= at {
            return Err(Error::Validation(
                "retimed clip interval overflows or collapses at this numeric precision".into(),
            ));
        }
        if !candidate.characters.contains_key(actor) {
            return Err(Error::Validation(format!("unknown clip actor {actor}")));
        }
        let clip = candidate
            .animation_clips
            .get(name)
            .ok_or_else(|| Error::Validation(format!("unknown animation clip {name}")))?;
        let scene = candidate
            .scenes
            .get_mut(scene_index)
            .ok_or_else(missing_event)?;
        if end > scene.duration {
            return Err(Error::Validation(format!(
                "retimed clip {name} ends at {end}, exceeding target scene duration {}",
                scene.duration
            )));
        }
        let mut tracks = clip.bone_tracks.clone();
        for (bone, keys) in &mut tracks {
            let mut previous = None;
            for key in keys {
                let mapped = at + (key.at / clip.duration) * duration;
                if !mapped.is_finite()
                    || mapped < at
                    || mapped > end
                    || previous.is_some_and(|time| mapped <= time)
                {
                    return Err(Error::Validation(format!(
                        "retimed clip {name} bone {bone}: key times overflow or collapse; choose a wider interval or smaller start"
                    )));
                }
                key.at = mapped;
                previous = Some(mapped);
            }
        }
        scene.composition.bone_tracks.insert(actor.into(), tracks);
        Ok(())
    })
}

/// Capture an actor's authored joint tracks for the current scene as a reusable clip.
pub fn capture_rig_clip(
    source: &str,
    scene_index: usize,
    actor: &str,
    name: &str,
    replace: bool,
) -> Result<String, Error> {
    edit_source(source, |candidate| {
        if !valid_clip_name(name) {
            return Err(Error::Validation(
                "clip name requires 1..64 ASCII letters, digits, underscores or hyphens".into(),
            ));
        }
        if candidate.rig_clips.contains_key(name) && !replace {
            return Err(Error::Validation(format!(
                "rig clip {name} already exists; explicitly enable replacement"
            )));
        }
        let scene = candidate
            .scenes
            .get(scene_index)
            .ok_or_else(missing_event)?;
        let tracks = scene
            .composition
            .joint_tracks
            .get(actor)
            .filter(|tracks| !tracks.is_empty())
            .ok_or_else(|| {
                Error::Validation(format!(
                    "{actor}: author at least one joint track before capturing a rig clip"
                ))
            })?;
        candidate.rig_clips.insert(
            name.into(),
            RigClip {
                duration: scene.duration,
                joint_tracks: tracks.clone(),
            },
        );
        Ok(())
    })
}

/// How a rig clip is copied onto a target custom-rig actor.
#[derive(Debug, Clone, PartialEq)]
pub struct RigClipPlacement {
    /// Clip joint id to target joint id. Unlisted clip joints keep their ids.
    pub joint_map: BTreeMap<String, String>,
    /// Multiplies translation offsets to suit a larger or smaller rig (0.01–100).
    pub translation_scale: f64,
    /// Scene-local `(start, duration)`; `None` keeps clip times (needs the clip to fit).
    pub interval: Option<(f64, f64)>,
}
impl Default for RigClipPlacement {
    fn default() -> Self {
        Self {
            joint_map: BTreeMap::new(),
            translation_scale: 1.0,
            interval: None,
        }
    }
}

/// Replace the target actor's joint tracks with a retargeted, optionally retimed copy
/// of a library clip. Every mapped joint must exist in the target rig and no two clip
/// joints may map to the same target; the library entry is never modified.
pub fn apply_rig_clip(
    source: &str,
    scene_index: usize,
    actor: &str,
    name: &str,
    placement: &RigClipPlacement,
) -> Result<String, Error> {
    edit_source(source, |candidate| {
        if !placement.translation_scale.is_finite()
            || !(0.01..=100.0).contains(&placement.translation_scale)
        {
            return Err(Error::Validation(
                "translation scale must be finite and between 0.01 and 100".into(),
            ));
        }
        let rig = candidate
            .characters
            .get(actor)
            .and_then(|character| character.rig.as_ref())
            .ok_or_else(|| Error::Validation(format!("{actor} has no custom rig")))?;
        let clip = candidate
            .rig_clips
            .get(name)
            .ok_or_else(|| Error::Validation(format!("unknown rig clip {name}")))?;
        let (offset, span) = match placement.interval {
            Some((at, duration)) => {
                if !at.is_finite() || at < 0.0 || !duration.is_finite() || duration <= 0.0 {
                    return Err(Error::Validation(
                        "retimed rig clip requires a finite nonnegative start and positive duration"
                            .into(),
                    ));
                }
                (at, duration)
            }
            None => (0.0, clip.duration),
        };
        let end = offset + span;
        let scene = candidate
            .scenes
            .get_mut(scene_index)
            .ok_or_else(missing_event)?;
        if !end.is_finite() || end > scene.duration {
            return Err(Error::Validation(format!(
                "rig clip {name} ends at {end}, exceeding target scene duration {}",
                scene.duration
            )));
        }
        let mut tracks = BTreeMap::new();
        for (joint, keys) in &clip.joint_tracks {
            let target = placement.joint_map.get(joint).unwrap_or(joint);
            if !rig.joints.iter().any(|candidate| &candidate.id == target) {
                return Err(Error::Validation(format!(
                    "rig clip {name}: clip joint {joint} maps to {target}, which {actor}'s rig does not have; add a joint mapping"
                )));
            }
            let mut mapped_keys = keys.clone();
            let mut previous = None;
            for key in &mut mapped_keys {
                let at = offset + (key.at / clip.duration) * span;
                if !at.is_finite() || at > end || previous.is_some_and(|time| at <= time) {
                    return Err(Error::Validation(format!(
                        "rig clip {name} joint {joint}: key times overflow or collapse; choose a wider interval"
                    )));
                }
                key.at = at;
                key.x *= placement.translation_scale;
                key.y *= placement.translation_scale;
                previous = Some(at);
            }
            if tracks.insert(target.clone(), mapped_keys).is_some() {
                return Err(Error::Validation(format!(
                    "rig clip {name}: two clip joints map to target joint {target}"
                )));
            }
        }
        scene.composition.joint_tracks.insert(actor.into(), tracks);
        Ok(())
    })
}

/// Delete a rig clip definition. Applied copies in scenes are independent and stay.
pub fn remove_rig_clip(source: &str, name: &str) -> Result<String, Error> {
    edit_source(source, |candidate| {
        candidate
            .rig_clips
            .remove(name)
            .map(|_| ())
            .ok_or_else(|| Error::Validation(format!("unknown rig clip {name}")))
    })
}

/// Add or update an instance by scene-local ID, preserving its existing layer position.
pub fn upsert_clip_instance(
    source: &str,
    scene_index: usize,
    instance: ClipInstance,
) -> Result<String, Error> {
    edit_source(source, |candidate| {
        let scene = candidate
            .scenes
            .get_mut(scene_index)
            .ok_or_else(missing_event)?;
        let instances = &mut scene.composition.clip_instances;
        if let Some(existing) = instances.iter_mut().find(|item| item.id == instance.id) {
            *existing = instance;
        } else {
            instances.push(instance);
        }
        Ok(())
    })
}

/// Remove one live layer without altering its definition or independent copied tracks.
pub fn remove_clip_instance(source: &str, scene_index: usize, id: &str) -> Result<String, Error> {
    edit_source(source, |candidate| {
        let scene = candidate
            .scenes
            .get_mut(scene_index)
            .ok_or_else(missing_event)?;
        let instances = &mut scene.composition.clip_instances;
        let index = instances
            .iter()
            .position(|item| item.id == id)
            .ok_or_else(|| Error::Validation(format!("unknown clip instance {id}")))?;
        instances.remove(index);
        Ok(())
    })
}

/// Move a live layer to an absolute index in the complete, unfiltered scene list.
pub fn reorder_clip_instance(
    source: &str,
    scene_index: usize,
    id: &str,
    new_index: usize,
) -> Result<String, Error> {
    edit_source(source, |candidate| {
        let scene = candidate
            .scenes
            .get_mut(scene_index)
            .ok_or_else(missing_event)?;
        let instances = &mut scene.composition.clip_instances;
        if new_index >= instances.len() {
            return Err(Error::Validation(
                "clip instance layer index is out of range".into(),
            ));
        }
        let index = instances
            .iter()
            .position(|item| item.id == id)
            .ok_or_else(|| Error::Validation(format!("unknown clip instance {id}")))?;
        let instance = instances.remove(index);
        instances.insert(new_index, instance);
        Ok(())
    })
}

/// Remove an unreferenced library entry; independent copied tracks remain intact.
pub fn remove_animation_clip(source: &str, name: &str) -> Result<String, Error> {
    edit_source(source, |candidate| {
        let references: Vec<_> = candidate
            .scenes
            .iter()
            .flat_map(|scene| {
                scene
                    .composition
                    .clip_instances
                    .iter()
                    .filter(|instance| instance.clip == name)
                    .map(move |instance| (scene.id.as_str(), instance.id.as_str()))
            })
            .collect();
        if let Some((scene, instance)) = references.first() {
            return Err(Error::Validation(format!(
                "clip {name} is referenced by {} instance(s); first scene {scene}, instance {instance}; remove instances before deleting the definition",
                references.len()
            )));
        }
        candidate
            .animation_clips
            .remove(name)
            .ok_or_else(|| Error::Validation(format!("unknown animation clip {name}")))?;
        Ok(())
    })
}

/// Append a scene after validating the complete candidate screenplay.
pub fn add_scene(source: &str, scene: Scene) -> Result<String, Error> {
    edit_source(source, |script| {
        script.scenes.push(scene);
        Ok(())
    })
}

/// Duplicate one scene, preserving its events and requiring a unique new identifier.
pub fn duplicate_scene(source: &str, index: usize, new_id: &str) -> Result<String, Error> {
    edit_source(source, |script| {
        let mut scene = script
            .scenes
            .get(index)
            .cloned()
            .ok_or_else(|| Error::Validation("selected scene no longer exists".into()))?;
        scene.id = new_id.into();
        script.scenes.insert(index + 1, scene);
        Ok(())
    })
}

/// Remove a scene; a screenplay must retain at least one scene.
pub fn remove_scene(source: &str, index: usize) -> Result<String, Error> {
    edit_source(source, |script| {
        if index >= script.scenes.len() {
            return Err(Error::Validation("selected scene no longer exists".into()));
        }
        if script.scenes.len() == 1 {
            return Err(Error::Validation("cannot remove the final scene".into()));
        }
        script.scenes.remove(index);
        Ok(())
    })
}

/// Add a character without replacing an existing stable identifier.
pub fn add_character(source: &str, id: &str, character: Character) -> Result<String, Error> {
    edit_source(source, |script| {
        if script.characters.contains_key(id) {
            return Err(Error::Validation(format!("character {id} already exists")));
        }
        script.characters.insert(id.into(), character);
        Ok(())
    })
}

/// Remove an unused character and its layer metadata atomically.
/// Event references in any scene reject the transaction.
pub fn remove_character(source: &str, id: &str) -> Result<String, Error> {
    edit_source(source, |script| {
        if script.characters.remove(id).is_none() {
            return Err(Error::Validation(format!(
                "character {id} no longer exists"
            )));
        }
        script.project.speaker_names.remove(id);
        for scene in &mut script.scenes {
            scene.composition.layers.remove(id);
            scene.composition.actor_tracks.remove(id);
            scene.composition.bone_tracks.remove(id);
            scene.composition.joint_tracks.remove(id);
            scene.composition.gaze_tracks.remove(id);
            for keys in scene.composition.gaze_tracks.values_mut() {
                keys.retain(|key| key.target.as_deref() != Some(id));
            }
            scene
                .composition
                .gaze_tracks
                .retain(|_, keys| !keys.is_empty());
            scene.composition.clip_weights.remove(id);
            scene.composition.clip_weight_tracks.remove(id);
            scene.composition.screens.retain(|cue| cue.actor != id);
            scene.composition.props.retain(|cue| cue.actor != id);
            // A pass to a removed character ends the cue there: later actions
            // continue from that character's hand.
            for cue in &mut scene.composition.props {
                let pass = cue.actions.iter().position(|a| {
                    a.hand_off
                        .as_ref()
                        .is_some_and(|h| h.to_actor.as_deref() == Some(id))
                });
                if let Some(pass) = pass {
                    cue.actions.truncate(pass);
                }
            }
            scene.composition.foot_lock.retain(|actor| actor != id);
            scene.composition.ik_tracks.remove(id);
            scene
                .composition
                .clip_instances
                .retain(|instance| instance.actor != id);
        }
        Ok(())
    })
}

fn edit_source(
    source: &str,
    edit: impl FnOnce(&mut Script) -> Result<(), Error>,
) -> Result<String, Error> {
    const LIMIT: usize = 1_048_576;
    if source.len() > LIMIT {
        return Err(Error::Validation("screenplay exceeds one MiB".into()));
    }
    let mut candidate = parse(source)?;
    edit(&mut candidate)?;
    to_source_preserving(&candidate, source)
}

/// Like [`to_source`], keeping the file header and the comments above
/// top-level sections of `original`, the text the edit started from.
pub fn to_source_preserving(script: &Script, original: &str) -> Result<String, Error> {
    script.validate()?;
    let value = serde_yaml::to_value(script)?;
    bounded(format::format_with_comments(&value, original)?.text)
}

/// Validate and encode an edited document as bounded, readable MotionScript
/// YAML in the canonical [`format`] layout.
pub fn to_source(script: &Script) -> Result<String, Error> {
    script.validate()?;
    bounded(format::format_value(&serde_yaml::to_value(script)?)?)
}

fn bounded(output: String) -> Result<String, Error> {
    if output.len() > 1_048_576 {
        return Err(Error::Validation(
            "updated screenplay exceeds one MiB".into(),
        ));
    }
    Ok(output)
}

impl Script {
    pub fn validate(&self) -> Result<(), Error> {
        motion_lipsync::english::Pronunciations::from_map(&self.pronunciations)
            .map_err(|e| Error::Validation(e.to_string()))?;
        timing::validate(self)?;
        if !self.rules.is_empty() {
            // Expansion validates the rule-free result, which covers all base content.
            return self.expand_rules().map(|_| ()).map_err(Error::from);
        }
        let fail = |s: String| Error::Validation(s);
        if self.project.title.trim().is_empty()
            || !(1..=240).contains(&self.project.fps)
            || self.project.width == 0
            || self.project.height == 0
            || self.project.width > 16384
            || self.project.height > 16384
        {
            return Err(fail(
                "project requires a title, fps 1..240, and dimensions 1..16384".into(),
            ));
        }
        for (id, character) in &self.characters {
            if let Some(rig) = &character.rig {
                rig.validate()
                    .map_err(|error| fail(format!("character {id}: {error}")))?;
            }
            character
                .resolved_rig()
                .map_err(|error| fail(format!("character {id}: {error}")))?;
            if character.principles.is_some() && character.rig.is_none() {
                return Err(Error::Unsupported(format!("principles for character {id}: animation principles drive custom-rig characters; add a rig")));
            }
            character_principles(character.principles.as_ref(), id)?;
            if character.acting.is_some() && character.rig.is_none() {
                return Err(Error::Unsupported(format!("acting profile for character {id}: posture, energy and expressiveness drive custom-rig characters; add a rig")));
            }
            character_acting(character.acting.as_ref(), id)?;
            if let Some(swaps) = &character.swaps {
                swaps.validate_for(id, character)?;
            }
        }
        if let Some(captions) = &self.project.captions {
            captions.validate(&self.characters)?;
        }
        subtitle_edits::validate(self)?;
        if self.animation_clips.len() > 64 {
            return Err(fail("animation library exceeds 64 clips".into()));
        }
        let mut library_keys = 0usize;
        for (name, clip) in &self.animation_clips {
            if !valid_clip_name(name)
                || !clip.duration.is_finite()
                || clip.duration <= 0.0
                || clip.duration > 600.0
                || clip.bone_tracks.is_empty()
            {
                return Err(fail(format!("clip {name}: require a 1..64 ASCII identifier, duration above zero and at most 600 seconds, and at least one bone track")));
            }
            for (bone, keys) in &clip.bone_tracks {
                library_keys = library_keys.saturating_add(keys.len());
                if library_keys > 65536
                    || !HUMANOID_BONES.contains(&bone.as_str())
                    || keys.iter().any(|key| {
                        key.at > clip.duration
                            || !motion_animation::valid_humanoid_offset(key.animation_key().value)
                    })
                    || motion_animation::Track::new(
                        keys.iter().map(ActorKey::animation_key).collect(),
                    )
                    .is_err()
                {
                    return Err(fail(format!("clip {name}: require original rig bones, 1..4096 increasing finite keys within the clip, bounded offsets/rotation within ±1000, scale 0.1..4, and at most 65536 library keys")));
                }
            }
        }
        if self.rig_clips.len() > 64 {
            return Err(fail("custom-rig library exceeds 64 clips".into()));
        }
        let mut rig_library_keys = 0usize;
        for (name, clip) in &self.rig_clips {
            if !valid_clip_name(name)
                || !clip.duration.is_finite()
                || clip.duration <= 0.0
                || clip.duration > 600.0
                || clip.joint_tracks.is_empty()
            {
                return Err(fail(format!("rig clip {name}: require a 1..64 ASCII identifier, duration above zero and at most 600 seconds, and at least one joint track")));
            }
            for (joint, keys) in &clip.joint_tracks {
                rig_library_keys = rig_library_keys.saturating_add(keys.len());
                if rig_library_keys > 65536
                    || joint.is_empty()
                    || joint.len() > 128
                    || keys.iter().any(|key| {
                        key.at > clip.duration
                            || !motion_animation::valid_humanoid_offset(key.animation_key().value)
                    })
                    || motion_animation::Track::new(
                        keys.iter().map(ActorKey::animation_key).collect(),
                    )
                    .is_err()
                {
                    return Err(fail(format!("rig clip {name} joint {joint}: require 1..4096 increasing finite keys within the clip, bounded offsets/rotation within ±1000, scale 0.1..4, and at most 65536 library keys")));
                }
            }
        }
        for (id, c) in &self.characters {
            if c.default_pose.as_deref().is_some_and(|p| p != "idle") {
                return Err(Error::Unsupported(format!(
                    "{id}: default_pose supports only idle"
                )));
            }
            if id.trim().is_empty() || c.asset.trim().is_empty() {
                return Err(fail("empty character or asset".into()));
            }
            if let Some(v) = &c.voice {
                let provider_language = match v.provider.as_str() {
                    "kokoro" => ["en-us", "en-gb"].contains(&v.language.as_str()),
                    "system" => v.language == "fi-fi" && !v.preset.starts_with("piper_"),
                    "piper" => v.language == "fi-fi" && v.preset.starts_with("piper_"),
                    _ => false,
                };
                if !provider_language
                    || !v.speed.is_finite()
                    || !(0.5..=2.0).contains(&v.speed)
                    || v.preset.is_empty()
                    || v.preset.len() > 128
                    || !v
                        .preset
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'_')
                {
                    return Err(fail(format!(
                        "{id}: expected kokoro/en-us/en-gb, system/fi-fi (private preview), or piper/fi-fi with piper_ preset; preset 1..128 ASCII letters/digits/underscores and speed 0.5..2.0"
                    )));
                }
            }
        }
        let mut ids = std::collections::BTreeSet::new();
        let mut project_instances = 0usize;
        let mut project_instance_keys = 0usize;
        for s in &self.scenes {
            if s.id.trim().is_empty()
                || !ids.insert(&s.id)
                || !s.duration.is_finite()
                || s.duration <= 0.0
            {
                return Err(fail("invalid or duplicate scene".into()));
            }
            if s.background.as_ref().is_some_and(|b| b.trim().is_empty()) {
                return Err(fail(format!("{}: background must not be empty", s.id)));
            }
            let composition = &s.composition;
            project_instances = project_instances.saturating_add(composition.clip_instances.len());
            if composition.clip_instances.len() > 128 || project_instances > 1024 {
                return Err(fail(format!(
                    "{}: clip instances exceed 128 per scene or 1024 per project",
                    s.id
                )));
            }
            let mut scene_instance_keys = 0usize;
            let mut instance_ids = std::collections::BTreeSet::new();
            let mut actor_instances = BTreeMap::new();
            let mut groups = std::collections::BTreeSet::new();
            let mut previous_group: Option<(&str, &str)> = None;
            for instance in &composition.clip_instances {
                if let Some(group) = instance.normalized_group.as_deref() {
                    if !valid_clip_name(group) || instance.blend_mode != ClipBlendMode::Override {
                        return Err(fail(format!(
                            "{}: normalized group requires a valid ID and override mode",
                            s.id
                        )));
                    }
                    if previous_group != Some((group, instance.actor.as_str()))
                        && !groups.insert(group)
                    {
                        return Err(fail(format!(
                            "{}: normalized group {group} must be one contiguous same-actor block",
                            s.id
                        )));
                    }
                    previous_group = Some((group, instance.actor.as_str()));
                } else {
                    previous_group = None;
                }
                if !valid_clip_name(&instance.id) || !instance_ids.insert(&instance.id) {
                    return Err(fail(format!(
                        "{}: invalid or duplicate clip instance ID {}",
                        s.id, instance.id
                    )));
                }
                if !self.animation_clips.contains_key(&instance.clip)
                    || !self.characters.contains_key(&instance.actor)
                {
                    return Err(fail(format!(
                        "{}: instance {} references unknown clip {} or actor {}",
                        s.id, instance.id, instance.clip, instance.actor
                    )));
                }
                if self.characters[&instance.actor].rig.is_some() {
                    return Err(fail(format!("{}: original-rig clip instance {} is unsupported for custom-rig actor {}; remove its live clip rows before assigning a custom rig", s.id, instance.id, instance.actor)));
                }
                let mut selected = std::collections::BTreeSet::new();
                if instance.joint_mask.len() > HUMANOID_BONES.len()
                    || instance.joint_mask.iter().any(|joint| {
                        !HUMANOID_BONES.contains(&joint.as_str()) || !selected.insert(joint)
                    })
                {
                    return Err(fail(format!(
                        "{}: instance {} joint mask requires at most seven unique humanoid joints",
                        s.id, instance.id
                    )));
                }
                let count = actor_instances.entry(&instance.actor).or_insert(0usize);
                *count += 1;
                if *count > 32 {
                    return Err(fail(format!(
                        "{}: actor {} exceeds 32 clip instances",
                        s.id, instance.actor
                    )));
                }
                let end = instance.at + instance.duration;
                if !instance.at.is_finite()
                    || instance.at < 0.0
                    || !instance.duration.is_finite()
                    || instance.duration <= 0.0
                    || !end.is_finite()
                    || end <= instance.at
                    || end > s.duration
                    || !instance.weight.is_finite()
                    || !(0.0..=1.0).contains(&instance.weight)
                {
                    return Err(fail(format!("{}: instance {} requires finite start >= 0, duration > 0, distinct end within scene, and weight 0..1", s.id, instance.id)));
                }
                if !instance.fade_in.is_finite()
                    || !instance.fade_out.is_finite()
                    || instance.fade_in < 0.0
                    || instance.fade_out < 0.0
                    || instance.fade_in > instance.duration
                    || instance.fade_out > instance.duration
                    || instance.fade_in + instance.fade_out > instance.duration
                {
                    return Err(fail(format!("{}: instance {} requires finite nonnegative fades with sum within duration", s.id, instance.id)));
                }
                scene_instance_keys =
                    scene_instance_keys.saturating_add(instance.weight_keys.len());
                project_instance_keys =
                    project_instance_keys.saturating_add(instance.weight_keys.len());
                if instance.weight_keys.len() > 256
                    || scene_instance_keys > 8192
                    || project_instance_keys > 65536
                {
                    return Err(fail(format!("{}: instance weight keys exceed 256 per instance, 8192 per scene or 65536 per project", s.id)));
                }
                let mut previous = None;
                for key in &instance.weight_keys {
                    if !key.time.is_finite()
                        || key.time < 0.0
                        || key.time > instance.duration
                        || previous.is_some_and(|time| key.time <= time)
                        || !key.weight.is_finite()
                        || !(0.0..=1.0).contains(&key.weight)
                    {
                        return Err(fail(format!("{}: instance {} requires strictly increasing local key times within duration and finite weights 0..1", s.id, instance.id)));
                    }
                    previous = Some(key.time);
                }
            }
            if !safe_background_color(&composition.background_color) {
                return Err(fail(format!("{}: background color requires #RRGGBB", s.id)));
            }
            if composition.background_keys.len() > 4096 {
                return Err(fail("background exceeds 4096 keys".into()));
            }
            let mut previous = None;
            for key in &composition.background_keys {
                if !key.at.is_finite()
                    || key.at < 0.0
                    || key.at > s.duration
                    || previous.is_some_and(|at| key.at <= at)
                    || !safe_background_color(&key.color)
                {
                    return Err(fail(format!(
                        "{}: background keys require increasing scene times and #RRGGBB colors",
                        s.id
                    )));
                }
                previous = Some(key.at);
            }
            if [composition.fade_in, composition.fade_out]
                .iter()
                .any(|v| !v.is_finite() || *v < 0.0)
                || composition.fade_in + composition.fade_out > s.duration
            {
                return Err(fail(format!(
                    "{}: fades must be finite, nonnegative, and fit the scene",
                    s.id
                )));
            }
            if composition.camera.len() > 4096 {
                return Err(fail("camera exceeds 4096 keys".into()));
            }
            let mut previous = None;
            for key in &composition.camera {
                if !key.at.is_finite()
                    || key.at < 0.0
                    || key.at > s.duration
                    || previous.is_some_and(|at| key.at <= at)
                    || !key.x.is_finite()
                    || !key.y.is_finite()
                    || key.x.abs() > 1_000_000.0
                    || key.y.abs() > 1_000_000.0
                    || !key.zoom.is_finite()
                    || !(0.05..=20.0).contains(&key.zoom)
                {
                    return Err(fail(format!("{}: camera keys require increasing scene times, finite offsets and zoom 0.05..20", s.id)));
                }
                if !CAMERA_ANGLES.contains(&key.angle()) {
                    return Err(Error::Unsupported(format!(
                        "{}: camera angle {}: supported angles are {}",
                        s.id,
                        key.angle(),
                        CAMERA_ANGLES.join(", ")
                    )));
                }
                previous = Some(key.at);
            }
            for (actor, weights) in &composition.clip_weights {
                if !self.characters.contains_key(actor) || !weights.is_valid() {
                    return Err(fail(format!("{}: clip weights require a known actor and finite intensities 0..1 ({actor})", s.id)));
                }
                if self.characters[actor].rig.is_some() && *weights != ClipWeights::default() {
                    return Err(Error::Unsupported(format!("procedural clip weights for custom-rig actor {actor}: remove nondefault original-rig strengths before assigning a custom rig")));
                }
            }
            for (actor, keys) in &composition.clip_weight_tracks {
                if !self.characters.contains_key(actor) || keys.is_empty() || keys.len() > 256 {
                    return Err(fail(format!(
                        "{}: clip weight tracks require a known actor and 1..256 keys",
                        s.id
                    )));
                }
                if self.characters[actor].rig.is_some() {
                    return Err(Error::Unsupported(format!("procedural clip weight track for custom-rig actor {actor}: remove original-rig strength animation before assigning a custom rig")));
                }
                let mut previous = None;
                for key in keys {
                    if !key.time.is_finite()
                        || key.time < 0.0
                        || key.time > s.duration
                        || previous.is_some_and(|time| key.time <= time)
                        || !key.weights.is_valid()
                    {
                        return Err(fail(format!("{}: clip weight tracks require increasing finite scene times and strengths 0..1", s.id)));
                    }
                    previous = Some(key.time);
                }
            }
            for actor in composition.layers.keys() {
                if !self.characters.contains_key(actor) {
                    return Err(fail(format!("unknown layer actor {actor}")));
                }
            }
            for (actor, keys) in &composition.actor_tracks {
                if !self.characters.contains_key(actor) {
                    return Err(fail(format!("unknown track actor {actor}")));
                }
                if keys.iter().any(|key| key.at > s.duration)
                    || motion_animation::Track::new(
                        keys.iter().map(ActorKey::animation_key).collect(),
                    )
                    .is_err()
                {
                    return Err(fail(format!("{}: actor tracks need 1..4096 increasing scene times and bounded finite transforms with positive scale", s.id)));
                }
            }
            let mut bone_key_count = 0usize;
            for (actor, tracks) in &composition.bone_tracks {
                if self
                    .characters
                    .get(actor)
                    .is_some_and(|character| character.rig.is_some())
                {
                    return Err(fail(format!("{}: original-rig bone tracks are unsupported for custom-rig actor {actor}; remove its bone tracks before assigning a custom rig", s.id)));
                }
                if !self.characters.contains_key(actor) || tracks.is_empty() {
                    return Err(fail(format!(
                        "{}: bone tracks need a known actor and at least one bone",
                        s.id
                    )));
                }
                for (bone, keys) in tracks {
                    bone_key_count = bone_key_count.saturating_add(keys.len());
                    if bone_key_count > 65536
                        || !motion_animation::HUMANOID_BONES.contains(&bone.as_str())
                        || keys.iter().any(|key| {
                            key.at > s.duration
                                || !motion_animation::valid_humanoid_offset(
                                    key.animation_key().value,
                                )
                        })
                        || motion_animation::Track::new(
                            keys.iter().map(ActorKey::animation_key).collect(),
                        )
                        .is_err()
                    {
                        return Err(fail(format!("{}: bone tracks require original rig names, 1..4096 increasing scene keys, at most 65536 keys per scene, offsets/rotation within ±1000 and scale 0.1..4", s.id)));
                    }
                }
            }
            let mut joint_key_count = 0usize;
            for (actor, tracks) in &composition.joint_tracks {
                let rig = self
                    .characters
                    .get(actor)
                    .and_then(|character| character.rig.as_ref())
                    .ok_or_else(|| {
                        fail(format!(
                            "{}: joint tracks require a custom-rig actor; {actor} has no rig",
                            s.id
                        ))
                    })?;
                if tracks.is_empty() {
                    return Err(fail(format!(
                        "{}: joint tracks for {actor} need at least one joint",
                        s.id
                    )));
                }
                for (joint, keys) in tracks {
                    joint_key_count = joint_key_count.saturating_add(keys.len());
                    if !rig.joints.iter().any(|candidate| &candidate.id == joint) {
                        return Err(fail(format!(
                            "{}: actor {actor} rig has no joint {joint}",
                            s.id
                        )));
                    }
                    if joint_key_count > 65536
                        || keys.iter().any(|key| {
                            key.at > s.duration
                                || !motion_animation::valid_humanoid_offset(
                                    key.animation_key().value,
                                )
                        })
                        || motion_animation::Track::new(
                            keys.iter().map(ActorKey::animation_key).collect(),
                        )
                        .is_err()
                    {
                        return Err(fail(format!("{}: joint tracks require 1..4096 increasing scene keys, at most 65536 keys per scene, offsets/rotation within ±1000 and scale 0.1..4", s.id)));
                    }
                }
            }
            for (actor, keys) in &composition.gaze_tracks {
                let has_eyes = self
                    .characters
                    .get(actor)
                    .and_then(|character| character.rig.as_ref())
                    .is_some_and(|rig| rig.eyes.is_some());
                if !has_eyes {
                    return Err(fail(format!(
                        "{}: gaze tracks require a custom-rig actor with eyes; {actor} has none",
                        s.id
                    )));
                }
                if keys.is_empty() || keys.len() > MAX_GAZE_KEYS {
                    return Err(fail(format!(
                        "{}: gaze track for {actor} needs 1..={MAX_GAZE_KEYS} keys",
                        s.id
                    )));
                }
                let mut previous = None;
                for key in keys {
                    let point_ok = |v: f64| v.is_finite() && v.abs() <= 1_000_000.0;
                    let target_ok = match (&key.target, key.x, key.y) {
                        (Some(target), None, None) => {
                            target != actor && self.characters.contains_key(target)
                        }
                        (None, Some(x), Some(y)) => point_ok(x) && point_ok(y),
                        _ => false,
                    };
                    if !key.at.is_finite()
                        || key.at < 0.0
                        || key.at > s.duration
                        || previous.is_some_and(|time| key.at <= time)
                        || !target_ok
                    {
                        return Err(fail(format!("{}: gaze keys for {actor} need strictly increasing scene times and either finite x and y or another known actor as target", s.id)));
                    }
                    previous = Some(key.at);
                }
            }
            self.validate_screens(s)?;
            self.validate_foot_lock(s)?;
            self.validate_ik_tracks(s)?;
            self.resolve_prop_cues(s)?;
            if s.composition.audio_cues.len() > MAX_AUDIO_CUES {
                return Err(fail(format!(
                    "{}: at most {MAX_AUDIO_CUES} audio cues per scene",
                    s.id
                )));
            }
            s.composition.audio_mix.validate(&s.id)?;
            let mut cue_ids = std::collections::BTreeSet::new();
            for cue in &s.composition.audio_cues {
                cue.validate(&s.id, s.duration)?;
                if !cue_ids.insert(cue.id.as_str()) {
                    return Err(fail(format!("{}: duplicate audio cue id {}", s.id, cue.id)));
                }
            }
            let mut moves: BTreeMap<&str, Vec<(f64, f64)>> = BTreeMap::new();
            for e in &s.events {
                let (at, actor) = e.actor_time();
                let c = self
                    .characters
                    .get(actor)
                    .ok_or_else(|| fail(format!("unknown actor {actor}")))?;
                if !at.is_finite() || at < 0.0 || at >= s.duration {
                    return Err(fail(format!("{}: event time must be within scene", s.id)));
                }
                match e {
                    Event::Speak {
                        text,
                        audio,
                        emotion,
                        intensity,
                        ..
                    } => {
                        validate_intensity(*intensity, &format!("{}: speak of {actor}", s.id))?;
                        if intensity.is_some() && emotion.is_none() {
                            return Err(fail(format!(
                                "{}: speak of {actor}: intensity needs an emotion",
                                s.id
                            )));
                        }
                        if text.trim().is_empty()
                            || audio.as_ref().is_some_and(|a| a.trim().is_empty())
                        {
                            return Err(fail(format!("{}: invalid dialogue text/audio", s.id)));
                        }
                        if c.voice.is_none() && audio.is_none() {
                            return Err(fail(format!(
                                "{actor}: configure voice or imported audio"
                            )));
                        }
                        if let Some(value) = emotion {
                            validate_emotion(value)?;
                        }
                    }
                    Event::Move {
                        x,
                        y,
                        duration,
                        gait,
                        ease,
                        pace,
                        arc,
                        bezier,
                        ..
                    } => {
                        if let Some(pace) = pace {
                            if !pace.is_finite() || !(0.25..=4.0).contains(pace) {
                                return Err(fail(format!("{actor}: move pace must be 0.25–4")));
                            }
                        }
                        if let Some(gait) = gait {
                            if motion_animation::Gait::parse(gait).is_none() {
                                return Err(Error::Unsupported(format!(
                                    "gait {gait}: supported gaits are {}",
                                    motion_animation::GAITS.join(", ")
                                )));
                            }
                        }
                        if let Some(ease) = ease {
                            if motion_animation::MoveEase::parse(ease).is_none() {
                                return Err(Error::Unsupported(format!(
                                    "move ease {ease}: supported values are {}",
                                    motion_animation::MOVE_EASES.join(", ")
                                )));
                            }
                        }
                        // Up to one frame beyond each edge, so actors can
                        // enter from and exit to outside the frame.
                        let (w, h) = (self.project.width as f64, self.project.height as f64);
                        let on_stage = |x: f64, y: f64| {
                            x.is_finite()
                                && y.is_finite()
                                && x >= -w
                                && y >= -h
                                && x <= 2.0 * w
                                && y <= 2.0 * h
                        };
                        if !on_stage(*x, *y) {
                            return Err(fail(format!(
                                "{actor}: move coordinates must be finite and at most one frame width or height outside the frame"
                            )));
                        }
                        if arc.is_some() && bezier.is_some() {
                            return Err(fail(format!(
                                "{actor}: a move takes either arc or bezier, not both"
                            )));
                        }
                        if let Some(arc) = arc {
                            if !arc.is_finite() || arc.abs() > MAX_MOVE_ARC {
                                return Err(fail(format!(
                                    "{actor}: move arc must be a finite number in -{MAX_MOVE_ARC}..={MAX_MOVE_ARC}, got {arc}"
                                )));
                            }
                        }
                        if let Some(points) = bezier {
                            if !(1..=2).contains(&points.len()) {
                                return Err(fail(format!(
                                    "{actor}: move bezier takes one control point (quadratic) or two (cubic), got {}",
                                    points.len()
                                )));
                            }
                            if points.iter().any(|p| !on_stage(p.x, p.y)) {
                                return Err(fail(format!(
                                    "{actor}: move bezier control points must be finite and at most one frame width or height outside the frame"
                                )));
                            }
                        }
                        validate_duration(*duration, at, s.duration)?;
                        moves.entry(actor).or_default().push((at, at + duration));
                    }
                    Event::Emotion {
                        value, intensity, ..
                    } => {
                        validate_emotion(value)?;
                        validate_intensity(*intensity, &format!("{}: emotion of {actor}", s.id))?;
                    }
                    Event::Gesture {
                        value,
                        duration,
                        principles,
                        ..
                    } => {
                        if let Some(spec) = principles {
                            if c.rig.is_none() {
                                return Err(Error::Unsupported(format!("principles on a gesture of {actor}: animation principles drive custom-rig characters; give {actor} a rig")));
                            }
                            let base = character_principles(c.principles.as_ref(), actor)?;
                            gesture_principles(base, Some(spec), actor)?;
                        }
                        let Some(gesture) = motion_animation::Gesture::parse(value) else {
                            return Err(Error::Unsupported(format!(
                                "gesture {value}: supported gestures are {}",
                                motion_animation::GESTURES.join(", ")
                            )));
                        };
                        if let Some(rig) = &c.rig {
                            let joint = gesture_joint(gesture);
                            if !rig.joints.iter().any(|j| j.id == joint) {
                                return Err(Error::Unsupported(format!("gesture {value} for custom-rig actor {actor}: the rig needs a joint named {joint}")));
                            }
                        }
                        validate_duration(*duration, at, s.duration)?;
                    }
                    Event::Face { value, .. } => {
                        if !FACINGS.contains(&value.as_str()) {
                            return Err(Error::Unsupported(format!(
                                "facing {value}: supported values are {}",
                                FACINGS.join(", ")
                            )));
                        }
                    }
                    Event::Pose { value, .. } => {
                        if !POSES.contains(&value.as_str()) {
                            return Err(Error::Unsupported(format!(
                                "pose {value}: supported poses are {}",
                                POSES.join(", ")
                            )));
                        }
                        let legs = c.rig.as_ref().is_some_and(|rig| {
                            ["root", "thigh_l", "shin_l", "thigh_r", "shin_r"]
                                .iter()
                                .all(|joint| rig.joints.iter().any(|j| j.id == *joint))
                        });
                        if !legs {
                            return Err(Error::Unsupported(format!(
                                "pose {value} for {actor}: body poses need a custom rig with root, thigh_l, shin_l, thigh_r and shin_r joints"
                            )));
                        }
                    }
                    Event::Hold { hand, item, .. } => {
                        holds::validate_hold(actor, c, *hand, item.as_deref())?;
                    }
                    Event::Swap { set, variant, .. } => {
                        swaps::validate_swap_event(actor, c, set, variant)?;
                    }
                }
            }
            for (actor, intervals) in &mut moves {
                intervals.sort_by(|a, b| a.0.total_cmp(&b.0));
                if intervals.windows(2).any(|w| w[0].1 > w[1].0 + TIME_EPSILON) {
                    return Err(fail(format!(
                        "{actor}: overlapping move events in scene {}",
                        s.id
                    )));
                }
            }
        }
        // Cuts retain legacy duration validation; crossfades require a
        // representable integer clock on both neighboring scenes.
        let mut incoming = 0_u64;
        for (index, scene) in self.scenes.iter().enumerate() {
            let outgoing = match scene.composition.transition {
                Transition::Cut => 0,
                Transition::Crossfade { duration } => {
                    let next = self
                        .scenes
                        .get(index + 1)
                        .ok_or_else(|| fail("final scene cannot crossfade".into()))?;
                    let overlap = transition_samples(duration).ok_or_else(|| {
                        fail("crossfade duration requires at least one finite 24 kHz sample".into())
                    })?;
                    let current = transition_samples(scene.duration).ok_or_else(|| {
                        fail("crossfade scene duration exceeds sequence clock".into())
                    })?;
                    let following = transition_samples(next.duration).ok_or_else(|| {
                        fail("crossfade scene duration exceeds sequence clock".into())
                    })?;
                    if overlap >= current || overlap >= following {
                        return Err(fail(
                            "crossfade must be shorter than both neighboring scenes".into(),
                        ));
                    }
                    overlap
                }
            };
            if incoming > 0 && outgoing > 0 {
                let length = transition_samples(scene.duration)
                    .ok_or_else(|| fail("invalid sequence duration".into()))?;
                if incoming
                    .checked_add(outgoing)
                    .is_none_or(|sum| sum > length)
                {
                    return Err(fail(
                        "incoming and outgoing crossfades cannot overlap".into(),
                    ));
                }
            }
            incoming = outgoing;
        }
        Ok(())
    }
}
fn transition_samples(seconds: f64) -> Option<u64> {
    let samples = (seconds * 24_000.0).round();
    (seconds.is_finite() && seconds > 0.0 && samples >= 1.0 && samples < u64::MAX as f64)
        .then_some(samples as u64)
}
impl Event {
    pub fn actor_time(&self) -> (f64, &str) {
        match self {
            Self::Speak { at, actor, .. }
            | Self::Move { at, actor, .. }
            | Self::Emotion { at, actor, .. }
            | Self::Gesture { at, actor, .. }
            | Self::Face { at, actor, .. }
            | Self::Hold { at, actor, .. }
            | Self::Pose { at, actor, .. }
            | Self::Swap { at, actor, .. } => (*at, actor),
        }
    }
}
/// The standard joint a custom rig needs before a gesture can drive it.
fn gesture_joint(gesture: motion_animation::Gesture) -> &'static str {
    use motion_animation::Gesture;
    match gesture {
        Gesture::Wave | Gesture::Point | Gesture::Facepalm | Gesture::ThumbsUp | Gesture::Think => {
            "upper_arm_r"
        }
        Gesture::Nod | Gesture::ShakeHead | Gesture::Bow | Gesture::Laugh => "head",
        Gesture::Stumble => "torso",
        Gesture::Shrug | Gesture::ArmsCrossed | Gesture::Clap => "upper_arm_l",
        Gesture::Jump => "root",
    }
}
fn validate_emotion(value: &str) -> Result<(), Error> {
    if !["neutral", "happy", "sad", "surprised", "angry"].contains(&value) {
        return Err(Error::Unsupported(format!(
            "emotion {value}: supported values are neutral, happy, sad, surprised, angry"
        )));
    }
    Ok(())
}
/// Slack for sums such as 0.1 + 0.2: far below one 24 kHz audio sample.
pub(crate) const TIME_EPSILON: f64 = 1e-9;
fn validate_duration(duration: f64, at: f64, scene_duration: f64) -> Result<(), Error> {
    if !duration.is_finite() || duration <= 0.0 || at + duration > scene_duration + TIME_EPSILON {
        return Err(Error::Validation(
            "event duration must be positive, finite, and end within scene".into(),
        ));
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parse_source_size_limit_is_enforced_before_yaml() {
        let base = include_str!("../../../examples/dialogue.yaml");
        assert!(parse(base).is_ok());
        let limit = compiler::MAX_SOURCE_BYTES;
        let pad = |len: usize| format!("{base}\n#{}", "x".repeat(len - base.len() - 2));
        let exact = pad(limit);
        assert_eq!(exact.len(), limit);
        assert!(parse(&exact).is_ok());
        let over = pad(limit + 1);
        assert_eq!(over.len(), limit + 1);
        // Invalid YAML past the limit must still report the size error, not a syntax error.
        for source in [over, "a: [".repeat(limit / 4 + 1)] {
            match parse(&source) {
                Err(Error::Validation(m)) => assert!(m.contains("limit"), "{m}"),
                other => panic!("expected size error, got {other:?}"),
            }
        }
    }
    #[test]
    fn example_and_unknown_actor() {
        let s = include_str!("../../../examples/dialogue.yaml");
        assert!(parse(s).is_ok());
        assert!(parse(&s.replace("actor: EMMA", "actor: MISSING")).is_err());
        assert!(parse(&s.replace("speed: 1.0", "speed: .nan")).is_err());
        assert!(parse(&s.replace("type: speak", "type: dance")).is_err());
    }
    #[test]
    fn pronunciations_are_validated_and_round_trip() {
        let s = include_str!("../../../examples/dialogue.yaml");
        let with = format!("pronunciations:\n  looksmaxxing: \"L UH K S M AE K S IH NG\"\n{s}");
        let script = parse(&with).unwrap();
        assert_eq!(script.pronunciations.len(), 1);
        let again = serde_yaml::to_string(&script).unwrap();
        assert!(parse(&again)
            .unwrap()
            .pronunciations
            .contains_key("looksmaxxing"));
        let bad = format!("pronunciations:\n  rizz: \"R IH ZZ\"\n{s}");
        assert!(matches!(parse(&bad), Err(Error::Validation(m)) if m.contains("rizz")));
        let bad_key = format!("pronunciations:\n  Rizz: \"R IH Z\"\n{s}");
        assert!(parse(&bad_key).is_err());
        assert!(parse(s).unwrap().pronunciations.is_empty());
    }
}

#[cfg(test)]
mod edit_tests {
    use super::*;
    const SOURCE: &str = "characters:\n  EMMA:\n    asset: characters/emma\nscenes:\n  - id: intro\n    duration: 5\n    events:\n      - type: move\n        actor: EMMA\n        at: 0\n        x: 10\n        y: 20\n        duration: 1\n";
    fn movement(actor: &str, at: f64) -> Event {
        Event::Move {
            actor: actor.into(),
            at,
            x: 200.0,
            y: 100.0,
            duration: 1.0,
            gait: None,
            ease: None,
            pace: None,
            arc: None,
            bezier: None,
        }
    }
    #[test]
    fn move_arcs_and_bezier_paths_parse_validate_and_roundtrip() {
        let script = |extra: &str| {
            format!("characters:\n  EMMA:\n    asset: characters/emma\nscenes:\n  - id: intro\n    duration: 5\n    events:\n      - {{type: move, actor: EMMA, at: 0, x: 10, y: 20, duration: 1{extra}}}\n")
        };
        let arc = parse(&script(", arc: 0.3")).unwrap();
        assert!(matches!(&arc.scenes[0].events[0], Event::Move { arc: Some(h), .. } if *h == 0.3));
        let cubic = parse(&script(", bezier: [{x: 0, y: 0}, {x: 5, y: -10}]")).unwrap();
        assert!(
            matches!(&cubic.scenes[0].events[0], Event::Move { bezier: Some(p), .. } if p.len() == 2)
        );
        for parsed in [&arc, &cubic] {
            let yaml = serde_yaml::to_string(parsed).unwrap();
            assert_eq!(
                parse(&yaml).unwrap().scenes[0].events,
                parsed.scenes[0].events
            );
        }
        let plain = serde_yaml::to_string(&parse(&script("")).unwrap()).unwrap();
        assert!(!plain.contains("arc") && !plain.contains("bezier"));
        for (extra, needle) in [
            (", arc: 0.6", "-0.5..=0.5"),
            (", arc: .nan", "arc"),
            (", bezier: []", "one control point"),
            (
                ", bezier: [{x: 1, y: 1}, {x: 2, y: 2}, {x: 3, y: 3}]",
                "got 3",
            ),
            (", bezier: [{x: 1e9, y: 1}]", "control points"),
            (", arc: 0.2, bezier: [{x: 1, y: 1}]", "not both"),
        ] {
            let error = parse(&script(extra)).unwrap_err().to_string();
            assert!(error.contains(needle), "{extra}: {error}");
        }
        assert!(parse(&script(", bezier: [{x: 1, y: 1, z: 2}]")).is_err());
    }

    #[test]
    fn gait_and_facing_parse_validate_and_roundtrip() {
        let script = |events: &str| {
            format!("characters:\n  EMMA:\n    asset: characters/emma\nscenes:\n  - id: intro\n    duration: 5\n    events:\n{events}")
        };
        let run = script("      - {type: move, actor: EMMA, at: 0, x: 10, y: 20, duration: 1, gait: run}\n      - {type: face, actor: EMMA, at: 1, value: left}\n");
        let parsed = parse(&run).unwrap();
        assert!(
            matches!(&parsed.scenes[0].events[0], Event::Move { gait: Some(g), .. } if g == "run")
        );
        assert!(
            matches!(&parsed.scenes[0].events[1], Event::Face { value, .. } if value == "left")
        );
        // A legacy move omits the field when written back.
        let moved = apply_event(SOURCE, 0, 0, movement("EMMA", 2.0)).unwrap();
        assert!(!moved.contains("gait"));
        let bad_gait = script(
            "      - {type: move, actor: EMMA, at: 0, x: 10, y: 20, duration: 1, gait: moonwalk}\n",
        );
        assert!(
            matches!(parse(&bad_gait), Err(Error::Unsupported(m)) if m.contains("walk, jog, run"))
        );
        let quarter =
            script("      - {type: face, actor: EMMA, at: 0, value: three_quarter_right}\n");
        assert!(
            matches!(&parse(&quarter).unwrap().scenes[0].events[0], Event::Face { value, .. } if value == "three_quarter_right")
        );
        let bad_face = script("      - {type: face, actor: EMMA, at: 0, value: up}\n");
        assert!(
            matches!(parse(&bad_face), Err(Error::Unsupported(m)) if m.contains("front, three_quarter_left, three_quarter_right, left, right, back"))
        );
        let late_face = script("      - {type: face, actor: EMMA, at: 5, value: back}\n");
        assert!(parse(&late_face).is_err());
    }
    #[test]
    fn custom_rig_gestures_need_the_driving_joint() {
        let source = |joint: &str| {
            format!("characters:\n  R:\n    asset: characters/r\n    rig:\n      version: 1\n      id: r\n      joints:\n        - {{id: root, parent: null}}\n        - {{id: {joint}, parent: root, y: -20}}\n      parts:\n        - {{id: body, joint: root, points: [[-5, 0], [5, 0], [0, -10]], color: [1, 2, 3, 255]}}\nscenes:\n  - id: s\n    duration: 2\n    events:\n      - {{type: gesture, actor: R, at: 0, value: wave, duration: 1}}\n")
        };
        assert!(parse(&source("upper_arm_r")).is_ok());
        assert!(
            matches!(parse(&source("arm")), Err(Error::Unsupported(m)) if m.contains("upper_arm_r"))
        );
    }
    #[test]
    fn valid_move_and_imported_dialogue_roundtrip() {
        let moved = apply_event(SOURCE, 0, 0, movement("EMMA", 2.0)).unwrap();
        assert!(matches!(
            parse(&moved).unwrap().scenes[0].events[0],
            Event::Move {
                at: 2.0,
                x: 200.0,
                ..
            }
        ));
        let spoken = apply_event(
            &moved,
            0,
            0,
            Event::Speak {
                at: 1.0,
                actor: "EMMA".into(),
                text: "Hello, studio!".into(),
                emotion: Some("happy".into()),
                audio: Some("voice.wav".into()),
                intensity: None,
            },
        )
        .unwrap();
        assert!(
            matches!(&parse(&spoken).unwrap().scenes[0].events[0], Event::Speak {text, ..} if text == "Hello, studio!")
        );
    }
    #[test]
    fn invalid_updates_leave_source_unchanged() {
        let original = SOURCE.to_owned();
        for event in [
            movement("MISSING", 0.0),
            movement("EMMA", 4.5),
            movement("EMMA", f64::NAN),
            Event::Emotion {
                actor: "EMMA".into(),
                at: 0.0,
                value: "unsupported".into(),
                intensity: None,
            },
        ] {
            assert!(apply_event(&original, 0, 0, event).is_err());
            assert_eq!(original, SOURCE);
            assert!(parse(&original).is_ok());
        }
        assert!(apply_event(SOURCE, 1, 0, movement("EMMA", 0.0)).is_err());
        assert!(apply_event(SOURCE, 0, 1, movement("EMMA", 0.0)).is_err());
    }
    #[test]
    fn bounds_input_and_output() {
        assert!(apply_event(&" ".repeat(1_048_577), 0, 0, movement("EMMA", 0.0)).is_err());
        let event = Event::Speak {
            at: 0.0,
            actor: "EMMA".into(),
            text: "a".repeat(1_048_577),
            emotion: None,
            audio: Some("voice.wav".into()),
            intensity: None,
        };
        assert!(apply_event(SOURCE, 0, 0, event).is_err());
    }
    #[test]
    fn lifecycle_preserves_order_and_roundtrips_fields() {
        let appended = insert_event(SOURCE, 0, 1, movement("EMMA", 3.0)).unwrap();
        let inserted = insert_event(
            &appended,
            0,
            1,
            Event::Speak {
                at: 2.0,
                actor: "EMMA".into(),
                text: "Hello!".into(),
                emotion: Some("happy".into()),
                audio: Some("dialogue.wav".into()),
                intensity: None,
            },
        )
        .unwrap();
        let script = parse(&inserted).unwrap();
        assert_eq!(
            script.scenes[0]
                .events
                .iter()
                .map(|e| e.actor_time().0)
                .collect::<Vec<_>>(),
            vec![0.0, 2.0, 3.0]
        );
        assert!(
            matches!(&script.scenes[0].events[1], Event::Speak {text, emotion: Some(emotion), audio: Some(audio), ..} if text == "Hello!" && emotion == "happy" && audio == "dialogue.wav")
        );
        let removed = remove_event(&inserted, 0, 1).unwrap();
        assert_eq!(
            serde_yaml::to_value(parse(&removed).unwrap()).unwrap(),
            serde_yaml::to_value(parse(&appended).unwrap()).unwrap()
        );
    }
    #[test]
    fn lifecycle_accepts_empty_scene() {
        let empty = remove_event(SOURCE, 0, 0).unwrap();
        assert!(parse(&empty).unwrap().scenes[0].events.is_empty());
        let restored = insert_event(&empty, 0, 0, movement("EMMA", 0.0)).unwrap();
        assert_eq!(parse(&restored).unwrap().scenes[0].events.len(), 1);
        assert!(remove_event(&empty, 0, 0).is_err());
    }
    #[test]
    fn lifecycle_rejects_invalid_candidates_without_mutating_source() {
        let original = SOURCE.to_owned();
        for event in [
            movement("MISSING", 2.0),
            movement("EMMA", 0.5),
            movement("EMMA", 4.5),
        ] {
            assert!(insert_event(&original, 0, 1, event).is_err());
            assert_eq!(original, SOURCE);
        }
        for (scene, event) in [(1, 0), (0, 2), (usize::MAX, usize::MAX)] {
            assert!(insert_event(&original, scene, event, movement("EMMA", 2.0)).is_err());
            assert!(remove_event(&original, scene, event).is_err());
        }
        assert!(remove_event(&original, 0, 1).is_err());
        assert_eq!(original, SOURCE);
        let oversized = " ".repeat(1_048_577);
        assert!(insert_event(&oversized, 0, 0, movement("EMMA", 2.0)).is_err());
        assert!(remove_event(&oversized, 0, 0).is_err());
        let huge = Event::Speak {
            at: 2.0,
            actor: "EMMA".into(),
            text: "a".repeat(1_048_577),
            emotion: None,
            audio: Some("voice.wav".into()),
            intensity: None,
        };
        assert!(insert_event(SOURCE, 0, 1, huge).is_err());
    }
}

#[cfg(test)]
mod voice_edit_tests {
    use super::*;
    const SOURCE: &str = "characters:\n  EMMA:\n    asset: characters/emma\n    voice: { provider: kokoro, preset: af_heart, language: en-us, speed: 1.0 }\n  ALEX:\n    asset: characters/alex\n    voice: { provider: kokoro, preset: am_michael, language: en-us, speed: 1.0 }\nscenes:\n  - id: intro\n    duration: 5\n    events:\n      - { type: speak, actor: EMMA, at: 0, text: Hello, audio: imported.wav }\n      - { type: speak, actor: ALEX, at: 1, text: Welcome }\n";
    fn voice() -> VoiceConfig {
        VoiceConfig {
            provider: "kokoro".into(),
            preset: "bf_emma".into(),
            language: "en-gb".into(),
            speed: 1.25,
        }
    }
    #[test]
    fn updates_preserve_other_characters_events_and_imports() {
        let before = parse(SOURCE).unwrap();
        let updated = parse(&apply_voice(SOURCE, "EMMA", Some(voice())).unwrap()).unwrap();
        assert_eq!(
            updated.characters["EMMA"].voice.as_ref().unwrap().preset,
            "bf_emma"
        );
        assert_eq!(
            updated.characters["EMMA"].voice.as_ref().unwrap().language,
            "en-gb"
        );
        assert_eq!(
            updated.characters["EMMA"].voice.as_ref().unwrap().speed,
            1.25
        );
        assert_eq!(
            serde_yaml::to_value(&updated.characters["ALEX"]).unwrap(),
            serde_yaml::to_value(&before.characters["ALEX"]).unwrap()
        );
        assert_eq!(
            serde_yaml::to_value(&updated.scenes).unwrap(),
            serde_yaml::to_value(&before.scenes).unwrap()
        );
    }
    #[test]
    fn removing_voice_requires_imports_for_every_spoken_line() {
        let updated = apply_voice(SOURCE, "EMMA", None).unwrap();
        assert!(parse(&updated).unwrap().characters["EMMA"].voice.is_none());
        assert!(apply_voice(SOURCE, "ALEX", None).is_err());
        let unspoken = SOURCE.replace("actor: ALEX", "actor: EMMA");
        assert!(apply_voice(&unspoken, "ALEX", None).is_ok());
        assert!(apply_voice(&unspoken, "EMMA", None).is_err());
    }
    #[test]
    fn invalid_configs_are_atomic_and_presets_are_safe_identifiers() {
        let original = SOURCE.to_owned();
        assert!(apply_voice(&original, "MISSING", Some(voice())).is_err());
        let mut invalid = Vec::new();
        let mut v = voice();
        v.provider = "cloud".into();
        invalid.push(v);
        let mut v = voice();
        v.language = "fi".into();
        invalid.push(v);
        for preset in [
            "",
            "../af_heart",
            "voices/af_heart",
            "af-heart",
            "ä",
            "af heart",
            &"a".repeat(129),
        ] {
            let mut v = voice();
            v.preset = preset.into();
            invalid.push(v);
        }
        for speed in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.49, 2.01] {
            let mut v = voice();
            v.speed = speed;
            invalid.push(v);
        }
        for v in invalid {
            assert!(apply_voice(&original, "EMMA", Some(v)).is_err());
            assert_eq!(original, SOURCE);
        }
        for speed in [0.5, 2.0] {
            let mut v = voice();
            v.speed = speed;
            v.preset = "A".repeat(128);
            assert!(apply_voice(SOURCE, "EMMA", Some(v)).is_ok());
        }
        assert!(parse(&SOURCE.replace("af_heart", "../af_heart")).is_err());
    }
    #[test]
    fn voice_edits_share_document_size_bounds() {
        assert!(apply_voice(&" ".repeat(1_048_577), "EMMA", Some(voice())).is_err());
        // Build a valid source just below the bound, then expand its short preset.
        let mut source = parse(SOURCE).unwrap();
        source
            .characters
            .get_mut("EMMA")
            .unwrap()
            .voice
            .as_mut()
            .unwrap()
            .preset = "a".into();
        source.project.title = "a".into();
        let base = serde_yaml::to_string(&source).unwrap();
        source.project.title = "a".repeat(1_048_560 - base.len() + 1);
        let bounded = serde_yaml::to_string(&source).unwrap();
        assert_eq!(bounded.len(), 1_048_560);
        let mut v = voice();
        v.preset = "a".repeat(128);
        assert!(apply_voice(&bounded, "EMMA", Some(v)).is_err());
    }
}

#[cfg(test)]
mod scene_settings_tests {
    use super::*;

    const SOURCE: &str = "project: {title: Studio, fps: 24, width: 1920, height: 1080}\ncharacters:\n  EMMA:\n    asset: characters/emma\n    default_pose: idle\n    voice: {provider: kokoro, preset: af_heart, language: en-us, speed: 1.0}\nscenes:\n  - id: intro\n    duration: 5\n    background: backgrounds/studio.svg\n    events:\n      - {type: speak, actor: EMMA, at: 1, text: Hello, audio: imported.wav}\n      - {type: gesture, actor: EMMA, at: 2, value: wave, duration: 2}\n  - id: outro\n    duration: 8\n    background: backgrounds/outro.svg\n    events:\n      - {type: move, actor: EMMA, at: 1, x: 800, y: 500, duration: 2}\n";

    #[test]
    fn settings_transaction_preserves_scenes_characters_and_audio() {
        let before = parse(SOURCE).unwrap();
        let project = Project {
            title: "Revised Studio".into(),
            fps: 60,
            width: 1280,
            height: 720,
            captions: None,
            speaker_names: Default::default(),
        };
        let after =
            parse(&apply_scene_settings(SOURCE, 0, project.clone(), "opening", 6.0).unwrap())
                .unwrap();
        assert_eq!(
            serde_yaml::to_value(&after.project).unwrap(),
            serde_yaml::to_value(project).unwrap()
        );
        assert_eq!(after.scenes[0].id, "opening");
        assert_eq!(after.scenes[0].duration, 6.0);
        assert_eq!(after.scenes[0].background, before.scenes[0].background);
        assert_eq!(
            serde_yaml::to_value(&after.scenes[0].events).unwrap(),
            serde_yaml::to_value(&before.scenes[0].events).unwrap()
        );
        assert_eq!(
            serde_yaml::to_value(&after.scenes[1]).unwrap(),
            serde_yaml::to_value(&before.scenes[1]).unwrap()
        );
        assert_eq!(
            serde_yaml::to_value(&after.characters).unwrap(),
            serde_yaml::to_value(&before.characters).unwrap()
        );
    }

    #[test]
    fn invalid_settings_reject_the_entire_transaction() {
        let original = SOURCE.to_owned();
        let base = parse(SOURCE).unwrap().project;
        let mut projects = Vec::new();
        let mut p = base.clone();
        p.title = "  ".into();
        projects.push(p);
        for fps in [0, 241] {
            let mut p = base.clone();
            p.fps = fps;
            projects.push(p);
        }
        for (width, height) in [
            (0, 1080),
            (1920, 0),
            (16385, 1080),
            (1920, 16385),
            // The outro move (800, 500) would end more than one frame
            // outside these frames; moves may leave the frame by at most that.
            (399, 1080),
            (1920, 249),
        ] {
            let mut p = base.clone();
            p.width = width;
            p.height = height;
            projects.push(p);
        }
        for p in projects {
            assert!(apply_scene_settings(&original, 0, p, "changed", 6.0).is_err());
        }
        for id in ["", " ", "outro"] {
            assert!(apply_scene_settings(&original, 0, base.clone(), id, 6.0).is_err());
        }
        for duration in [
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
            -1.0,
            0.0,
            1.0,
            3.99,
        ] {
            assert!(apply_scene_settings(&original, 0, base.clone(), "changed", duration).is_err());
        }
        for index in [2, usize::MAX] {
            assert!(apply_scene_settings(&original, index, base.clone(), "changed", 6.0).is_err());
        }
        assert_eq!(original, SOURCE);
        assert_eq!(parse(&original).unwrap().project.title, "Studio");
        // An exact event-end boundary and the FPS endpoints are valid.
        for fps in [1, 240] {
            let mut p = base.clone();
            p.fps = fps;
            assert!(apply_scene_settings(SOURCE, 0, p, "opening", 4.0).is_ok());
        }
    }

    #[test]
    fn settings_transactions_share_input_and_output_size_limits() {
        let project = parse(SOURCE).unwrap().project;
        assert!(
            apply_scene_settings(&" ".repeat(1_048_577), 0, project.clone(), "opening", 6.0)
                .is_err()
        );
        let mut huge_project = project.clone();
        huge_project.title = "a".repeat(1_048_577);
        assert!(apply_scene_settings(SOURCE, 0, huge_project, "opening", 6.0).is_err());
        assert!(apply_scene_settings(SOURCE, 0, project, &"a".repeat(1_048_577), 6.0).is_err());
    }
}

#[cfg(test)]
mod lifecycle_tests {
    use super::*;
    const SOURCE: &str = "characters: {EMMA: {asset: emma}}\nscenes: [{id: intro, duration: 3, events: [{type: emotion, at: 0, actor: EMMA, value: happy}]}]\n";
    #[test]
    fn scene_lifecycle_preserves_events_and_rejects_last_or_duplicate() {
        let copy = duplicate_scene(SOURCE, 0, "copy").unwrap();
        let script = parse(&copy).unwrap();
        assert_eq!(script.scenes.len(), 2);
        assert_eq!(
            serde_yaml::to_value(&script.scenes[0].events).unwrap(),
            serde_yaml::to_value(&script.scenes[1].events).unwrap()
        );
        assert!(duplicate_scene(SOURCE, 0, "intro").is_err());
        assert!(duplicate_scene(SOURCE, usize::MAX, "copy").is_err());
        assert!(remove_scene(SOURCE, 0).is_err());
        assert_eq!(
            parse(&remove_scene(&copy, 0).unwrap()).unwrap().scenes[0].id,
            "copy"
        );
        assert!(add_scene(
            SOURCE,
            Scene {
                composition: Composition::default(),
                background: None,
                id: "next".into(),
                duration: 0.,
                events: vec![]
            }
        )
        .is_err());
    }
    #[test]
    fn character_removal_rejects_dangling_references() {
        assert!(remove_character(SOURCE, "EMMA").is_err());
        assert!(remove_character(SOURCE, "missing").is_err());
        let actor = parse(SOURCE).unwrap().characters["EMMA"].clone();
        assert!(add_character(SOURCE, "EMMA", actor.clone()).is_err());
        let added = add_character(SOURCE, "ALEX", actor).unwrap();
        let removed = remove_character(&added, "ALEX").unwrap();
        assert_eq!(parse(&removed).unwrap().characters.len(), 1);
        assert_eq!(parse(SOURCE).unwrap().scenes.len(), 1);
    }
}

#[cfg(test)]
mod composition_tests {
    use super::*;
    const SOURCE: &str =
        "characters: {EMMA: {asset: emma}}\nscenes: [{id: intro, duration: 4, events: []}]";
    #[test]
    fn deleting_unused_character_removes_layers_but_preserves_event_safety() {
        let mut composition = Composition::default();
        composition.layers.insert("EMMA".into(), Layer::default());
        let source = apply_composition(SOURCE, 0, composition).unwrap();
        let removed = parse(&remove_character(&source, "EMMA").unwrap()).unwrap();
        assert!(removed.characters.is_empty());
        assert!(removed.scenes[0].composition.layers.is_empty());
        let with_event = insert_event(
            &source,
            0,
            0,
            Event::Emotion {
                at: 0.0,
                actor: "EMMA".into(),
                value: "happy".into(),
                intensity: None,
            },
        )
        .unwrap();
        assert!(remove_character(&with_event, "EMMA").is_err());
        assert_eq!(
            parse(&with_event).unwrap().scenes[0]
                .composition
                .layers
                .len(),
            1
        );
    }
    #[test]
    fn composition_transaction_preserves_events_and_rejects_invalid_keys() {
        let mut composition = Composition {
            camera: vec![
                CameraKey {
                    at: 0.0,
                    x: 0.0,
                    y: 0.0,
                    zoom: 1.0,
                    angle: None,
                },
                CameraKey {
                    at: 4.0,
                    x: 100.0,
                    y: 50.0,
                    zoom: 2.0,
                    angle: None,
                },
            ],
            background_color: "#12abEF".into(),
            fade_in: 1.0,
            fade_out: 1.0,
            ..Composition::default()
        };
        composition.layers.insert(
            "EMMA".into(),
            Layer {
                z: -1,
                visible: false,
            },
        );
        let updated = apply_composition(SOURCE, 0, composition.clone()).unwrap();
        assert_eq!(parse(&updated).unwrap().scenes[0].composition, composition);
        assert!(parse(&updated).unwrap().scenes[0].events.is_empty());
        for at in [0.0, -1.0, 5.0, f64::NAN] {
            let mut invalid = composition.clone();
            invalid.camera[1].at = at;
            assert!(apply_composition(SOURCE, 0, invalid).is_err());
        }
        for zoom in [0.0, 21.0, f64::INFINITY] {
            let mut invalid = composition.clone();
            invalid.camera[1].zoom = zoom;
            assert!(apply_composition(SOURCE, 0, invalid).is_err());
        }
        let mut reverse = composition.clone();
        reverse.camera[1].angle = Some("reverse".into());
        let updated = apply_composition(SOURCE, 0, reverse.clone()).unwrap();
        assert!(updated.contains("angle: reverse"));
        assert_eq!(parse(&updated).unwrap().scenes[0].composition, reverse);
        assert_eq!(reverse.camera[0].angle(), "front");
        let mut invalid = composition.clone();
        invalid.camera[1].angle = Some("dutch".into());
        assert!(matches!(
            apply_composition(SOURCE, 0, invalid),
            Err(Error::Unsupported(m)) if m.contains("front, reverse, high, low")
        ));
        let mut invalid = composition.clone();
        invalid.layers.insert("MISSING".into(), Layer::default());
        assert!(apply_composition(SOURCE, 0, invalid).is_err());
        let mut invalid = composition.clone();
        invalid.background_color = "#ffffff\"/>".into();
        assert!(apply_composition(SOURCE, 0, invalid).is_err());
        let mut invalid = composition.clone();
        invalid.fade_out = 4.0;
        assert!(apply_composition(SOURCE, 0, invalid).is_err());
        assert!(apply_composition(SOURCE, 1, composition).is_err());
        assert_eq!(
            parse(SOURCE).unwrap().scenes[0].composition,
            Composition::default()
        );
    }
}

#[cfg(test)]
mod actor_track_tests {
    use super::*;
    const SOURCE: &str =
        "characters: {A: {asset: a}, B: {asset: b}}\nscenes: [{id: shot, duration: 4, events: []}]";
    #[test]
    fn actor_track_transaction_roundtrip_removal_and_invalid_rollback() {
        let keys = vec![
            ActorKey::default(),
            ActorKey {
                at: 4.0,
                x: 100.0,
                easing: ActorEasing::Smoothstep,
                ..Default::default()
            },
        ];
        let updated = apply_actor_track(SOURCE, 0, "A", &keys).unwrap();
        let script = parse(&updated).unwrap();
        assert_eq!(script.scenes[0].composition.actor_tracks["A"], keys);
        let removed = apply_actor_track(&updated, 0, "A", &[]).unwrap();
        assert!(parse(&removed).unwrap().scenes[0]
            .composition
            .actor_tracks
            .is_empty());
        for key in [
            ActorKey {
                at: 4.1,
                ..Default::default()
            },
            ActorKey {
                scale_x: 0.0,
                ..Default::default()
            },
            ActorKey {
                rotation: f64::NAN,
                ..Default::default()
            },
            ActorKey {
                y: f64::INFINITY,
                ..Default::default()
            },
        ] {
            assert!(apply_actor_track(&updated, 0, "A", &[key]).is_err());
            assert_eq!(
                parse(&updated).unwrap().scenes[0].composition.actor_tracks["A"],
                keys
            );
        }
        assert!(apply_actor_track(SOURCE, 0, "unknown", &keys).is_err());
        assert!(apply_actor_track(SOURCE, 1, "A", &keys).is_err());
        assert!(
            apply_actor_track(SOURCE, 0, "A", &[ActorKey::default(), ActorKey::default()]).is_err()
        );
        assert!(apply_scene_settings(&updated, 0, script.project, "shot", 3.0).is_err());
        let deleted = remove_character(&updated, "A").unwrap();
        assert!(parse(&deleted).unwrap().scenes[0]
            .composition
            .actor_tracks
            .is_empty());
    }
}

#[cfg(test)]
mod background_key_tests {
    use super::*;
    const SOURCE: &str = "characters: {A: {asset: a}}\nscenes: [{id: shot, duration: 4, events: [{type: emotion, at: 1, actor: A, value: happy}]}]";
    fn composition() -> Composition {
        Composition {
            background_keys: vec![
                BackgroundKey {
                    at: 0.0,
                    color: "#00aAFF".into(),
                },
                BackgroundKey {
                    at: 4.0,
                    color: "#FFFFFF".into(),
                },
            ],
            ..Composition::default()
        }
    }
    #[test]
    fn background_edit_roundtrips_and_invalid_edits_leave_source_intact() {
        let original = parse(SOURCE).unwrap();
        let updated = apply_composition(SOURCE, 0, composition()).unwrap();
        let parsed = parse(&updated).unwrap();
        assert_eq!(parsed.scenes[0].composition, composition());
        assert_eq!(
            serde_yaml::to_string(&parsed.scenes[0].events).unwrap(),
            serde_yaml::to_string(&original.scenes[0].events).unwrap()
        );
        for at in [-1.0, 0.0, 4.01, f64::INFINITY, f64::NAN] {
            let mut invalid = composition();
            invalid.background_keys[1].at = at;
            assert!(apply_composition(&updated, 0, invalid).is_err());
            assert_eq!(
                parse(&updated).unwrap().scenes[0].composition,
                parsed.scenes[0].composition
            );
        }
        for color in ["", "red", "#fff", "#GG0000", "#ffffff\"/>"] {
            let mut invalid = composition();
            invalid.background_keys[0].color = color.into();
            assert!(apply_composition(&updated, 0, invalid).is_err());
        }
        let mut invalid = composition();
        invalid.background_keys.reverse();
        assert!(apply_composition(&updated, 0, invalid).is_err());
        let mut removed = composition();
        removed.background_keys.clear();
        let cleared = apply_composition(&updated, 0, removed).unwrap();
        assert!(parse(&cleared).unwrap().scenes[0]
            .composition
            .background_keys
            .is_empty());
    }
    #[test]
    fn duration_and_background_retiming_share_one_atomic_transaction() {
        let initial = apply_composition(SOURCE, 0, composition()).unwrap();
        let project = parse(&initial).unwrap().project;
        let mut shorter = composition();
        shorter.background_keys[1].at = 2.0;
        // The old endpoint lies beyond the shorter duration until keys are retimed.
        assert!(apply_scene_settings(&initial, 0, project.clone(), "short", 2.0).is_err());
        let shortened = apply_scene_settings_with_composition(
            &initial,
            0,
            project.clone(),
            "short",
            2.0,
            shorter.clone(),
        )
        .unwrap();
        let scene = &parse(&shortened).unwrap().scenes[0];
        assert_eq!(scene.duration, 2.0);
        assert_eq!(scene.composition, shorter);
        let mut longer = shorter;
        longer.background_keys.push(BackgroundKey {
            at: 6.0,
            color: "#abcdef".into(),
        });
        assert!(apply_composition(&shortened, 0, longer.clone()).is_err());
        let extended = apply_scene_settings_with_composition(
            &shortened,
            0,
            project.clone(),
            "long",
            6.0,
            longer.clone(),
        )
        .unwrap();
        let parsed = parse(&extended).unwrap();
        assert_eq!(parsed.scenes[0].duration, 6.0);
        assert_eq!(parsed.scenes[0].composition, longer);
        assert!(apply_scene_settings_with_composition(
            &extended,
            0,
            project,
            "invalid",
            3.0,
            longer.clone()
        )
        .is_err());
        assert_eq!(parse(&extended).unwrap().scenes[0].composition, longer);
        assert_eq!(parse(&extended).unwrap().scenes[0].id, "long");
    }

    #[test]
    fn background_key_schema_is_strict_and_budget_is_bounded() {
        for key in [
            "{at: 1, color: '#112233', typo: true}",
            "{at: 1}",
            "{color: '#112233'}",
        ] {
            let source = format!("characters: {{}}\nscenes: [{{id: shot, duration: 4, events: [], composition: {{background_keys: [{key}]}}}}]");
            assert!(parse(&source).is_err());
        }
        let mut value = composition();
        value.background_keys = (0..4096)
            .map(|i| BackgroundKey {
                at: i as f64 / 1024.0,
                color: "#112233".into(),
            })
            .collect();
        assert!(apply_composition(SOURCE, 0, value.clone()).is_ok());
        value.background_keys.push(BackgroundKey {
            at: 4.0,
            color: "#112233".into(),
        });
        assert!(apply_composition(SOURCE, 0, value).is_err());
        assert!(parse(SOURCE).unwrap().scenes[0]
            .composition
            .background_keys
            .is_empty());
    }
}

#[cfg(test)]
mod transition_tests {
    use super::*;
    const SOURCE: &str = "characters: {}\nscenes: [{id: a, duration: 2, events: []}, {id: b, duration: 2, events: []}, {id: c, duration: 2, events: []}]";
    #[test]
    fn crossfade_validation_rejects_invalid_neighbors_and_triple_overlap() {
        for duration in [0.0, -1.0, f64::NAN, f64::INFINITY, 0.000001, 2.0, 3.0] {
            let mut value = parse(SOURCE).unwrap();
            value.scenes[0].composition.transition = Transition::Crossfade { duration };
            assert!(value.validate().is_err(), "duration {duration}");
        }
        let mut value = parse(SOURCE).unwrap();
        value.scenes[2].composition.transition = Transition::Crossfade { duration: 0.5 };
        assert!(value.validate().is_err());
        value.scenes[2].composition.transition = Transition::Cut;
        value.scenes[0].composition.transition = Transition::Crossfade { duration: 1.25 };
        value.scenes[1].composition.transition = Transition::Crossfade { duration: 1.0 };
        assert!(value.validate().is_err());
        value.scenes[0].composition.transition = Transition::Crossfade { duration: 1.0 };
        assert!(value.validate().is_ok());
    }
    #[test]
    fn composition_edit_validates_transition_atomically_and_strictly() {
        let mut composition = Composition {
            transition: Transition::Crossfade { duration: 0.5 },
            ..Default::default()
        };
        let updated = apply_composition(SOURCE, 0, composition.clone()).unwrap();
        assert_eq!(
            parse(&updated).unwrap().scenes[0].composition.transition,
            composition.transition
        );
        composition.transition = Transition::Crossfade { duration: 2.0 };
        assert!(apply_composition(&updated, 0, composition).is_err());
        assert_eq!(
            parse(&updated).unwrap().scenes[0].composition.transition,
            Transition::Crossfade { duration: 0.5 }
        );
        for invalid in [
            "type: cut\nduration: 1",
            "type: cut\nduration: null",
            "type: cut\nunexpected: true",
            "type: crossfade\nduration: 1\nunexpected: true",
            "type: dissolve",
        ] {
            assert!(
                serde_yaml::from_str::<Transition>(invalid).is_err(),
                "{invalid}"
            );
        }
        assert_eq!(
            serde_yaml::from_str::<Transition>("type: cut").unwrap(),
            Transition::Cut
        );
    }
}

#[cfg(test)]
mod bone_track_tests {
    use super::*;
    const SOURCE: &str =
        "characters: {A: {asset: a}, B: {asset: b}}\nscenes: [{id: shot, duration: 4, events: []}]";
    #[test]
    fn aggregate_scene_key_budget_and_strict_bone_schema_are_enforced() {
        let mut script = parse(SOURCE).unwrap();
        let character = script.characters["A"].clone();
        script.characters.insert("C".into(), character);
        let keys: Vec<_> = (0..4096)
            .map(|i| ActorKey {
                at: i as f64 / 1024.0,
                ..Default::default()
            })
            .collect();
        for actor in ["A", "B", "C"] {
            for bone in HUMANOID_BONES {
                script.scenes[0]
                    .composition
                    .bone_tracks
                    .entry(actor.into())
                    .or_default()
                    .insert(bone.into(), keys.clone());
            }
        }
        assert!(script.validate().is_err());
        script.scenes[0].composition.bone_tracks.remove("C");
        assert!(script.validate().is_ok());
        let invalid = "characters: {A: {asset: a}}\nscenes: [{id: shot, duration: 4, events: [], composition: {bone_tracks: {A: {head: [{at: 0, unknown: 1}]}}}}]";
        assert!(parse(invalid).is_err());
    }
    #[test]
    fn bone_tracks_roundtrip_atomic_rejection_removal_and_character_cleanup() {
        let keys = vec![
            ActorKey::default(),
            ActorKey {
                at: 4.0,
                rotation: 0.5,
                easing: ActorEasing::Hold,
                ..Default::default()
            },
        ];
        let source = apply_bone_track(SOURCE, 0, "A", "chest", &keys).unwrap();
        assert_eq!(
            parse(&source).unwrap().scenes[0].composition.bone_tracks["A"]["chest"],
            keys
        );
        for (actor, bone) in [("missing", "head"), ("A", "unknown")] {
            assert!(apply_bone_track(&source, 0, actor, bone, &keys).is_err());
        }
        for key in [
            ActorKey {
                at: 4.1,
                ..Default::default()
            },
            ActorKey {
                x: 1000.1,
                ..Default::default()
            },
            ActorKey {
                rotation: f64::NAN,
                ..Default::default()
            },
            ActorKey {
                scale_x: 4.01,
                ..Default::default()
            },
            ActorKey {
                scale_y: 0.09,
                ..Default::default()
            },
        ] {
            assert!(apply_bone_track(&source, 0, "A", "head", &[key]).is_err());
        }
        assert!(apply_bone_track(
            &source,
            0,
            "A",
            "head",
            &[ActorKey::default(), ActorKey::default()]
        )
        .is_err());
        assert!(apply_bone_track(&source, 1, "A", "head", &keys).is_err());
        assert_eq!(
            parse(&source).unwrap().scenes[0].composition.bone_tracks["A"]["chest"],
            keys
        );
        let removed = apply_bone_track(&source, 0, "A", "chest", &[]).unwrap();
        assert!(parse(&removed).unwrap().scenes[0]
            .composition
            .bone_tracks
            .is_empty());
        let deleted = remove_character(&source, "A").unwrap();
        assert!(parse(&deleted).unwrap().scenes[0]
            .composition
            .bone_tracks
            .is_empty());
        assert!(
            apply_scene_settings(&source, 0, parse(&source).unwrap().project, "shot", 3.0).is_err()
        );
    }
}

#[cfg(test)]
mod clip_weight_tests {
    use super::*;
    const SOURCE: &str =
        "characters: {A: {asset: a}, B: {asset: b}}\nscenes: [{id: shot, duration: 4, events: []}]";

    #[test]
    fn missing_defaults_roundtrip_and_atomic_weight_edits() {
        assert!(parse(SOURCE).unwrap().scenes[0]
            .composition
            .clip_weights
            .is_empty());
        let weights = ClipWeights {
            posture: 0.2,
            walk: 0.5,
            gesture: 0.0,
        };
        let source = apply_clip_weights(SOURCE, 0, "A", weights).unwrap();
        assert_eq!(
            parse(&source).unwrap().scenes[0].composition.clip_weights["A"],
            weights
        );
        assert!(apply_clip_weights(&source, 0, "unknown", weights).is_err());
        assert!(apply_clip_weights(&source, 1, "A", weights).is_err());
        for bad in [f64::NAN, f64::INFINITY, -0.1, 1.1] {
            assert!(apply_clip_weights(
                &source,
                0,
                "A",
                ClipWeights {
                    walk: bad,
                    ..weights
                }
            )
            .is_err());
        }
        assert_eq!(
            parse(&source).unwrap().scenes[0].composition.clip_weights["A"],
            weights
        );
        let reset = apply_clip_weights(&source, 0, "A", ClipWeights::default()).unwrap();
        assert!(parse(&reset).unwrap().scenes[0]
            .composition
            .clip_weights
            .is_empty());
        let removed = remove_character(&source, "A").unwrap();
        assert!(parse(&removed).unwrap().scenes[0]
            .composition
            .clip_weights
            .is_empty());
    }

    #[test]
    fn strict_weight_schema_and_actor_validation() {
        let source = |map: &str| {
            format!("characters: {{A: {{asset: a}}}}\nscenes: [{{id: shot, duration: 4, events: [], composition: {{clip_weights: {map}}}}}]")
        };
        let parsed = parse(&source("{A: {walk: 0.25}}")).unwrap();
        assert_eq!(
            parsed.scenes[0].composition.clip_weights["A"],
            ClipWeights {
                walk: 0.25,
                ..Default::default()
            }
        );
        for map in [
            "{unknown: {}}",
            "{A: {walk: true}}",
            "{A: {walk: .nan}}",
            "{A: {walk: .inf}}",
            "{A: {walk: -1}}",
            "{A: {posture: 2}}",
            "{A: {unexpected: 0}}",
        ] {
            assert!(parse(&source(map)).is_err(), "{map}");
        }
    }
}

#[cfg(test)]
mod clip_weight_track_tests {
    use super::*;
    const SOURCE: &str =
        "characters: {A: {asset: a}, B: {asset: b}}\nscenes: [{id: shot, duration: 4, events: []}]";
    fn key(
        time: f64,
        posture: f64,
        walk: f64,
        gesture: f64,
        easing: ActorEasing,
    ) -> ClipWeightKeyframe {
        ClipWeightKeyframe {
            time,
            weights: ClipWeights {
                posture,
                walk,
                gesture,
            },
            easing,
        }
    }
    #[test]
    fn track_sampling_clamps_and_uses_outgoing_easing_independently() {
        let mut composition = Composition::default();
        let fallback = ClipWeights {
            posture: 0.1,
            walk: 0.2,
            gesture: 0.3,
        };
        composition.clip_weights.insert("A".into(), fallback);
        assert_eq!(composition.sample_clip_weights("A", 1.0), fallback);
        let keys = vec![
            key(1.0, 0.0, 1.0, 0.2, ActorEasing::Linear),
            key(3.0, 1.0, 0.0, 0.6, ActorEasing::Hold),
        ];
        composition
            .clip_weight_tracks
            .insert("A".into(), keys.clone());
        assert_eq!(composition.sample_clip_weights("A", 0.0), keys[0].weights);
        assert_eq!(composition.sample_clip_weights("A", 4.0), keys[1].weights);
        let middle = composition.sample_clip_weights("A", 2.0);
        assert_eq!((middle.posture, middle.walk), (0.5, 0.5));
        assert!((middle.gesture - 0.4).abs() < 1e-12);
        composition.clip_weight_tracks.get_mut("A").unwrap()[0].easing = ActorEasing::Smoothstep;
        assert_eq!(composition.sample_clip_weights("A", 1.5).posture, 0.15625);
        composition.clip_weight_tracks.get_mut("A").unwrap()[0].easing = ActorEasing::Hold;
        assert_eq!(composition.sample_clip_weights("A", 2.999).posture, 0.0);
        assert_eq!(composition.sample_clip_weights("A", 3.0), keys[1].weights);
        assert_eq!(
            composition.sample_clip_weights("B", 2.0),
            ClipWeights::default()
        );
        composition
            .clip_weight_tracks
            .insert("A".into(), vec![keys[0].clone()]);
        assert_eq!(composition.sample_clip_weights("A", 4.0), keys[0].weights);
    }
    #[test]
    fn track_edits_roundtrip_reject_invalid_atomically_and_clean_up() {
        let keys = vec![
            key(0.0, 0.0, 0.3, 1.0, ActorEasing::Linear),
            key(4.0, 1.0, 0.8, 0.0, ActorEasing::Smoothstep),
        ];
        let source = apply_clip_weight_track(SOURCE, 0, "A", keys.clone()).unwrap();
        assert_eq!(
            parse(&source).unwrap().scenes[0]
                .composition
                .clip_weight_tracks["A"],
            keys
        );
        assert!(apply_clip_weight_track(&source, 1, "A", keys.clone()).is_err());
        assert!(apply_clip_weight_track(&source, 0, "unknown", keys.clone()).is_err());
        for invalid in [f64::NAN, f64::INFINITY, -0.1, 4.1] {
            let mut bad = keys.clone();
            bad[0].time = invalid;
            assert!(apply_clip_weight_track(&source, 0, "A", bad).is_err());
        }
        for invalid in [f64::NAN, f64::INFINITY, -0.1, 1.1] {
            let mut bad = keys.clone();
            bad[0].weights.walk = invalid;
            assert!(apply_clip_weight_track(&source, 0, "A", bad).is_err());
        }
        for bad in [
            vec![keys[0].clone(), keys[0].clone()],
            vec![keys[1].clone(), keys[0].clone()],
            (0..257)
                .map(|i| key(i as f64 / 100.0, 1.0, 1.0, 1.0, ActorEasing::Linear))
                .collect(),
        ] {
            assert!(apply_clip_weight_track(&source, 0, "A", bad).is_err());
        }
        let boundary: Vec<_> = (0..256)
            .map(|i| key(i as f64 / 100.0, 1.0, 1.0, 1.0, ActorEasing::Linear))
            .collect();
        assert!(apply_clip_weight_track(&source, 0, "A", boundary).is_ok());
        assert_eq!(
            parse(&source).unwrap().scenes[0]
                .composition
                .clip_weight_tracks["A"],
            keys
        );
        assert!(
            parse(&apply_clip_weight_track(&source, 0, "A", vec![]).unwrap())
                .unwrap()
                .scenes[0]
                .composition
                .clip_weight_tracks
                .is_empty()
        );
        assert!(parse(&remove_character(&source, "A").unwrap())
            .unwrap()
            .scenes[0]
            .composition
            .clip_weight_tracks
            .is_empty());
    }
    #[test]
    fn strict_track_yaml_rejects_unknown_fields_and_empty_serialized_tracks() {
        let source = |track: &str| {
            format!("characters: {{A: {{asset: a}}}}\nscenes: [{{id: shot, duration: 4, events: [], composition: {{clip_weight_tracks: {{A: {track}}}}}}}]")
        };
        assert!(parse(&source("[{time: 0, weights: {walk: 0.5}}]")).is_ok());
        for track in [
            "[]",
            "[{time: 0, weights: {}, extra: 1}]",
            "[{time: 0, weights: {extra: 1}}]",
            "[{time: 0, weights: {}, easing: cubic}]",
            "[{time: true, weights: {}}]",
            "[{time: 0}]",
        ] {
            assert!(parse(&source(track)).is_err(), "{track}");
        }
    }
}

#[cfg(test)]
mod animation_library_tests {
    use super::*;
    fn source() -> String {
        "characters: {A: {asset: a}, B: {asset: b}}\nscenes: [{id: source, duration: 4, events: [], composition: {bone_tracks: {A: {head: [{at: 0, x: 2}, {at: 4, x: 4}]}, B: {chest: [{at: 0, y: 3}]}}}}, {id: target, duration: 6, events: [], composition: {bone_tracks: {B: {chest: [{at: 0, y: 9}]}}}}, {id: short, duration: 2, events: []}]".into()
    }
    #[test]
    fn retimed_clip_maps_all_bones_and_preserves_values_and_independent_state() {
        let mut script = parse(&source()).unwrap();
        let keys = [0.0, 1.0, 4.0].map(|at| ActorKey {
            at,
            x: 2.0,
            y: -3.0,
            rotation: 0.7,
            scale_x: 1.2,
            scale_y: 0.8,
            easing: ActorEasing::Smoothstep,
        });
        let tracks: BTreeMap<_, _> = HUMANOID_BONES
            .into_iter()
            .map(|bone| (bone.into(), keys.to_vec()))
            .collect();
        script.scenes[1]
            .composition
            .actor_tracks
            .insert("B".into(), keys.to_vec());
        script.scenes[1].composition.clip_weights.insert(
            "B".into(),
            ClipWeights {
                walk: 0.3,
                ..Default::default()
            },
        );
        script.animation_clips.insert(
            "clip".into(),
            AnimationClip {
                duration: 4.0,
                bone_tracks: tracks.clone(),
            },
        );
        let source = serde_yaml::to_string(&script).unwrap();
        let before = parse(&source).unwrap();
        let result = apply_animation_clip_retimed(&source, 1, "B", "clip", 2.0, 2.0).unwrap();
        let after = parse(&result).unwrap();
        for (bone, original) in &tracks {
            let mapped = &after.scenes[1].composition.bone_tracks["B"][bone];
            for ((key, original), time) in mapped.iter().zip(original).zip([2.0, 2.5, 4.0]) {
                let mut expected = original.clone();
                expected.at = time;
                assert_eq!(key, &expected);
            }
        }
        let mut restored = after.clone();
        restored.scenes[1].composition.bone_tracks =
            before.scenes[1].composition.bone_tracks.clone();
        assert_eq!(serde_yaml::to_string(&restored).unwrap(), source);
        let removed = parse(&remove_animation_clip(&result, "clip").unwrap()).unwrap();
        assert_eq!(
            removed.scenes[1].composition.bone_tracks,
            after.scenes[1].composition.bone_tracks
        );
    }
    #[test]
    fn retimed_clip_compresses_long_clips_without_changing_original_apply() {
        let source = capture_animation_clip(&source(), 0, "A", "clip", false).unwrap();
        assert!(apply_animation_clip(&source, 2, "B", "clip").is_err());
        let compressed = apply_animation_clip_retimed(&source, 2, "B", "clip", 0.5, 1.5).unwrap();
        let compressed = parse(&compressed).unwrap();
        let keys = &compressed.scenes[2].composition.bone_tracks["B"]["head"];
        assert_eq!(keys[0].at, 0.5);
        assert_eq!(keys[1].at, 2.0);
        let original = parse(&apply_animation_clip(&source, 1, "B", "clip").unwrap()).unwrap();
        assert_eq!(
            original.scenes[1].composition.bone_tracks["B"],
            original.animation_clips["clip"].bone_tracks
        );
    }
    #[test]
    fn retimed_clip_rejects_invalid_intervals_references_and_precision_collapse() {
        let source = capture_animation_clip(&source(), 0, "A", "clip", false).unwrap();
        for (at, duration) in [
            (-1.0, 1.0),
            (f64::NAN, 1.0),
            (f64::INFINITY, 1.0),
            (0.0, 0.0),
            (0.0, -1.0),
            (0.0, f64::NAN),
            (0.0, f64::INFINITY),
            (f64::MAX, f64::MAX),
            (5.0, 2.0),
            (1.0, f64::MIN_POSITIVE),
        ] {
            assert!(apply_animation_clip_retimed(&source, 1, "B", "clip", at, duration).is_err());
        }
        for (index, actor, name) in [
            (99, "B", "clip"),
            (1, "missing", "clip"),
            (1, "B", "missing"),
        ] {
            assert!(apply_animation_clip_retimed(&source, index, actor, name, 0.0, 1.0).is_err());
        }
        let mut script = parse(&source).unwrap();
        script
            .animation_clips
            .get_mut("clip")
            .unwrap()
            .bone_tracks
            .get_mut("head")
            .unwrap()
            .insert(
                1,
                ActorKey {
                    at: f64::MIN_POSITIVE,
                    ..Default::default()
                },
            );
        let source = serde_yaml::to_string(&script).unwrap();
        assert!(parse(&source).is_ok());
        let error = apply_animation_clip_retimed(&source, 1, "B", "clip", 1.0, 1.0)
            .unwrap_err()
            .to_string();
        assert!(error.contains("collapse"), "{error}");
        assert_eq!(
            parse(&source).unwrap().animation_clips["clip"].bone_tracks["head"][1].at,
            f64::MIN_POSITIVE
        );
    }
    #[test]
    fn capture_apply_replace_remove_are_independent_and_preserve_other_state() {
        let original = source();
        assert!(parse(&original).unwrap().animation_clips.is_empty());
        let captured = capture_animation_clip(&original, 0, "A", "Head-1", false).unwrap();
        let parsed = parse(&captured).unwrap();
        let clip = parsed.animation_clips["Head-1"].clone();
        assert_eq!(clip.duration, 4.0);
        assert_eq!(
            clip.bone_tracks,
            parsed.scenes[0].composition.bone_tracks["A"]
        );
        assert!(capture_animation_clip(&captured, 0, "B", "Head-1", false).is_err());
        let replaced = capture_animation_clip(&captured, 0, "B", "Head-1", true).unwrap();
        assert!(parse(&replaced).unwrap().animation_clips["Head-1"]
            .bone_tracks
            .contains_key("chest"));
        let same_scene = apply_animation_clip(&captured, 0, "B", "Head-1").unwrap();
        assert_eq!(
            parse(&same_scene).unwrap().scenes[0]
                .composition
                .bone_tracks["A"],
            clip.bone_tracks
        );
        let applied = apply_animation_clip(&captured, 1, "B", "Head-1").unwrap();
        let parsed = parse(&applied).unwrap();
        assert_eq!(
            parsed.scenes[1].composition.bone_tracks["B"],
            clip.bone_tracks
        );
        assert!(!parsed.scenes[1].composition.bone_tracks["B"].contains_key("chest"));
        assert_eq!(
            parsed.scenes[0].composition,
            parse(&captured).unwrap().scenes[0].composition
        );
        let deleted_actor = remove_character(&captured, "A").unwrap();
        assert!(apply_animation_clip(&deleted_actor, 1, "B", "Head-1").is_ok());
        let removed = remove_animation_clip(&applied, "Head-1").unwrap();
        let parsed = parse(&removed).unwrap();
        assert!(parsed.animation_clips.is_empty());
        assert_eq!(
            parsed.scenes[1].composition.bone_tracks["B"],
            clip.bone_tracks
        );
        assert!(remove_animation_clip(&removed, "Head-1").is_err());
        assert!(apply_animation_clip(&captured, 2, "B", "Head-1").is_err());
        assert!(apply_animation_clip(&captured, 1, "unknown", "Head-1").is_err());
        assert!(apply_animation_clip(&captured, 99, "B", "Head-1").is_err());
        assert!(apply_animation_clip(&captured, 1, "B", "missing").is_err());
        for name in ["", "bad name", "é", &"a".repeat(65)] {
            assert!(capture_animation_clip(&original, 0, "A", name, false).is_err());
        }
        assert!(capture_animation_clip(&original, 1, "A", "empty", false).is_err());
    }
    #[test]
    fn library_schema_and_numeric_boundaries_are_strict() {
        let base =
            parse(&capture_animation_clip(&source(), 0, "A", "clip", false).unwrap()).unwrap();
        let invalid = |edit: fn(&mut AnimationClip)| {
            let mut script = base.clone();
            edit(script.animation_clips.get_mut("clip").unwrap());
            assert!(script.validate().is_err());
        };
        for edit in [
            (|clip: &mut AnimationClip| clip.duration = f64::NAN) as fn(&mut AnimationClip),
            |clip| clip.duration = 0.0,
            |clip| clip.duration = 600.001,
            |clip| clip.bone_tracks.clear(),
            |clip| {
                clip.bone_tracks
                    .insert("tail".into(), vec![ActorKey::default()]);
            },
            |clip| {
                clip.bone_tracks.get_mut("head").unwrap().clear();
            },
            |clip| clip.bone_tracks.get_mut("head").unwrap()[0].at = -1.0,
            |clip| clip.bone_tracks.get_mut("head").unwrap()[0].x = f64::INFINITY,
            |clip| clip.bone_tracks.get_mut("head").unwrap()[0].scale_x = 0.0,
            |clip| clip.bone_tracks.get_mut("head").unwrap()[1].at = 0.0,
            |clip| clip.bone_tracks.get_mut("head").unwrap()[1].at = 4.001,
        ] {
            invalid(edit);
        }
        let mut yaml = serde_yaml::to_value(&base).unwrap();
        yaml["animation_clips"]["clip"]["unknown"] = serde_yaml::Value::Bool(true);
        assert!(parse(&serde_yaml::to_string(&yaml).unwrap()).is_err());
        let yaml = serde_yaml::to_string(&base).unwrap();
        assert!(parse(&yaml.replace("bone_tracks:", "unknown_tracks:")).is_err());
        let mut max = base.clone();
        let clip = max.animation_clips["clip"].clone();
        for i in 1..64 {
            max.animation_clips.insert(format!("clip{i}"), clip.clone());
        }
        assert!(max.validate().is_ok());
        max.animation_clips.insert("overflow".into(), clip);
        assert!(max.validate().is_err());
    }
    #[test]
    fn library_key_budget_is_global_and_per_track_is_bounded() {
        let mut script = parse(&source()).unwrap();
        let keys: Vec<_> = (0..4096)
            .map(|i| ActorKey {
                at: i as f64 / 10.0,
                ..ActorKey::default()
            })
            .collect();
        let clip = AnimationClip {
            duration: 600.0,
            bone_tracks: BTreeMap::from([("head".into(), keys.clone())]),
        };
        for i in 0..16 {
            script.animation_clips.insert(format!("c{i}"), clip.clone());
        }
        assert!(script.validate().is_ok());
        script.animation_clips.insert(
            "overflow".into(),
            AnimationClip {
                duration: 1.0,
                bone_tracks: BTreeMap::from([("head".into(), vec![ActorKey::default()])]),
            },
        );
        assert!(script.validate().is_err());
        script.animation_clips.clear();
        let mut too_many = keys;
        too_many.push(ActorKey {
            at: 410.0,
            ..ActorKey::default()
        });
        script.animation_clips.insert(
            "too-many".into(),
            AnimationClip {
                duration: 600.0,
                bone_tracks: BTreeMap::from([("head".into(), too_many)]),
            },
        );
        assert!(script.validate().is_err());
        let long_scene = source().replace("duration: 4", "duration: 601");
        assert!(capture_animation_clip(&long_scene, 0, "A", "too-long", false).is_err());
    }
}

#[cfg(test)]
mod live_clip_instance_tests {
    use super::*;

    fn source() -> String {
        let source = "characters: {A: {asset: a}, B: {asset: b}}\nscenes: [{id: source, duration: 4, events: [], composition: {bone_tracks: {A: {head: [{at: 0, x: 2}, {at: 4, x: 4}]}}}}, {id: target, duration: 6, events: []}]";
        capture_animation_clip(source, 0, "A", "head", false).unwrap()
    }

    fn instance(id: &str) -> ClipInstance {
        ClipInstance {
            id: id.into(),
            clip: "head".into(),
            actor: "B".into(),
            at: 1.0,
            duration: 2.0,
            weight: 1.0,
            blend_mode: ClipBlendMode::Override,
            normalized_group: None,
            fade_in: 0.0,
            fade_out: 0.0,
            weight_keys: Vec::new(),
            looping: false,
            joint_mask: Vec::new(),
        }
    }

    fn weight_key(time: f64, weight: f64, easing: ActorEasing) -> InstanceWeightKey {
        InstanceWeightKey {
            time,
            weight,
            easing,
        }
    }

    const TWO_RIGS: &str = "characters:
  P:
    asset: custom
    rig:
      version: 1
      id: p
      joints: [{id: root, parent: null}, {id: arm, parent: root, x: 5}]
      parts: [{id: a, joint: arm, points: [[0, 0], [2, 0], [0, 2]], color: [1, 2, 3, 255]}]
  Q:
    asset: custom
    rig:
      version: 1
      id: q
      joints: [{id: hip, parent: null}, {id: wing, parent: hip, x: 9}]
      parts: [{id: b, joint: wing, points: [[0, 0], [2, 0], [0, 2]], color: [4, 5, 6, 255]}]
  PLAIN: {asset: x}
scenes:
  - {id: s, duration: 4, events: []}
  - {id: t, duration: 2, events: []}
";
    fn authored() -> String {
        let keys = [
            ActorKey {
                x: 2.0,
                ..ActorKey::default()
            },
            ActorKey {
                at: 2.0,
                x: 4.0,
                rotation: 1.0,
                ..ActorKey::default()
            },
        ];
        apply_joint_track(TWO_RIGS, 0, "P", "arm", &keys).unwrap()
    }
    #[test]
    fn rig_clips_capture_retarget_retime_scale_and_reject_bad_mappings() {
        let source = authored();
        let captured = capture_rig_clip(&source, 0, "P", "wave", false).unwrap();
        let script = parse(&captured).unwrap();
        assert_eq!(script.rig_clips["wave"].duration, 4.0);
        assert_eq!(script.rig_clips["wave"].joint_tracks["arm"].len(), 2);
        // Replacement is explicit; empty captures and bad names fail.
        assert!(capture_rig_clip(&captured, 0, "P", "wave", false).is_err());
        assert!(capture_rig_clip(&captured, 0, "P", "wave", true).is_ok());
        assert!(capture_rig_clip(TWO_RIGS, 0, "P", "none", false).is_err());
        assert!(capture_rig_clip(&source, 0, "P", "bad name", false).is_err());
        // Identity placement onto another rig needs a mapping; unmapped joints are named.
        let error = apply_rig_clip(&captured, 0, "Q", "wave", &RigClipPlacement::default())
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("add a joint mapping") && error.contains("arm"),
            "{error}"
        );
        let placement = RigClipPlacement {
            joint_map: BTreeMap::from([("arm".into(), "wing".into())]),
            translation_scale: 2.0,
            interval: None,
        };
        let applied = apply_rig_clip(&captured, 0, "Q", "wave", &placement).unwrap();
        let q = &parse(&applied).unwrap().scenes[0].composition.joint_tracks["Q"]["wing"];
        assert_eq!(
            (q[0].at, q[0].x, q[1].at, q[1].x, q[1].rotation),
            (0.0, 4.0, 2.0, 8.0, 1.0)
        );
        // The library entry is untouched and the source actor keeps its own track.
        let after = parse(&applied).unwrap();
        assert_eq!(after.rig_clips, parse(&captured).unwrap().rig_clips);
        assert_eq!(
            after.scenes[0].composition.joint_tracks["P"]["arm"][1].x,
            4.0
        );
        // Retiming maps clip time proportionally into an explicit scene interval.
        let retimed = RigClipPlacement {
            interval: Some((1.0, 2.0)),
            ..RigClipPlacement::default()
        };
        let placed = apply_rig_clip(&captured, 0, "P", "wave", &retimed).unwrap();
        let keys = &parse(&placed).unwrap().scenes[0].composition.joint_tracks["P"]["arm"];
        assert_eq!((keys[0].at, keys[1].at), (1.0, 2.0));
        // A clip longer than the scene, bad scale, plain actors and collisions fail.
        assert!(apply_rig_clip(&captured, 1, "P", "wave", &RigClipPlacement::default()).is_err());
        for scale in [0.0, 101.0, f64::NAN] {
            let bad = RigClipPlacement {
                translation_scale: scale,
                ..RigClipPlacement::default()
            };
            assert!(apply_rig_clip(&captured, 0, "P", "wave", &bad).is_err());
        }
        assert!(
            apply_rig_clip(&captured, 0, "PLAIN", "wave", &RigClipPlacement::default()).is_err()
        );
        assert!(
            apply_rig_clip(&captured, 0, "P", "missing", &RigClipPlacement::default()).is_err()
        );
        let overshoot = RigClipPlacement {
            interval: Some((3.5, 1.0)),
            ..RigClipPlacement::default()
        };
        assert!(apply_rig_clip(&captured, 0, "P", "wave", &overshoot).is_err());
        // Removing the definition leaves applied copies; unknown names fail.
        let removed = remove_rig_clip(&applied, "wave").unwrap();
        let after = parse(&removed).unwrap();
        assert!(after.rig_clips.is_empty());
        assert!(after.scenes[0].composition.joint_tracks.contains_key("Q"));
        assert!(remove_rig_clip(&removed, "wave").is_err());
    }
    #[test]
    fn invalid_rig_clip_definitions_fail_script_validation() {
        let valid = capture_rig_clip(&authored(), 0, "P", "wave", false).unwrap();
        for (from, to) in [
            ("duration: 4", "duration: 0"),
            ("duration: 4", "duration: 700"),
            ("at: 2", "at: 5"),
            ("wave:", "bad name:"),
        ] {
            let source = valid.replace(from, to);
            assert_ne!(source, valid, "{from}");
            assert!(parse(&source).is_err(), "{to}");
        }
    }
    #[test]
    fn joint_tracks_roundtrip_apply_remove_and_character_cleanup() {
        let source = "characters:\n  P:\n    asset: custom\n    rig:\n      version: 1\n      id: p\n      joints: [{id: root, parent: null}, {id: arm, parent: root, x: 5}]\n      parts: [{id: a, joint: arm, points: [[0, 0], [2, 0], [0, 2]], color: [1, 2, 3, 255]}]\nscenes:\n  - {id: s, duration: 2, events: []}\n";
        let keys = [
            ActorKey::default(),
            ActorKey {
                at: 2.0,
                rotation: 1.0,
                ..ActorKey::default()
            },
        ];
        let edited = apply_joint_track(source, 0, "P", "arm", &keys).unwrap();
        assert_eq!(
            parse(&edited).unwrap().scenes[0].composition.joint_tracks["P"]["arm"],
            keys
        );
        // Rejected edits leave the source untouched (the caller keeps its text).
        assert!(apply_joint_track(source, 0, "P", "missing", &keys).is_err());
        assert!(apply_joint_track(source, 0, "NOPE", "arm", &keys).is_err());
        assert!(apply_joint_track(
            source,
            0,
            "P",
            "arm",
            &[ActorKey {
                at: 3.0,
                ..ActorKey::default()
            }]
        )
        .is_err());
        let cleared = apply_joint_track(&edited, 0, "P", "arm", &[]).unwrap();
        assert!(parse(&cleared).unwrap().scenes[0]
            .composition
            .joint_tracks
            .is_empty());
        // Removing the only character removes its tracks; a leftover track would be
        // an unknown actor and fail validation, so the edit must have succeeded cleanly.
        let without = remove_character(&edited, "P").unwrap();
        let script = parse(&without).unwrap();
        assert!(script.characters.is_empty());
        assert!(script.scenes[0].composition.joint_tracks.is_empty());
    }
    #[test]
    fn custom_rig_rejects_original_joint_tracks_but_accepts_root_motion() {
        let definition: motion_rig::RigDefinition = serde_yaml::from_str("version: 1\nid: custom\njoints: [{id: root, parent: null}]\nparts: [{id: shape, joint: root, points: [[0, 0], [2, 0], [0, 2]], color: [255, 0, 0, 255]}]").unwrap();
        let mut script = parse(&source()).unwrap();
        script.characters.get_mut("B").unwrap().rig = Some(definition);
        script.scenes[1].composition.actor_tracks.insert(
            "B".into(),
            vec![ActorKey {
                x: 10.0,
                ..ActorKey::default()
            }],
        );
        script.validate().unwrap();
        script.scenes[1]
            .composition
            .clip_weights
            .insert("B".into(), ClipWeights::default());
        script.validate().unwrap();
        script.scenes[1]
            .composition
            .clip_weights
            .get_mut("B")
            .unwrap()
            .posture = 0.5;
        assert!(matches!(script.validate(), Err(Error::Unsupported(_))));
        script.scenes[1].composition.clip_weights.clear();
        script.scenes[1].composition.clip_weight_tracks.insert(
            "B".into(),
            vec![ClipWeightKeyframe {
                time: 0.0,
                weights: ClipWeights::default(),
                easing: ActorEasing::Linear,
            }],
        );
        assert!(matches!(script.validate(), Err(Error::Unsupported(_))));
        script.scenes[1].composition.clip_weight_tracks.clear();
        let valid = serde_yaml::to_string(&script).unwrap();
        assert!(upsert_clip_instance(&valid, 1, instance("unsupported"))
            .unwrap_err()
            .to_string()
            .contains("custom-rig"));
        script.scenes[1].composition.bone_tracks.insert(
            "B".into(),
            BTreeMap::from([("head".into(), vec![ActorKey::default()])]),
        );
        assert!(script
            .validate()
            .unwrap_err()
            .to_string()
            .contains("custom-rig"));
        script.scenes[1].composition.bone_tracks.clear();
        script.scenes[1].events.push(Event::Gesture {
            at: 0.0,
            actor: "B".into(),
            value: "wave".into(),
            duration: 1.0,
            principles: None,
        });
        assert!(matches!(script.validate(), Err(Error::Unsupported(_))));
        let legacy = parse(&source()).unwrap();
        assert!(legacy.characters["A"].rig.is_none());
        assert!(!serde_yaml::to_string(&legacy.characters["A"])
            .unwrap()
            .contains("rig:"));
    }

    #[test]
    fn normalized_group_schema_validation_and_atomic_edits() {
        let source = source();
        let mut first = instance("a");
        first.normalized_group = Some("reach".into());
        let saved = upsert_clip_instance(&source, 1, first.clone()).unwrap();
        let reopened = parse(&saved).unwrap();
        assert_eq!(reopened.scenes[1].composition.clip_instances[0], first);
        assert!(saved.contains("normalized_group: reach"));
        assert!(instance("legacy").normalized_group.is_none());
        let mut second = instance("b");
        second.normalized_group = Some("reach".into());
        let saved = upsert_clip_instance(&saved, 1, second.clone()).unwrap();
        let before = saved.clone();
        for invalid in ["", "two words", "../bad"] {
            let mut bad = second.clone();
            bad.normalized_group = Some(invalid.into());
            assert!(upsert_clip_instance(&saved, 1, bad).is_err());
        }
        let mut bad = second.clone();
        bad.blend_mode = ClipBlendMode::Additive;
        assert!(upsert_clip_instance(&saved, 1, bad).is_err());
        let mut bad = second.clone();
        bad.actor = "A".into();
        assert!(upsert_clip_instance(&saved, 1, bad).is_err());
        let separated = upsert_clip_instance(&saved, 1, instance("gap")).unwrap();
        let mut bad = instance("after");
        bad.normalized_group = Some("reach".into());
        assert!(upsert_clip_instance(&separated, 1, bad).is_err());
        assert_eq!(saved, before);
        assert!(
            parse(&saved.replace("normalized_group: reach", "normalized_group: [reach]")).is_err()
        );
        let legacy = serde_yaml::to_string(&instance("legacy")).unwrap();
        assert!(!legacy.contains("normalized_group"));
    }

    #[test]
    fn looping_masks_default_roundtrip_and_reject_invalid_selections() {
        let source = source();
        let mut layer = instance("masked");
        let original = upsert_clip_instance(&source, 1, layer.clone()).unwrap();
        let without_fields = original
            .lines()
            .filter(|line| {
                !line.trim_start().starts_with("looping:")
                    && !line.trim_start().starts_with("joint_mask:")
            })
            .collect::<Vec<_>>()
            .join("\n");
        assert_eq!(
            parse(&without_fields).unwrap().scenes[1]
                .composition
                .clip_instances[0],
            layer
        );
        layer.looping = true;
        layer.joint_mask = vec!["head".into(), "right_hand".into()];
        let updated = upsert_clip_instance(&source, 1, layer.clone()).unwrap();
        assert_eq!(
            parse(&updated).unwrap().scenes[1]
                .composition
                .clip_instances[0],
            layer
        );
        for mask in [vec!["head", "head"], vec!["unknown"], vec!["head"; 8]] {
            layer.joint_mask = mask.into_iter().map(str::to_owned).collect();
            assert!(upsert_clip_instance(&updated, 1, layer.clone()).is_err());
        }
        assert!(parse(&updated.replace("looping: true", "looping: forever")).is_err());
    }

    #[test]
    fn instance_envelope_samples_products_endpoints_easing_and_seeks() {
        let mut item = instance("envelope");
        item.duration = 4.0;
        item.weight = 0.8;
        for time in [1.0, 1.25, 4.999] {
            assert_eq!(item.sample_weight(time), 0.8);
        }
        for time in [0.0, 5.0, f64::NAN, f64::INFINITY] {
            assert_eq!(item.sample_weight(time), 0.0);
        }
        item.fade_in = 1.0;
        item.fade_out = 1.0;
        item.weight_keys = vec![
            weight_key(1.0, 0.25, ActorEasing::Linear),
            weight_key(3.0, 0.75, ActorEasing::Hold),
        ];
        assert_eq!(item.sample_weight(1.0), 0.0);
        assert_eq!(item.sample_weight(1.5), 0.1);
        assert_eq!(item.sample_weight(3.0), 0.4);
        assert!((item.sample_weight(4.5) - 0.3).abs() < 1e-12);
        assert_eq!(item.sample_weight(2.0), 0.2); // backward seek is stateless
        item.fade_in = 0.0;
        item.fade_out = 0.0;
        item.weight_keys = vec![
            weight_key(0.0, 0.0, ActorEasing::Smoothstep),
            weight_key(4.0, 1.0, ActorEasing::Linear),
        ];
        assert_eq!(item.sample_weight(2.0), 0.125);
        item.weight_keys[0].easing = ActorEasing::Hold;
        assert_eq!(item.sample_weight(4.999), 0.0);
        item.weight_keys[1].time = 2.0;
        assert_eq!(item.sample_weight(3.0), 0.8);
        let mut adjacent = instance("next");
        adjacent.at = 5.0;
        assert_eq!(item.sample_weight(5.0), 0.0);
        assert_eq!(adjacent.sample_weight(5.0), 1.0);
    }

    #[test]
    fn instance_envelopes_validate_even_when_weight_zero_and_edits_are_atomic() {
        let source = source();
        let mut item = instance("envelope");
        item.weight = 0.0;
        for invalid in [f64::NAN, f64::INFINITY, -0.01, 2.01] {
            item.fade_in = invalid;
            assert!(upsert_clip_instance(&source, 1, item.clone()).is_err());
            item.fade_in = 0.0;
            item.fade_out = invalid;
            assert!(upsert_clip_instance(&source, 1, item.clone()).is_err());
            item.fade_out = 0.0;
        }
        item.fade_in = 1.0;
        item.fade_out = 1.01;
        assert!(upsert_clip_instance(&source, 1, item.clone()).is_err());
        item.fade_out = 1.0;
        item.weight_keys = vec![weight_key(2.0, 1.0, ActorEasing::Linear)];
        let valid = upsert_clip_instance(&source, 1, item.clone()).unwrap();
        item.duration = 1.0;
        assert!(upsert_clip_instance(&valid, 1, item.clone()).is_err());
        assert_eq!(
            parse(&valid).unwrap().scenes[1].composition.clip_instances[0].duration,
            2.0
        );
        item.fade_in = 0.0;
        item.fade_out = 0.0;
        item.duration = 2.0;
        for invalid in [f64::NAN, f64::INFINITY, -0.1, 2.01] {
            item.weight_keys = vec![weight_key(invalid, 0.5, ActorEasing::Linear)];
            assert!(upsert_clip_instance(&source, 1, item.clone()).is_err());
        }
        for invalid in [f64::NAN, f64::INFINITY, -0.1, 1.01] {
            item.weight_keys = vec![weight_key(0.0, invalid, ActorEasing::Linear)];
            assert!(upsert_clip_instance(&source, 1, item.clone()).is_err());
        }
        for times in [[1.0, 1.0], [1.0, 0.0]] {
            item.weight_keys = times
                .map(|t| weight_key(t, 1.0, ActorEasing::Linear))
                .to_vec();
            assert!(upsert_clip_instance(&source, 1, item.clone()).is_err());
        }
        for yaml in [
            "{time: 0, weight: 1, unknown: 0}",
            "{time: true, weight: 1}",
            "{time: 0, weight: true}",
            "{time: 0, weight: 1, easing: missing}",
        ] {
            assert!(serde_yaml::from_str::<InstanceWeightKey>(yaml).is_err());
        }
    }

    #[test]
    fn instance_envelope_key_budgets_cover_instance_scene_and_project() {
        let mut script = parse(&source()).unwrap();
        let mut item = instance("keys");
        item.weight_keys = (0..256)
            .map(|i| weight_key(i as f64 / 256.0, 1.0, ActorEasing::Linear))
            .collect();
        script.scenes[1].composition.clip_instances = vec![item.clone()];
        assert!(script.validate().is_ok());
        script.scenes[1].composition.clip_instances[0]
            .weight_keys
            .push(weight_key(2.0, 1.0, ActorEasing::Linear));
        assert!(script.validate().is_err());
        let layers: Vec<_> = (0..32)
            .map(|i| {
                let mut layer = item.clone();
                layer.id = format!("key-{i}");
                layer
            })
            .collect();
        script.scenes[1].composition.clip_instances = layers.clone();
        assert!(script.validate().is_ok());
        let mut extra = item;
        extra.id = "extra".into();
        extra.actor = "A".into();
        script.scenes[1].composition.clip_instances.push(extra);
        assert!(script.validate().is_err());
        script.scenes[1].composition.clip_instances = layers;
        let template = script.scenes[1].clone();
        script.scenes = (0..8)
            .map(|i| {
                let mut scene = template.clone();
                scene.id = format!("scene-{i}");
                scene
            })
            .collect();
        assert!(script.validate().is_ok());
        let mut extra_scene = template;
        extra_scene.id = "over-budget".into();
        script.scenes.push(extra_scene);
        assert!(script.validate().is_err());
    }

    #[test]
    fn blend_modes_default_strict_roundtrip_and_atomic_upsert() {
        let yaml = "{id: a, clip: head, actor: B, at: 0, duration: 1}";
        let legacy: ClipInstance = serde_yaml::from_str(yaml).unwrap();
        assert_eq!(legacy.blend_mode, ClipBlendMode::Override);
        assert!(!serde_yaml::to_string(&legacy)
            .unwrap()
            .contains("blend_mode"));
        for (name, mode) in [
            ("override", ClipBlendMode::Override),
            ("additive", ClipBlendMode::Additive),
        ] {
            let explicit =
                format!("{{id: a, clip: head, actor: B, at: 0, duration: 1, blend_mode: {name}}}");
            let item: ClipInstance = serde_yaml::from_str(&explicit).unwrap();
            assert_eq!(item.blend_mode, mode);
            assert_eq!(
                serde_yaml::from_str::<ClipInstance>(&serde_yaml::to_string(&item).unwrap())
                    .unwrap(),
                item
            );
        }
        for mode in ["Additive", "replace", "null", "1", "{additive: true}"] {
            let invalid =
                format!("{{id: a, clip: head, actor: B, at: 0, duration: 1, blend_mode: {mode}}}");
            assert!(serde_yaml::from_str::<ClipInstance>(&invalid).is_err());
        }
        let original = source();
        let mut additive = instance("add");
        additive.blend_mode = ClipBlendMode::Additive;
        let saved = upsert_clip_instance(&original, 1, additive.clone()).unwrap();
        let saved = upsert_clip_instance(&saved, 1, instance("over")).unwrap();
        let reopened = parse(&saved).unwrap();
        assert_eq!(
            reopened.scenes[1].composition.clip_instances,
            vec![additive.clone(), instance("over")]
        );
        let before = saved.clone();
        additive.duration = 99.0;
        assert!(upsert_clip_instance(&saved, 1, additive).is_err());
        assert_eq!(saved, before);
        assert_eq!(
            parse(&saved).unwrap().scenes[1].composition.clip_instances,
            reopened.scenes[1].composition.clip_instances
        );
    }

    #[test]
    fn strict_instance_schema_defaults_and_required_fields() {
        let source = source();
        assert!(parse(&source).unwrap().scenes[0]
            .composition
            .clip_instances
            .is_empty());
        let yaml = "{id: a, clip: head, actor: B, at: 0, duration: 1}";
        assert_eq!(
            serde_yaml::from_str::<ClipInstance>(yaml).unwrap().weight,
            1.0
        );
        let value: serde_yaml::Value = serde_yaml::from_str(yaml).unwrap();
        for field in ["id", "clip", "actor", "at", "duration"] {
            let mut missing = value.clone();
            missing.as_mapping_mut().unwrap().remove(field);
            assert!(serde_yaml::from_value::<ClipInstance>(missing).is_err());
        }
        for extra in [", unknown: 1", ", weight: true"] {
            assert!(serde_yaml::from_str::<ClipInstance>(&format!(
                "{}{} }}",
                &yaml[..yaml.len() - 1],
                extra
            ))
            .is_err());
        }
    }

    #[test]
    fn instance_validation_rejects_all_invalid_numbers_and_references_even_at_zero_weight() {
        let source = source();
        for invalid in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            for field in 0..3 {
                let mut item = instance("a");
                match field {
                    0 => item.at = invalid,
                    1 => item.duration = invalid,
                    _ => item.weight = invalid,
                }
                assert!(upsert_clip_instance(&source, 1, item).is_err());
            }
        }
        let invalid_edits: [fn(&mut ClipInstance); 11] = [
            |item| item.at = -1.0,
            |item| item.duration = 0.0,
            |item| item.duration = -1.0,
            |item| item.duration = 6.0,
            |item| item.weight = -0.01,
            |item| item.weight = 1.01,
            |item| item.clip = "missing".into(),
            |item| item.actor = "missing".into(),
            |item| item.id = "".into(),
            |item| item.id = "bad id".into(),
            |item| item.id = "x".repeat(65),
        ];
        for edit in invalid_edits {
            let mut item = instance("a");
            item.weight = 0.0;
            edit(&mut item);
            assert!(upsert_clip_instance(&source, 1, item).is_err());
        }
        let mut script = parse(&source).unwrap();
        script.scenes[1].duration = f64::MAX;
        let mut item = instance("a");
        item.at = f64::MAX;
        item.duration = 1.0;
        script.scenes[1].composition.clip_instances = vec![item.clone()];
        assert!(script.validate().is_err()); // precision collapse
        item.duration = f64::MAX;
        script.scenes[1].composition.clip_instances = vec![item];
        assert!(script.validate().is_err()); // overflow
        let mut script = parse(&source).unwrap();
        script.scenes[1].composition.clip_instances = vec![instance("same"), instance("same")];
        assert!(script.validate().is_err());
        let mut endpoint = instance(&"x".repeat(64));
        endpoint.at = 0.0;
        endpoint.duration = 6.0;
        endpoint.weight = 0.0;
        assert!(upsert_clip_instance(&source, 1, endpoint).is_ok());
    }

    #[test]
    fn instance_budgets_include_inactive_zero_weight_layers_at_every_boundary() {
        let mut script = parse(&source()).unwrap();
        for actor in ["C", "D", "E"] {
            script
                .characters
                .insert(actor.into(), script.characters["B"].clone());
        }
        let layers: Vec<_> = (0..128)
            .map(|index| {
                let mut item = instance(&format!("i{index}"));
                item.actor = ["A", "B", "C", "D"][index / 32].into();
                item.weight = 0.0;
                item
            })
            .collect();
        script.scenes[1].composition.clip_instances = layers.clone();
        assert!(script.validate().is_ok());
        script.scenes[1]
            .composition
            .clip_instances
            .push(ClipInstance {
                actor: "E".into(),
                ..instance("overflow")
            });
        assert!(script.validate().is_err());
        script.scenes[1].composition.clip_instances = layers[..32].to_vec();
        assert!(script.validate().is_ok());
        script.scenes[1]
            .composition
            .clip_instances
            .push(ClipInstance {
                actor: "A".into(),
                ..instance("actor_overflow")
            });
        assert!(script.validate().is_err());
        script.scenes.truncate(1);
        script.scenes[0].composition.clip_instances = layers;
        for index in 1..8 {
            let mut scene = script.scenes[0].clone();
            scene.id = format!("scene{index}");
            script.scenes.push(scene);
        }
        assert!(script.validate().is_ok());
        let mut scene = script.scenes[0].clone();
        scene.id = "overflow".into();
        scene.composition.clip_instances = vec![instance("extra")];
        script.scenes.push(scene);
        assert!(script.validate().is_err());
    }

    #[test]
    fn atomic_instance_edits_preserve_layer_order_and_copied_tracks() {
        let source = apply_animation_clip(&source(), 1, "B", "head").unwrap();
        let copied = parse(&source).unwrap().scenes[1]
            .composition
            .bone_tracks
            .clone();
        let source = upsert_clip_instance(&source, 1, instance("first")).unwrap();
        let source = upsert_clip_instance(&source, 1, instance("second")).unwrap();
        let mut changed = instance("first");
        changed.weight = 0.5;
        let source = upsert_clip_instance(&source, 1, changed.clone()).unwrap();
        let script = parse(&source).unwrap();
        assert_eq!(
            script.scenes[1].composition.clip_instances,
            vec![changed, instance("second")]
        );
        let moved = reorder_clip_instance(&source, 1, "first", 1).unwrap();
        assert_eq!(
            parse(&moved).unwrap().scenes[1].composition.clip_instances[0].id,
            "second"
        );
        for (index, id, target) in [(1, "first", 2), (1, "missing", 0), (99, "first", 0)] {
            assert!(reorder_clip_instance(&source, index, id, target).is_err());
        }
        assert!(remove_clip_instance(&source, 1, "missing").is_err());
        assert!(remove_clip_instance(&source, 99, "first").is_err());
        let before = source.clone();
        let mut invalid = instance("first");
        invalid.duration = 99.0;
        assert!(upsert_clip_instance(&source, 1, invalid).is_err());
        assert_eq!(source, before);
        let removed = remove_clip_instance(&moved, 1, "first").unwrap();
        let script = parse(&removed).unwrap();
        assert_eq!(
            script.scenes[1].composition.clip_instances,
            vec![instance("second")]
        );
        assert_eq!(script.scenes[1].composition.bone_tracks, copied);
    }

    #[test]
    fn live_reference_guard_replacement_character_cleanup_and_scene_lifecycle() {
        let source = apply_animation_clip(&source(), 1, "B", "head").unwrap();
        let copied = parse(&source).unwrap().scenes[1]
            .composition
            .bone_tracks
            .clone();
        let source = upsert_clip_instance(&source, 1, instance("live")).unwrap();
        let duplicated = duplicate_scene(&source, 1, "duplicate").unwrap();
        let error = remove_animation_clip(&duplicated, "head")
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("2 instance(s)") && error.contains("target") && error.contains("live")
        );
        assert!(capture_animation_clip(&source, 0, "A", "head", false).is_err());
        let replaced = capture_animation_clip(&source, 1, "B", "head", true).unwrap();
        let script = parse(&replaced).unwrap();
        assert_eq!(script.animation_clips["head"].duration, 6.0);
        assert_eq!(
            script.scenes[1].composition.clip_instances,
            vec![instance("live")]
        );
        assert_eq!(script.scenes[1].composition.bone_tracks, copied);
        // A candidate replacement cannot bypass definition validation.
        let mut invalid = parse(&source).unwrap();
        invalid.scenes[0].duration = 601.0;
        let invalid = serde_yaml::to_string(&invalid).unwrap();
        assert!(capture_animation_clip(&invalid, 0, "A", "head", true).is_err());
        let deleted = remove_scene(&duplicated, 1).unwrap();
        assert_eq!(
            parse(&deleted).unwrap().scenes[1]
                .composition
                .clip_instances,
            vec![instance("live")]
        );
        let no_actor = remove_character(&duplicated, "B").unwrap();
        let script = parse(&no_actor).unwrap();
        assert!(script
            .scenes
            .iter()
            .all(|scene| scene.composition.clip_instances.is_empty()));
        assert!(script.animation_clips.contains_key("head"));
        assert!(remove_animation_clip(&no_actor, "head").is_ok());
        let no_instance = remove_clip_instance(&source, 1, "live").unwrap();
        let deleted = remove_animation_clip(&no_instance, "head").unwrap();
        assert_eq!(
            parse(&deleted).unwrap().scenes[1].composition.bone_tracks,
            copied
        );
    }
}

#[cfg(test)]
mod caption_style_tests {
    use super::*;

    fn source(captions: &str) -> String {
        format!("project: {{title: T, fps: 24, width: 640, height: 360{captions}}}\ncharacters:\n  EMMA: {{asset: a}}\n  ALEX: {{asset: b}}\nscenes:\n  - {{id: s, duration: 5, events: [{{type: speak, actor: EMMA, at: 0, text: Hi, audio: a.wav}}]}}\n")
    }

    #[test]
    fn caption_mode_resolves_over_the_screenplay_style() {
        let on = CaptionStyle::default();
        let off = CaptionStyle {
            enabled: false,
            ..CaptionStyle::default()
        };
        let drawn = |m: CaptionMode, s: Option<&CaptionStyle>| m.resolve(s).unwrap().is_some();
        assert!(drawn(CaptionMode::Follow, Some(&on)));
        assert!(!drawn(CaptionMode::Follow, Some(&off)));
        assert!(!drawn(CaptionMode::Follow, None));
        assert!(drawn(CaptionMode::Show, Some(&on)));
        let shown = CaptionMode::Show.resolve(Some(&off)).unwrap().unwrap();
        assert!(shown.enabled && shown.font_size == off.font_size);
        assert!(!drawn(CaptionMode::Hide, Some(&on)));
        assert!(!drawn(CaptionMode::Hide, None));
        let err = CaptionMode::Show.resolve(None).unwrap_err();
        assert!(err.contains("project.captions"));
        assert_eq!(
            serde_yaml::from_str::<CaptionMode>("hide").unwrap(),
            CaptionMode::Hide
        );
    }

    #[test]
    fn absent_means_no_captions_and_defaults_apply_when_present() {
        assert!(parse(&source("")).unwrap().project.captions.is_none());
        let style = parse(&source(", captions: {}"))
            .unwrap()
            .project
            .captions
            .unwrap();
        assert_eq!(style, CaptionStyle::default());
        assert!(style.enabled && style.uppercase);
    }

    #[test]
    fn per_speaker_colours_and_disable() {
        let script = parse(&source(
            ", captions: {enabled: false, fill: '#ffffff', speaker_fill: {ALEX: '#ffd400'}}",
        ))
        .unwrap();
        let style = script.project.captions.unwrap();
        assert!(!style.enabled);
        assert_eq!(style.fill_for("ALEX"), "#ffd400");
        assert_eq!(style.fill_for("EMMA"), "#ffffff");
    }

    #[test]
    fn invalid_styles_are_rejected_with_actionable_errors() {
        for bad in [
            ", captions: {font_size: 0}",
            ", captions: {font_size: .nan}",
            ", captions: {max_width: 1.5}",
            ", captions: {bottom_margin: 0.9}",
            ", captions: {outline_width: -1}",
            ", captions: {fill: red}",
            ", captions: {background: red}",
            ", captions: {speaker_fill: {NOBODY: '#ffffff'}}",
            ", captions: {speaker_fill: {EMMA: '#ggg000'}}",
        ] {
            let error = parse(&source(bad)).unwrap_err().to_string();
            assert!(error.contains("project.captions"), "{bad}: {error}");
        }
        assert!(parse(&source(", captions: {unknown: 1}")).is_err());
    }
}

#[cfg(test)]
mod local_finnish_voice_boundary_tests {
    use super::*;
    fn source(provider: &str, preset: &str, language: &str) -> String {
        format!("characters:\n  AINO:\n    asset: aino\n    voice: {{provider: {provider}, preset: {preset}, language: {language}, speed: 1}}\nscenes: []\n")
    }
    #[test]
    fn providers_cannot_silently_cross_finnish_and_english_boundaries() {
        assert!(parse(&source("piper", "piper_harri", "fi-fi")).is_ok());
        assert!(parse(&source("system", "Satu", "fi-fi")).is_ok());
        for (provider, preset, language) in [
            ("kokoro", "af_heart", "fi-fi"),
            ("system", "piper_harri", "fi-fi"),
            ("piper", "Satu", "fi-fi"),
            ("piper", "piper_harri", "en-us"),
            ("cloud", "voice", "fi-fi"),
        ] {
            assert!(parse(&source(provider, preset, language)).is_err());
        }
    }
}
