//! "Keep the speaker in the picture" for portrait and square projects.
//!
//! The result is ordinary, editable camera keys, so preview and export sample
//! it through the one shared evaluator. Only the stretches where the current
//! speaker's face leaves the picture change: the speaker is the character of the
//! latest `speak` event, until the next one starts. Such a stretch gets one
//! centred, still framing, or follows the speaker when one framing cannot hold
//! the whole movement. Locked cameras are never written, and every scene is
//! judged again after the change so that what stayed out of frame is reported.

use eframe::egui;
use motion_render::framing::{
    check_framing, project, subject_world_bounds, Bounds, FramingRule, FramingViolation, Subject,
};
use motion_scene::{CameraAngle, CameraPose, EvaluatedScene, ValidatedScript};
use motion_script::{CameraKey, Event, Scene, Script};
use std::sync::Arc;

/// Only a real crop counts, as in the framing warnings.
const PICTURE: FramingRule = FramingRule {
    margin: 0.0,
    min_primary_height: 0.0,
};
/// Clear space around a reframed face.
const MARGIN: f64 = FramingRule::CLOSE_UP.margin;
/// Spacing of the keys that follow a moving speaker, in seconds.
const STEP: f64 = 0.25;
/// Length of the blend that makes a cut; shorter than any frame (fps ≤ 240).
const CUT: f64 = 0.001;
/// Upper bound on frames judged in one scene.
const MAX_FRAMES: usize = 36_000;

#[derive(Debug, PartialEq)]
pub(crate) struct Reframed {
    /// The new screenplay; `None` when no camera needed to change.
    pub source: Option<String>,
    pub changed: usize,
    /// What could not be reframed, in Finnish.
    pub problems: Vec<String>,
}

/// A stretch of one scene with the same speakers and camera angle.
struct Stretch {
    start: f64,
    end: f64,
    speakers: Vec<String>,
}

pub(crate) fn applies_to(width: u32, height: u32) -> bool {
    width <= height
}

pub(crate) fn reframe(source: &str) -> Result<Reframed, String> {
    let script = motion_script::parse(source).map_err(|e| e.to_string())?;
    if !applies_to(script.project.width, script.project.height) {
        return Err("Puhujan rajaus on tarkoitettu pystykuvalle (9:16) ja neliölle (1:1).".into());
    }
    // Rule cameras are part of what the viewer sees, so they are the base track.
    let expanded = if script.rules.is_empty() {
        script.clone()
    } else {
        script.expand_rules().map_err(|e| e.to_string())?
    };
    let validated = validated(&script)?;
    let mut updated = source.to_owned();
    let mut changed = Vec::new();
    let mut problems = Vec::new();
    for (index, scene) in script.scenes.iter().enumerate() {
        if scene.composition.camera_lock {
            continue;
        }
        let base = &expanded
            .scenes
            .get(index)
            .ok_or("Kohtausta ei ole.")?
            .composition
            .camera;
        let Some(camera) = plan(&validated, index, scene, base, script.project.fps)? else {
            continue;
        };
        if camera.len() > 4096 {
            problems.push(format!(
                "{}: kameraraita ylittäisi 4096 avainruutua, ei muutettu.",
                scene.id
            ));
            continue;
        }
        let mut composition = scene.composition.clone();
        composition.camera = camera;
        updated = motion_script::apply_composition(&updated, index, composition)
            .map_err(|e| e.to_string())?;
        changed.push(index);
    }
    if updated.len() > crate::project_history::MAX_SOURCE_BYTES {
        return Err("Rajaus ylittäisi muokkaimen 256 KiB:n kokorajan.".into());
    }
    // Judge the result itself, through the same evaluation as preview and export.
    let result = if changed.is_empty() {
        validated
    } else {
        self::validated(&motion_script::parse(&updated).map_err(|e| e.to_string())?)?
    };
    for (index, scene) in script.scenes.iter().enumerate() {
        let (times, truncated) = frame_times(scene, script.project.fps);
        let mut reported: Vec<&str> = Vec::new();
        for stretch in stretches(scene, &[]) {
            for &at in times.iter().filter(|&&t| within(t, &stretch, scene)) {
                let frame = result.evaluate(index, at).map_err(|e| e.to_string())?;
                for actor in &stretch.speakers {
                    if reported.contains(&actor.as_str()) || cut(&frame, actor) != Some(true) {
                        continue;
                    }
                    let why = if scene.composition.camera_lock {
                        "kamera on lukittu, joten rajausta ei muutettu"
                    } else {
                        "rajausta ei saatu sovitettua"
                    };
                    problems.push(format!(
                        "{}: {actor} jää kuvan ulkopuolelle tai leikkautuu kohdassa {} – {why}.",
                        scene.id,
                        crate::fmt_ui::sec(at, 1)
                    ));
                    if let Some((id, _)) = script.characters.get_key_value(actor) {
                        reported.push(id);
                    }
                }
            }
        }
        if truncated {
            problems.push(format!(
                "{}: kohtaus on pitkä, vain alkuosa rajattiin ja tarkistettiin.",
                scene.id
            ));
        }
    }
    Ok(Reframed {
        source: (!changed.is_empty()).then_some(updated),
        changed: changed.len(),
        problems,
    })
}

