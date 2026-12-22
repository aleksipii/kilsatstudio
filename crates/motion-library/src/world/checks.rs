//! Quality checks over a [`WorldModel`] (workstream W8).
//!
//! [`check`] runs W2's [`audit`] (overlap, fixtures off the floor, blocked or
//! floorless doors, unreachable fixtures, floor pockets) and adds the checks
//! that audit does not cover: obstructed door keep-clear strips, passages
//! narrower than [`QcOptions::min_passage`], openings without a supporting
//! wall, and light/shadow inconsistencies. Pure and deterministic: the output
//! is sorted and every measured distance is quantised to 1/64.
//!
//! The checks never mutate the model; see [`super::repair`] for proposals.
use super::model::{Entity, EntityKind, Opening, OpeningKind, WorldModel, ZoneKind};
use super::nav::overlaps;
use super::placement::{audit, door_geometry, ConflictCode, Severity};
use motion_art::{Rect, TimeOfDay, MAX_COORDINATE};
use std::collections::BTreeSet;

/// Default minimum clear width of a passage between two fixtures.
pub const DEFAULT_MIN_PASSAGE: f64 = 0.75;
const EPS: f64 = 1.0 / 4096.0;

/// Quantise to 1/64.
pub fn q64(v: f64) -> f64 {
    (v * 64.0).round() / 64.0
}

/// Failures of the QC and repair functions (never panics on bad input).
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum QcError {
    #[error("{id:?}: {field} must be finite and within bounds")]
    NonFinite { id: String, field: &'static str },
    #[error("min_passage must be finite and in 0..=100")]
    InvalidOptions,
    #[error("unknown id {id:?}")]
    UnknownId { id: String },
    #[error("{id:?} is locked and cannot be changed")]
    Locked { id: String },
    #[error("stale repair: {id:?} no longer matches the plan")]
    Stale { id: String },
}

/// What a check found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum QcKind {
    /// Two fixtures overlap.
    Overlap,
    /// A fixture is not on the floor.
    OutsideFloor,
    /// A door is blocked: its approach cell or keep-clear strip is obstructed.
    BlockedDoor,
    /// A door has no floor in front of it.
    DoorWithoutFloor,
    /// A fixture or door cannot be reached from the first door.
    Unreachable,
    /// Walkable floor cut off from the entrance.
    FloorPocket,
    /// A gap between two fixtures is narrower than the minimum passage.
    NarrowPassage,
    /// An opening has no wall to sit in (unknown or non-wall host, or outside it).
    OpeningWithoutWall,
    /// The ambient light strength disagrees with the time of day.
    AmbientMismatch,
    /// A lamp's centre is covered by another fixture, so it casts no usable light.
    LampShadowed,
}

/// One finding. Sorted by `(severity, kind, subject, detail)`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct QcIssue {
    pub severity: Severity,
    pub kind: QcKind,
    /// Primary id (entity, opening or the model id).
    pub subject: String,
    /// Other ids involved, sorted; the repair planner may move any unlocked one.
    pub related: Vec<String>,
    pub detail: String,
}

/// Check parameters. `locked` ids are never moved by the repair planner.
#[derive(Debug, Clone, PartialEq)]
pub struct QcOptions {
    pub min_passage: f64,
    pub locked: BTreeSet<String>,
}

impl Default for QcOptions {
    fn default() -> Self {
        QcOptions {
            min_passage: DEFAULT_MIN_PASSAGE,
            locked: BTreeSet::new(),
        }
    }
}

fn sane(v: f64) -> bool {
    v.is_finite() && v.abs() <= MAX_COORDINATE
}

fn rect_sane(r: &Rect) -> bool {
    [r.x, r.y, r.width, r.height].into_iter().all(sane) && r.width > 0.0 && r.height > 0.0
}

/// Bounds check so the checks and the nav grid cannot be fed NaN or huge input.
fn prepare(model: &WorldModel, opts: &QcOptions) -> Result<(), QcError> {
    if !opts.min_passage.is_finite() || !(0.0..=100.0).contains(&opts.min_passage) {
        return Err(QcError::InvalidOptions);
    }
    for (field, v) in [("width", model.width), ("height", model.height)] {
        if !sane(v) || v <= 0.0 || v > 4096.0 {
            return Err(QcError::NonFinite {
                id: model.id.clone(),
                field,
            });
        }
    }
    let rects = model
        .zones
        .iter()
        .map(|z| (&z.id, &z.rect))
        .chain(model.openings.iter().map(|o| (&o.id, &o.rect)))
        .chain(model.entities.iter().map(|e| (&e.id, &e.rect)));
    for (id, r) in rects {
        if !rect_sane(r) {
            return Err(QcError::NonFinite {
                id: id.clone(),
                field: "rect",
            });
        }
    }
    if let Some((_, s)) = &model.environment.ambient {
        if !s.is_finite() {
            return Err(QcError::NonFinite {
                id: model.id.clone(),
                field: "ambient",
            });
        }
    }
    Ok(())
}

