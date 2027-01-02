//! Viseme lane: each prepared dialogue line's mouth shapes as bars under the
//! timeline ruler. Bars can be selected, dragged to retime, resized from either
//! edge, given another shape, inserted, deleted and split, with the mouse or the
//! keyboard. Every committed change is one project edit and one undo step.
//!
//! Bars live on the 24 kHz dialogue clock, relative to the line's first audible
//! sample (`motion_lipsync::viseme_edit`). The edits are applied to the prepared
//! scene manifest by `motion_voice::viseme_edits::apply`; preview, single-scene
//! export, the X-sheet and sequence export all read that manifest. Edited lines
//! carry provenance `manual`: an edit never claims forced alignment and its timing
//! has not been measured against the audio. Pointer state here is ephemeral.
use crate::a11y::Named;
use crate::{timeline_view, Studio, ACCENT};
use eframe::egui;
use motion_audio::clock::{frame_to_sample, sample_to_frame, DIALOGUE_SAMPLE_RATE};
use motion_lipsync::{
    mouth_chart::ALL_VISEMES,
    viseme_edit::{self, Edge, VisemeBar},
    AlignmentSource, Viseme,
};
use motion_voice::export::SceneManifest;
use motion_voice::viseme_edits::{self as apply_edits, LineEditState};
use std::sync::Arc;

/// Finnish name of a mouth shape for menus, tooltips and messages. The ids
/// written to files (`rest`, `teeth_lip`, ...) stay unchanged.
pub(crate) fn viseme_label(viseme: Viseme) -> &'static str {
    match viseme {
        Viseme::Rest => "lepo",
        Viseme::Closed => "kiinni (m, p, b)",
        Viseme::TeethLip => "hampaat huulella (f, v)",
        Viseme::TongueTeeth => "kieli hampaissa (th)",
        Viseme::TongueUp => "kieli ylhäällä (l, n, t, d)",
        Viseme::Sibilant => "sihisevä (s, z)",
        Viseme::Sh => "suhuäänne (š)",
        Viseme::R => "r",
        Viseme::A => "a",
        Viseme::E => "e",
        Viseme::I => "i",
        Viseme::O => "o",
        Viseme::U => "u",
    }
}

/// Short Finnish tag drawn inside a narrow lane bar.
pub(crate) fn viseme_short(viseme: Viseme) -> &'static str {
    match viseme {
        Viseme::Rest => "lepo",
        Viseme::Closed => "m",
        Viseme::TeethLip => "f",
        Viseme::TongueTeeth => "th",
        Viseme::TongueUp => "l",
        Viseme::Sibilant => "s",
        Viseme::Sh => "š",
        other => viseme_label(other),
    }
}

/// Height of one line's lane.
const LANE: f32 = 20.0;
/// Label column of the timeline, shared with the event tracks.
const LABEL_WIDTH: f32 = 112.0;
/// Pointer distance from a bar edge that grabs the edge instead of the bar.
const EDGE_GRAB: f32 = 5.0;
/// Length of an inserted bar, in video frames.
const INSERT_FRAMES: u64 = 2;
const RATE: f64 = DIALOGUE_SAMPLE_RATE as f64;

const LANE_NAME: &str = "Suun muodot (viseemit). Vasen- ja oikeanuoli valitsee edellisen tai seuraavan muodon, ylös- ja alasnuoli vaihtaa repliikkiä, Alt+vasen- tai oikeanuoli siirtää muotoa ruudun (Alt+Shift: 10 ruutua), Shift+vasen- tai oikeanuoli siirtää loppureunaa ja Cmd+Shift+vasen- tai oikeanuoli alkureunaa ruudun, V ja Shift+V vaihtavat muodon, S jakaa toistopäästä, Enter lisää muodon toistopäähän, Delete poistaa, Esc peruu vedon. Muokattu ajoitus on käsin tehty, ei pakotettu kohdistus. Kumoa palauttaa jokaisen muutoksen yhdellä askeleella.";

/// A bar on a line: `line` indexes the scene's dialogue clips, `bar` its bars.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BarRef {
    pub line: usize,
    pub bar: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DragKind {
    Move,
    Edge(Edge),
}

struct BarDrag {
    at: BarRef,
    kind: DragKind,
    origin_x: f32,
    original: Vec<VisemeBar>,
    proposed: Vec<VisemeBar>,
}

/// Requested change, applied by [`Studio::apply_viseme_action`].
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum VisemeAction {
    Seek(f64),
    /// Replace a line's bars; one undo step.
    Edit {
        line: usize,
        bars: Vec<VisemeBar>,
        select: Option<usize>,
        message: String,
    },
    /// Drop the line's edit and use its prepared timing again.
    Revert {
        line: usize,
    },
}

#[derive(Default)]
pub(crate) struct VisemeLane {
    selected: Option<BarRef>,
    drag: Option<BarDrag>,
    /// Per dialogue clip of the shown preview, from the last application.
    states: Vec<LineEditState>,
    /// Shape used by Enter / "Lisää".
    brush: Option<Viseme>,
}

/// One dialogue line as the lane draws it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Row {
    pub line: usize,
    pub actor: String,
    /// First audible scene sample.
    pub start: u64,
    pub duration: u64,
    pub bars: Vec<VisemeBar>,
    pub source: Option<AlignmentSource>,
    pub state: LineEditState,
}

pub(crate) fn rows(edited: &SceneManifest, states: &[LineEditState]) -> Vec<Row> {
    edited
        .dialogue
        .iter()
        .enumerate()
        .map(|(line, clip)| Row {
            line,
            actor: clip.actor.clone(),
            start: clip.start_frame,
            duration: clip.duration_frames,
            bars: apply_edits::clip_bars(clip),
            source: clip.alignment_source.clone(),
            state: states.get(line).cloned().unwrap_or(LineEditState::Prepared),
        })
        .collect()
}

