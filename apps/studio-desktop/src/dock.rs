//! Workspace layout: where the project list, stage, inspector, timeline and
//! status bar go inside the window. The sizes are plain geometry so they can be
//! tested without a window.
//!
//! The panels are placed by hand, not with egui's side and bottom panels,
//! because egui's Tab order is the order the widgets are added in, and a panel
//! has to be added before the central area. Placing the regions ourselves lets
//! the code add them in reading order: project list, stage, inspector, timeline.
//!
//! Wide windows show every region. When the window (after interface zoom and
//! text size) is too small for that, one region fills the workspace at a time
//! and a row of tabs switches between them, so nothing is cut off.
use eframe::egui::{self, pos2, vec2, Rect};

/// Height of the status bar at 100 % text size.
const STATUS_HEIGHT: f32 = 27.0;
/// Width of the draggable gap between two regions.
pub(crate) const GAP: f32 = 6.0;
const MIN_LEFT: f32 = 170.0;
const MIN_RIGHT: f32 = 210.0;
const MIN_TIMELINE: f32 = 110.0;
/// The stage column is never narrower than this in the full layout.
const MIN_CENTER: f32 = 420.0;
/// The stage column is never shorter than this in the full layout.
const MIN_CENTER_HEIGHT: f32 = 380.0;
const TAB_ROW: f32 = 34.0;

/// Panel sizes the user has chosen, in points at 100 % text size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Dock {
    pub left: f32,
    pub right: f32,
    pub timeline: f32,
}

impl Default for Dock {
    fn default() -> Self {
        Self {
            left: 250.0,
            right: 290.0,
            timeline: 150.0,
        }
    }
}

/// The region shown in the compact layout.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum View {
    #[default]
    Stage,
    Project,
    Timeline,
    Inspector,
}

impl View {
    /// Every region, in the order of the compact tabs. Their names depend on
    /// the stage.
    pub(crate) const ALL: [View; 4] = [View::Stage, View::Project, View::Timeline, View::Inspector];
}

/// Which side regions the current stage uses. The stage column and the status
/// bar are always there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Parts {
    pub left: bool,
    pub right: bool,
    pub timeline: bool,
}

impl Parts {
    #[cfg(test)]
    pub(crate) const ALL: Self = Self {
        left: true,
        right: true,
        timeline: true,
    };

    pub(crate) fn has(self, view: View) -> bool {
        match view {
            View::Stage => true,
            View::Project => self.left,
            View::Timeline => self.timeline,
            View::Inspector => self.right,
        }
    }

    /// `view`, or the stage column when this stage has no such region.
    pub(crate) fn shown(self, view: View) -> View {
        if self.has(view) {
            view
        } else {
            View::Stage
        }
    }
}

/// Where every region goes. `None` means the region is not shown.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Rects {
    pub tabs: Option<Rect>,
    pub left: Option<Rect>,
    pub stage: Option<Rect>,
    pub right: Option<Rect>,
    pub timeline: Option<Rect>,
    pub status: Rect,
}

impl Rects {
    #[cfg(test)]
    pub(crate) fn compact(&self) -> bool {
        self.tabs.is_some()
    }
}

