//! Framing warnings for the current scene: cut-off or covered faces and action
//! that happens entirely outside the picture.
//!
//! Frames come from the shared scene evaluator and are judged with
//! `motion_render::framing`, so they match preview and export. The whole scene
//! is checked once per edit on a background thread (at most one at a time).
//! Advisory only: nothing changes the camera or the document.
//!
//! Limits: speech length is not known here, so a line is checked for its first
//! second (a cover is reported when it lasts that long); only other characters are considered as covers (not artwork layers
//! or captions); custom-rig parts count by their polygon, so transparent pixels
//! of a textured part count as covering.

use eframe::egui;
use motion_render::framing::{
    check_framing, project, subject_world_bounds, FramingRule, FramingViolation, Subject,
};
use motion_scene::{ActorPose, EvaluatedScene, ValidatedScript, Vec2};
use motion_script::{Event, Script};
use std::sync::{mpsc, Arc};

/// Only a real crop counts; the safety margin of authored shots is not enforced.
const PICTURE: FramingRule = FramingRule {
    margin: 0.0,
    min_primary_height: 0.0,
};
/// Share of a face that must be hidden before it is reported.
const COVERED_SHARE: f64 = 0.25;
/// Face sample grid per axis.
const GRID: u32 = 12;
/// Upper bound on evaluated frames per scene.
const MAX_SAMPLES: usize = 600;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Kind {
    /// The speaker's face crosses the picture edge.
    FaceCut,
    /// The speaker's face is completely outside the picture.
    SpeakerOutside,
    /// A move or gesture is never visible.
    ActionOutside,
    /// Another character is drawn over the face.
    FaceCovered { by: String },
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Warning {
    pub actor: String,
    /// First sampled scene time at which the problem shows.
    pub at: f64,
    pub kind: Kind,
}

impl Warning {
    fn text(&self) -> String {
        let actor = &self.actor;
        let what = match &self.kind {
            Kind::FaceCut => format!("{actor}: puhujan kasvot leikkautuvat kuvan reunaan"),
            Kind::SpeakerOutside => format!("{actor}: puhuja on kokonaan kuvan ulkopuolella"),
            Kind::ActionOutside => format!("{actor}: liike tai ele jää kuvan ulkopuolelle"),
            Kind::FaceCovered { by } => format!("{actor}: {by} peittää kasvot"),
        };
        format!("{what} ({:.1} s)", self.at)
    }
}

#[derive(Debug, Default, PartialEq)]
pub(crate) struct Report {
    pub warnings: Vec<Warning>,
    /// The scene had more moments to check than `MAX_SAMPLES`.
    pub truncated: bool,
}

enum Check<'a> {
    Speech(&'a str),
    /// One move or gesture with all its sample times.
    Action(&'a str),
}

/// Check one scene. Deterministic: the same script gives the same report.
pub(crate) fn analyze(script: &Script, scene_index: usize) -> Result<Report, String> {
    let scene = script.scenes.get(scene_index).ok_or("Kohtausta ei ole.")?;
    let validated = ValidatedScript::new(Arc::new(script.clone())).map_err(|e| e.to_string())?;
    let clamp = |t: f64| t.clamp(0.0, scene.duration);
    let mut checks: Vec<(Check, Vec<f64>)> = Vec::new();
    for event in &scene.events {
        match event {
            Event::Speak { at, actor, .. } => checks.push((
                Check::Speech(actor),
                [0.0, 0.5, 1.0].map(|d| clamp(at + d)).to_vec(),
            )),
            Event::Move {
                at,
                actor,
                duration,
                ..
            }
            | Event::Gesture {
                at,
                actor,
                duration,
                ..
            } => checks.push((
                Check::Action(actor),
                [0.0, 0.25, 0.5, 0.75, 1.0]
                    .map(|f| clamp(at + duration * f))
                    .to_vec(),
            )),
            _ => {}
        }
    }

    let mut times: Vec<f64> = checks.iter().flat_map(|(_, t)| t.iter().copied()).collect();
    times.sort_by(f64::total_cmp);
    times.dedup();
    let truncated = times.len() > MAX_SAMPLES;
    times.truncate(MAX_SAMPLES);
    let mut frames = Vec::with_capacity(times.len());
    for &t in &times {
        frames.push(
            validated
                .evaluate(scene_index, t)
                .map_err(|e| e.to_string())?,
        );
    }
    let frame_at = |t: f64| {
        times
            .binary_search_by(|x| x.total_cmp(&t))
            .ok()
            .map(|i| &frames[i])
    };

    let mut found = Vec::new();
    for (check, sampled) in &checks {
        match check {
            Check::Speech(actor) => {
                // Passing in front of each other is normal; report a face
                // that stays covered for the whole checked part of the line.
                let cover: Vec<Option<String>> = sampled
                    .iter()
                    .map(|&at| {
                        covered(frame_at(at)?)
                            .into_iter()
                            .find(|(id, _)| id == actor)
                            .map(|(_, by)| by)
                    })
                    .collect();
                if cover.iter().all(Option::is_some) {
                    if let Some(by) = cover.into_iter().flatten().next() {
                        found.push(Warning {
                            actor: (*actor).to_string(),
                            at: sampled[0],
                            kind: Kind::FaceCovered { by },
                        });
                    }
                }
                for &at in sampled {
                    if let Some(kind) = frame_at(at).and_then(|f| speaker(f, actor)) {
                        found.push(Warning {
                            actor: (*actor).to_string(),
                            at,
                            kind,
                        });
                    }
                }
            }
            Check::Action(actor) => {
                let seen: Vec<bool> = sampled
                    .iter()
                    .filter_map(|&at| frame_at(at).and_then(|f| visible(f, actor)))
                    .collect();
                // A hidden actor is not reported, and entering or leaving is fine.
                if seen.len() == sampled.len() && !seen.contains(&true) {
                    found.push(Warning {
                        actor: (*actor).to_string(),
                        at: sampled[0],
                        kind: Kind::ActionOutside,
                    });
                }
            }
        }
    }
    // One warning per actor and problem, at its first moment.
    found.sort_by(|a, b| a.at.total_cmp(&b.at));
    let mut warnings: Vec<Warning> = Vec::new();
    for warning in found {
        if !warnings
            .iter()
            .any(|w| w.actor == warning.actor && w.kind == warning.kind)
        {
            warnings.push(warning);
        }
    }
    Ok(Report {
        warnings,
        truncated,
    })
}

fn on_screen(scene: &EvaluatedScene, subject: &Subject) -> Option<bool> {
    let b = project(scene, subject_world_bounds(scene, subject).ok()?);
    Some(
        b.max.x > 0.0
            && b.max.y > 0.0
            && b.min.x < f64::from(scene.width)
            && b.min.y < f64::from(scene.height),
    )
}

fn visible(scene: &EvaluatedScene, actor: &str) -> Option<bool> {
    on_screen(scene, &Subject::Actor(actor.into()))
}

/// The speaker's face against the picture; a rig without a face or head part is
/// judged as a whole.
fn speaker(scene: &EvaluatedScene, actor: &str) -> Option<Kind> {
    let mut subject = Subject::Head(actor.into());
    if subject_world_bounds(scene, &subject).is_err() {
        subject = Subject::Actor(actor.into());
    }
    if !on_screen(scene, &subject)? {
        return Some(Kind::SpeakerOutside);
    }
    let whole_body = matches!(subject, Subject::Actor(_));
    let cut = check_framing(scene, &[subject], PICTURE)
        .iter()
        .any(|v| matches!(v, FramingViolation::OutsideMargin { .. }));
    // A cropped body is an ordinary shot size; only a cropped face is reported.
    (cut && !whole_body).then_some(Kind::FaceCut)
}

/// World-space shapes an actor paints: filled polygons and thick lines.
struct Shapes {
    polygons: Vec<Vec<Vec2>>,
    lines: Vec<(Vec2, Vec2)>,
    half_stroke: f64,
}

impl Shapes {
    fn hides(&self, p: Vec2) -> bool {
        self.polygons.iter().any(|poly| inside(poly, p))
            || self
                .lines
                .iter()
                .any(|&(a, b)| distance(p, a, b) <= self.half_stroke)
    }
}

/// Matches the stick figure in `motion_render::render_svg` (radius 25, stroke 5).
fn head_circle(actor: &ActorPose) -> Vec<Vec2> {
    let c = actor.skeleton[motion_scene::HEAD];
    (0..24)
        .map(|i| {
            let angle = f64::from(i) * std::f64::consts::TAU / 24.0;
            actor.local_to_world(Vec2::new(
                c.x + 25.0 * angle.cos(),
                c.y + 25.0 * angle.sin(),
            ))
        })
        .collect()
}

fn part_polygons(actor: &ActorPose, keep: impl Fn(&str) -> bool) -> Vec<Vec<Vec2>> {
    actor
        .rigid_parts
        .iter()
        .filter(|p| p.color[3] == 255 && keep(&p.id))
        .map(|p| p.points.iter().map(|&v| actor.local_to_world(v)).collect())
        .collect()
}

fn shapes(actor: &ActorPose) -> Shapes {
    if !actor.rigid_parts.is_empty() {
        return Shapes {
            polygons: part_polygons(actor, |_| true),
            lines: Vec::new(),
            half_stroke: 0.0,
        };
    }
    use motion_scene::{CHEST, HEAD, HIP, LEFT_FOOT, LEFT_HAND, RIGHT_FOOT, RIGHT_HAND};
    let joint = |i: usize| actor.local_to_world(actor.skeleton[i]);
    Shapes {
        polygons: vec![head_circle(actor)],
        lines: [
            (HIP, CHEST),
            (CHEST, HEAD),
            (CHEST, LEFT_HAND),
            (CHEST, RIGHT_HAND),
            (HIP, LEFT_FOOT),
            (HIP, RIGHT_FOOT),
        ]
        .map(|(a, b)| (joint(a), joint(b)))
        .to_vec(),
        half_stroke: 2.5 * actor.scale.y.abs(),
    }
}

fn face_polygons(actor: &ActorPose) -> Vec<Vec<Vec2>> {
    if actor.rigid_parts.is_empty() {
        return vec![head_circle(actor)];
    }
    let face = part_polygons(actor, |id| id == "face");
    if face.is_empty() {
        part_polygons(actor, |id| id == "head")
    } else {
        face
    }
}

/// `(covered actor, covering actor)` pairs in this frame. Later actors are
/// painted over earlier ones, so only they can cover.
fn covered(scene: &EvaluatedScene) -> Vec<(String, String)> {
    let all: Vec<Shapes> = scene.actors.iter().map(shapes).collect();
    let mut out = Vec::new();
    for (index, actor) in scene.actors.iter().enumerate() {
        // A face that is off the picture is not reported as covered.
        if on_screen(scene, &Subject::Head(actor.id.clone())) != Some(true) {
            continue;
        }
        let face = face_polygons(actor);
        let points: Vec<Vec2> = face.iter().flatten().copied().collect();
        let Some(first) = points.first() else {
            continue;
        };
        let (mut min, mut max) = (*first, *first);
        for p in &points {
            min = Vec2::new(min.x.min(p.x), min.y.min(p.y));
            max = Vec2::new(max.x.max(p.x), max.y.max(p.y));
        }
        let mut total = 0u32;
        let mut hidden = vec![0u32; scene.actors.len()];
        let mut any = 0u32;
        for ix in 0..GRID {
            for iy in 0..GRID {
                let step = |lo: f64, hi: f64, i: u32| {
                    lo + (hi - lo) * (f64::from(i) + 0.5) / f64::from(GRID)
                };
                let p = Vec2::new(step(min.x, max.x, ix), step(min.y, max.y, iy));
                if !face.iter().any(|poly| inside(poly, p)) {
                    continue;
                }
                total += 1;
                let mut covered_here = false;
                for (other, shape) in all.iter().enumerate().skip(index + 1) {
                    if shape.hides(p) {
                        hidden[other] += 1;
                        covered_here = true;
                    }
                }
                any += u32::from(covered_here);
            }
        }
        if total == 0 || f64::from(any) < COVERED_SHARE * f64::from(total) {
            continue;
        }
        // Name the character that hides the most.
        if let Some((by, _)) = hidden.iter().enumerate().max_by_key(|(_, n)| **n) {
            out.push((actor.id.clone(), scene.actors[by].id.clone()));
        }
    }
    out
}

/// Even-odd point in polygon.
fn inside(poly: &[Vec2], p: Vec2) -> bool {
    let Some(&last) = poly.last() else {
        return false;
    };
    let mut previous = last;
    let mut inside = false;
    for &v in poly {
        if (v.y > p.y) != (previous.y > p.y)
            && p.x < (previous.x - v.x) * (p.y - v.y) / (previous.y - v.y) + v.x
        {
            inside = !inside;
        }
        previous = v;
    }
    inside
}

fn distance(p: Vec2, a: Vec2, b: Vec2) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let length = dx * dx + dy * dy;
    let t = if length > 0.0 {
        (((p.x - a.x) * dx + (p.y - a.y) * dy) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (p.x - a.x - t * dx).hypot(p.y - a.y - t * dy)
}

type Key = (String, usize);
type Outcome = Result<Report, String>;

/// Cached report for one `(source, scene)`; one background check at a time.
#[derive(Default)]
pub(crate) struct Warnings {
    done: Option<(Key, Outcome)>,
    pending: Option<(Key, mpsc::Receiver<Outcome>)>,
}

impl Warnings {
    /// The report for this scene, or `None` while it is being checked.
    fn report(
        &mut self,
        ctx: &egui::Context,
        source: &str,
        script: &Script,
        scene_index: usize,
    ) -> Option<&Outcome> {
        if let Some((key, rx)) = &self.pending {
            match rx.try_recv() {
                Ok(outcome) => self.done = Some((key.clone(), outcome)),
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.done = Some((key.clone(), Err("Tarkistus keskeytyi.".into())));
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
            if self.done.as_ref().is_some_and(|(k, _)| k == key) {
                self.pending = None;
            }
        }
        let current = |key: &Key| key.0 == source && key.1 == scene_index;
        let fresh = self.done.as_ref().is_some_and(|(key, _)| current(key));
        if !fresh && self.pending.is_none() {
            let (tx, rx) = mpsc::sync_channel(1);
            let (script, repaint) = (script.clone(), ctx.clone());
            std::thread::spawn(move || {
                let _ = tx.send(analyze(&script, scene_index));
                repaint.request_repaint();
            });
            self.pending = Some(((source.to_owned(), scene_index), rx));
        }
        self.done
            .as_ref()
            .filter(|(key, _)| current(key))
            .map(|(_, outcome)| outcome)
    }
}

impl crate::Studio {
    pub(crate) fn framing_warnings_ui(&mut self, ui: &mut egui::Ui) {
        let Some(script) = self.script.as_ref() else {
            return;
        };
        let mut seek = None;
        match self
            .framing_warnings
            .report(ui.ctx(), &self.source, script, self.scene_index)
        {
            None => {
                ui.weak("Tarkistetaan rajausta…");
            }
            Some(Err(error)) => {
                ui.weak(format!("Rajausta ei voitu tarkistaa: {error}"));
            }
            Some(Ok(report)) => {
                if report.warnings.is_empty() {
                    ui.weak("Rajaus: ei huomautettavaa tarkistetuissa kohdissa.");
                }
                for warning in &report.warnings {
                    let text = egui::RichText::new(warning.text())
                        .color(crate::settings::warning_color(ui.visuals()));
                    if ui
                        .add(egui::Button::new(text).frame(false).wrap())
                        .on_hover_text("Siirry tähän kohtaan")
                        .clicked()
                    {
                        seek = Some(warning.at);
                    }
                }
                if report.truncated {
                    ui.weak("Kohtaus on pitkä: vain alkuosa tarkistettiin.");
                }
            }
        }
        if let Some(at) = seek {
            self.seek_scene(at);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two stick figures standing at canvas x/y on the default 1920 × 1080 canvas
    /// (actor tracks are offsets from the start point, 960/756).
    fn script(positions: [(f64, f64); 2], events: &str) -> Script {
        let actor = |id: &str| {
            format!("{id}: {{asset: characters/x, voice: {{provider: kokoro, preset: af_heart, language: en-us, speed: 1.0}}}}")
        };
        let place = |(x, y): (f64, f64)| format!("{{at: 0.0, x: {}, y: {}}}", x - 960.0, y - 756.0);
        motion_script::parse(&format!(
            "characters: {{{}, {}}}\nscenes:\n  - id: a\n    duration: 4\n    events: [{events}]\n    composition:\n      actor_tracks:\n        ANNA: [{}]\n        BERT: [{}]\n",
            actor("ANNA"),
            actor("BERT"),
            place(positions[0]),
            place(positions[1]),
        ))
        .unwrap()
    }

    fn kinds(script: &Script) -> Vec<(String, Kind)> {
        analyze(script, 0)
            .unwrap()
            .warnings
            .into_iter()
            .map(|w| (w.actor, w.kind))
            .collect()
    }

    const SPEAK: &str = "{type: speak, at: 1.0, actor: ANNA, text: Hi}";

    #[test]
    fn a_well_framed_scene_has_no_warnings() {
        let s = script([(400.0, 756.0), (1400.0, 756.0)], SPEAK);
        assert_eq!(kinds(&s), []);
    }

    #[test]
    fn speaker_outside_and_cut_faces_are_told_apart() {
        let outside = script([(-500.0, 756.0), (1400.0, 756.0)], SPEAK);
        assert_eq!(kinds(&outside), [("ANNA".into(), Kind::SpeakerOutside)]);
        let cut = script([(0.0, 756.0), (1400.0, 756.0)], SPEAK);
        assert_eq!(kinds(&cut), [("ANNA".into(), Kind::FaceCut)]);
        assert_eq!(analyze(&cut, 0).unwrap().warnings[0].at, 1.0);
    }

    #[test]
    fn only_action_that_is_never_visible_is_reported() {
        let gesture = "{type: gesture, at: 1.0, actor: ANNA, value: wave, duration: 1.0}";
        let hidden = script([(-500.0, 756.0), (1400.0, 756.0)], gesture);
        assert_eq!(kinds(&hidden), [("ANNA".into(), Kind::ActionOutside)]);
        let leaving = script(
            [(400.0, 756.0), (1400.0, 756.0)],
            "{type: move, at: 0.0, actor: ANNA, x: -900, y: 756, duration: 2.0}",
        );
        assert_eq!(kinds(&leaving), []);
    }

    #[test]
    fn only_a_face_that_stays_covered_while_speaking_is_reported() {
        let stacked = script([(600.0, 756.0), (604.0, 756.0)], SPEAK);
        let report = analyze(&stacked, 0).unwrap();
        assert_eq!(
            report.warnings,
            [Warning {
                actor: "ANNA".into(),
                at: 1.0,
                kind: Kind::FaceCovered { by: "BERT".into() },
            }]
        );
        assert_eq!(report, analyze(&stacked, 0).unwrap());
        let walking_away = script(
            [(600.0, 756.0), (604.0, 756.0)],
            "{type: move, at: 1.0, actor: ANNA, x: 1500, y: 756, duration: 1.0}, {type: speak, at: 1.0, actor: ANNA, text: Hi}",
        );
        assert_eq!(kinds(&walking_away), []);
    }

    #[test]
    fn the_background_check_delivers_and_caches_the_report() {
        let s = script([(-500.0, 756.0), (1400.0, 756.0)], SPEAK);
        let ctx = egui::Context::default();
        let mut cache = Warnings::default();
        let start = std::time::Instant::now();
        while cache.report(&ctx, "one", &s, 0).is_none() {
            assert!(start.elapsed().as_secs() < 30);
            std::thread::yield_now();
        }
        assert!(cache.pending.is_none());
        assert_eq!(cache.report(&ctx, "one", &s, 0), Some(&analyze(&s, 0)));
        // A changed source is never answered with the old report.
        assert_eq!(cache.report(&ctx, "two", &s, 0), None);
    }
}