fn source_label(row: &Row) -> String {
    match (&row.state, &row.source) {
        (LineEditState::Stale(_), _) => "muokkaus vanhentunut".into(),
        (_, Some(AlignmentSource::Manual)) => "käsin".into(),
        (_, Some(AlignmentSource::Estimated { tool, .. })) => format!("arvio · {tool}"),
        (_, Some(AlignmentSource::Forced { tool, .. })) => format!("kohdistus · {tool}"),
        (_, None) => "ei ajoitusta".into(),
    }
}

/// Fill colour of a shape; closed and rest are dark, open vowels bright.
fn colour(viseme: Viseme) -> egui::Color32 {
    let (r, g, b) = match viseme {
        Viseme::Rest => (70, 72, 80),
        Viseme::Closed => (150, 60, 70),
        Viseme::TeethLip => (190, 110, 60),
        Viseme::TongueTeeth => (180, 140, 60),
        Viseme::TongueUp => (160, 160, 70),
        Viseme::Sibilant => (110, 160, 80),
        Viseme::Sh => (70, 150, 110),
        Viseme::R => (60, 140, 150),
        Viseme::A => (70, 120, 190),
        Viseme::E => (100, 100, 200),
        Viseme::I => (140, 90, 190),
        Viseme::O => (180, 80, 160),
        Viseme::U => (190, 80, 120),
    };
    egui::Color32::from_rgb(r, g, b)
}

fn next_viseme(viseme: Viseme, forward: bool) -> Viseme {
    let at = ALL_VISEMES.iter().position(|v| *v == viseme).unwrap_or(0);
    let n = ALL_VISEMES.len();
    ALL_VISEMES[if forward {
        (at + 1) % n
    } else {
        (at + n - 1) % n
    }]
}

/// Scene sample `frames` video frames before (negative) or after `sample`,
/// landing on a frame start; always moves at least to the adjacent boundary.
pub(crate) fn step_frames(sample: u64, frames: i64, fps: u32) -> u64 {
    let fps = fps.max(1);
    let Ok(shown) = sample_to_frame(sample, fps) else {
        return sample;
    };
    let target = if frames >= 0 {
        shown.saturating_add(frames as u64)
    } else {
        let on_boundary = frame_to_sample(shown, fps) == Ok(sample);
        let ceil = if on_boundary { shown } else { shown + 1 };
        ceil.saturating_sub(frames.unsigned_abs())
    };
    frame_to_sample(target, fps).unwrap_or(sample)
}