fn validated(script: &Script) -> Result<ValidatedScript, String> {
    ValidatedScript::new(Arc::new(script.clone())).map_err(|e| e.to_string())
}

/// Every frame the scene has at the project frame rate.
fn frame_times(scene: &Scene, fps: u32) -> (Vec<f64>, bool) {
    let count = (scene.duration * f64::from(fps)).ceil() as usize;
    let times = (0..count.min(MAX_FRAMES))
        .map(|frame| frame as f64 / f64::from(fps))
        .collect();
    (times, count > MAX_FRAMES)
}

fn within(time: f64, stretch: &Stretch, scene: &Scene) -> bool {
    time >= stretch.start && (time < stretch.end || stretch.end >= scene.duration)
}

/// Stretches from the first line on, cut at every line start and at `cuts`.
fn stretches(scene: &Scene, cuts: &[f64]) -> Vec<Stretch> {
    let lines: Vec<(f64, &str)> = scene
        .events
        .iter()
        .filter_map(|event| match event {
            Event::Speak { at, actor, .. } if *at < scene.duration => Some((*at, actor.as_str())),
            _ => None,
        })
        .collect();
    let Some(first) = lines.iter().map(|(at, _)| *at).min_by(f64::total_cmp) else {
        return Vec::new();
    };
    let mut bounds: Vec<f64> = lines
        .iter()
        .map(|(at, _)| *at)
        .chain(
            cuts.iter()
                .copied()
                .filter(|&t| t > first && t < scene.duration),
        )
        .chain([scene.duration])
        .collect();
    bounds.sort_by(f64::total_cmp);
    bounds.dedup();
    bounds
        .windows(2)
        .map(|pair| {
            let latest = lines
                .iter()
                .map(|(at, _)| *at)
                .filter(|&at| at <= pair[0])
                .fold(first, f64::max);
            Stretch {
                start: pair[0],
                end: pair[1],
                speakers: lines
                    .iter()
                    .filter(|(at, _)| *at == latest)
                    .map(|(_, actor)| (*actor).to_owned())
                    .collect(),
            }
        })
        .collect()
}

/// The speaker's face, or the whole character for a rig without one.
fn face(frame: &EvaluatedScene, actor: &str) -> Option<(Subject, Bounds)> {
    [Subject::Head(actor.into()), Subject::Actor(actor.into())]
        .into_iter()
        .find_map(|subject| {
            let bounds = subject_world_bounds(frame, &subject).ok()?;
            Some((subject, bounds))
        })
}

/// Whether the picture crops this speaker; `None` when they are not in the scene.
fn cut(frame: &EvaluatedScene, actor: &str) -> Option<bool> {
    let (subject, bounds) = face(frame, actor)?;
    Some(if matches!(subject, Subject::Head(_)) {
        check_framing(frame, &[subject], PICTURE)
            .iter()
            .any(|v| matches!(v, FramingViolation::OutsideMargin { .. }))
    } else {
        // A cropped body is an ordinary shot size; only a missing one counts.
        let b = project(frame, bounds);
        b.max.x <= 0.0
            || b.max.y <= 0.0
            || b.min.x >= f64::from(frame.width)
            || b.min.y >= f64::from(frame.height)
    })
}

/// World bounds that hold every speaker of one frame.
fn faces(frame: &EvaluatedScene, speakers: &[String]) -> Option<Bounds> {
    speakers
        .iter()
        .filter_map(|actor| face(frame, actor).map(|(_, bounds)| bounds))
        .reduce(union)
}

fn union(mut a: Bounds, b: Bounds) -> Bounds {
    a.min.x = a.min.x.min(b.min.x);
    a.min.y = a.min.y.min(b.min.y);
    a.max.x = a.max.x.max(b.max.x);
    a.max.y = a.max.y.max(b.max.y);
    a
}

/// Space a reframed face may use, in canvas pixels.
fn room(frame: &EvaluatedScene) -> (f64, f64) {
    let margin = MARGIN * f64::from(frame.width.min(frame.height));
    (
        f64::from(frame.width) - 2.0 * margin,
        f64::from(frame.height) - 2.0 * margin,
    )
}

