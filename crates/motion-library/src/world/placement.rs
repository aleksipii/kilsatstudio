//! Constraint-based furniture placement and conflict reports (workstream W2).
//!
//! Hard rules filter candidate positions; soft goals score the survivors on a
//! quantised integer scale; ties break on the lowest `(y, x, orientation)`, so
//! the result depends only on program, floor, openings and seed.
use super::model::{Entity, EntityKind, OpeningKind, WorldModel, ZoneKind};
use super::nav::{overlaps, NavGrid, Point, DEFAULT_CELL};
use super::program::{FurnitureSpec, Goal, RoomProgram, Rule};
use crate::manifest::Depth;
use motion_art::Rect;
use std::collections::BTreeMap;

/// Depth of the door keep-clear strip in front of every door.
pub const DOOR_CLEAR_DEPTH: f64 = 1.5;
const EPS: f64 = 1.0 / 4096.0;

/// Deterministic splitmix64 stream.
#[derive(Debug, Clone)]
pub struct Rng(pub u64);
impl Rng {
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    /// Uniform in `0..n` (`n > 0`).
    pub fn below(&mut self, n: u64) -> u64 {
        self.next_u64() % n.max(1)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    /// The model breaks a structural rule.
    Error,
    /// Suspicious but usable (e.g. an unreachable floor pocket).
    Warning,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ConflictCode {
    /// Two fixtures overlap.
    Overlap,
    /// A fixture is not on the floor.
    OutsideFloor,
    /// The cell in front of a door is not walkable.
    DoorBlocked,
    /// A door has no floor in front of it.
    DoorWithoutFloor,
    /// A door approach or fixture cannot be reached from the first door.
    Unreachable,
    /// Walkable floor cut off from the entrance.
    FloorPocket,
    /// A required furniture instance had no legal position.
    ItemUnplaceable,
    /// Fewer instances placed than the program's minimum.
    BelowMinimum,
    /// An opening does not fit on its wall.
    OpeningDoesNotFit,
}

/// Machine-readable conflict report. Sorted by `(severity, code, subject)`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Conflict {
    pub severity: Severity,
    pub code: ConflictCode,
    pub subject: String,
    pub detail: String,
}

fn conflict(severity: Severity, code: ConflictCode, subject: &str, detail: String) -> Conflict {
    Conflict {
        severity,
        code,
        subject: subject.to_owned(),
        detail,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    pub id: String,
    pub kind: String,
    pub rect: Rect,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Placement {
    pub items: Vec<Placed>,
    pub conflicts: Vec<Conflict>,
}

/// Keep-clear strip inside the floor in front of `door` and the approach
/// point (centre of the first floor cell). `None` when the door does not abut
/// the floor rectangle.
pub fn door_geometry(door: &Rect, floor: &Rect) -> Option<(Rect, Point)> {
    let g = DEFAULT_CELL;
    let (dx, dy, dw, dh) = (door.x, door.y, door.width, door.height);
    let x_overlap = dx < floor.x + floor.width - EPS && dx + dw > floor.x + EPS;
    let y_overlap = dy < floor.y + floor.height - EPS && dy + dh > floor.y + EPS;
    let near = |a: f64, b: f64| (a - b).abs() < EPS;
    let (cx, cy) = (dx + 0.5 * dw, dy + 0.5 * dh);
    if x_overlap && near(dy + dh, floor.y) {
        let clear = Rect {
            x: dx - g,
            y: floor.y,
            width: dw + 2.0 * g,
            height: DOOR_CLEAR_DEPTH,
        };
        Some((clear, (cx, floor.y + 0.5 * g)))
    } else if x_overlap && near(dy, floor.y + floor.height) {
        let y = floor.y + floor.height - DOOR_CLEAR_DEPTH;
        let clear = Rect {
            x: dx - g,
            y,
            width: dw + 2.0 * g,
            height: DOOR_CLEAR_DEPTH,
        };
        Some((clear, (cx, floor.y + floor.height - 0.5 * g)))
    } else if y_overlap && near(dx + dw, floor.x) {
        let clear = Rect {
            x: floor.x,
            y: dy - g,
            width: DOOR_CLEAR_DEPTH,
            height: dh + 2.0 * g,
        };
        Some((clear, (floor.x + 0.5 * g, cy)))
    } else if y_overlap && near(dx, floor.x + floor.width) {
        let x = floor.x + floor.width - DOOR_CLEAR_DEPTH;
        let clear = Rect {
            x,
            y: dy - g,
            width: DOOR_CLEAR_DEPTH,
            height: dh + 2.0 * g,
        };
        Some((clear, (floor.x + floor.width - 0.5 * g, cy)))
    } else {
        None
    }
}

fn centre(r: &Rect) -> Point {
    (r.x + 0.5 * r.width, r.y + 0.5 * r.height)
}
fn expanded(r: &Rect, g: f64) -> Rect {
    Rect {
        x: r.x - g,
        y: r.y - g,
        width: r.width + 2.0 * g,
        height: r.height + 2.0 * g,
    }
}
fn same(a: f64, b: f64) -> bool {
    (a - b).abs() < EPS
}
/// Edge-to-edge neighbours with identical extent along the shared edge.
fn joined(a: &Rect, b: &Rect) -> bool {
    let x_touch = same(a.x + a.width, b.x) || same(b.x + b.width, a.x);
    let y_touch = same(a.y + a.height, b.y) || same(b.y + b.height, a.y);
    (x_touch && same(a.y, b.y) && same(a.height, b.height))
        || (y_touch && same(a.x, b.x) && same(a.width, b.width))
}

struct Ctx<'a> {
    floor: Rect,
    clears: Vec<Rect>,
    approaches: Vec<Point>,
    door_centre: Option<Point>,
    windows: &'a [Rect],
}

fn violated(
    spec: &FurnitureSpec,
    rect: &Rect,
    placed: &[Placed],
    cx: &Ctx,
) -> Option<&'static str> {
    if cx.clears.iter().any(|c| overlaps(rect, c)) {
        return Some("door_clear");
    }
    for rule in &spec.rules {
        match *rule {
            Rule::MinGap(g) => {
                let grown = expanded(rect, g);
                for p in placed {
                    let allowed = spec.joinable && p.kind == spec.kind && joined(rect, &p.rect);
                    if !allowed && overlaps(&grown, &p.rect) {
                        return Some("min_gap");
                    }
                }
            }
            Rule::NoSliver(g) => {
                let f = &cx.floor;
                for gap in [
                    rect.x - f.x,
                    rect.y - f.y,
                    f.x + f.width - (rect.x + rect.width),
                    f.y + f.height - (rect.y + rect.height),
                ] {
                    if gap > EPS && gap < g - EPS {
                        return Some("no_sliver");
                    }
                }
            }
            Rule::KeepFromWindows(g) => {
                let grown = expanded(rect, g);
                if cx.windows.iter().any(|w| overlaps(&grown, w)) {
                    return Some("keep_from_windows");
                }
            }
        }
    }
    None
}

/// Total goal score, quantised to 1/64 as an integer.
fn score(spec: &FurnitureSpec, rect: &Rect, placed: &[Placed], cx: &Ctx) -> i64 {
    let f = &cx.floor;
    let diag = (f.width.powi(2) + f.height.powi(2)).sqrt();
    let mut total = 0.0;
    for goal in &spec.goals {
        total += match *goal {
            Goal::AgainstWall(w) => {
                let d = [
                    rect.x - f.x,
                    rect.y - f.y,
                    f.x + f.width - (rect.x + rect.width),
                    f.y + f.height - (rect.y + rect.height),
                ]
                .into_iter()
                .fold(f64::MAX, f64::min);
                w * (1.0 - (d / 4.0).min(1.0))
            }
            Goal::FarFromDoor(w) | Goal::NearDoor(w) => {
                let Some(dc) = cx.door_centre else { continue };
                let c = centre(rect);
                let d = ((c.0 - dc.0).powi(2) + (c.1 - dc.1).powi(2)).sqrt() / diag;
                if matches!(goal, Goal::FarFromDoor(_)) {
                    w * d.min(1.0)
                } else {
                    w * (1.0 - d.min(1.0))
                }
            }
            Goal::AlignRow(w) => {
                let mut best: f64 = 0.0;
                for p in placed.iter().filter(|p| p.kind == spec.kind) {
                    if joined(rect, &p.rect) {
                        best = best.max(1.0);
                    } else if same(rect.x, p.rect.x) || same(rect.y, p.rect.y) {
                        best = best.max(0.5);
                    }
                }
                w * best
            }
            Goal::Centred(w) => {
                let (c, m) = (centre(rect), centre(f));
                let d = ((c.0 - m.0).powi(2) + (c.1 - m.1).powi(2)).sqrt() / (0.5 * diag);
                w * (1.0 - d.min(1.0))
            }
        };
    }
    (total * 64.0).round() as i64
}

/// Walkable-area check used while placing: entrance reachable, every placed
/// fixture reachable from it.
fn connected(grid: &NavGrid, approaches: &[Point], items: &[&Rect]) -> bool {
    let Some(first) = approaches.first().and_then(|p| grid.cell_of(*p)) else {
        return true;
    };
    let reach = grid.reachable_from(first);
    approaches.iter().all(|p| {
        grid.cell_of(*p)
            .is_some_and(|(c, r)| grid.is_reached(&reach, c, r))
    }) && items.iter().all(|r| grid.rect_accessible(&reach, r))
}

/// Place `program.furniture` on `floor`, avoiding the given doors and windows.
pub fn place(
    program: &RoomProgram,
    floor: &Rect,
    doors: &[Rect],
    windows: &[Rect],
    seed: u64,
) -> Placement {
    let geo: Vec<(Rect, Point)> = doors
        .iter()
        .filter_map(|d| door_geometry(d, floor))
        .collect();
    let cx = Ctx {
        floor: *floor,
        clears: geo.iter().map(|g| g.0).collect(),
        approaches: geo.iter().map(|g| g.1).collect(),
        door_centre: doors.first().map(centre),
        windows,
    };
    let mut grid = free_grid(floor);
    let mut rng = Rng(seed ^ 0xA076_1D64_78BD_642F);
    let mut out = Placement::default();
    for spec in &program.furniture {
        let span = u64::from(spec.max - spec.min) + 1;
        let want = spec.min + rng.below(span) as u32;
        let mut done = 0;
        for n in 0..want {
            let id = format!("{}_{:02}", spec.kind, n);
            let required = n < spec.min;
            match place_one(spec, &id, &cx, &grid, &out.items) {
                Ok(p) => {
                    grid.block_rect(&p.rect);
                    out.items.push(p);
                    done += 1;
                }
                Err(detail) if required => {
                    out.conflicts.push(conflict(
                        Severity::Error,
                        ConflictCode::ItemUnplaceable,
                        &id,
                        detail,
                    ));
                }
                Err(_) => break,
            }
        }
        if done < spec.min {
            out.conflicts.push(conflict(
                Severity::Error,
                ConflictCode::BelowMinimum,
                &spec.kind,
                format!("placed {done} of at least {}", spec.min),
            ));
        }
    }
    out.conflicts.sort();
    out
}

fn free_grid(floor: &Rect) -> NavGrid {
    let mut g = NavGrid::empty(floor, DEFAULT_CELL);
    g.open_rect(floor);
    g
}

fn place_one(
    spec: &FurnitureSpec,
    id: &str,
    cx: &Ctx,
    grid: &NavGrid,
    placed: &[Placed],
) -> Result<Placed, String> {
    let g = DEFAULT_CELL;
    let f = &cx.floor;
    let mut orients = vec![(spec.size.0, spec.size.1)];
    if !same(spec.size.0, spec.size.1) {
        orients.push((spec.size.1, spec.size.0));
    }
    let mut reasons: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut cands: Vec<(i64, usize, usize, usize, Rect)> = Vec::new();
    for (o, (w, d)) in orients.iter().enumerate() {
        if *w > f.width + EPS || *d > f.height + EPS {
            *reasons.entry("larger_than_floor").or_default() += 1;
            continue;
        }
        let nx = ((f.width - w) / g + EPS).floor() as usize;
        let ny = ((f.height - d) / g + EPS).floor() as usize;
        for iy in 0..=ny {
            for ix in 0..=nx {
                let rect = Rect {
                    x: f.x + ix as f64 * g,
                    y: f.y + iy as f64 * g,
                    width: *w,
                    height: *d,
                };
                if let Some(why) = violated(spec, &rect, placed, cx) {
                    *reasons.entry(why).or_default() += 1;
                    continue;
                }
                cands.push((score(spec, &rect, placed, cx), iy, ix, o, rect));
            }
        }
    }
    // Best score first; deterministic tie-break on (y, x, orientation).
    cands.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then(a.1.cmp(&b.1))
            .then(a.2.cmp(&b.2))
            .then(a.3.cmp(&b.3))
    });
    for (_, _, _, _, rect) in &cands {
        let mut trial = grid.clone();
        trial.block_rect(rect);
        let mut all: Vec<&Rect> = placed.iter().map(|p| &p.rect).collect();
        all.push(rect);
        if connected(&trial, &cx.approaches, &all) {
            return Ok(Placed {
                id: id.to_owned(),
                kind: spec.kind.clone(),
                rect: *rect,
            });
        }
        *reasons.entry("connectivity").or_default() += 1;
    }
    let why: Vec<String> = reasons.iter().map(|(k, v)| format!("{k}: {v}")).collect();
    Err(format!("no legal position ({})", why.join(", ")))
}