/// Nearest video-frame start to a scene sample.
pub(crate) fn snap(sample: u64, fps: u32) -> u64 {
    let fps = u64::from(fps.max(1));
    let frame = (u128::from(sample) * u128::from(fps) * 2 + u128::from(DIALOGUE_SAMPLE_RATE))
        / (2 * u128::from(DIALOGUE_SAMPLE_RATE));
    frame_to_sample(frame as u64, fps as u32).unwrap_or(sample)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LaneKey {
    Select { forward: bool },
    Row { down: bool },
    Move(i64),
    Resize(Edge, i64),
    Cycle { forward: bool },
    Split,
    Insert,
    Delete,
    Cancel,
}

pub(crate) fn read_lane_key(input: &mut egui::InputState) -> Option<LaneKey> {
    use egui::{Key, Modifiers};
    let mut take = |modifiers, key| input.consume_key(modifiers, key);
    let arrows = [(Key::ArrowLeft, -1i64), (Key::ArrowRight, 1)];
    for (key, sign) in arrows {
        if take(Modifiers::ALT | Modifiers::SHIFT, key) {
            return Some(LaneKey::Move(10 * sign));
        }
        if take(Modifiers::ALT, key) {
            return Some(LaneKey::Move(sign));
        }
        if take(Modifiers::COMMAND | Modifiers::SHIFT, key) {
            return Some(LaneKey::Resize(Edge::Start, sign));
        }
        if take(Modifiers::SHIFT, key) {
            return Some(LaneKey::Resize(Edge::End, sign));
        }
    }
    if take(Modifiers::SHIFT, Key::V) {
        return Some(LaneKey::Cycle { forward: false });
    }
    [
        (Key::ArrowLeft, LaneKey::Select { forward: false }),
        (Key::ArrowRight, LaneKey::Select { forward: true }),
        (Key::ArrowUp, LaneKey::Row { down: false }),
        (Key::ArrowDown, LaneKey::Row { down: true }),
        (Key::V, LaneKey::Cycle { forward: true }),
        (Key::S, LaneKey::Split),
        (Key::Enter, LaneKey::Insert),
        (Key::Delete, LaneKey::Delete),
        (Key::Backspace, LaneKey::Delete),
        (Key::Escape, LaneKey::Cancel),
    ]
    .into_iter()
    .find(|(key, _)| take(Modifiers::NONE, *key))
    .map(|(_, command)| command)
}

fn edit(
    row: &Row,
    result: Result<Vec<VisemeBar>, viseme_edit::VisemeEditError>,
    select: Option<usize>,
    message: impl Into<String>,
) -> Option<VisemeAction> {
    match result {
        Ok(bars) if bars != row.bars => Some(VisemeAction::Edit {
            line: row.line,
            bars,
            select,
            message: message.into(),
        }),
        _ => None,
    }
}

/// Bar under clip-relative sample `at`, or the one nearest to it.
fn nearest_bar(row: &Row, at: u64) -> Option<usize> {
    row.bars
        .iter()
        .enumerate()
        .min_by_key(|(_, bar)| {
            if bar.start <= at && at < bar.end {
                0
            } else {
                bar.start.abs_diff(at).min(bar.end.abs_diff(at))
            }
        })
        .map(|(index, _)| index)
}

/// Turn a lane key into an action, updating the selection. `playhead` is a scene
/// sample.
pub(crate) fn lane_command(
    command: LaneKey,
    lane: &mut VisemeLane,
    rows: &[Row],
    playhead: u64,
    fps: u32,
) -> Option<VisemeAction> {
    if rows.is_empty() {
        return None;
    }
    let selected = lane
        .selected
        .filter(|s| rows.get(s.line).is_some_and(|r| s.bar < r.bars.len()));
    let line = selected.map_or(0, |s| s.line);
    let row = &rows[line];
    let seek_to = |row: &Row, bar: usize| (row.start + row.bars[bar].start) as f64 / RATE;
    let relative = |row: &Row, scene: u64| scene.saturating_sub(row.start);
    match command {
        LaneKey::Select { forward } => {
            let bar = match selected {
                Some(s) if forward => (s.bar + 1).min(row.bars.len().checked_sub(1)?),
                Some(s) => s.bar.saturating_sub(1),
                None => nearest_bar(row, relative(row, playhead))?,
            };
            lane.selected = Some(BarRef { line, bar });
            Some(VisemeAction::Seek(seek_to(row, bar)))
        }
        LaneKey::Row { down } => {
            let next = if down {
                (line + 1).min(rows.len() - 1)
            } else {
                line.saturating_sub(1)
            };
            let row = &rows[next];
            let Some(bar) = nearest_bar(row, relative(row, playhead)) else {
                lane.selected = None;
                return None;
            };
            lane.selected = Some(BarRef { line: next, bar });
            Some(VisemeAction::Seek(seek_to(row, bar)))
        }
        LaneKey::Move(frames) => {
            let s = selected?;
            let start = step_frames(row.start + row.bars[s.bar].start, frames, fps);
            edit(
                row,
                viseme_edit::move_bar(&row.bars, s.bar, relative(row, start), row.duration),
                Some(s.bar),
                "Suun muoto siirretty.",
            )
        }
        LaneKey::Resize(which, frames) => {
            let s = selected?;
            let bar = row.bars[s.bar];
            let edge = match which {
                Edge::Start => bar.start,
                Edge::End => bar.end,
            };
            let to = step_frames(row.start + edge, frames, fps);
            edit(
                row,
                viseme_edit::resize_bar(&row.bars, s.bar, which, relative(row, to), row.duration),
                Some(s.bar),
                "Suun muodon kesto muutettu.",
            )
        }
        LaneKey::Cycle { forward } => {
            let s = selected?;
            let viseme = next_viseme(row.bars[s.bar].viseme, forward);
            lane.brush = Some(viseme);
            edit(
                row,
                viseme_edit::set_viseme(&row.bars, s.bar, viseme, row.duration),
                Some(s.bar),
                format!("Suun muodoksi vaihdettiin {}.", viseme_label(viseme)),
            )
        }
        LaneKey::Split => {
            let s = selected?;
            let bar = row.bars[s.bar];
            let at = relative(row, playhead);
            let at = if bar.start < at && at < bar.end {
                at
            } else {
                relative(row, snap(row.start + bar.start + bar.len() / 2, fps))
                    .clamp(bar.start + 1, bar.end.saturating_sub(1).max(bar.start + 1))
            };
            edit(
                row,
                viseme_edit::split_bar(&row.bars, s.bar, at, row.duration),
                Some(s.bar + 1),
                "Suun muoto jaettu kahtia.",
            )
        }
        LaneKey::Insert => {
            // The line under the playhead, else the selected one.
            let row = rows
                .iter()
                .find(|r| r.start <= playhead && playhead < r.start + r.duration)
                .unwrap_or(row);
            insert_action(lane, row, relative(row, playhead), fps)
        }
        LaneKey::Delete => {
            let s = selected?;
            lane.selected = None;
            edit(
                row,
                viseme_edit::delete_bar(&row.bars, s.bar, row.duration),
                None,
                "Suun muoto poistettu; kohta on lepoasento.",
            )
        }
        LaneKey::Cancel => {
            lane.drag = None;
            None
        }
    }
}

fn insert_action(lane: &mut VisemeLane, row: &Row, at: u64, fps: u32) -> Option<VisemeAction> {
    if at >= row.duration {
        return None;
    }
    let viseme = lane.brush.unwrap_or(Viseme::A);
    let length = frame_to_sample(INSERT_FRAMES, fps.max(1)).unwrap_or(2000);
    let (bars, index) =
        viseme_edit::insert_bar(&row.bars, at, viseme, length, row.duration).ok()?;
    edit(
        row,
        Ok(bars),
        Some(index),
        format!("Suun muoto {} lisätty.", viseme_label(viseme)),
    )
}

/// The edited proposal of a drag to the scene sample under the pointer.
fn drag_proposal(drag: &BarDrag, row: &Row, delta: i64, fps: u32, precise: bool) -> Vec<VisemeBar> {
    let bar = drag.original[drag.at.bar];
    let shift = |relative: u64| {
        let scene = (row.start + relative).saturating_add_signed(delta);
        let scene = if precise { scene } else { snap(scene, fps) };
        scene.saturating_sub(row.start)
    };
    let result = match drag.kind {
        DragKind::Move => {
            viseme_edit::move_bar(&drag.original, drag.at.bar, shift(bar.start), row.duration)
        }
        DragKind::Edge(Edge::Start) => viseme_edit::resize_bar(
            &drag.original,
            drag.at.bar,
            Edge::Start,
            shift(bar.start),
            row.duration,
        ),
        DragKind::Edge(Edge::End) => viseme_edit::resize_bar(
            &drag.original,
            drag.at.bar,
            Edge::End,
            shift(bar.end),
            row.duration,
        ),
    };
    result.unwrap_or_else(|_| drag.original.clone())
}

/// The scene has lines but no prepared mouth shapes to show yet.
pub(crate) fn awaits_audio(scene: &motion_script::Scene, edited: Option<&SceneManifest>) -> bool {
    edited.is_none_or(|m| m.dialogue.is_empty())
        && scene
            .events
            .iter()
            .any(|e| matches!(e, motion_script::Event::Speak { .. }))
}

/// Draw the lane for the open scene and return the requested edit or seek.
/// `edited` is the manifest preview and export use; nothing is drawn without it.
#[allow(clippy::too_many_arguments)]
pub(crate) fn lane_ui(
    ui: &mut egui::Ui,
    lane: &mut VisemeLane,
    edited: Option<&SceneManifest>,
    view: &timeline_view::View,
    duration: f64,
    fps: u32,
    playhead: f64,
    editable: bool,
) -> Option<VisemeAction> {
    let Some(edited) = edited.filter(|m| !m.dialogue.is_empty()) else {
        lane.drag = None;
        lane.selected = None;
        return None;
    };
    let rows = rows(edited, &lane.states);
    if lane
        .selected
        .is_some_and(|s| rows.get(s.line).is_none_or(|r| s.bar >= r.bars.len()))
    {
        lane.selected = None;
    }
    let playhead_sample = (playhead.max(0.0) * RATE).round() as u64;
    let width = ui.available_width().max(180.0);
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(width, rows.len() as f32 * LANE + 4.0),
        egui::Sense::hover(),
    );
    let response = ui
        .interact(
            rect,
            egui::Id::new("viseme_lane"),
            egui::Sense::click_and_drag(),
        )
        .named(LANE_NAME);
    if response.clicked() || response.drag_started() {
        response.request_focus();
    }
    let track_left = rect.left() + LABEL_WIDTH;
    let track_width = (rect.width() - LABEL_WIDTH - 10.0).max(1.0);
    let x_at = |sample: u64| view.x_at(sample as f64 / RATE, duration, track_left, track_width);
    let row_top = |row: usize| rect.top() + 2.0 + row as f32 * LANE;
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 4.0, egui::Color32::from_rgb(28, 24, 30));
    let lanes = painter.with_clip_rect(egui::Rect::from_min_max(
        egui::pos2(track_left - 2.0, rect.top()),
        egui::pos2(track_left + track_width + 2.0, rect.bottom()),
    ));
    let mut hits: Vec<(BarRef, egui::Rect)> = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        let top = row_top(index);
        let stale = matches!(row.state, LineEditState::Stale(_));
        timeline_view::lane_label(
            &painter,
            egui::pos2(rect.left() + 8.0, top + LANE / 2.0),
            track_left,
            format!("Suu {} · {}", row.actor, source_label(row)),
            egui::FontId::proportional(11.0),
            if stale {
                egui::Color32::from_rgb(230, 170, 90)
            } else {
                egui::Color32::from_gray(205)
            },
        );
        // The audible window of the line; gaps inside it are rest.
        let window = egui::Rect::from_min_max(
            egui::pos2(x_at(row.start), top + 3.0),
            egui::pos2(x_at(row.start + row.duration), top + LANE - 3.0),
        );
        lanes.rect_filled(window, 2.0, egui::Color32::from_rgb(45, 42, 50));
        let bars = match &lane.drag {
            Some(drag) if drag.at.line == row.line => &drag.proposed,
            _ => &row.bars,
        };
        for (bar_index, bar) in bars.iter().enumerate() {
            let at = BarRef {
                line: row.line,
                bar: bar_index,
            };
            let left = x_at(row.start + bar.start);
            let right = x_at(row.start + bar.end).max(left + 1.0);
            let shape = egui::Rect::from_min_max(
                egui::pos2(left, top + 2.0),
                egui::pos2(right, top + LANE - 2.0),
            );
            let selected = lane.selected == Some(at);
            lanes.rect_filled(shape, 2.0, colour(bar.viseme));
            lanes.rect_stroke(
                shape,
                2.0,
                if selected {
                    egui::Stroke::new(2.0_f32, egui::Color32::WHITE)
                } else {
                    egui::Stroke::new(1.0_f32, egui::Color32::from_gray(20))
                },
                egui::StrokeKind::Inside,
            );
            if shape.width() > 18.0 {
                lanes.text(
                    shape.left_center() + egui::vec2(3.0, 0.0),
                    egui::Align2::LEFT_CENTER,
                    viseme_short(bar.viseme),
                    egui::FontId::monospace(11.0),
                    egui::Color32::WHITE,
                );
            }
            hits.push((at, shape));
        }
        painter.line_segment(
            [
                egui::pos2(rect.left(), top + LANE),
                egui::pos2(rect.right(), top + LANE),
            ],
            egui::Stroke::new(1.0_f32, egui::Color32::from_gray(45)),
        );
    }
    let cursor = x_at(playhead_sample);
    lanes.line_segment(
        [
            egui::pos2(cursor, rect.top()),
            egui::pos2(cursor, rect.bottom()),
        ],
        egui::Stroke::new(2.0_f32, ACCENT),
    );
    let mut action = None;
    if response.has_focus() {
        painter.rect_stroke(
            rect,
            4.0,
            egui::Stroke::new(2.0_f32, ACCENT),
            egui::StrokeKind::Inside,
        );
        ui.memory_mut(|memory| {
            memory.set_focus_lock_filter(
                response.id,
                egui::EventFilter {
                    horizontal_arrows: true,
                    vertical_arrows: true,
                    tab: false,
                    escape: false,
                },
            )
        });
        if editable {
            if let Some(command) = ui.input_mut(read_lane_key) {
                action = lane_command(command, lane, &rows, playhead_sample, fps);
            }
        } else if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            lane.drag = None;
        }
    }
    let hit = |position: egui::Pos2| {
        hits.iter()
            .filter(|(_, shape)| shape.expand2(egui::vec2(EDGE_GRAB, 0.0)).contains(position))
            .min_by(|a, b| {
                a.1.center()
                    .distance(position)
                    .total_cmp(&b.1.center().distance(position))
            })
            .copied()
    };
    let row_at = |y: f32| {
        let index = ((y - rect.top() - 2.0) / LANE).floor();
        (index >= 0.0)
            .then_some(index as usize)
            .filter(|i| *i < rows.len())
    };
    let sample_at = |x: f32| {
        let seconds = view.time_at(x, duration, track_left, track_width).max(0.0);
        (seconds * RATE).round() as u64
    };
    if editable {
        if response.drag_started_by(egui::PointerButton::Primary) {
            if let Some(origin) = ui.input(|i| i.pointer.press_origin()) {
                if let Some((at, shape)) = hit(origin) {
                    let kind = if shape.width() >= 3.0 * EDGE_GRAB
                        && (origin.x - shape.left()).abs() <= EDGE_GRAB
                    {
                        DragKind::Edge(Edge::Start)
                    } else if shape.width() >= 3.0 * EDGE_GRAB
                        && (origin.x - shape.right()).abs() <= EDGE_GRAB
                    {
                        DragKind::Edge(Edge::End)
                    } else {
                        DragKind::Move
                    };
                    lane.selected = Some(at);
                    let original = rows[at.line].bars.clone();
                    lane.drag = Some(BarDrag {
                        at,
                        kind,
                        origin_x: origin.x,
                        proposed: original.clone(),
                        original,
                    });
                }
            }
        }
        let precise = ui.input(|i| i.modifiers.shift);
        if let (Some(drag), Some(position)) = (&mut lane.drag, ui.input(|i| i.pointer.latest_pos()))
        {
            if let Some(row) = rows.get(drag.at.line) {
                let delta = f64::from(position.x - drag.origin_x)
                    / f64::from(view.scaled_width(track_width))
                    * duration
                    * RATE;
                drag.proposed = drag_proposal(drag, row, delta.round() as i64, fps, precise);
                let bar = drag.proposed[drag.at.bar];
                lanes.text(
                    egui::pos2(x_at(row.start + bar.start) + 2.0, rect.top() + 1.0),
                    egui::Align2::LEFT_TOP,
                    format!(
                        "{:.3}–{:.3} s · vapauta muuttaaksesi",
                        crate::fmt_ui::Num((row.start + bar.start) as f64 / RATE),
                        crate::fmt_ui::Num((row.start + bar.end) as f64 / RATE)
                    ),
                    egui::FontId::monospace(11.0),
                    ACCENT,
                );
            }
        }
        if response.drag_stopped_by(egui::PointerButton::Primary) {
            if let Some(drag) = lane.drag.take() {
                if let Some(row) = rows.get(drag.at.line) {
                    let message = match drag.kind {
                        DragKind::Move => "Suun muoto siirretty.",
                        DragKind::Edge(_) => "Suun muodon kesto muutettu.",
                    };
                    action = edit(row, Ok(drag.proposed), Some(drag.at.bar), message);
                }
            }
        }
        if response.double_clicked_by(egui::PointerButton::Primary) {
            if let Some(position) = response.interact_pointer_pos() {
                if let (None, Some(line)) = (hit(position), row_at(position.y)) {
                    let row = &rows[line];
                    let at = snap(sample_at(position.x), fps).saturating_sub(row.start);
                    action = insert_action(lane, row, at, fps);
                }
            }
        } else if response.clicked_by(egui::PointerButton::Primary) {
            if let Some(position) = response.interact_pointer_pos() {
                match hit(position) {
                    Some((at, _)) => {
                        lane.selected = Some(at);
                        let row = &rows[at.line];
                        action = Some(VisemeAction::Seek(
                            (row.start + row.bars[at.bar].start) as f64 / RATE,
                        ));
                    }
                    None if position.x >= track_left => {
                        action = Some(VisemeAction::Seek(sample_at(position.x) as f64 / RATE));
                    }
                    None => {}
                }
            }
        }
    } else {
        lane.drag = None;
    }
    if let Some(position) = response.hover_pos() {
        if let Some((at, _)) = hit(position) {
            let row = &rows[at.line];
            if let Some(bar) = row.bars.get(at.bar) {
                response.on_hover_text(format!(
                    "{} · {}\n{:.3}–{:.3} s ({} näytettä) · {}\nVedä siirtääksesi, reunasta muuttaaksesi kestoa (Shift: näytteen tarkkuus). Kaksoisnapsautus tyhjään lisää muodon.",
                    row.actor,
                    viseme_label(bar.viseme),
                    crate::fmt_ui::Num((row.start + bar.start) as f64 / RATE),
                    crate::fmt_ui::Num((row.start + bar.end) as f64 / RATE),
                    bar.len(),
                    source_label(row),
                ));
            }
        } else if let Some(LineEditState::Stale(reason)) =
            row_at(position.y).map(|line| &rows[line].state)
        {
            response.on_hover_text(format!(
                "Tallennettu suun muokkaus ei enää vastaa repliikkiä ({reason}). Käytössä on valmisteltu ajoitus."
            ));
        }
    }
    if let Some(inspector) = inspector_ui(ui, lane, &rows, playhead_sample, fps, editable) {
        action = Some(inspector);
    }
    action
}