fn fit(frame: &EvaluatedScene, bounds: Bounds) -> f64 {
    let (width, height) = room(frame);
    (width / bounds.width().max(1.0)).min(height / bounds.height().max(1.0))
}

/// Centre the faces sideways and move up or down only as far as needed. The
/// result is in evaluated coordinates, like `frame.camera`.
fn framed(frame: &EvaluatedScene, bounds: Bounds, base_y: f64, zoom: f64) -> (f64, f64) {
    let (cx, cy) = (f64::from(frame.width) / 2.0, f64::from(frame.height) / 2.0);
    let half = room(frame).1 / 2.0 / zoom;
    let (low, high) = (bounds.max.y - cy - half, bounds.min.y - cy + half);
    (
        (bounds.min.x + bounds.max.x) / 2.0 - cx,
        base_y.max(low).min(high.max(low)),
    )
}

/// A stored key for an evaluated pose: the reverse view mirrors the camera x.
fn key(at: f64, x: f64, y: f64, zoom: f64, angle: CameraAngle) -> CameraKey {
    CameraKey {
        at,
        x: if angle == CameraAngle::Reverse { -x } else { x },
        y,
        zoom,
        angle: (angle != CameraAngle::Front).then(|| angle.name().to_string()),
    }
}

fn pose_key(at: f64, pose: CameraPose) -> CameraKey {
    key(at, pose.x, pose.y, pose.zoom, pose.angle)
}

fn put(track: &mut Vec<CameraKey>, new: CameraKey) {
    match track.binary_search_by(|k| k.at.total_cmp(&new.at)) {
        Ok(index) => track[index] = new,
        Err(index) => track.insert(index, new),
    }
}

/// The new camera track of one scene, or `None` when the base track already
/// shows every speaker.
fn plan(
    validated: &ValidatedScript,
    index: usize,
    scene: &Scene,
    base: &[CameraKey],
    fps: u32,
) -> Result<Option<Vec<CameraKey>>, String> {
    let evaluate = |at: f64| validated.evaluate(index, at).map_err(|e| e.to_string());
    let angle_cuts: Vec<f64> = base
        .windows(2)
        .filter(|pair| pair[0].angle() != pair[1].angle())
        .map(|pair| pair[1].at)
        .collect();
    let (times, _) = frame_times(scene, fps);
    let stretches = stretches(scene, &angle_cuts);
    let mut broken = Vec::with_capacity(stretches.len());
    for stretch in &stretches {
        let mut found = false;
        for &at in times.iter().filter(|&&t| within(t, stretch, scene)) {
            let frame = evaluate(at)?;
            if stretch
                .speakers
                .iter()
                .any(|actor| cut(&frame, actor) == Some(true))
            {
                found = true;
                break;
            }
        }
        broken.push(found);
    }
    if !broken.contains(&true) {
        return Ok(None);
    }

    let mut track = base.to_vec();
    // The last framing written, when it ends where the next stretch starts.
    let mut previous: Option<CameraKey> = None;
    for (number, stretch) in stretches.iter().enumerate() {
        if !broken[number] {
            previous = None;
            continue;
        }
        let last_frame = times
            .iter()
            .copied()
            .rfind(|&t| within(t, stretch, scene))
            .unwrap_or(stretch.start);
        let mut samples = vec![stretch.start];
        let mut at = stretch.start + STEP;
        while at < last_frame {
            samples.push(at);
            at += STEP;
        }
        if last_frame > stretch.start {
            samples.push(last_frame);
        }
        let mut seen = Vec::with_capacity(samples.len());
        for at in samples {
            let frame = evaluate(at)?;
            if let Some(bounds) = faces(&frame, &stretch.speakers) {
                seen.push((at, frame, bounds));
            }
        }
        let Some((_, first, _)) = seen.first() else {
            previous = None;
            continue;
        };
        // Zoom out only when the faces of one instant do not fit.
        let zoom = seen
            .iter()
            .map(|(_, frame, bounds)| frame.camera.zoom.min(fit(frame, *bounds)))
            .fold(f64::INFINITY, f64::min)
            .clamp(0.05, 20.0);
        let angle = first.camera.angle;
        let whole = seen
            .iter()
            .map(|(_, _, bounds)| *bounds)
            .reduce(union)
            .unwrap_or(seen[0].2);
        let still = fit(first, whole) >= zoom;
        let still_pose = framed(first, whole, first.camera.y, zoom);
        let pose_at = |time: f64| {
            if still {
                return still_pose;
            }
            let (_, frame, bounds) = seen
                .iter()
                .rev()
                .find(|(at, ..)| *at <= time)
                .unwrap_or(&seen[0]);
            framed(frame, *bounds, frame.camera.y, zoom)
        };

        let open_end = stretch.end >= scene.duration;
        let stop = if open_end {
            f64::INFINITY
        } else {
            stretch.end - CUT
        };
        // Times of replaced keys stay, so rule cameras remain covered by keys.
        let mut key_times: Vec<f64> = base
            .iter()
            .map(|k| k.at)
            .filter(|&t| t > stretch.start && t < stop)
            .collect();
        key_times.push(stretch.start);
        if !open_end {
            key_times.push(stop);
        }
        if !still {
            key_times.extend(
                seen.iter()
                    .map(|(at, ..)| *at)
                    .filter(|&t| t > stretch.start && t < stop),
            );
        }
        let hold = stretch.start - CUT;
        if hold > 0.0 {
            let held = match &previous {
                Some(last) => CameraKey {
                    at: hold,
                    ..last.clone()
                },
                None => pose_key(hold, evaluate(hold)?.camera),
            };
            track.retain(|k| !(k.at > hold && k.at < stretch.start));
            put(&mut track, held);
        }
        // What the base track shows right after the stretch.
        let resume = if !open_end && !broken.get(number + 1).copied().unwrap_or(false) {
            Some(pose_key(stretch.end, evaluate(stretch.end)?.camera))
        } else {
            None
        };
        track.retain(|k| k.at < stretch.start || k.at >= stretch.end);
        key_times.sort_by(f64::total_cmp);
        key_times.dedup();
        for at in key_times {
            let (x, y) = pose_at(at);
            let new = key(at, x, y, zoom, angle);
            previous = Some(new.clone());
            put(&mut track, new);
        }
        if let Some(resume) = resume {
            if !track.iter().any(|k| k.at == resume.at) {
                put(&mut track, resume);
            }
        }
    }
    Ok((track != base).then_some(track))
}