/// Splits `avail` into regions. `text_scale` is the text size relative to the
/// default (1.0 = 100 %); minimum sizes grow with it.
pub(crate) fn layout(avail: Rect, dock: &Dock, view: View, text_scale: f32, parts: Parts) -> Rects {
    let ts = if text_scale.is_finite() {
        text_scale.clamp(1.0, 3.0)
    } else {
        1.0
    };
    let status_height = (STATUS_HEIGHT * ts).min(avail.height());
    let status = Rect::from_min_max(
        pos2(avail.left(), avail.bottom() - status_height),
        avail.max,
    );
    let body = Rect::from_min_max(avail.min, pos2(avail.right(), status.top()));
    let (min_left, min_right) = (MIN_LEFT * ts, MIN_RIGHT * ts);
    let min_timeline = MIN_TIMELINE * ts;
    // An absent region takes no room, not even its gap.
    let keep = |present: bool, size: f32| if present { size } else { 0.0 };
    let gap_left = keep(parts.left, GAP);
    let gap_right = keep(parts.right, GAP);
    let need_width = keep(parts.left, min_left)
        + keep(parts.right, min_right)
        + MIN_CENTER
        + gap_left
        + gap_right;
    let need_height = MIN_CENTER_HEIGHT + keep(parts.timeline, min_timeline + GAP);
    let room_for_full = body.width() >= need_width && body.height() >= need_height;
    if !room_for_full {
        let tabs = Rect::from_min_size(
            body.min,
            vec2(body.width(), (TAB_ROW * ts).min(body.height())),
        );
        let content = Rect::from_min_max(pos2(body.left(), tabs.bottom()), body.max);
        let mut rects = Rects {
            tabs: Some(tabs),
            left: None,
            stage: None,
            right: None,
            timeline: None,
            status,
        };
        match parts.shown(view) {
            View::Stage => rects.stage = Some(content),
            View::Project => rects.left = Some(content),
            View::Timeline => rects.timeline = Some(content),
            View::Inspector => rects.right = Some(content),
        }
        return rects;
    }
    // The side panels take at most 30 % of the width each, and the timeline at
    // most 40 % of the height, so the stage always keeps the rest.
    let side = |chosen: f32, min: f32| chosen.max(0.0).max(min).min((body.width() * 0.3).max(min));
    // Both side panels shrink toward their minimum before the stage column
    // gets narrower than MIN_CENTER.
    let mut left = keep(parts.left, side(dock.left, min_left));
    let mut right = keep(parts.right, side(dock.right, min_right));
    let over = MIN_CENTER + gap_left + gap_right - (body.width() - left - right);
    if over > 0.0 {
        let from_right = over.min((right - min_right).max(0.0));
        right -= from_right;
        left -= (over - from_right).min((left - min_left).max(0.0));
    }
    let timeline = keep(
        parts.timeline,
        dock.timeline.max(0.0).max(min_timeline).min(
            (body.height() - MIN_CENTER_HEIGHT - GAP)
                .min(body.height() * 0.4)
                .max(min_timeline),
        ),
    );
    let top = body.top();
    let main_bottom = body.bottom() - timeline - keep(parts.timeline, GAP);
    let left_rect = parts.left.then(|| {
        Rect::from_min_max(
            pos2(body.left(), top),
            pos2(body.left() + left, main_bottom),
        )
    });
    let right_rect = parts.right.then(|| {
        Rect::from_min_max(
            pos2(body.right() - right, top),
            pos2(body.right(), main_bottom),
        )
    });
    let stage = Rect::from_min_max(
        pos2(body.left() + left + gap_left, top),
        pos2(body.right() - right - gap_right, main_bottom),
    );
    let timeline_rect = parts
        .timeline
        .then(|| Rect::from_min_max(pos2(body.left(), main_bottom + GAP), body.max));
    Rects {
        tabs: None,
        left: left_rect,
        stage: Some(stage),
        right: right_rect,
        timeline: timeline_rect,
        status,
    }
}

/// The text size relative to the default 13-point body text.
pub(crate) fn text_scale(style: &egui::Style) -> f32 {
    style
        .text_styles
        .get(&egui::TextStyle::Body)
        .map_or(1.0, |font| (font.size / 13.0).max(1.0))
}

/// A body-text-relative font size: bars and labels painted by hand follow the
/// user's text size setting.
pub(crate) fn scaled(ui: &egui::Ui, points: f32) -> f32 {
    points * text_scale(ui.style())
}