pub(super) fn is_fixture(e: &Entity) -> bool {
    matches!(e.kind, EntityKind::Fixture | EntityKind::Prop)
}

pub(super) fn inside(inner: &Rect, outer: &Rect) -> bool {
    inner.x >= outer.x - EPS
        && inner.y >= outer.y - EPS
        && inner.x + inner.width <= outer.x + outer.width + EPS
        && inner.y + inner.height <= outer.y + outer.height + EPS
}

/// Acceptable ambient strength `(min, max)` for a time of day.
pub fn ambient_range(t: TimeOfDay) -> (f64, f64) {
    match t {
        TimeOfDay::Day => (0.0, 0.3),
        TimeOfDay::Morning => (0.0, 0.5),
        TimeOfDay::Evening => (0.15, 0.65),
        TimeOfDay::Night => (0.45, 1.0),
    }
}

fn map_code(c: ConflictCode) -> QcKind {
    match c {
        ConflictCode::Overlap => QcKind::Overlap,
        ConflictCode::OutsideFloor => QcKind::OutsideFloor,
        ConflictCode::DoorBlocked => QcKind::BlockedDoor,
        ConflictCode::DoorWithoutFloor => QcKind::DoorWithoutFloor,
        ConflictCode::Unreachable => QcKind::Unreachable,
        ConflictCode::FloorPocket => QcKind::FloorPocket,
        ConflictCode::OpeningDoesNotFit => QcKind::OpeningWithoutWall,
        // Placement-time codes cannot arise from `audit`; keep them visible.
        ConflictCode::ItemUnplaceable | ConflictCode::BelowMinimum => QcKind::FloorPocket,
    }
}

/// Run every check. Deterministic and sorted; does not mutate the model.
pub fn check(model: &WorldModel, opts: &QcOptions) -> Result<Vec<QcIssue>, QcError> {
    prepare(model, opts)?;
    let mut out: Vec<QcIssue> = Vec::new();
    let fixtures: Vec<&Entity> = {
        let mut f: Vec<&Entity> = model.entities.iter().filter(|e| is_fixture(e)).collect();
        f.sort_by(|a, b| a.id.cmp(&b.id));
        f
    };

    for c in audit(model) {
        let kind = map_code(c.code);
        let mut related = Vec::new();
        if kind == QcKind::Overlap {
            if let Some(other) = c.detail.strip_prefix("overlaps ") {
                related.push(other.to_owned());
            }
        }
        out.push(QcIssue {
            severity: c.severity,
            kind,
            subject: c.subject,
            related,
            detail: c.detail,
        });
    }

    door_strips(model, &fixtures, &mut out);
    narrow_passages(model, &fixtures, opts.min_passage, &mut out);
    openings_without_wall(model, &mut out);
    light_checks(model, &fixtures, &mut out);

    // A door blocked by audit and by the strip check is one finding.
    out.sort();
    out.dedup_by(|b, a| {
        a.kind == QcKind::BlockedDoor && b.kind == QcKind::BlockedDoor && a.subject == b.subject
    });
    // Fixtures obstructing a blocked door become the door's related ids.
    for issue in &mut out {
        if issue.kind == QcKind::BlockedDoor && issue.related.is_empty() {
            if let Some(d) = model.openings.iter().find(|o| o.id == issue.subject) {
                issue.related = door_obstructions(model, &fixtures, d);
            }
        }
    }
    out.sort();
    Ok(out)
}

fn door_obstructions(model: &WorldModel, fixtures: &[&Entity], d: &Opening) -> Vec<String> {
    let mut ids = BTreeSet::new();
    for z in model.zones.iter().filter(|z| z.kind == ZoneKind::Floor) {
        if let Some((strip, p)) = door_geometry(&d.rect, &z.rect) {
            let approach = Rect {
                x: p.0 - 0.01,
                y: p.1 - 0.01,
                width: 0.02,
                height: 0.02,
            };
            for e in fixtures {
                if overlaps(&e.rect, &strip) || overlaps(&e.rect, &approach) {
                    ids.insert(e.id.clone());
                }
            }
        }
    }
    ids.into_iter().collect()
}

fn door_strips(model: &WorldModel, fixtures: &[&Entity], out: &mut Vec<QcIssue>) {
    let mut doors: Vec<&Opening> = model
        .openings
        .iter()
        .filter(|o| o.kind == OpeningKind::Door)
        .collect();
    doors.sort_by(|a, b| a.id.cmp(&b.id));
    for d in doors {
        let blockers = door_obstructions(model, fixtures, d);
        if !blockers.is_empty() {
            out.push(QcIssue {
                severity: Severity::Error,
                kind: QcKind::BlockedDoor,
                subject: d.id.clone(),
                detail: format!("keep-clear strip obstructed by {}", blockers.join(", ")),
                related: blockers,
            });
        }
    }
}

