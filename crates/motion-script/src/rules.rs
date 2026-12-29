//! Reusable, conditional animation rules.
//!
//! A rule is declarative data: a trigger (an authored event kind, a fixed
//! scene time or a logged key press), optional conditions and one bounded
//! effect. Expansion is a pure, deterministic function from a validated
//! [`Script`] (and, optionally, an [`EventLog`] of external input) to an ordinary
//! script whose compositions contain the generated clip instances and camera keys. Rules fire only on
//! authored events, fixed times and logged key presses, never on their own
//! outputs, so recursion and cycles cannot occur. There is no scripting language
//! and no runtime evaluation.
//!
//! Authored work wins over rules: an output that collides with authored data or
//! with a higher-ranked rule is left out and reported as suppressed, with its
//! cause, in the [`Provenance`] of its [`RuleFiring`]. It is never an error.
use crate::event_log::{valid_key, EventLog, EventLogError, ExternalEvent, MAX_KEY_NAME};
use crate::{
    camera_preset_keys, valid_clip_name, validate_emotion, CameraKey, CameraPreset, ClipBlendMode,
    ClipInstance, Error, Event, Script,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

/// Maximum named rules per screenplay.
pub const MAX_RULES: usize = 64;
/// Maximum generated outputs (clip instances plus camera segments) per scene.
pub const MAX_RULE_OUTPUTS_PER_SCENE: usize = 128;
/// Maximum generated outputs across the whole screenplay.
pub const MAX_RULE_OUTPUTS: usize = 1024;
/// Rule names are valid clip identifiers of at most this length, so generated
/// instance IDs (`r_<rule>_<n>`) stay within the 64-character identifier limit.
pub const MAX_RULE_NAME: usize = 40;

/// Event kind (or fixed time) that fires a rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuleTrigger {
    Emotion,
    Speak,
    Gesture,
    Move,
    /// Fires once per scene at `at`.
    Time,
    /// Fires on each logged key press ([`ExternalEvent::Key`]) in the scene;
    /// `value` optionally names the key. Without an event log it never fires.
    Key,
}

/// Camera template used by a camera effect; same geometry as [`CameraPreset`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuleCameraPreset {
    PushIn,
    PullOut,
    PanLeft,
    PanRight,
}

impl RuleCameraPreset {
    fn preset(self) -> CameraPreset {
        match self {
            Self::PushIn => CameraPreset::PushIn,
            Self::PullOut => CameraPreset::PullOut,
            Self::PanLeft => CameraPreset::PanLeft,
            Self::PanRight => CameraPreset::PanRight,
        }
    }
}

fn one() -> f64 {
    1.0
}

/// Conditions that must all hold; an empty condition always holds.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RuleCondition {
    /// Scene IDs in which the rule may fire; empty means every scene.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub scenes: Vec<String>,
    /// Subject actor: the event's actor, or for `time` triggers the actor the
    /// condition (and, by default, the effect) refers to.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub actor: Option<String>,
    /// Subject actor's emotion at the trigger time (latest `emotion` event at or
    /// before it, `neutral` if none).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub emotion: Option<String>,
    /// Inclusive lower bound on the trigger time, in scene seconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<f64>,
    /// Exclusive upper bound on the trigger time, in scene seconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub until: Option<f64>,
    // The rule-level `priority` and `enabled` keys, reached through
    // [`Rule::priority`] and [`Rule::enabled`]. They live here, unserialized,
    // so that `Rule` literals written before these keys still compile; they are
    // not part of the `when` schema.
    #[serde(skip)]
    priority: i32,
    #[serde(skip)]
    disabled: bool,
}