/// Shape, split, delete, insert and revert controls for the selection.
fn inspector_ui(
    ui: &mut egui::Ui,
    lane: &mut VisemeLane,
    rows: &[Row],
    playhead: u64,
    fps: u32,
    editable: bool,
) -> Option<VisemeAction> {
    let mut action = None;
    let selected = lane.selected?;
    let row = rows.get(selected.line)?;
    let bar = *row.bars.get(selected.bar)?;
    ui.horizontal_wrapped(|ui| {
        ui.add_enabled_ui(editable, |ui| {
            ui.weak(format!(
                "{} · muoto {}/{} · {:.3}–{:.3} s",
                row.actor,
                selected.bar + 1,
                row.bars.len(),
                crate::fmt_ui::Num((row.start + bar.start) as f64 / RATE),
                crate::fmt_ui::Num((row.start + bar.end) as f64 / RATE),
            ));
            let mut viseme = bar.viseme;
            egui::ComboBox::from_id_salt("viseme_lane_shape")
                .selected_text(viseme_label(viseme))
                .show_ui(ui, |ui| {
                    for v in ALL_VISEMES {
                        ui.selectable_value(&mut viseme, v, viseme_label(v));
                    }
                })
                .response
                .named("Suun muoto");
            if viseme != bar.viseme {
                lane.brush = Some(viseme);
                action = edit(
                    row,
                    viseme_edit::set_viseme(&row.bars, selected.bar, viseme, row.duration),
                    Some(selected.bar),
                    format!("Suun muodoksi vaihdettiin {}.", viseme_label(viseme)),
                );
            }
            if ui
                .button("Jaa")
                .on_hover_text("S: jaa toistopäästä tai keskeltä")
                .clicked()
            {
                action = lane_command(LaneKey::Split, lane, rows, playhead, fps);
            }
            if ui
                .button("Lisää toistopäähän")
                .on_hover_text("Enter")
                .clicked()
            {
                action = lane_command(LaneKey::Insert, lane, rows, playhead, fps);
            }
            if ui.button("Poista").on_hover_text("Delete").clicked() {
                action = lane_command(LaneKey::Delete, lane, rows, playhead, fps);
            }
            let revertible = matches!(row.state, LineEditState::Applied | LineEditState::Stale(_));
            if ui
                .add_enabled(revertible, egui::Button::new("Palauta valmisteltu ajoitus"))
                .on_hover_text("Poistaa tämän repliikin käsin tehdyn suun ajoituksen")
                .clicked()
            {
                lane.selected = None;
                action = Some(VisemeAction::Revert { line: row.line });
            }
        });
    });
    action
}