/// What the last run left out, shown while the screenplay it made is current.
type Note = Arc<(String, Vec<String>)>;

impl crate::Studio {
    pub(crate) fn speaker_framing_ui(&mut self, ui: &mut egui::Ui) {
        let Some(project) = self.script.as_ref().map(|script| &script.project) else {
            return;
        };
        if !applies_to(project.width, project.height) {
            return;
        }
        let id = egui::Id::new("speaker_framing_note");
        let enabled = self.editing_idle() && !self.setup_busy && !self.scene_playing();
        if ui
            .add_enabled(enabled, egui::Button::new("Pidä puhuja kuvassa"))
            .on_hover_text("Lisää kameran avainruudut kaikkiin kohtauksiin niihin kohtiin, joissa puhujan kasvot jäävät kuvan ulkopuolelle. Lukittuja kameroita ei muuteta. Yksi Kumoa peruu kaiken.")
            .clicked()
        {
            let problems = self.keep_speaker_in_frame();
            let note: Note = Arc::new((self.source.clone(), problems));
            ui.data_mut(|data| data.insert_temp(id, note));
        }
        let note: Option<Note> = ui.data(|data| data.get_temp(id));
        if let Some(note) = note.filter(|note| note.0 == self.source) {
            for problem in &note.1 {
                ui.colored_label(crate::settings::warning_color(ui.visuals()), problem);
            }
        }
    }

    /// One undoable screenplay edit. Returns what could not be reframed.
    pub(crate) fn keep_speaker_in_frame(&mut self) -> Vec<String> {
        if !self.editing_idle() || self.setup_busy || self.scene_playing() {
            return Vec::new();
        }
        match reframe(&self.source) {
            Ok(Reframed {
                source: Some(source),
                changed,
                problems,
            }) => {
                let left = if problems.is_empty() {
                    ""
                } else {
                    " Kaikkea ei voitu rajata."
                };
                self.apply_artist_source(
                    Ok(source),
                    &format!("Puhujan rajaus lisätty {changed} kohtaukseen. Kumoa peruu.{left}"),
                );
                problems
            }
            Ok(Reframed { problems, .. }) => {
                self.status = if problems.is_empty() {
                    "Puhuja on jo kuvassa; kameraa ei muutettu.".into()
                } else {
                    "Kameraa ei muutettu. Kaikkea ei voitu rajata.".into()
                };
                problems
            }
            Err(error) => {
                self.set_error(format!("Rajaus epäonnistui: {error}"));
                Vec::new()
            }
        }
    }
}

#[cfg(test)]
#[path = "speaker_framing_tests.rs"]
mod tests;