/// Bounded effect that maps onto an existing composition capability.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum RuleEffect {
    /// Add a live clip instance for the target actor (original rig only).
    Clip {
        clip: String,
        /// Defaults to the trigger actor, then `when.actor`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        actor: Option<String>,
        /// Seconds after the trigger time.
        #[serde(default)]
        offset: f64,
        duration: f64,
        #[serde(default = "one")]
        weight: f64,
        #[serde(default, skip_serializing_if = "ClipBlendMode::is_override")]
        blend_mode: ClipBlendMode,
        #[serde(default)]
        fade_in: f64,
        #[serde(default)]
        fade_out: f64,
    },
    /// Add two camera keys using a preset over `[trigger + offset, + duration]`.
    Camera {
        preset: RuleCameraPreset,
        #[serde(default)]
        offset: f64,
        duration: f64,
    },
}

/// One named reusable rule.
///
/// In YAML a rule may also carry `priority` (integer, default 0, higher wins)
/// and `enabled` (default true); see [`Rule::priority`] and [`Rule::enabled`].
/// Both are omitted when default.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(from = "RuleDocument", into = "RuleDocument")]
pub struct Rule {
    pub on: RuleTrigger,
    /// Emotion or gesture name the triggering event must carry.
    pub value: Option<String>,
    /// Scene time for `time` triggers.
    pub at: Option<f64>,
    pub condition: RuleCondition,
    pub effect: RuleEffect,
}

impl Rule {
    /// Rank among rules: a higher priority wins a collision and layers its clips
    /// on top. Equal priorities order by rule name.
    pub fn priority(&self) -> i32 {
        self.condition.priority
    }
    /// A disabled rule is still validated but produces no output.
    pub fn enabled(&self) -> bool {
        !self.condition.disabled
    }
    pub fn set_priority(&mut self, priority: i32) {
        self.condition.priority = priority;
    }
    pub fn set_enabled(&mut self, enabled: bool) {
        self.condition.disabled = !enabled;
    }
    /// Whether the rule needs `priority` or `enabled`, which older builds reject.
    pub fn uses_precedence_keys(&self) -> bool {
        self.priority() != 0 || !self.enabled()
    }
}

/// The YAML shape of [`Rule`].
#[derive(Serialize, Deserialize)]
#[serde(rename = "Rule", deny_unknown_fields)]
struct RuleDocument {
    on: RuleTrigger,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    value: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    at: Option<f64>,
    #[serde(default, rename = "when", skip_serializing_if = "is_default")]
    condition: RuleCondition,
    #[serde(rename = "then")]
    effect: RuleEffect,
    #[serde(default, skip_serializing_if = "is_zero")]
    priority: i32,
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    enabled: bool,
}

impl From<RuleDocument> for Rule {
    fn from(document: RuleDocument) -> Self {
        let mut rule = Rule {
            on: document.on,
            value: document.value,
            at: document.at,
            condition: document.condition,
            effect: document.effect,
        };
        rule.set_priority(document.priority);
        rule.set_enabled(document.enabled);
        rule
    }
}

impl From<Rule> for RuleDocument {
    fn from(mut rule: Rule) -> Self {
        let (priority, enabled) = (rule.priority(), rule.enabled());
        rule.set_priority(0);
        rule.set_enabled(true);
        RuleDocument {
            on: rule.on,
            value: rule.value,
            at: rule.at,
            condition: rule.condition,
            effect: rule.effect,
            priority,
            enabled,
        }
    }
}

fn is_default(condition: &RuleCondition) -> bool {
    *condition == RuleCondition::default()
}
fn is_zero(priority: &i32) -> bool {
    *priority == 0
}
fn yes() -> bool {
    true
}
fn is_true(enabled: &bool) -> bool {
    *enabled
}