impl Studio {
    /// The manifest preview and export use: the prepared one with this project's
    /// viseme edits applied. Also records each line's state for the lane.
    pub(crate) fn edited_manifest(&mut self, base: &SceneManifest) -> SceneManifest {
        let mut manifest = base.clone();
        let edits = self
            .project_document
            .as_ref()
            .map(|d| d.viseme_edits.clone())
            .unwrap_or_default();
        self.viseme_lane.states = match &self.script {
            Some(script) => apply_edits::apply(&mut manifest, script, self.scene_index, &edits),
            None => vec![],
        };
        manifest
    }

    /// Re-apply the edits to the open scene preview after they changed.
    pub(crate) fn refresh_viseme_manifest(&mut self) {
        let Some(base) = self
            .scene_preview
            .as_ref()
            .map(|p| Arc::clone(&p.base_manifest))
        else {
            return;
        };
        let manifest = Arc::new(self.edited_manifest(&base));
        if let Some(preview) = self.scene_preview.as_mut() {
            preview.manifest = manifest;
        }
    }

    /// Undo/redo of a change that touched only viseme edits restores them without
    /// discarding the prepared scene audio. Returns false for any other change.
    pub(crate) fn restore_viseme_only(
        &mut self,
        snapshot: &crate::project_history::Snapshot,
    ) -> bool {
        if snapshot.source != self.source {
            return false;
        }
        let (Some(current), Some(restored)) = (self.snapshot().document(), snapshot.document())
        else {
            return false;
        };
        if current.viseme_edits == restored.viseme_edits {
            return false;
        }
        let mut same = restored.clone();
        same.viseme_edits = current.viseme_edits.clone();
        let equal = serde_json::to_value(&same).ok() == serde_json::to_value(&current).ok();
        if !equal || restored.viseme_edits.validate().is_err() {
            return false;
        }
        if let Some(document) = self.project_document.as_mut() {
            document.viseme_edits = restored.viseme_edits;
        } else {
            return false;
        }
        self.viseme_lane.drag = None;
        self.refresh_viseme_manifest();
        true
    }