/// Independent structural audit of any model: overlaps, fixtures off the
/// floor, blocked doors and unreachable areas. Sorted, deterministic.
pub fn audit(model: &WorldModel) -> Vec<Conflict> {
    let mut out = Vec::new();
    let fixtures: Vec<&Entity> = model
        .entities
        .iter()
        .filter(|e| matches!(e.kind, EntityKind::Fixture | EntityKind::Prop))
        .collect();
    for (i, a) in fixtures.iter().enumerate() {
        for b in &fixtures[i + 1..] {
            if overlaps(&a.rect, &b.rect) {
                let (x, y) = if a.id <= b.id { (a, b) } else { (b, a) };
                out.push(conflict(
                    Severity::Error,
                    ConflictCode::Overlap,
                    &x.id,
                    format!("overlaps {}", y.id),
                ));
            }
        }
    }
    let floors: Vec<&Rect> = model
        .zones
        .iter()
        .filter(|z| z.kind == ZoneKind::Floor)
        .map(|z| &z.rect)
        .collect();
    for e in &fixtures {
        let inside = floors.iter().any(|f| {
            e.rect.x >= f.x - EPS
                && e.rect.y >= f.y - EPS
                && e.rect.x + e.rect.width <= f.x + f.width + EPS
                && e.rect.y + e.rect.height <= f.y + f.height + EPS
        });
        if !inside {
            out.push(conflict(
                Severity::Error,
                ConflictCode::OutsideFloor,
                &e.id,
                "not fully on a floor zone".into(),
            ));
        }
    }
    let grid = NavGrid::from_model(model, DEFAULT_CELL);
    let mut doors: Vec<_> = model
        .openings
        .iter()
        .filter(|o| o.kind == OpeningKind::Door)
        .collect();
    doors.sort_by(|a, b| a.id.cmp(&b.id));
    let mut approaches: Vec<(&str, Point)> = Vec::new();
    for d in doors {
        match floors.iter().find_map(|f| door_geometry(&d.rect, f)) {
            Some((_, p)) => approaches.push((&d.id, p)),
            None => out.push(conflict(
                Severity::Error,
                ConflictCode::DoorWithoutFloor,
                &d.id,
                "no floor zone in front of the door".into(),
            )),
        }
    }
    let mut anchor_cell = None;
    for (id, p) in &approaches {
        match grid.cell_of(*p).filter(|c| grid.is_walkable(c.0, c.1)) {
            Some(c) => {
                anchor_cell.get_or_insert(c);
            }
            None => out.push(conflict(
                Severity::Error,
                ConflictCode::DoorBlocked,
                id,
                "the floor cell in front of the door is blocked".into(),
            )),
        }
    }
    if let Some(start) = anchor_cell {
        let reach = grid.reachable_from(start);
        for (id, p) in &approaches {
            if let Some((c, r)) = grid.cell_of(*p) {
                if grid.is_walkable(c, r) && !grid.is_reached(&reach, c, r) {
                    out.push(conflict(
                        Severity::Error,
                        ConflictCode::Unreachable,
                        id,
                        "door cannot be reached from the first door".into(),
                    ));
                }
            }
        }
        for e in &fixtures {
            if !grid.rect_accessible(&reach, &e.rect) {
                out.push(conflict(
                    Severity::Error,
                    ConflictCode::Unreachable,
                    &e.id,
                    "no reachable floor cell next to the fixture".into(),
                ));
            }
        }
        let cut_off = (0..grid.rows())
            .flat_map(|r| (0..grid.cols()).map(move |c| (c, r)))
            .filter(|(c, r)| grid.is_walkable(*c, *r) && !grid.is_reached(&reach, *c, *r))
            .count();
        if cut_off > 0 {
            out.push(conflict(
                Severity::Warning,
                ConflictCode::FloorPocket,
                &model.id,
                format!("{cut_off} walkable cells are cut off from the entrance"),
            ));
        }
    }
    out.sort();
    out
}

/// Build the entity for a placed item (shared by the generator and tests).
pub fn to_entity(p: &Placed, spec: &FurnitureSpec) -> Entity {
    Entity {
        id: p.id.clone(),
        kind: EntityKind::Fixture,
        rect: p.rect,
        depth: Depth::Mid,
        fill: Some(spec.fill),
        light: spec.light,
    }
}