/// Typed rule failure; converts to [`Error`] (`Unsupported` stays `Unsupported`).
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum RuleError {
    #[error("rule {rule}: unknown {kind} {name}")]
    UnknownReference {
        rule: String,
        kind: &'static str,
        name: String,
    },
    #[error("unsupported: {0}")]
    Unsupported(String),
    #[error("rules conflict: {0}")]
    Conflict(String),
    #[error("rule bound exceeded: {0}")]
    Bound(String),
    #[error("rule {rule}: {message}")]
    Invalid { rule: String, message: String },
    #[error("event log: {0}")]
    EventLog(#[from] EventLogError),
}

impl From<RuleError> for Error {
    fn from(error: RuleError) -> Self {
        match error {
            RuleError::Unsupported(message) => Error::Unsupported(message),
            RuleError::EventLog(e @ EventLogError::UnsupportedVersion(_)) => {
                Error::Unsupported(e.to_string())
            }
            other => Error::Validation(other.to_string()),
        }
    }
}

fn invalid(rule: &str, message: impl Into<String>) -> RuleError {
    RuleError::Invalid {
        rule: rule.into(),
        message: message.into(),
    }
}

/// Report unsupported trigger/effect/preset names explicitly before typed decoding.
pub(crate) fn precheck(document: &serde_yaml::Value) -> Result<(), Error> {
    let Some(rules) = document
        .get("rules")
        .and_then(serde_yaml::Value::as_mapping)
    else {
        return Ok(());
    };
    let check = |value: Option<&serde_yaml::Value>, what: &str, ok: &[&str]| match value
        .and_then(serde_yaml::Value::as_str)
    {
        Some(name) if !ok.contains(&name) => Err(Error::Unsupported(format!(
            "rule {what} {name}: supported values are {}",
            ok.join(", ")
        ))),
        _ => Ok(()),
    };
    for rule in rules.values() {
        check(
            rule.get("on"),
            "trigger",
            &["emotion", "speak", "gesture", "move", "time", "key"],
        )?;
        let then = rule.get("then");
        check(
            then.and_then(|t| t.get("type")),
            "effect",
            &["clip", "camera"],
        )?;
        check(
            then.and_then(|t| t.get("preset")),
            "camera preset",
            &["push_in", "pull_out", "pan_left", "pan_right"],
        )?;
    }
    Ok(())
}

struct Firing<'a> {
    time: f64,
    actor: Option<&'a str>,
    source: FiringSource,
}

/// What produced one rule firing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FiringSource {
    /// Authored event at this index of the scene's `events`.
    Authored(usize),
    /// The rule's fixed `at` time.
    Time,
    /// Event at this index of the [`EventLog`]'s `events`.
    Logged(usize),
}

/// What authored an output. Only user rules exist today.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Origin {
    /// The rule of this name under `rules:`.
    UserRule(String),
}

/// The trigger an output hangs on. It does not depend on the generated
/// `r_<rule>_<n>` numbering, which shifts when earlier triggers are added.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Anchor {
    pub scene: String,
    /// Subject actor; `None` for a `time` or `key` camera rule without one.
    pub actor: Option<String>,
    pub trigger: RuleTrigger,
    /// Trigger time as a project frame (rounded to nearest).
    pub frame: u64,
    /// Position among the scene's triggers of the same kind, actor and frame.
    pub ordinal: u32,
}

/// Why the output exists, for the user interface to word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ReasonCode {
    EmotionChange,
    Speech,
    Gesture,
    Movement,
    SceneTime,
    KeyPress,
}

impl From<RuleTrigger> for ReasonCode {
    fn from(trigger: RuleTrigger) -> Self {
        match trigger {
            RuleTrigger::Emotion => Self::EmotionChange,
            RuleTrigger::Speak => Self::Speech,
            RuleTrigger::Gesture => Self::Gesture,
            RuleTrigger::Move => Self::Movement,
            RuleTrigger::Time => Self::SceneTime,
            RuleTrigger::Key => Self::KeyPress,
        }
    }
}

