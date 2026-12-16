//! Timeline view state that is not part of the document: zoom and scroll,
//! multi-selection, stacked sub-lanes for overlapping bars, and the group
//! retime used when several selected events move together.
use eframe::egui;
use std::collections::BTreeSet;

use motion_scene::event_edit::Retime;
use motion_script::Event;

/// Most the timeline can be magnified relative to "whole scene fits".
pub const MAX_ZOOM: f64 = 64.0;
/// Factor of one zoom button press or keyboard shortcut.
pub const ZOOM_STEP: f64 = 1.5;

/// Visible time window of the timeline. `zoom` 1 shows the whole scene;
/// `start` is the time at the left edge of the tracks, in seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub zoom: f64,
    pub start: f64,
}

impl Default for View {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            start: 0.0,
        }
    }
}

impl View {
    /// Seconds shown across the track width.
    pub fn visible(&self, duration: f64) -> f64 {
        if duration.is_finite() && duration > 0.0 {
            duration / self.zoom
        } else {
            0.0
        }
    }

    /// Keep zoom in range and the window inside the scene.
    pub fn clamp(&mut self, duration: f64) {
        if !self.zoom.is_finite() {
            self.zoom = 1.0;
        }
        self.zoom = self.zoom.clamp(1.0, MAX_ZOOM);
        let max_start = (duration - self.visible(duration)).max(0.0);
        self.start = if self.start.is_finite() {
            self.start.clamp(0.0, max_start)
        } else {
            0.0
        };
    }

    /// Screen x of `time`; times outside the window map outside the tracks.
    pub fn x_at(&self, time: f64, duration: f64, left: f32, width: f32) -> f32 {
        let visible = self.visible(duration);
        if visible <= 0.0 || !time.is_finite() {
            return left;
        }
        left + ((time - self.start) / visible) as f32 * width
    }

    /// Scene time under screen x, kept inside the scene.
    pub fn time_at(&self, x: f32, duration: f64, left: f32, width: f32) -> f64 {
        let visible = self.visible(duration);
        if visible <= 0.0 || !x.is_finite() || !width.is_finite() || width <= 0.0 {
            return 0.0;
        }
        (self.start + f64::from((x - left) / width) * visible).clamp(0.0, duration)
    }

    /// Track width as if the whole scene were drawn at this zoom: dragging
    /// converts pixels to seconds with it.
    pub fn scaled_width(&self, width: f32) -> f32 {
        width * self.zoom as f32
    }

    /// Multiply the zoom by `factor`, keeping `anchor` (seconds) under the
    /// same screen position.
    pub fn zoom_by(&mut self, factor: f64, anchor: f64, duration: f64) {
        if !factor.is_finite() || factor <= 0.0 || !duration.is_finite() || duration <= 0.0 {
            return;
        }
        let visible = self.visible(duration);
        let anchor = if anchor.is_finite() {
            anchor.clamp(self.start, self.start + visible)
        } else {
            self.start + visible / 2.0
        };
        let fraction = if visible > 0.0 {
            (anchor - self.start) / visible
        } else {
            0.0
        };
        self.zoom = (self.zoom * factor).clamp(1.0, MAX_ZOOM);
        self.start = anchor - fraction * self.visible(duration);
        self.clamp(duration);
    }

    /// Show the whole scene.
    pub fn fit(&mut self) {
        *self = Self::default();
    }

    /// Scroll by `seconds` (negative: earlier).
    pub fn pan(&mut self, seconds: f64, duration: f64) {
        if seconds.is_finite() {
            self.start += seconds;
            self.clamp(duration);
        }
    }

    /// Scroll the least amount that brings `time` into view.
    pub fn reveal(&mut self, time: f64, duration: f64) {
        let visible = self.visible(duration);
        if !time.is_finite() || visible <= 0.0 {
            return;
        }
        let margin = visible * 0.05;
        if time < self.start + margin {
            self.start = time - margin;
        } else if time > self.start + visible - margin {
            self.start = time - visible + margin;
        }
        self.clamp(duration);
    }

