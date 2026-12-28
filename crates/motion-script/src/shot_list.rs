//! The shots of a screenplay, for the storyboard, the animatic and shot status.
//!
//! A shot starts at every scene start, at every hard cut (two camera keys less
//! than half a frame apart, which is how the story compiler and the shot
//! library write a cut) and at every camera-angle change (angles never blend).
//! Within a scene the shots are numbered 010, 020, … as in a studio shot list,
//! and a shot's id is `<scene id>/<number>`.
//!
//! The list is a pure function of the script: the same screenplay always gives
//! the same shots, times and panel moments.
use crate::{CameraKey, Event, Script};
use sha2::{Digest, Sha256};

/// Most shots listed for one screenplay.
pub const MAX_LISTED_SHOTS: usize = 2048;

/// Version prefix of [`ShotInfo::digest`]. Change it whenever the digested
/// data changes, so that older digests are not compared with newer ones.
///
/// The digest covers the shot's length, its camera keys and every event that
/// starts in the shot (or is still moving or gesturing when it starts), with
/// times relative to the shot: moving a whole shot does not change it.
pub const SHOT_DIGEST_PREFIX: &str = "1:";

/// JSON with sorted keys and without nulls, so that the digest does not depend
/// on field order or on optional fields added later.
fn canonical(value: &serde_json::Value, out: &mut String) {
    use serde_json::Value;
    match value {
        Value::Object(map) => {
            let mut entries: Vec<_> = map.iter().filter(|(_, v)| !v.is_null()).collect();
            entries.sort_by_key(|(key, _)| *key);
            out.push('{');
            for (key, value) in entries {
                out.push_str(&Value::from(key.as_str()).to_string());
                out.push(':');
                canonical(value, out);
                out.push(',');
            }
            out.push('}');
        }
        Value::Array(items) => {
            out.push('[');
            for item in items {
                canonical(item, out);
                out.push(',');
            }
            out.push(']');
        }
        other => out.push_str(&other.to_string()),
    }
}

/// One event or camera key with its time relative to the shot's start.
fn timed(item: &impl serde::Serialize, at: f64, start: f64) -> Result<String, crate::Error> {
    let mut value =
        serde_json::to_value(item).map_err(|e| crate::Error::Validation(e.to_string()))?;
    // Whole microseconds: subtraction noise must not look like an edit.
    value["at"] = (((at - start) * 1e6).round() as i64).into();
    let mut out = String::new();
    canonical(&value, &mut out);
    Ok(out)
}

fn shot_digest(
    events: &[Event],
    keys: &[CameraKey],
    start: f64,
    end: f64,
    gap: f64,
) -> Result<String, crate::Error> {
    let mut parts = vec![format!("length {}", ((end - start) * 1e6).round() as i64)];
    // The key holding at the start and every key inside the shot.
    let holding = keys.iter().rposition(|k| k.at <= start + gap).unwrap_or(0);
    for key in keys.iter().skip(holding).filter(|k| k.at < end - gap) {
        let mut key = key.clone();
        key.angle = Some(key.angle().to_string());
        parts.push(timed(&key, key.at, start)?);
    }
    let mut happening = Vec::new();
    for event in events {
        let at = event.actor_time().0;
        let running = match event {
            Event::Move { duration, .. } | Event::Gesture { duration, .. } => {
                at < start && at + duration > start + gap
            }
            _ => false,
        };
        if running || (at >= start && at < end) {
            happening.push(timed(event, at, start)?);
        }
    }
    // The order of simultaneous events in the screenplay is not a change.
    happening.sort();
    parts.append(&mut happening);
    Ok(format!(
        "{SHOT_DIGEST_PREFIX}{:x}",
        Sha256::digest(parts.join("\n"))
    ))
}

/// One line of dialogue inside a shot.
#[derive(Debug, Clone, PartialEq)]
pub struct ShotDialogue {
    pub at: f64,
    pub actor: String,
    pub text: String,
    pub emotion: Option<String>,
}

/// One action inside a shot: `kind` is the event type (`gesture`, `emotion`,
/// `move`, `pose`, `face`, `hold`), `value` its value (`wave`, `sad 0.4`, …).
#[derive(Debug, Clone, PartialEq)]
pub struct ShotAction {
    pub at: f64,
    pub actor: String,
    pub kind: &'static str,
    pub value: String,
}