/// Gaps between two facing fixtures that are open (> 0) but narrower than `min`.
fn narrow_passages(model: &WorldModel, fixtures: &[&Entity], min: f64, out: &mut Vec<QcIssue>) {
    for (i, a) in fixtures.iter().enumerate() {
        for b in &fixtures[i + 1..] {
            let (ra, rb) = (&a.rect, &b.rect);
            let y_span = ra.y.max(rb.y)..(ra.y + ra.height).min(rb.y + rb.height);
            let x_span = ra.x.max(rb.x)..(ra.x + ra.width).min(rb.x + rb.width);
            let x_gap = (ra.x.max(rb.x)) - (ra.x + ra.width).min(rb.x + rb.width);
            let y_gap = (ra.y.max(rb.y)) - (ra.y + ra.height).min(rb.y + rb.height);
            let mut found: Option<(f64, Rect)> = None;
            if y_span.end - y_span.start > EPS && x_gap > EPS && x_gap < min - EPS {
                let x0 = (ra.x + ra.width).min(rb.x + rb.width);
                found = Some((
                    x_gap,
                    Rect {
                        x: x0,
                        y: y_span.start,
                        width: x_gap,
                        height: y_span.end - y_span.start,
                    },
                ));
            } else if x_span.end - x_span.start > EPS && y_gap > EPS && y_gap < min - EPS {
                let y0 = (ra.y + ra.height).min(rb.y + rb.height);
                found = Some((
                    y_gap,
                    Rect {
                        x: x_span.start,
                        y: y0,
                        width: x_span.end - x_span.start,
                        height: y_gap,
                    },
                ));
            }
            if let Some((gap, strip)) = found {
                // Something else in the gap makes it a pocket, not a passage.
                let plugged = fixtures
                    .iter()
                    .any(|e| e.id != a.id && e.id != b.id && overlaps(&e.rect, &strip));
                let on_floor = model
                    .zones
                    .iter()
                    .any(|z| z.kind == ZoneKind::Floor && inside(&strip, &z.rect));
                if !plugged && on_floor {
                    out.push(QcIssue {
                        severity: Severity::Warning,
                        kind: QcKind::NarrowPassage,
                        subject: a.id.clone(),
                        related: vec![b.id.clone()],
                        detail: format!("gap to {} is {} (minimum {})", b.id, q64(gap), q64(min)),
                    });
                }
            }
        }
    }
}

fn openings_without_wall(model: &WorldModel, out: &mut Vec<QcIssue>) {
    let mut openings: Vec<&Opening> = model.openings.iter().collect();
    openings.sort_by(|a, b| a.id.cmp(&b.id));
    for o in openings {
        let why = match model.zones.iter().find(|z| z.id == o.host) {
            None => Some(format!("host {:?} does not exist", o.host)),
            Some(z) if z.kind != ZoneKind::Wall => Some(format!("host {:?} is not a wall", o.host)),
            Some(z) if !inside(&o.rect, &z.rect) => {
                Some(format!("lies outside its wall {:?}", o.host))
            }
            _ => None,
        };
        if let Some(detail) = why {
            out.push(QcIssue {
                severity: Severity::Error,
                kind: QcKind::OpeningWithoutWall,
                subject: o.id.clone(),
                related: Vec::new(),
                detail,
            });
        }
    }
}

fn light_checks(model: &WorldModel, fixtures: &[&Entity], out: &mut Vec<QcIssue>) {
    if let Some((_, s)) = &model.environment.ambient {
        let (lo, hi) = ambient_range(model.environment.time_of_day);
        if *s < lo - EPS || *s > hi + EPS {
            out.push(QcIssue {
                severity: Severity::Warning,
                kind: QcKind::AmbientMismatch,
                subject: model.id.clone(),
                related: Vec::new(),
                detail: format!(
                    "ambient strength {} outside {}..{} for {:?}",
                    q64(*s),
                    q64(lo),
                    q64(hi),
                    model.environment.time_of_day
                ),
            });
        }
    }
    for lamp in fixtures
        .iter()
        .filter(|e| e.light.is_some_and(|l| l.intensity > 0.0))
    {
        let (cx, cy) = (
            lamp.rect.x + 0.5 * lamp.rect.width,
            lamp.rect.y + 0.5 * lamp.rect.height,
        );
        let mut cover: Vec<String> = fixtures
            .iter()
            .filter(|o| {
                o.id != lamp.id
                    && cx > o.rect.x
                    && cx < o.rect.x + o.rect.width
                    && cy > o.rect.y
                    && cy < o.rect.y + o.rect.height
            })
            .map(|o| o.id.clone())
            .collect();
        cover.sort();
        if !cover.is_empty() {
            out.push(QcIssue {
                severity: Severity::Warning,
                kind: QcKind::LampShadowed,
                subject: lamp.id.clone(),
                detail: format!("lamp centre covered by {}", cover.join(", ")),
                related: cover,
            });
        }
    }
}