/// What a suppressed output collided with.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum Suppression {
    /// An authored camera key inside the camera span, at this scene time.
    AuthoredCameraKey { at: f64 },
    /// An authored clip instance already has the generated ID.
    AuthoredClipId { id: String },
    /// The camera span overlaps an applied output of this higher-ranked rule
    /// (or an earlier output of the same rule).
    Rule { name: String },
    /// The scene's camera is locked (`composition.camera_lock`).
    CameraLocked,
}

/// Whether an output is in the expanded script.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum Status {
    Applied,
    Suppressed { by: Suppression },
}

/// Where one rule output came from and what happened to it.
#[derive(Debug, Clone, PartialEq)]
pub struct Provenance {
    pub origin: Origin,
    pub anchor: Anchor,
    pub reason: ReasonCode,
    pub status: Status,
}

/// One rule firing whose conditions held, in expansion order.
#[derive(Debug, Clone, PartialEq)]
pub struct RuleFiring {
    pub scene: String,
    pub rule: String,
    /// Trigger time in scene seconds, before the effect offset.
    pub time: f64,
    pub source: FiringSource,
    /// Generated clip instance ID; `None` for a camera effect or a suppressed
    /// output.
    pub clip_instance: Option<String>,
    pub provenance: Provenance,
}

/// Expanded script plus the firings that produced its rule outputs.
#[derive(Debug, Clone)]
pub struct RuleExpansion {
    pub script: Script,
    pub firings: Vec<RuleFiring>,
}

impl Script {
    /// Expand rules into an ordinary script (rules cleared) and validate the result.
    ///
    /// Output order is deterministic. Rules rank by descending priority, then
    /// ascending name; firings by ascending trigger time and authored event
    /// order. Generated clip instances are appended after authored ones, lowest
    /// priority first and by name within a priority, with IDs `r_<rule>_<n>`
    /// (`n` from 1 per rule and scene), so priority and then name control
    /// override layering. A camera output that collides with an authored key or
    /// a higher-ranked camera output, and a clip output whose ID is authored,
    /// are suppressed. Preview, seek and export all evaluate this one expanded
    /// script. `key` rules do not fire here; use
    /// [`Script::expand_rules_with_events`].
    pub fn expand_rules(&self) -> Result<Script, RuleError> {
        self.expand(None).map(|expansion| expansion.script)
    }

    /// [`Script::expand_rules`] with every firing and its [`Provenance`],
    /// applied and suppressed, in rank order per scene.
    pub fn expand_rules_with_provenance(&self) -> Result<RuleExpansion, RuleError> {
        self.expand(None)
    }

    /// Expand rules with external input from `log`, which is validated against
    /// this script first ([`EventLog::validate_for`]).
    ///
    /// Ordering is the same as [`Script::expand_rules`]; `key` rules fire on the
    /// scene's logged key presses in log order (sample order within a scene).
    /// With a log that contains no key presses the script equals
    /// `expand_rules()`. Logged events never create facts that other rules
    /// match, so expansion cannot chain.
    pub fn expand_rules_with_events(&self, log: &EventLog) -> Result<RuleExpansion, RuleError> {
        log.validate_for(self)?;
        self.expand(Some(log))
    }