/// Framing class of a shot from its camera zoom.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShotSize {
    /// Zoom below 1.25.
    Wide,
    /// Zoom 1.25–1.95 (medium shots and two-shots).
    Medium,
    /// Zoom 1.95 and above (reactions and close-ups).
    CloseUp,
}
impl ShotSize {
    pub fn from_zoom(zoom: f64) -> Self {
        if zoom < 1.25 {
            Self::Wide
        } else if zoom < 1.95 {
            Self::Medium
        } else {
            Self::CloseUp
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Wide => "wide",
            Self::Medium => "medium",
            Self::CloseUp => "close_up",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ShotInfo {
    /// `<scene id>/<number>`, for example `kahvila_aamu/020`.
    pub id: String,
    pub scene_index: usize,
    pub scene_id: String,
    /// 10, 20, 30, … within the scene.
    pub number: u32,
    /// Scene-local start and end in seconds.
    pub start: f64,
    pub end: f64,
    /// Scene-local moment drawn as the storyboard panel and held in the animatic.
    pub panel: f64,
    pub size: ShotSize,
    pub zoom: f64,
    pub angle: String,
    pub lines: Vec<ShotDialogue>,
    pub actions: Vec<ShotAction>,
    /// Digest of what happens in the shot, see [`SHOT_DIGEST_PREFIX`].
    pub digest: String,
}
impl ShotInfo {
    pub fn duration(&self) -> f64 {
        self.end - self.start
    }
}

fn shot_id(scene: &str, number: u32) -> String {
    format!("{scene}/{number:03}")
}

/// Every shot of `script`, scene by scene. Scenes without camera keys are one
/// shot each. More than [`MAX_LISTED_SHOTS`] shots is an error.
pub fn shot_list(script: &Script) -> Result<Vec<ShotInfo>, crate::Error> {
    // Rule camera moves are part of the picture, so list the expanded script,
    // the one preview and export draw.
    let expanded;
    let script = if script.rules.is_empty() {
        script
    } else {
        expanded = script.expand_rules().map_err(crate::Error::from)?;
        &expanded
    };
    let fps = f64::from(script.project.fps.max(1));
    let gap = 0.5 / fps;
    let mut shots = Vec::new();
    for (scene_index, scene) in script.scenes.iter().enumerate() {
        let mut keys = scene.composition.camera.clone();
        keys.sort_by(|a, b| a.at.total_cmp(&b.at));
        let mut cuts = vec![0.0];
        for pair in keys.windows(2) {
            let (before, key) = (&pair[0], &pair[1]);
            if key.at - before.at <= gap || key.angle() != before.angle() {
                cuts.push(key.at);
            }
        }
        // A cut at (or within half a frame of) the start or end is not a shot.
        cuts.retain(|t| *t == 0.0 || (*t > gap && *t < scene.duration - gap));
        cuts.dedup_by(|b, a| *b - *a <= gap);
        for (i, &start) in cuts.iter().enumerate() {
            let end = cuts.get(i + 1).copied().unwrap_or(scene.duration);
            let inside = |at: f64| at >= start && at < end;
            let mut lines = Vec::new();
            let mut actions = Vec::new();
            for event in &scene.events {
                let (at, actor) = event.actor_time();
                if !inside(at) {
                    continue;
                }
                let actor = actor.to_string();
                let (kind, value) = match event {
                    Event::Speak { text, emotion, .. } => {
                        lines.push(ShotDialogue {
                            at,
                            actor,
                            text: text.clone(),
                            emotion: emotion.clone(),
                        });
                        continue;
                    }
                    Event::Gesture { value, .. } => ("gesture", value.clone()),
                    Event::Emotion {
                        value, intensity, ..
                    } => (
                        "emotion",
                        match intensity {
                            Some(i) => format!("{value} {i}"),
                            None => value.clone(),
                        },
                    ),
                    Event::Move { gait, .. } => {
                        ("move", gait.clone().unwrap_or_else(|| "walk".into()))
                    }
                    Event::Pose { value, .. } => ("pose", value.clone()),
                    Event::Swap { set, variant, .. } => ("swap", format!("{set} {variant}")),
                    Event::Face { value, .. } => ("face", value.clone()),
                    Event::Hold { item, .. } => {
                        ("hold", item.clone().unwrap_or_else(|| "none".into()))
                    }
                };
                actions.push(ShotAction {
                    at,
                    actor,
                    kind,
                    value,
                });
            }
            lines.sort_by(|a, b| a.at.total_cmp(&b.at));
            actions.sort_by(|a, b| a.at.total_cmp(&b.at));
            let panel = panel_time(scene, start, end, fps);
            // The framing that holds at the panel (the key at or before it).
            let key = keys
                .iter()
                .rev()
                .find(|k| k.at <= panel)
                .or_else(|| keys.first());
            let zoom = key.map_or(1.0, |k| k.zoom);
            let number = 10 * (i as u32 + 1);
            let digest = shot_digest(&scene.events, &keys, start, end, gap)?;
            shots.push(ShotInfo {
                id: shot_id(&scene.id, number),
                scene_index,
                scene_id: scene.id.clone(),
                number,
                start,
                end,
                panel,
                size: ShotSize::from_zoom(zoom),
                zoom,
                angle: key.map_or("front", |k| k.angle()).to_string(),
                lines,
                actions,
                digest,
            });
            if shots.len() > MAX_LISTED_SHOTS {
                return Err(crate::Error::Validation(format!(
                    "the screenplay has more than {MAX_LISTED_SHOTS} shots"
                )));
            }
        }
    }
    Ok(shots)
}

/// The panel moment: the peak of the first gesture, else just into the first
/// line, else the middle of the first move, else the middle of the shot. On a
/// frame, inside the shot.
fn panel_time(scene: &crate::Scene, start: f64, end: f64, fps: f64) -> f64 {
    let inside = |at: f64| at >= start && at < end;
    let first = |pick: &dyn Fn(&Event) -> Option<f64>| {
        scene
            .events
            .iter()
            .filter(|e| inside(e.actor_time().0))
            .filter_map(pick)
            .min_by(f64::total_cmp)
    };
    let moment = first(&|e| match e {
        Event::Gesture { at, duration, .. } => Some(at + 0.4 * duration),
        _ => None,
    })
    .or_else(|| {
        first(&|e| match e {
            Event::Speak { at, .. } => Some(at + 0.4),
            _ => None,
        })
    })
    .or_else(|| {
        first(&|e| match e {
            Event::Move { at, duration, .. } => Some(at + duration / 2.0),
            _ => None,
        })
    })
    .unwrap_or((start + end) / 2.0);
    let last = ((end * fps).ceil() - 1.0).max((start * fps).ceil()) / fps;
    let frame = (moment.clamp(start, last) * fps).round() / fps;
    frame.clamp(start, last.max(start))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn script(scenes: &str) -> Script {
        crate::parse(&format!(
            "project: {{fps: 24}}\ncharacters: {{A: {{asset: a, voice: {{provider: kokoro, preset: af_heart, language: en-us, speed: 1}}}}}}\nscenes: {scenes}\n"
        ))
        .unwrap()
    }

    #[test]
    fn cuts_angles_and_scenes_start_shots() {
        let s = script(
            "[{id: one, duration: 10, events: [{type: gesture, at: 4.5, actor: A, value: wave, duration: 1}, {type: speak, at: 7, actor: A, text: Hello}], composition: {camera: [\
             {at: 0, x: 0, y: 0, zoom: 1}, {at: 3.999, x: 0, y: 0, zoom: 1}, {at: 4, x: 50, y: 0, zoom: 2.4},\
             {at: 5, x: 60, y: 0, zoom: 2.5}, {at: 6, x: 0, y: 0, zoom: 1.5, angle: reverse}]}},\
             {id: two, duration: 2, events: []}]",
        );
        let shots = shot_list(&s).unwrap();
        let ids: Vec<_> = shots.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, ["one/010", "one/020", "one/030", "two/010"]);
        let spans: Vec<_> = shots.iter().map(|s| (s.start, s.end)).collect();
        assert_eq!(spans, [(0.0, 4.0), (4.0, 6.0), (6.0, 10.0), (0.0, 2.0)]);
        // A camera move inside a shot (4 → 5) is not a cut.
        assert_eq!(shots[1].size, ShotSize::CloseUp);
        assert_eq!(shots[0].size, ShotSize::Wide);
        assert_eq!(
            (shots[2].size, shots[2].angle.as_str()),
            (ShotSize::Medium, "reverse")
        );
        // Panels: the gesture peak, just into the line, the middle of a quiet shot.
        assert!(
            (shots[1].panel - 118.0 / 24.0).abs() < 1e-9,
            "{}",
            shots[1].panel
        );
        assert!((shots[2].panel - 178.0 / 24.0).abs() < 1e-9);
        assert!((shots[3].panel - 1.0).abs() < 1e-9);
        assert_eq!(shots[2].lines[0].text, "Hello");
        assert_eq!(shots[1].actions[0].kind, "gesture");
        assert_eq!(shots[0].actions.len(), 0);
    }

    #[test]
    fn digests_follow_content_not_position() {
        let digests = |events: &str, camera: &str| {
            let s = script(&format!(
                "[{{id: one, duration: 8, events: [{events}], composition: {{camera: [{camera}]}}}}]"
            ));
            let shots = shot_list(&s).unwrap();
            shots.into_iter().map(|s| s.digest).collect::<Vec<_>>()
        };
        let cut = "{at: 0, x: 0, y: 0, zoom: 1}, {at: 3.999, x: 0, y: 0, zoom: 1}, {at: 4, x: 0, y: 0, zoom: 2}";
        let events = "{type: speak, at: 4.5, actor: A, text: Hei}, {type: move, at: 5.1, actor: A, x: 10, y: 0, duration: 1}";
        let base = digests(events, cut);
        assert_eq!(base, digests(events, cut));
        assert!(base[1].starts_with(SHOT_DIGEST_PREFIX));
        // Only the shot whose content changed gets a new digest.
        for edit in [
            ("Hei", "Moi"),
            ("x: 10", "x: 90"),
            ("duration: 1", "duration: 2"),
        ] {
            let changed = digests(&events.replace(edit.0, edit.1), cut);
            assert_eq!(changed[0], base[0], "{edit:?}");
            assert_ne!(changed[1], base[1], "{edit:?}");
        }
        assert_ne!(
            digests(events, &cut.replace("zoom: 2", "zoom: 2.4"))[1],
            base[1]
        );
        // An explicit default angle is not a change.
        let front = cut.replace("zoom: 2", "zoom: 2, angle: front");
        assert_eq!(digests(events, &front), base);
        // A move from the previous shot that is still running counts.
        let running = "{type: move, at: 3, actor: A, x: 10, y: 0, duration: 2}";
        assert_ne!(
            digests(running, cut)[1],
            digests(&running.replace("x: 10", "x: 20"), cut)[1]
        );
    }

    #[test]
    fn a_shot_moved_as_a_whole_keeps_its_digest() {
        let digest = |cut: f64| {
            let s = script(&format!(
                "[{{id: one, duration: {}, events: [{{type: speak, at: {}, actor: A, text: Hei}}], composition: {{camera: [{{at: 0, x: 0, y: 0, zoom: 1}}, {{at: {}, x: 0, y: 0, zoom: 1}}, {{at: {cut}, x: 0, y: 0, zoom: 2}}]}}}}]",
                cut + 3.0,
                cut + 0.7,
                cut - 0.001,
            ));
            shot_list(&s).unwrap()[1].digest.clone()
        };
        assert_eq!(digest(4.0), digest(6.3));
    }

    #[test]
    fn panels_land_on_frames_inside_short_shots() {
        let s = script(
            "[{id: one, duration: 1, events: [{type: gesture, at: 0.9, actor: A, value: wave, duration: 0.1}], composition: {camera: [{at: 0, x: 0, y: 0, zoom: 1}, {at: 0.5, x: 0, y: 0, zoom: 1}, {at: 0.5001, x: 0, y: 0, zoom: 2}]}}]",
        );
        for shot in shot_list(&s).unwrap() {
            assert!(
                shot.panel >= shot.start && shot.panel < shot.end,
                "{shot:?}"
            );
            let frames = shot.panel * 24.0;
            assert!((frames - frames.round()).abs() < 1e-9);
        }
    }

    #[test]
    fn the_story_example_lists_its_cuts_deterministically() {
        let starter: serde_json::Value = serde_json::from_str(include_str!(
            "../../../examples/stick-studio/stick-studio.kilsat"
        ))
        .unwrap();
        let script = crate::parse(starter["source"].as_str().unwrap()).unwrap();
        let first = shot_list(&script).unwrap();
        assert_eq!(first, shot_list(&script).unwrap());
        assert!(first.len() >= script.scenes.len());
        for pair in first.windows(2) {
            if pair[0].scene_index == pair[1].scene_index {
                assert_eq!(pair[0].end, pair[1].start);
                assert!(pair[1].number > pair[0].number);
            }
        }
    }
}