    /// Ruler tick times inside the window: about one tick per 80 px on a
    /// 1–2–5 step, so labels never collide however far in the user zooms.
    pub fn ticks(&self, duration: f64, width: f32) -> Vec<f64> {
        let visible = self.visible(duration);
        if visible <= 0.0 || !width.is_finite() || width <= 0.0 {
            return Vec::new();
        }
        let target = visible * 80.0 / f64::from(width);
        let step = nice_step(target);
        let first = (self.start / step).ceil() as i64;
        let last = ((self.start + visible) / step).floor() as i64;
        (first..=last.min(first + 200))
            .map(|i| i as f64 * step)
            .collect()
    }
}

/// Smallest 1–2–5 × 10ⁿ step at least `target`, with a floor of one
/// thousandth of a second.
fn nice_step(target: f64) -> f64 {
    if !target.is_finite() || target <= 0.001 {
        return 0.001;
    }
    let power = 10f64.powf(target.log10().floor());
    [1.0, 2.0, 5.0, 10.0]
        .into_iter()
        .map(|m| m * power)
        .find(|step| *step >= target - 1e-12)
        .unwrap_or(10.0 * power)
}

/// Paint a lane's name inside the label column only: the text is elided
/// with "…" before `track_left - gap`, so it never covers a key drawn at the
/// start of the scene. Returns the rectangle the text occupies.
pub fn lane_label(
    painter: &egui::Painter,
    left_center: egui::Pos2,
    track_left: f32,
    text: String,
    font: egui::FontId,
    color: egui::Color32,
) -> egui::Rect {
    const GAP: f32 = 10.0;
    let max_width = (track_left - GAP - left_center.x).max(8.0);
    let mut job = egui::text::LayoutJob::simple_singleline(text, font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(max_width);
    let galley = painter.layout_job(job);
    let rect = egui::Align2::LEFT_CENTER.anchor_size(left_center, galley.size());
    painter.galley(rect.min, galley, color);
    rect
}

/// Row of each horizontal span `(left, right)` so that spans in the same row
/// do not overlap (`gap` pixels apart at least). Spans are placed in order of
/// their left edge, ties by input order, each in the lowest free row: the
/// layout is deterministic.
pub fn stack_rows(spans: &[(f32, f32)], gap: f32) -> Vec<usize> {
    let mut order: Vec<usize> = (0..spans.len()).collect();
    order.sort_by(|a, b| spans[*a].0.total_cmp(&spans[*b].0).then(a.cmp(b)));
    let mut row_ends: Vec<f32> = Vec::new();
    let mut rows = vec![0; spans.len()];
    for index in order {
        let (left, right) = spans[index];
        let row = match row_ends.iter().position(|end| *end + gap <= left) {
            Some(row) => row,
            None => {
                row_ends.push(f32::NEG_INFINITY);
                row_ends.len() - 1
            }
        };
        row_ends[row] = right.max(left);
        rows[index] = row;
    }
    rows
}

/// How a click changes the selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClickMode {
    /// Plain click: select only this event.
    Replace,
    /// Cmd-click: add or remove this event.
    Toggle,
    /// Shift-click: every event from the anchor to this one in time order.
    Range,
}

impl ClickMode {
    pub fn from_modifiers(modifiers: egui::Modifiers) -> Self {
        if modifiers.command {
            Self::Toggle
        } else if modifiers.shift {
            Self::Range
        } else {
            Self::Replace
        }
    }
}

/// Selected events of one scene. `primary` is the event shown in the
/// inspector and the anchor of Shift ranges; it is always in `items`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Selection {
    pub scene: usize,
    pub revision: u64,
    pub primary: Option<usize>,
    pub items: BTreeSet<usize>,
}

impl Selection {
    /// Whether this selection still describes `scene` at `revision` with the
    /// inspector showing `primary`. Anything else selected elsewhere in the
    /// app makes it obsolete.
    pub fn is_current(&self, scene: usize, revision: u64, primary: Option<usize>) -> bool {
        self.scene == scene
            && self.revision == revision
            && self.primary.is_some()
            && self.primary == primary
    }