    fn expand(&self, log: Option<&EventLog>) -> Result<RuleExpansion, RuleError> {
        let mut out = self.clone();
        out.rules.clear();
        let mut trace = Vec::new();
        if self.rules.is_empty() {
            out.validate().map_err(base_error)?;
            return Ok(RuleExpansion {
                script: out,
                firings: trace,
            });
        }
        if self.rules.len() > MAX_RULES {
            return Err(RuleError::Bound(format!("more than {MAX_RULES} rules")));
        }
        for (name, rule) in &self.rules {
            self.check_rule(name, rule)?;
        }
        // Stable sort: equal priorities keep the map's name order.
        let mut ranked: Vec<(&String, &Rule)> =
            self.rules.iter().filter(|(_, r)| r.enabled()).collect();
        ranked.sort_by_key(|(_, rule)| std::cmp::Reverse(rule.priority()));
        let fps = f64::from(self.project.fps);
        let frame_of = |time: f64| (time * fps).round() as u64;
        let mut total = 0usize;
        for scene in &mut out.scenes {
            let original = self.scenes.iter().find(|s| s.id == scene.id).unwrap();
            let mut order: Vec<usize> = (0..original.events.len()).collect();
            order.sort_by(|a, b| {
                original.events[*a]
                    .actor_time()
                    .0
                    .total_cmp(&original.events[*b].actor_time().0)
            });
            // Emotion history per actor in time order (stable for equal times), so
            // a condition lookup is a binary search instead of a full scan.
            let mut emotions: BTreeMap<&str, Vec<(f64, &str)>> = BTreeMap::new();
            for index in &order {
                if let Event::Emotion {
                    at, actor, value, ..
                } = &original.events[*index]
                {
                    emotions.entry(actor).or_default().push((*at, value));
                }
            }
            // Ordinal of each authored event among those of its kind, actor
            // and frame.
            let mut ordinals = vec![0u32; original.events.len()];
            let mut seen = HashMap::new();
            for index in &order {
                let event = &original.events[*index];
                let (time, actor) = event.actor_time();
                let next = seen
                    .entry((std::mem::discriminant(event), actor, frame_of(time)))
                    .or_insert(0u32);
                ordinals[*index] = *next;
                *next += 1;
            }
            let mut generated: Vec<(i32, ClipInstance)> = Vec::new();
            let mut scene_outputs = 0usize;
            let mut camera_spans: Vec<(f64, f64, String)> = Vec::new();
            let mut new_camera: Vec<CameraKey> = Vec::new();
            let authored_ids: std::collections::BTreeSet<&str> = original
                .composition
                .clip_instances
                .iter()
                .map(|i| i.id.as_str())
                .collect();
            for &(name, rule) in &ranked {
                if !rule.condition.scenes.is_empty() && !rule.condition.scenes.contains(&scene.id) {
                    continue;
                }
                let mut firings = Vec::new();
                if rule.on == RuleTrigger::Time {
                    let at = rule.at.expect("checked");
                    if at < original.duration {
                        firings.push(Firing {
                            time: at,
                            actor: rule
                                .condition
                                .actor
                                .as_deref()
                                .or(effect_actor(&rule.effect)),
                            source: FiringSource::Time,
                        });
                    }
                } else if rule.on == RuleTrigger::Key {
                    let Some(log) = log else { continue };
                    for (index, event) in log.scene_events(&scene.id) {
                        if let ExternalEvent::Key { key } = &event.value {
                            if rule.value.as_ref().is_none_or(|v| v == key) {
                                firings.push(Firing {
                                    time: log.seconds(event.sample),
                                    actor: rule
                                        .condition
                                        .actor
                                        .as_deref()
                                        .or(effect_actor(&rule.effect)),
                                    source: FiringSource::Logged(index),
                                });
                            }
                        }
                    }
                } else {
                    for index in &order {
                        let event = &original.events[*index];
                        let matched = match (rule.on, event) {
                            (RuleTrigger::Emotion, Event::Emotion { value, .. })
                            | (RuleTrigger::Gesture, Event::Gesture { value, .. }) => {
                                rule.value.as_ref().is_none_or(|v| v == value)
                            }
                            (RuleTrigger::Speak, Event::Speak { .. })
                            | (RuleTrigger::Move, Event::Move { .. }) => true,
                            _ => false,
                        };
                        if matched {
                            let (time, actor) = event.actor_time();
                            firings.push(Firing {
                                time,
                                actor: Some(actor),
                                source: FiringSource::Authored(*index),
                            });
                        }
                    }
                }
                let mut n = 0usize;
                let mut key_ordinals: BTreeMap<u64, u32> = BTreeMap::new();
                for firing in firings {
                    let frame = frame_of(firing.time);
                    let ordinal = match firing.source {
                        FiringSource::Authored(index) => ordinals[index],
                        FiringSource::Time => 0,
                        // Counted over every matching press, before conditions.
                        FiringSource::Logged(_) => {
                            let next = key_ordinals.entry(frame).or_default();
                            *next += 1;
                            *next - 1
                        }
                    };
                    if !condition_holds(name, rule, &emotions, &firing)? {
                        continue;
                    }
                    n += 1;
                    scene_outputs += 1;
                    total += 1;
                    if scene_outputs > MAX_RULE_OUTPUTS_PER_SCENE || total > MAX_RULE_OUTPUTS {
                        return Err(RuleError::Bound(format!(
                            "rule outputs exceed {MAX_RULE_OUTPUTS_PER_SCENE} per scene or {MAX_RULE_OUTPUTS} per screenplay (scene {})",
                            scene.id
                        )));
                    }
                    let start = firing.time
                        + match &rule.effect {
                            RuleEffect::Clip { offset, .. } | RuleEffect::Camera { offset, .. } => {
                                *offset
                            }
                        };
                    let mut status = Status::Applied;
                    let clip_instance = match &rule.effect {
                        RuleEffect::Clip {
                            clip,
                            actor,
                            duration,
                            weight,
                            blend_mode,
                            fade_in,
                            fade_out,
                            ..
                        } => {
                            let target = actor
                                .as_deref()
                                .or(firing.actor)
                                .ok_or_else(|| invalid(name, "clip effect has no target actor"))?;
                            if !self.characters.contains_key(target) {
                                return Err(RuleError::UnknownReference {
                                    rule: name.clone(),
                                    kind: "actor",
                                    name: target.into(),
                                });
                            }
                            let id = format!("r_{name}_{n}");
                            // Generated IDs are unique among themselves, so a
                            // taken ID is an authored one.
                            if authored_ids.contains(id.as_str()) {
                                status = Status::Suppressed {
                                    by: Suppression::AuthoredClipId { id },
                                };
                                None
                            } else {
                                let instance = ClipInstance {
                                    id: id.clone(),
                                    clip: clip.clone(),
                                    actor: target.into(),
                                    at: start,
                                    duration: *duration,
                                    weight: *weight,
                                    blend_mode: *blend_mode,
                                    normalized_group: None,
                                    fade_in: *fade_in,
                                    fade_out: *fade_out,
                                    weight_keys: vec![],
                                    looping: false,
                                    joint_mask: vec![],
                                };
                                generated.push((rule.priority(), instance));
                                Some(id)
                            }
                        }
                        RuleEffect::Camera {
                            preset, duration, ..
                        } => {
                            let end = start + duration;
                            if !start.is_finite() || start < 0.0 || !end.is_finite() {
                                return Err(invalid(name, "camera span must be finite and >= 0"));
                            }
                            let authored = original
                                .composition
                                .camera
                                .iter()
                                .filter(|k| k.at >= start && k.at <= end)
                                .map(|k| k.at)
                                .min_by(f64::total_cmp);
                            let other = camera_spans
                                .iter()
                                .find(|(s, e, _)| start <= *e && *s <= end);
                            if original.composition.camera_lock {
                                status = Status::Suppressed {
                                    by: Suppression::CameraLocked,
                                };
                            } else if let Some(at) = authored {
                                status = Status::Suppressed {
                                    by: Suppression::AuthoredCameraKey { at },
                                };
                            } else if let Some((_, _, other)) = other {
                                status = Status::Suppressed {
                                    by: Suppression::Rule {
                                        name: other.clone(),
                                    },
                                };
                            } else {
                                camera_spans.push((start, end, name.clone()));
                                let keys = camera_preset_keys(preset.preset(), *duration)
                                    .map_err(|e| invalid(name, e.to_string()))?;
                                new_camera.extend(keys.into_iter().map(|mut k| {
                                    k.at += start;
                                    k
                                }));
                            }
                            None
                        }
                    };
                    trace.push(RuleFiring {
                        scene: scene.id.clone(),
                        rule: name.clone(),
                        time: firing.time,
                        source: firing.source,
                        clip_instance,
                        provenance: Provenance {
                            origin: Origin::UserRule(name.clone()),
                            anchor: Anchor {
                                scene: scene.id.clone(),
                                actor: firing.actor.map(str::to_owned),
                                trigger: rule.on,
                                frame,
                                ordinal,
                            },
                            reason: rule.on.into(),
                            status,
                        },
                    });
                }
            }
            // Later instances override earlier ones: lowest priority first.
            // Stable, so equal priorities keep name order.
            generated.sort_by_key(|(priority, _)| *priority);
            scene
                .composition
                .clip_instances
                .extend(generated.into_iter().map(|(_, instance)| instance));
            if !new_camera.is_empty() {
                scene.composition.camera.extend(new_camera);
                scene
                    .composition
                    .camera
                    .sort_by(|a, b| a.at.total_cmp(&b.at));
            }
        }
        out.validate().map_err(base_error)?;
        Ok(RuleExpansion {
            script: out,
            firings: trace,
        })
    }