    pub(crate) fn apply_viseme_action(&mut self, action: VisemeAction) {
        if let VisemeAction::Seek(time) = action {
            self.seek_scene(time);
            return;
        }
        if !self.editing_idle() || self.scene_playing() {
            return;
        }
        let Some(script) = self.script.clone() else {
            return;
        };
        let Some(scene) = script.scenes.get(self.scene_index) else {
            return;
        };
        let Some(base) = self
            .scene_preview
            .as_ref()
            .filter(|p| p.scene == scene.id)
            .map(|p| Arc::clone(&p.base_manifest))
        else {
            self.set_error("Valmistele kohtauksen ääni ennen suun muotojen muokkaamista.");
            return;
        };
        self.flush_text_edit();
        if self.project_document.is_none() {
            match motion_project::ProjectDocument::new(self.source.clone()) {
                Ok(document) => self.project_document = Some(document),
                Err(error) => {
                    self.set_error(format!("Suun muotoja ei voi tallentaa projektiin: {error}"));
                    return;
                }
            }
        }
        let before = self.snapshot();
        let Some(document) = self.project_document.as_ref() else {
            return;
        };
        let mut edits = document.viseme_edits.clone();
        let (select, message) = match action {
            VisemeAction::Seek(_) => unreachable!("handled above"),
            VisemeAction::Edit {
                line,
                bars,
                select,
                message,
            } => {
                let previous = u32::try_from(line)
                    .ok()
                    .and_then(|l| edits.get(&scene.id, l))
                    .filter(|_| {
                        matches!(
                            self.viseme_lane.states.get(line),
                            Some(LineEditState::Applied)
                        )
                    });
                match apply_edits::line_edit(&base, &script, self.scene_index, line, bars, previous)
                {
                    Ok(edit) => edits.put(edit),
                    Err(error) => {
                        self.set_error(format!("Suun muotoa ei muutettu: {error}"));
                        return;
                    }
                }
                (select.map(|bar| BarRef { line, bar }), message)
            }
            VisemeAction::Revert { line } => {
                let Ok(line) = u32::try_from(line) else {
                    return;
                };
                if edits.remove(&scene.id, line).is_none() {
                    return;
                }
                (
                    None,
                    "Repliikin valmisteltu suun ajoitus palautettiin.".to_string(),
                )
            }
        };
        if let Err(error) = edits.validate() {
            self.set_error(format!("Suun muotoa ei muutettu: {error}"));
            return;
        }
        if let Some(document) = self.project_document.as_mut() {
            document.viseme_edits = edits;
        }
        self.history.record(before, self.snapshot());
        self.viseme_lane.selected = select;
        self.refresh_viseme_manifest();
        self.set_status(
            format!("{message} Ajoitus on käsin tehty (ei pakotettu kohdistus). Kumoa palauttaa."),
            crate::status::Severity::Info,
        );
    }
}

#[cfg(test)]
mod label_tests {
    use super::*;