    /// Apply a click on `index`. `order` lists the scene's event indices in
    /// time order.
    pub fn click(&mut self, index: usize, mode: ClickMode, order: &[usize]) {
        match mode {
            ClickMode::Replace => {
                self.items = BTreeSet::from([index]);
                self.primary = Some(index);
            }
            ClickMode::Toggle => {
                if self.items.remove(&index) {
                    if self.primary == Some(index) {
                        self.primary = self.items.iter().next_back().copied();
                    }
                } else {
                    self.items.insert(index);
                    self.primary = Some(index);
                }
            }
            ClickMode::Range => {
                let anchor = self.primary.unwrap_or(index);
                let position = |i: usize| order.iter().position(|o| *o == i);
                match (position(anchor), position(index)) {
                    (Some(a), Some(b)) => {
                        let (from, to) = (a.min(b), a.max(b));
                        self.items = order[from..=to].iter().copied().collect();
                    }
                    _ => self.items = BTreeSet::from([index]),
                }
                // The anchor stays, so repeated Shift-clicks reshape the range.
                self.primary = Some(anchor);
                self.items.insert(anchor);
            }
        }
    }

    /// Select every event in `order`, keeping the primary when it is there.
    pub fn select_all(&mut self, order: &[usize]) {
        self.items = order.iter().copied().collect();
        if !self.primary.is_some_and(|p| self.items.contains(&p)) {
            self.primary = order.first().copied();
        }
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn contains(&self, index: usize) -> bool {
        self.items.contains(&index)
    }
}

/// Move every event in `indices` by the same shift, snapped to the frame
/// grid. The shift is first limited so the whole group stays inside the
/// scene, so events keep their spacing instead of piling up at an edge.
/// Returns the replacement events in the order they can be applied one by
/// one without an intermediate overlap: latest first when moving later.
pub fn group_shift(
    events: &[Event],
    indices: &BTreeSet<usize>,
    delta: f64,
    scene_duration: f64,
    fps: u32,
) -> Result<Vec<(usize, Event)>, String> {
    if !delta.is_finite() || !scene_duration.is_finite() || scene_duration <= 0.0 || fps == 0 {
        return Err(
            "Ryhmän siirto vaatii äärellisen siirron, kohtauksen keston ja kuvanopeuden.".into(),
        );
    }
    let frame = 1.0 / f64::from(fps);
    let mut group = Vec::new();
    let (mut lowest, mut highest) = (f64::NEG_INFINITY, f64::INFINITY);
    for index in indices {
        let event = events
            .get(*index)
            .ok_or("Valittu tapahtuma puuttuu kohtauksesta; valitse tapahtumat uudelleen.")?;
        let retime =
            Retime::new(event).ok_or("Valitulla tapahtumalla on virheellinen aika tai kesto.")?;
        lowest = lowest.max(-retime.original_at);
        // Point events must start before the scene end; spans must end by it.
        let room = if retime.duration > 0.0 {
            scene_duration - retime.duration - retime.original_at
        } else {
            scene_duration - frame - retime.original_at
        };
        highest = highest.min(room);
        group.push((*index, event, retime));
    }
    if group.is_empty() {
        return Err("Valitse ensin siirrettävät tapahtumat.".into());
    }
    let delta = if lowest > highest {
        0.0
    } else {
        delta.clamp(lowest, highest)
    };
    // Whole frames, so every member moves by exactly the same amount.
    let frames = (delta * f64::from(fps)).trunc();
    let delta = frames / f64::from(fps);
    if delta == 0.0 {
        return Ok(Vec::new());
    }
    group.sort_by(|a, b| {
        a.2.original_at
            .total_cmp(&b.2.original_at)
            .then(a.0.cmp(&b.0))
    });
    if delta > 0.0 {
        group.reverse();
    }
    group
        .into_iter()
        .map(|(index, event, retime)| {
            let (at, length) = retime
                .snap(delta, scene_duration, fps)
                .map_err(|error| error.to_string())?;
            Ok((index, retime.apply(event, at, length)))
        })
        .collect()
}

/// Indices in descending order, so removing them one by one keeps the
/// remaining indices valid.
pub fn removal_order(indices: &BTreeSet<usize>) -> Vec<usize> {
    indices.iter().rev().copied().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Deuteranopia (Machado et al. 2009, severity 1.0) in linear RGB, then
    /// CIE76 distance in Lab.
    fn deutan_distance(a: egui::Color32, b: egui::Color32) -> f64 {
        fn linear(v: u8) -> f64 {
            let c = f64::from(v) / 255.0;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        }
        fn lab(color: egui::Color32) -> [f64; 3] {
            let rgb = [linear(color.r()), linear(color.g()), linear(color.b())];
            let m = [
                [0.367322, 0.860646, -0.227968],
                [0.280085, 0.672501, 0.047413],
                [-0.011820, 0.042940, 0.968881],
            ];
            let sim: Vec<f64> = m
                .iter()
                .map(|row| (row[0] * rgb[0] + row[1] * rgb[1] + row[2] * rgb[2]).clamp(0.0, 1.0))
                .collect();
            let x = (0.4124 * sim[0] + 0.3576 * sim[1] + 0.1805 * sim[2]) / 0.95047;
            let y = 0.2126 * sim[0] + 0.7152 * sim[1] + 0.0722 * sim[2];
            let z = (0.0193 * sim[0] + 0.1192 * sim[1] + 0.9505 * sim[2]) / 1.08883;
            let f = |t: f64| {
                if t > 0.008856 {
                    t.cbrt()
                } else {
                    7.787 * t + 16.0 / 116.0
                }
            };
            [
                116.0 * f(y) - 16.0,
                500.0 * (f(x) - f(y)),
                200.0 * (f(y) - f(z)),
            ]
        }
        let (a, b) = (lab(a), lab(b));
        ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
    }

    #[test]
    fn event_kinds_that_look_alike_in_deuteranopia_differ_by_letter_on_every_bar_wide_enough() {
        // QC-07: either the simulated colour distance is at least 30, or the
        // bar carries its own kind letter (also on bars too narrow for a label).
        let legend = crate::KIND_LEGEND;
        let mut close_pairs = 0;
        for (i, (name_a, marker_a, a)) in legend.iter().enumerate() {
            for (name_b, marker_b, b) in &legend[i + 1..] {
                let distance = deutan_distance(*a, *b);
                if distance < 30.0 {
                    close_pairs += 1;
                    assert_ne!(marker_a, marker_b, "{name_a}/{name_b} ({distance:.1})");
                    for width in [13.0, 20.0, 60.0] {
                        let text_a = crate::bar_text(*a, "x", width).unwrap_or_default();
                        let text_b = crate::bar_text(*b, "x", width).unwrap_or_default();
                        assert!(
                            text_a.starts_with(marker_a),
                            "{name_a} at {width}: {text_a}"
                        );
                        assert!(
                            text_b.starts_with(marker_b),
                            "{name_b} at {width}: {text_b}"
                        );
                    }
                }
            }
        }
        // The check is meaningful: the palette really has look-alike pairs.
        assert!(close_pairs > 0 || legend.len() < 2);
    }

    #[test]
    fn lane_labels_stop_before_a_key_at_zero_seconds() {
        let ctx = egui::Context::default();
        let mut right = 0.0;
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let rect = lane_label(
                    ui.painter(),
                    egui::pos2(8.0, 20.0),
                    120.0,
                    "IK VEIKKO · vasen käsi ja vielä pidempi nimi".into(),
                    egui::FontId::proportional(11.0),
                    egui::Color32::WHITE,
                );
                right = rect.right();
            });
        });
        // A key diamond at 0 s spans track_left ± 6 px.
        assert!(right > 8.0 && right <= 120.0 - 6.0, "label ends at {right}");
    }

    #[test]
    fn zoom_keeps_the_anchor_in_place_and_fit_restores_the_whole_scene() {
        let mut view = View::default();
        let duration = 10.0;
        let x = view.x_at(4.0, duration, 100.0, 500.0);
        view.zoom_by(4.0, 4.0, duration);
        assert_eq!(view.zoom, 4.0);
        assert!((view.x_at(4.0, duration, 100.0, 500.0) - x).abs() < 1e-3);
        assert!((view.visible(duration) - 2.5).abs() < 1e-12);
        // Time under the pointer is the inverse of x_at.
        let t = view.time_at(350.0, duration, 100.0, 500.0);
        assert!((view.x_at(t, duration, 100.0, 500.0) - 350.0).abs() < 1e-3);
        // Zoom never exceeds the range and never shows outside the scene.
        view.zoom_by(1e9, 9.9, duration);
        assert_eq!(view.zoom, MAX_ZOOM);
        assert!(view.start + view.visible(duration) <= duration + 1e-9);
        view.zoom_by(1e-9, 0.0, duration);
        assert_eq!(view, View::default());
        view.zoom_by(2.0, 9.0, duration);
        view.fit();
        assert_eq!(view, View::default());
        // Bad inputs leave the view unchanged.
        let before = view;
        view.zoom_by(f64::NAN, 1.0, duration);
        view.zoom_by(2.0, 1.0, 0.0);
        assert_eq!(view, before);
    }

    #[test]
    fn pan_and_reveal_stay_inside_the_scene() {
        let mut view = View::default();
        view.zoom_by(5.0, 0.0, 10.0);
        view.pan(100.0, 10.0);
        assert_eq!(view.start, 8.0);
        view.pan(-100.0, 10.0);
        assert_eq!(view.start, 0.0);
        view.reveal(7.0, 10.0);
        assert!(view.start <= 7.0 && 7.0 <= view.start + view.visible(10.0));
        view.reveal(f64::NAN, 10.0);
        // A drag at zoom 4 converts pixels to seconds four times finer.
        assert_eq!(
            View {
                zoom: 4.0,
                start: 0.0
            }
            .scaled_width(100.0),
            400.0
        );
    }

    #[test]
    fn ruler_ticks_use_round_steps_at_every_zoom() {
        let view = View::default();
        let ticks = view.ticks(10.0, 800.0);
        assert_eq!(ticks.first(), Some(&0.0));
        assert_eq!(ticks.last(), Some(&10.0));
        assert_eq!(ticks.len(), 11);
        let mut zoomed = View::default();
        zoomed.zoom_by(40.0, 5.0, 10.0);
        let fine = zoomed.ticks(10.0, 800.0);
        assert!(fine.len() >= 2 && fine.len() <= 12, "{fine:?}");
        assert!(fine.windows(2).all(|w| w[1] > w[0]));
        assert_eq!(nice_step(0.3), 0.5);
        assert_eq!(nice_step(0.07), 0.1);
        assert!(view.ticks(0.0, 800.0).is_empty());
    }

    #[test]
    fn overlapping_spans_stack_and_separate_spans_share_a_row() {
        // Two overlapping gestures and a later one that fits after the first.
        let rows = stack_rows(&[(0.0, 100.0), (50.0, 150.0), (120.0, 200.0)], 2.0);
        assert_eq!(rows, vec![0, 1, 0]);
        // Point markers at the same frame stack instead of hiding each other.
        assert_eq!(
            stack_rows(&[(10.0, 18.0), (10.0, 18.0), (10.0, 18.0)], 2.0),
            vec![0, 1, 2]
        );
        // Input order does not change the layout of differently placed spans.
        assert_eq!(stack_rows(&[(120.0, 200.0), (0.0, 100.0)], 2.0), vec![0, 0]);
        assert!(stack_rows(&[], 2.0).is_empty());
    }

    #[test]
    fn cmd_and_shift_clicks_build_the_selection() {
        let order = [4, 0, 2, 1, 3];
        let mut selection = Selection::default();
        selection.click(0, ClickMode::Replace, &order);
        selection.click(1, ClickMode::Toggle, &order);
        assert_eq!(selection.items, BTreeSet::from([0, 1]));
        assert_eq!(selection.primary, Some(1));
        selection.click(1, ClickMode::Toggle, &order);
        assert_eq!(selection.items, BTreeSet::from([0]));
        assert_eq!(selection.primary, Some(0));
        // Shift range follows time order, not index order.
        selection.click(3, ClickMode::Range, &order);
        assert_eq!(selection.items, BTreeSet::from([0, 2, 1, 3]));
        assert_eq!(selection.primary, Some(0));
        selection.click(4, ClickMode::Range, &order);
        assert_eq!(selection.items, BTreeSet::from([4, 0]));
        selection.select_all(&order);
        assert_eq!(selection.len(), 5);
        selection.click(2, ClickMode::Replace, &order);
        assert_eq!(selection.items, BTreeSet::from([2]));
        assert_eq!(
            ClickMode::from_modifiers(egui::Modifiers::COMMAND),
            ClickMode::Toggle
        );
        assert_eq!(
            ClickMode::from_modifiers(egui::Modifiers::SHIFT),
            ClickMode::Range
        );
        assert_eq!(
            ClickMode::from_modifiers(egui::Modifiers::NONE),
            ClickMode::Replace
        );
    }

    #[test]
    fn selection_becomes_obsolete_when_the_context_changes() {
        let selection = Selection {
            scene: 1,
            revision: 7,
            primary: Some(2),
            items: BTreeSet::from([2, 3]),
        };
        assert!(selection.is_current(1, 7, Some(2)));
        assert!(!selection.is_current(0, 7, Some(2)));
        assert!(!selection.is_current(1, 8, Some(2)));
        assert!(!selection.is_current(1, 7, Some(3)));
    }

    fn gesture(at: f64, duration: f64) -> Event {
        Event::Gesture {
            at,
            actor: "A".into(),
            value: "wave".into(),
            duration,
            principles: None,
        }
    }

    fn emotion(at: f64) -> Event {
        Event::Emotion {
            at,
            actor: "A".into(),
            value: "happy".into(),
            intensity: None,
        }
    }

    #[test]
    fn group_shift_moves_every_event_by_the_same_frames_and_stays_in_the_scene() {
        let events = vec![gesture(1.0, 1.0), emotion(0.5), gesture(3.0, 0.5)];
        let all = BTreeSet::from([0, 1, 2]);
        let moved = group_shift(&events, &all, 0.26, 4.0, 24).unwrap();
        // Moving later: latest event first.
        assert_eq!(
            moved.iter().map(|(i, _)| *i).collect::<Vec<_>>(),
            vec![2, 0, 1]
        );
        let starts: Vec<f64> = moved.iter().map(|(_, e)| e.actor_time().0).collect();
        let shift = starts[0] - 3.0;
        assert!((starts[1] - 1.0 - shift).abs() < 1e-9);
        assert!((starts[2] - 0.5 - shift).abs() < 1e-9);
        assert!((shift * 24.0 - (shift * 24.0).round()).abs() < 1e-9);
        // A huge shift stops where the last event ends at the scene end,
        // keeping the spacing.
        let moved = group_shift(&events, &all, 100.0, 4.0, 24).unwrap();
        let last = moved
            .iter()
            .find(|(i, _)| *i == 2)
            .unwrap()
            .1
            .actor_time()
            .0;
        let first = moved
            .iter()
            .find(|(i, _)| *i == 1)
            .unwrap()
            .1
            .actor_time()
            .0;
        assert!((last + 0.5 - 4.0).abs() < 1e-9);
        assert!((last - first - 2.5).abs() < 1e-9);
        // Moving earlier stops at zero for the earliest event.
        let moved = group_shift(&events, &all, -100.0, 4.0, 24).unwrap();
        assert_eq!(moved[0].0, 1);
        assert_eq!(moved[0].1.actor_time().0, 0.0);
        // Nothing to do, bad input or a missing event.
        assert!(group_shift(&events, &all, 0.0, 4.0, 24).unwrap().is_empty());
        assert!(group_shift(&events, &all, f64::NAN, 4.0, 24).is_err());
        assert!(group_shift(&events, &BTreeSet::from([9]), 1.0, 4.0, 24).is_err());
        assert!(group_shift(&events, &BTreeSet::new(), 1.0, 4.0, 24).is_err());
        assert_eq!(removal_order(&all), vec![2, 1, 0]);
    }
}