    fn check_rule(&self, name: &str, rule: &Rule) -> Result<(), RuleError> {
        if !valid_clip_name(name) || name.len() > MAX_RULE_NAME {
            return Err(invalid(
                name,
                format!("name must be 1..{MAX_RULE_NAME} ASCII letters, digits, '_' or '-'"),
            ));
        }
        let finite = |v: f64| v.is_finite();
        match rule.on {
            RuleTrigger::Time => {
                if rule.value.is_some() {
                    return Err(invalid(name, "time triggers do not take a value"));
                }
                if !rule.at.is_some_and(|at| finite(at) && at >= 0.0) {
                    return Err(invalid(name, "time trigger requires finite at >= 0"));
                }
            }
            on => {
                if rule.at.is_some() {
                    return Err(invalid(name, "only time triggers take at"));
                }
                match (on, rule.value.as_deref()) {
                    (_, None) => {}
                    (RuleTrigger::Key, Some(v)) => {
                        if !valid_key(v) {
                            return Err(invalid(
                                name,
                                format!("key value must be 1..{MAX_KEY_NAME} ASCII letters, digits, '_' or '-'"),
                            ));
                        }
                    }
                    (RuleTrigger::Emotion, Some(v)) => validate_emotion(v).map_err(base_error)?,
                    (RuleTrigger::Gesture, Some(v)) => {
                        if motion_animation::Gesture::parse(v).is_none() {
                            return Err(RuleError::Unsupported(format!(
                                "rule {name}: gesture {v}: supported gestures are {}",
                                motion_animation::GESTURES.join(", ")
                            )));
                        }
                    }
                    _ => {
                        return Err(invalid(
                            name,
                            "value applies only to emotion, gesture and key",
                        ))
                    }
                }
            }
        }
        let condition = &rule.condition;
        for scene in &condition.scenes {
            if !self.scenes.iter().any(|s| &s.id == scene) {
                return Err(RuleError::UnknownReference {
                    rule: name.into(),
                    kind: "scene",
                    name: scene.clone(),
                });
            }
        }
        if let Some(actor) = &condition.actor {
            if !self.characters.contains_key(actor) {
                return Err(RuleError::UnknownReference {
                    rule: name.into(),
                    kind: "actor",
                    name: actor.clone(),
                });
            }
        }
        if let Some(emotion) = &condition.emotion {
            validate_emotion(emotion).map_err(base_error)?;
        }
        for bound in [condition.from, condition.until].into_iter().flatten() {
            if !finite(bound) || bound < 0.0 {
                return Err(invalid(name, "from/until require finite values >= 0"));
            }
        }
        if let (Some(from), Some(until)) = (condition.from, condition.until) {
            if until <= from {
                return Err(invalid(name, "until must be greater than from"));
            }
        }
        match &rule.effect {
            RuleEffect::Clip {
                clip,
                actor,
                offset,
                duration,
                ..
            } => {
                if !self.animation_clips.contains_key(clip) {
                    return Err(RuleError::UnknownReference {
                        rule: name.into(),
                        kind: "clip",
                        name: clip.clone(),
                    });
                }
                if let Some(actor) = actor {
                    if !self.characters.contains_key(actor) {
                        return Err(RuleError::UnknownReference {
                            rule: name.into(),
                            kind: "actor",
                            name: actor.clone(),
                        });
                    }
                }
                if rule.on == RuleTrigger::Time && condition.actor.is_none() && actor.is_none() {
                    return Err(invalid(name, "time trigger with a clip needs an actor"));
                }
                if rule.on == RuleTrigger::Key && condition.actor.is_none() && actor.is_none() {
                    return Err(invalid(name, "key trigger with a clip needs an actor"));
                }
                if !finite(*offset) || !finite(*duration) || *duration <= 0.0 {
                    return Err(invalid(
                        name,
                        "offset and duration must be finite, duration > 0",
                    ));
                }
            }
            RuleEffect::Camera {
                offset, duration, ..
            } => {
                if !finite(*offset) || !finite(*duration) || *duration <= 0.0 {
                    return Err(invalid(
                        name,
                        "offset and duration must be finite, duration > 0",
                    ));
                }
            }
        }
        if condition.emotion.is_some()
            && matches!(rule.on, RuleTrigger::Time | RuleTrigger::Key)
            && condition.actor.is_none()
            && effect_actor(&rule.effect).is_none()
        {
            return Err(invalid(
                name,
                if rule.on == RuleTrigger::Time {
                    "emotion condition on a time trigger needs an actor"
                } else {
                    "emotion condition on a key trigger needs an actor"
                },
            ));
        }
        Ok(())
    }
}