    #[test]
    fn every_shape_has_a_finnish_label_distinct_from_its_file_id() {
        use motion_lipsync::mouth_chart::viseme_name;
        let mut seen = std::collections::BTreeSet::new();
        for v in ALL_VISEMES {
            assert!(seen.insert(viseme_label(v)), "duplicate label");
            assert!(!viseme_short(v).is_empty());
            // Multi-letter English ids never reach the menu.
            if viseme_name(v).len() > 1 {
                assert_ne!(viseme_label(v), viseme_name(v));
                assert!(!viseme_label(v).contains('_'));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use motion_voice::export::{DialogueManifest, SampleViseme};

    fn bar(start: u64, end: u64, viseme: Viseme) -> VisemeBar {
        VisemeBar { start, end, viseme }
    }
    fn row() -> Row {
        Row {
            line: 0,
            actor: "EMMA".into(),
            start: 12_000,
            duration: 24_000,
            bars: vec![bar(0, 2_000, Viseme::Closed), bar(4_000, 8_000, Viseme::A)],
            source: None,
            state: LineEditState::Prepared,
        }
    }
    fn select(lane: &mut VisemeLane, line: usize, bar: usize) {
        lane.selected = Some(BarRef { line, bar });
    }
    fn edited(action: Option<VisemeAction>) -> Vec<VisemeBar> {
        match action {
            Some(VisemeAction::Edit { bars, .. }) => bars,
            other => panic!("expected an edit, got {other:?}"),
        }
    }

    #[test]
    fn frame_steps_land_on_frame_starts() {
        // 24 fps: one frame is 1000 samples.
        assert_eq!(step_frames(12_000, 1, 24), 13_000);
        assert_eq!(step_frames(12_000, -1, 24), 11_000);
        assert_eq!(step_frames(12_500, 1, 24), 13_000);
        assert_eq!(step_frames(12_500, -1, 24), 12_000);
        assert_eq!(step_frames(12_000, 10, 24), 22_000);
        assert_eq!(step_frames(500, -5, 24), 0);
        // 30 fps: 800 samples per frame.
        assert_eq!(step_frames(0, 1, 30), 800);
        assert_eq!(snap(12_499, 24), 12_000);
        assert_eq!(snap(12_500, 24), 13_000);
        assert_eq!(snap(401, 30), 800);
    }

    #[test]
    fn keyboard_selects_moves_resizes_and_cycles() {
        let rows = [row()];
        let mut lane = VisemeLane::default();
        // Nothing selected: the bar nearest the playhead (scene 17 000 = clip 5 000).
        assert_eq!(
            lane_command(
                LaneKey::Select { forward: true },
                &mut lane,
                &rows,
                17_000,
                24
            ),
            Some(VisemeAction::Seek(16_000.0 / RATE))
        );
        assert_eq!(lane.selected, Some(BarRef { line: 0, bar: 1 }));
        assert_eq!(
            lane_command(LaneKey::Select { forward: false }, &mut lane, &rows, 0, 24),
            Some(VisemeAction::Seek(0.5))
        );
        select(&mut lane, 0, 1);
        let moved = edited(lane_command(LaneKey::Move(-1), &mut lane, &rows, 0, 24));
        assert_eq!(moved[1], bar(3_000, 7_000, Viseme::A));
        let moved = edited(lane_command(LaneKey::Move(-10), &mut lane, &rows, 0, 24));
        assert_eq!(moved[1], bar(2_000, 6_000, Viseme::A), "stops at neighbour");
        let longer = edited(lane_command(
            LaneKey::Resize(Edge::End, 1),
            &mut lane,
            &rows,
            0,
            24,
        ));
        assert_eq!(longer[1], bar(4_000, 9_000, Viseme::A));
        let earlier = edited(lane_command(
            LaneKey::Resize(Edge::Start, -1),
            &mut lane,
            &rows,
            0,
            24,
        ));
        assert_eq!(earlier[1], bar(3_000, 8_000, Viseme::A));
        let cycled = edited(lane_command(
            LaneKey::Cycle { forward: true },
            &mut lane,
            &rows,
            0,
            24,
        ));
        assert_eq!(cycled[1].viseme, Viseme::E);
        assert_eq!(lane.brush, Some(Viseme::E));
    }

    #[test]
    fn keyboard_splits_inserts_and_deletes() {
        let rows = [row()];
        let mut lane = VisemeLane::default();
        select(&mut lane, 0, 1);
        // Playhead inside the bar: split there.
        let split = edited(lane_command(LaneKey::Split, &mut lane, &rows, 18_000, 24));
        assert_eq!(
            &split[1..],
            [bar(4_000, 6_000, Viseme::A), bar(6_000, 8_000, Viseme::A)]
        );
        // Playhead elsewhere: split at the frame nearest the middle.
        let split = edited(lane_command(LaneKey::Split, &mut lane, &rows, 0, 24));
        assert_eq!(split[1].end, 6_000);
        // Insert into the rest gap under the playhead with the brush shape.
        lane.brush = Some(Viseme::O);
        let inserted = edited(lane_command(LaneKey::Insert, &mut lane, &rows, 14_000, 24));
        assert_eq!(inserted[1], bar(2_000, 4_000, Viseme::O));
        // Covered sample: no insert.
        assert_eq!(
            lane_command(LaneKey::Insert, &mut lane, &rows, 17_000, 24),
            None
        );
        let deleted = edited(lane_command(LaneKey::Delete, &mut lane, &rows, 0, 24));
        assert_eq!(deleted, [bar(0, 2_000, Viseme::Closed)]);
        assert_eq!(lane.selected, None);
        assert_eq!(lane_command(LaneKey::Delete, &mut lane, &rows, 0, 24), None);
    }

    #[test]
    fn drag_proposal_snaps_unless_precise_and_respects_neighbours() {
        let row = row();
        let drag = BarDrag {
            at: BarRef { line: 0, bar: 1 },
            kind: DragKind::Move,
            origin_x: 0.0,
            original: row.bars.clone(),
            proposed: row.bars.clone(),
        };
        assert_eq!(
            drag_proposal(&drag, &row, 1_400, 24, false)[1],
            bar(5_000, 9_000, Viseme::A)
        );
        assert_eq!(
            drag_proposal(&drag, &row, 1_400, 24, true)[1],
            bar(5_400, 9_400, Viseme::A)
        );
        assert_eq!(
            drag_proposal(&drag, &row, -9_000, 24, false)[1],
            bar(2_000, 6_000, Viseme::A)
        );
        let edge = BarDrag {
            kind: DragKind::Edge(Edge::End),
            ..drag
        };
        assert_eq!(
            drag_proposal(&edge, &row, 99_000, 24, false)[1],
            bar(4_000, 24_000, Viseme::A)
        );
    }

    fn settle(studio: &mut Studio) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while studio.busy {
            studio.poll();
            assert!(std::time::Instant::now() < deadline, "{}", studio.status);
            std::thread::sleep(std::time::Duration::from_millis(3));
        }
    }

    /// Model-free sound check (imported WAVs, no synthesis, no download): an edit
    /// changes the manifest preview reads, export writes the same manifest, and
    /// undo/redo restore it in one step without re-preparing the audio.
    #[test]
    fn edit_reaches_preview_and_export_and_undoes_in_one_step() {
        let mut studio = Studio::default();
        studio.load_sound_check();
        settle(&mut studio);
        let preview = studio.scene_preview.as_ref().expect("prepared scene");
        let base = Arc::clone(&preview.base_manifest);
        assert!(!base.dialogue.is_empty());
        let clip = &base.dialogue[0];
        assert!(clip.duration_frames > 3_000);
        let bars = vec![bar(0, 1_000, Viseme::Closed), bar(1_000, 3_000, Viseme::O)];
        studio.apply_viseme_action(VisemeAction::Edit {
            line: 0,
            bars: bars.clone(),
            select: Some(1),
            message: "test".into(),
        });
        assert!(studio.history.can_undo());
        let preview = studio.scene_preview.as_ref().expect("preview kept");
        let edited = &preview.manifest.dialogue[0];
        assert_eq!(edited.alignment_source, Some(AlignmentSource::Manual));
        assert_eq!(apply_edits::clip_bars(edited), bars);
        assert_eq!(
            edited.visemes[0].start_frame, clip.start_frame,
            "bars sit on the scene's 24 kHz clock at the clip start"
        );
        // The prepared manifest is unchanged; other lines keep their provenance.
        assert_eq!(preview.base_manifest.dialogue[0].visemes, clip.visemes);
        for (a, b) in preview.manifest.dialogue.iter().zip(&base.dialogue).skip(1) {
            assert_eq!(a.visemes, b.visemes);
            assert_eq!(a.alignment_source, b.alignment_source);
        }
        assert_eq!(studio.viseme_lane.states[0], LineEditState::Applied);
        let document = studio.project_document.as_ref().unwrap();
        let stored = &document.viseme_edits.lines[0];
        assert_eq!(stored.bars, bars);
        assert_eq!(stored.derived_from, clip.alignment_source);
        // The project roundtrips the edit.
        let mut saved = document.clone();
        saved.source = studio.source.clone();
        let reopened = motion_project::decode(&motion_project::encode(&saved).unwrap()).unwrap();
        assert_eq!(reopened.viseme_edits, document.viseme_edits);

        // Export writes exactly the manifest the preview draws from.
        let root = studio.demo_assets.as_ref().unwrap().root.clone();
        let out = root.join("viseme-lane-export");
        studio.export_path = out.to_string_lossy().into_owned();
        studio.export_format = crate::export_worker::Format::Svg;
        studio.start_export(false);
        assert!(studio.export_busy, "{}", studio.status);
        settle(&mut studio);
        let written: SceneManifest =
            serde_json::from_slice(&std::fs::read(out.join("scene.json")).unwrap()).unwrap();
        let shown = &studio.scene_preview.as_ref().unwrap().manifest;
        assert_eq!(
            serde_json::to_value(&written).unwrap(),
            serde_json::to_value(shown.as_ref()).unwrap()
        );
        assert_eq!(
            written.dialogue[0].alignment_source,
            Some(AlignmentSource::Manual)
        );

        // One undo step restores the prepared timing without dropping the audio.
        studio.undo_edit(false);
        let preview = studio.scene_preview.as_ref().expect("audio kept on undo");
        assert_eq!(preview.manifest.dialogue[0].visemes, clip.visemes);
        assert_eq!(
            preview.manifest.dialogue[0].alignment_source,
            clip.alignment_source
        );
        assert!(studio
            .project_document
            .as_ref()
            .unwrap()
            .viseme_edits
            .is_empty());
        studio.undo_edit(true);
        let preview = studio.scene_preview.as_ref().unwrap();
        assert_eq!(apply_edits::clip_bars(&preview.manifest.dialogue[0]), bars);

        // Revert drops the edit as another single step.
        studio.apply_viseme_action(VisemeAction::Revert { line: 0 });
        let preview = studio.scene_preview.as_ref().unwrap();
        assert_eq!(preview.manifest.dialogue[0].visemes, clip.visemes);
        studio.undo_edit(false);
        let preview = studio.scene_preview.as_ref().unwrap();
        assert_eq!(apply_edits::clip_bars(&preview.manifest.dialogue[0]), bars);
    }

    #[test]
    fn rows_read_the_edited_manifest() {
        let manifest = SceneManifest {
            schema_version: 1,
            scene_id: "s".into(),
            sample_rate: DIALOGUE_SAMPLE_RATE,
            channels: 1,
            total_frames: 48_000,
            dialogue: vec![DialogueManifest {
                actor: "EMMA".into(),
                start_frame: 1_000,
                duration_frames: 5_000,
                trim_start_frame: 0,
                gain: 1.0,
                alignment_source: Some(AlignmentSource::Manual),
                visemes: vec![SampleViseme {
                    start_frame: 2_000,
                    end_frame: 3_000,
                    viseme: Viseme::U,
                }],
            }],
            cues: vec![],
        };
        let rows = rows(&manifest, &[LineEditState::Applied]);
        assert_eq!(rows[0].bars, [bar(1_000, 2_000, Viseme::U)]);
        assert_eq!(source_label(&rows[0]), "käsin");
        assert_eq!(next_viseme(Viseme::U, true), Viseme::Rest);
        assert_eq!(next_viseme(Viseme::Rest, false), Viseme::U);
    }
}