/// Clamps the user's panel sizes to what `layout` accepts and applies a drag
/// of the gap between two regions.
impl Dock {
    pub(crate) fn drag_left(&mut self, dx: f32) {
        self.left = (self.left + dx).clamp(MIN_LEFT, 600.0);
    }
    pub(crate) fn drag_right(&mut self, dx: f32) {
        self.right = (self.right - dx).clamp(MIN_RIGHT, 600.0);
    }
    pub(crate) fn drag_timeline(&mut self, dy: f32) {
        self.timeline = (self.timeline - dy).clamp(MIN_TIMELINE, 800.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn avail(w: f32, h: f32) -> Rect {
        Rect::from_min_size(pos2(0.0, 50.0), vec2(w, h))
    }

    fn all(rects: &Rects) -> Vec<Rect> {
        [
            rects.tabs,
            rects.left,
            rects.stage,
            rects.right,
            rects.timeline,
        ]
        .into_iter()
        .flatten()
        .chain([rects.status])
        .collect()
    }

    #[test]
    fn regions_never_overlap_and_stay_inside_the_window() {
        for (w, h) in [
            (1408.0, 700.0),
            (1280.0, 640.0),
            (940.0, 440.0),
            (704.0, 340.0),
            (400.0, 200.0),
        ] {
            for ts in [1.0, 1.25, 1.5, 2.0] {
                for view in View::ALL {
                    let area = avail(w, h);
                    let rects = layout(area, &Dock::default(), view, ts, Parts::ALL);
                    let list = all(&rects);
                    for (i, a) in list.iter().enumerate() {
                        assert!(
                            area.expand(0.01).contains_rect(*a) || a.height() <= 0.0,
                            "{w}x{h} text {ts}: {a:?} escapes {area:?}"
                        );
                        for b in &list[i + 1..] {
                            assert!(
                                !a.shrink(0.01).intersects(b.shrink(0.01)),
                                "{w}x{h} text {ts}: {a:?} overlaps {b:?}"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_large_window_shows_everything_and_gives_the_stage_most_of_the_width() {
        let rects = layout(
            avail(1408.0, 700.0),
            &Dock::default(),
            View::Stage,
            1.0,
            Parts::ALL,
        );
        assert!(!rects.compact());
        let stage = rects.stage.unwrap();
        assert!(stage.width() >= 800.0, "stage {}", stage.width());
        assert!(rects.left.is_some() && rects.right.is_some() && rects.timeline.is_some());
    }

    #[test]
    fn a_small_window_shows_one_region_at_a_time_with_tabs() {
        let rects = layout(
            avail(704.0, 340.0),
            &Dock::default(),
            View::Inspector,
            1.0,
            Parts::ALL,
        );
        assert!(rects.compact());
        assert!(rects.stage.is_none() && rects.left.is_none() && rects.timeline.is_none());
        assert!(rects.right.unwrap().height() > 150.0);
    }

    #[test]
    fn bigger_text_grows_the_minimum_sizes() {
        let normal = layout(
            avail(1100.0, 700.0),
            &Dock::default(),
            View::Stage,
            1.0,
            Parts::ALL,
        );
        let large = layout(
            avail(1100.0, 700.0),
            &Dock::default(),
            View::Stage,
            1.5,
            Parts::ALL,
        );
        assert!(!normal.compact());
        assert!(large.status.height() > normal.status.height());
    }

    #[test]
    fn nonsense_sizes_still_give_a_valid_layout() {
        let dock = Dock {
            left: f32::NAN,
            right: -50.0,
            timeline: f32::INFINITY,
        };
        let rects = layout(
            avail(1300.0, 700.0),
            &dock,
            View::Stage,
            f32::NAN,
            Parts::ALL,
        );
        let stage = rects.stage.unwrap();
        assert!(stage.width() > 0.0 && stage.height() > 0.0);
    }

    #[test]
    fn a_stage_without_side_regions_gives_their_room_to_the_stage_column() {
        let parts = Parts {
            left: true,
            right: false,
            timeline: false,
        };
        let area = avail(1280.0, 700.0);
        let rects = layout(area, &Dock::default(), View::Inspector, 1.0, parts);
        assert!(rects.right.is_none() && rects.timeline.is_none() && !rects.compact());
        let stage = rects.stage.unwrap();
        assert_eq!(stage.right(), area.right());
        assert_eq!(stage.bottom(), rects.status.top());
        // A view the stage does not have falls back to the stage column.
        let small = layout(
            avail(500.0, 300.0),
            &Dock::default(),
            View::Inspector,
            1.0,
            parts,
        );
        assert!(small.compact() && small.stage.is_some() && small.right.is_none());
    }

    #[test]
    fn dragging_a_gap_is_clamped() {
        let mut dock = Dock::default();
        dock.drag_left(10_000.0);
        dock.drag_right(-10_000.0);
        dock.drag_timeline(-10_000.0);
        assert!(dock.left <= 600.0 && dock.right <= 600.0 && dock.timeline <= 800.0);
        dock.drag_left(-10_000.0);
        assert_eq!(dock.left, MIN_LEFT);
    }
}