fn condition_holds(
    name: &str,
    rule: &Rule,
    emotions: &BTreeMap<&str, Vec<(f64, &str)>>,
    firing: &Firing<'_>,
) -> Result<bool, RuleError> {
    let c = &rule.condition;
    if c.from.is_some_and(|from| firing.time < from)
        || c.until.is_some_and(|until| firing.time >= until)
    {
        return Ok(false);
    }
    if let Some(actor) = &c.actor {
        if firing.actor != Some(actor.as_str()) {
            return Ok(false);
        }
    }
    if let Some(wanted) = &c.emotion {
        let subject = firing
            .actor
            .ok_or_else(|| invalid(name, "emotion condition needs a subject actor"))?;
        // Latest emotion event at or before the trigger time; `neutral` if none.
        let current = emotions.get(subject).map_or("neutral", |history| {
            let seen = history.partition_point(|(at, _)| *at <= firing.time);
            seen.checked_sub(1).map_or("neutral", |i| history[i].1)
        });
        if current != wanted {
            return Ok(false);
        }
    }
    Ok(true)
}

fn effect_actor(effect: &RuleEffect) -> Option<&str> {
    match effect {
        RuleEffect::Clip { actor, .. } => actor.as_deref(),
        RuleEffect::Camera { .. } => None,
    }
}

fn base_error(error: Error) -> RuleError {
    match error {
        Error::Unsupported(message) => RuleError::Unsupported(message),
        Error::Validation(message) => {
            RuleError::Conflict(format!("expanded screenplay invalid: {message}"))
        }
        Error::Syntax(error) => {
            RuleError::Conflict(format!("expanded screenplay invalid: {error}"))
        }
    }
}

/// Rule map alias used by [`Script`].
pub type Rules = BTreeMap<String, Rule>;

#[cfg(test)]
#[path = "rules_tests.rs"]
mod tests;
