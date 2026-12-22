//! BSP/treemap floor plans with walls, doors and windows (W5).
//!
//! A [`PlanProgram`] lists rooms (usage, area weight, minimum side), required
//! adjacencies and an entrance room. [`generate_plan`] searches a bounded,
//! seed-derived sequence of treemap partitions of the footprint and keeps
//! the first that satisfies every required adjacency (otherwise the best
//! connected one, with the shortfall reported as [`PlanIssue`]s that carry a
//! *suggestion* only; nothing is repaired automatically).
//!
//! Geometry is a plan view in metres on a 1/4 m grid (which is also the grid
//! of [`NavGrid`](super::NavGrid), so doors line up with walkable cells and
//! the W2 [`audit`](super::audit) applies). A room's floor excludes the wall
//! strips: an interior wall is owned by the room right of / below the
//! partition line, exterior walls lie inside the footprint. Doors exist only
//! in walls shared by two rooms (plus one exterior entrance door), windows
//! only in exterior walls and never in front of furniture.
use super::model::{
    Arc, ArcKind, Environment, Opening, OpeningKind, WorldModel, Zone, ZoneKind,
    WORLD_SCHEMA_VERSION,
};
use super::nav::overlaps;
use super::placement::Rng;
use super::validate::WorldError;
use motion_art::{Color, Rect};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Plan grid in metres; every generated coordinate is a multiple of it.
pub const GRID: f64 = 0.25;
pub const DOOR_WIDTH: f64 = 1.0;
pub const WINDOW_WIDTH: f64 = 1.0;
/// Free wall length kept between a door and the floor corner.
pub const DOOR_MARGIN: f64 = 0.25;
/// Free wall length kept between a window and a corner or door.
pub const WINDOW_MARGIN: f64 = 0.5;
/// Depth in front of a window that must be free of furniture.
pub const WINDOW_CLEAR_DEPTH: f64 = 1.0;
pub const MAX_ROOMS: usize = 12;
/// Number of seed-derived partitions tried.
pub const MAX_ATTEMPTS: u32 = 96;
const MAX_ASPECT: f64 = 5.0;

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum BuildingError {
    #[error("{field}: {detail}")]
    Invalid { field: &'static str, detail: String },
    #[error("duplicate room id {0:?}")]
    DuplicateRoom(String),
    #[error("unknown room id {0:?}")]
    UnknownRoom(String),
    #[error("no valid layout in {attempts} attempts: {reason}")]
    NoLayout { attempts: u32, reason: String },
    #[error("no stair position fits between level {level} and the one above")]
    StairsDoNotFit { level: usize },
    #[error(transparent)]
    Stair(#[from] super::stairs::StairError),
    #[error(transparent)]
    World(#[from] WorldError),
}

fn invalid(field: &'static str, detail: impl Into<String>) -> BuildingError {
    BuildingError::Invalid {
        field,
        detail: detail.into(),
    }
}

/// Room usage; decides window needs and door preference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoomUse {
    Hall,
    Living,
    Kitchen,
    Bedroom,
    Bath,
    Office,
    Storage,
}

impl RoomUse {
    /// Habitable rooms should get at least one window when they have an
    /// exterior wall with room for one.
    pub fn wants_window(self) -> bool {
        !matches!(self, RoomUse::Hall | RoomUse::Storage)
    }
    fn max_windows(self) -> usize {
        match self {
            RoomUse::Bath => 1,
            RoomUse::Hall | RoomUse::Storage => 0,
            _ => 3,
        }
    }
    fn floor_color(self) -> Color {
        let (r, g, b) = match self {
            RoomUse::Hall => (170, 160, 145),
            RoomUse::Living => (160, 125, 95),
            RoomUse::Kitchen => (185, 175, 150),
            RoomUse::Bedroom => (150, 130, 115),
            RoomUse::Bath => (150, 175, 185),
            RoomUse::Office => (140, 135, 125),
            RoomUse::Storage => (120, 115, 105),
        };
        Color { r, g, b, a: 255 }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoomReq {
    pub id: String,
    pub usage: RoomUse,
    /// Relative area share (> 0).
    pub area: f64,
    /// Minimum floor side in metres (1..=20).
    pub min_side: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlanProgram {
    /// Outer footprint in metres (4..=60), snapped to the plan grid.
    pub width: f64,
    pub depth: f64,
    /// Wall thicknesses (0.25..=0.75), snapped to the plan grid.
    pub exterior_wall: f64,
    pub interior_wall: f64,
    pub rooms: Vec<RoomReq>,
    /// Pairs of room ids that must share a doored wall.
    #[serde(default)]
    pub adjacent: Vec<(String, String)>,
    /// Room that holds the exterior entrance door.
    pub entrance: String,
}

fn snap(v: f64) -> f64 {
    (v / GRID).round() * GRID
}

fn id_ok(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 32
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}

impl PlanProgram {
    /// A small three-bedroom-less house: hall, living room, kitchen, bedroom,
    /// bath; useful as a default and in tests.
    pub fn small_house() -> PlanProgram {
        let room = |id: &str, usage, area, min_side| RoomReq {
            id: id.into(),
            usage,
            area,
            min_side,
        };
        PlanProgram {
            width: 12.0,
            depth: 9.0,
            exterior_wall: 0.25,
            interior_wall: 0.25,
            rooms: vec![
                room("hall", RoomUse::Hall, 1.0, 1.5),
                room("living", RoomUse::Living, 3.0, 2.5),
                room("kitchen", RoomUse::Kitchen, 2.0, 2.0),
                room("bedroom", RoomUse::Bedroom, 2.5, 2.5),
                room("bath", RoomUse::Bath, 1.0, 1.5),
            ],
            adjacent: vec![
                ("hall".into(), "living".into()),
                ("living".into(), "kitchen".into()),
            ],
            entrance: "hall".into(),
        }
    }

    pub fn validate(&self) -> Result<(), BuildingError> {
        for (field, v, lo, hi) in [
            ("width", self.width, 4.0, 60.0),
            ("depth", self.depth, 4.0, 60.0),
            ("exterior_wall", self.exterior_wall, 0.25, 0.75),
            ("interior_wall", self.interior_wall, 0.25, 0.75),
        ] {
            if !v.is_finite() || v < lo || v > hi {
                return Err(invalid(field, format!("{v} is outside {lo}..={hi}")));
            }
        }
        if self.rooms.is_empty() || self.rooms.len() > MAX_ROOMS {
            return Err(invalid(
                "rooms",
                format!("need 1..={MAX_ROOMS} rooms, got {}", self.rooms.len()),
            ));
        }
        let mut seen = BTreeMap::new();
        for r in &self.rooms {
            if !id_ok(&r.id) {
                return Err(invalid("rooms", format!("bad room id {:?}", r.id)));
            }
            if seen.insert(r.id.as_str(), ()).is_some() {
                return Err(BuildingError::DuplicateRoom(r.id.clone()));
            }
            if !r.area.is_finite() || r.area <= 0.0 || r.area > 1e6 {
                return Err(invalid("area", format!("{}: {}", r.id, r.area)));
            }
            if !r.min_side.is_finite() || !(1.0..=20.0).contains(&r.min_side) {
                return Err(invalid("min_side", format!("{}: {}", r.id, r.min_side)));
            }
        }
        for (a, b) in &self.adjacent {
            for id in [a, b] {
                if !seen.contains_key(id.as_str()) {
                    return Err(BuildingError::UnknownRoom(id.clone()));
                }
            }
            if a == b {
                return Err(invalid("adjacent", format!("{a} adjacent to itself")));
            }
        }
        if !seen.contains_key(self.entrance.as_str()) {
            return Err(BuildingError::UnknownRoom(self.entrance.clone()));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PlanIssueCode {
    /// A required adjacency has no door-wide shared wall.
    AdjacencyUnsatisfied,
    /// No window position is free of doors and furniture.
    NoWindowSpace,
}

/// A plan shortfall. `suggestion` is advice only; the plan is not altered.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct PlanIssue {
    pub code: PlanIssueCode,
    pub subject: String,
    pub detail: String,
    pub suggestion: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlacedRoom {
    pub id: String,
    pub usage: RoomUse,
    /// Partition cell (includes the wall strips it owns).
    pub rect: Rect,
    /// Walkable floor.
    pub floor: Rect,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Wall {
    pub id: String,
    pub rect: Rect,
    /// Rooms on either side; `None` for the outside.
    pub rooms: (String, Option<String>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Door {
    pub id: String,
    pub rect: Rect,
    pub wall: String,
    pub between: (String, Option<String>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Window {
    pub id: String,
    pub rect: Rect,
    pub wall: String,
    pub room: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FloorPlan {
    pub prefix: String,
    pub footprint: Rect,
    pub exterior_wall: f64,
    pub interior_wall: f64,
    pub entrance: String,
    pub rooms: Vec<PlacedRoom>,
    pub walls: Vec<Wall>,
    pub doors: Vec<Door>,
    pub windows: Vec<Window>,
    pub issues: Vec<PlanIssue>,
}

/// Shrink (`d > 0`) or grow (`d < 0`) a rectangle on every side, quantized
/// to 1/64. `None` when it collapses.
pub fn offset_rect(r: &Rect, d: f64) -> Option<Rect> {
    let q = |v: f64| (v * 64.0).round() / 64.0;
    let (w, h) = (q(r.width - 2.0 * d), q(r.height - 2.0 * d));
    (w > 0.0 && h > 0.0).then(|| Rect {
        x: q(r.x + d),
        y: q(r.y + d),
        width: w,
        height: h,
    })
}

fn rect(x: f64, y: f64, width: f64, height: f64) -> Rect {
    Rect {
        x,
        y,
        width,
        height,
    }
}

#[derive(Clone, Copy)]
struct Geom {
    f: Rect,
    te: f64,
    ti: f64,
}

impl Geom {
    fn floor_of(&self, r: &Rect) -> Rect {
        let f = &self.f;
        let left = if r.x == f.x { self.te } else { self.ti };
        let top = if r.y == f.y { self.te } else { self.ti };
        let right = if r.x + r.width == f.x + f.width {
            self.te
        } else {
            0.0
        };
        let bottom = if r.y + r.height == f.y + f.height {
            self.te
        } else {
            0.0
        };
        rect(
            r.x + left,
            r.y + top,
            r.width - left - right,
            r.height - top - bottom,
        )
    }
}

/// Wall shared by two partition cells; `first` is left of / above `second`.
#[derive(Clone, Copy)]
struct Shared {
    first: usize,
    second: usize,
    vertical: bool,
    line: f64,
    lo: f64,
    hi: f64,
}

fn shared_edge(rects: &[Rect], i: usize, j: usize) -> Option<Shared> {
    let (a, b) = (&rects[i], &rects[j]);
    let span = |a0: f64, a1: f64, b0: f64, b1: f64| {
        let (lo, hi) = (a0.max(b0), a1.min(b1));
        (hi > lo).then_some((lo, hi))
    };
    let mk = |first, second, vertical, line, (lo, hi)| Shared {
        first,
        second,
        vertical,
        line,
        lo,
        hi,
    };
    if a.x + a.width == b.x {
        span(a.y, a.y + a.height, b.y, b.y + b.height).map(|s| mk(i, j, true, b.x, s))
    } else if b.x + b.width == a.x {
        span(a.y, a.y + a.height, b.y, b.y + b.height).map(|s| mk(j, i, true, a.x, s))
    } else if a.y + a.height == b.y {
        span(a.x, a.x + a.width, b.x, b.x + b.width).map(|s| mk(i, j, false, b.y, s))
    } else if b.y + b.height == a.y {
        span(a.x, a.x + a.width, b.x, b.x + b.width).map(|s| mk(j, i, false, a.y, s))
    } else {
        None
    }
}

impl Shared {
    fn strip(&self, ti: f64) -> Rect {
        if self.vertical {
            rect(self.line, self.lo, ti, self.hi - self.lo)
        } else {
            rect(self.lo, self.line, self.hi - self.lo, ti)
        }
    }
    /// Range along the wall where both floors exist, minus the door margin.
    fn door_range(&self, g: &Geom, rects: &[Rect]) -> Option<(f64, f64)> {
        let (fa, fb) = (
            g.floor_of(&rects[self.first]),
            g.floor_of(&rects[self.second]),
        );
        let along = |f: &Rect| {
            if self.vertical {
                (f.y, f.y + f.height)
            } else {
                (f.x, f.x + f.width)
            }
        };
        let ((a0, a1), (b0, b1)) = (along(&fa), along(&fb));
        let lo = a0.max(b0) + DOOR_MARGIN;
        let hi = a1.min(b1) - DOOR_MARGIN;
        (hi - lo >= DOOR_WIDTH - 1e-9).then_some((lo, hi))
    }
}

fn candidates(lo: f64, hi: f64, width: f64) -> Vec<f64> {
    let mut out = Vec::new();
    let mut p = (lo / GRID).ceil() * GRID;
    while p + width <= hi + 1e-9 {
        out.push(p);
        p += GRID;
    }
    out
}

fn pick(rng: &mut Rng, n: usize) -> usize {
    rng.below(n as u64) as usize
}

struct Ctx<'a> {
    prog: &'a PlanProgram,
    g: Geom,
}

impl Ctx<'_> {
    fn need(&self, members: &[usize]) -> f64 {
        let m = members
            .iter()
            .map(|i| self.prog.rooms[*i].min_side)
            .fold(0.0, f64::max);
        ((m + self.g.te + self.g.ti) / GRID).ceil() * GRID
    }

    fn treemap(
        &self,
        order: &[usize],
        r: Rect,
        rng: &mut Rng,
        out: &mut Vec<(usize, Rect)>,
    ) -> bool {
        if order.len() == 1 {
            out.push((order[0], r));
            return true;
        }
        let n = order.len() as i64;
        let k = (n / 2 + rng.below(3) as i64 - 1).clamp(1, n - 1) as usize;
        let (a, b) = order.split_at(k);
        let w = |m: &[usize]| m.iter().map(|i| self.prog.rooms[*i].area).sum::<f64>();
        let frac = w(a) / (w(a) + w(b));
        let wide = r.width >= r.height;
        let flip = rng.below(5) == 0;
        let axes = if wide != flip {
            [true, false]
        } else {
            [false, true]
        };
        let mark = out.len();
        for vertical in axes {
            let along = if vertical { r.width } else { r.height };
            let (na, nb) = (self.need(a), self.need(b));
            let mut cut = snap(along * frac);
            cut = cut.max(na).min(along - nb);
            if cut < na - 1e-9 {
                continue;
            }
            let (ra, rb) = if vertical {
                (
                    rect(r.x, r.y, cut, r.height),
                    rect(r.x + cut, r.y, along - cut, r.height),
                )
            } else {
                (
                    rect(r.x, r.y, r.width, cut),
                    rect(r.x, r.y + cut, r.width, along - cut),
                )
            };
            if self.treemap(a, ra, rng, out) && self.treemap(b, rb, rng, out) {
                return true;
            }
            out.truncate(mark);
        }
        false
    }
}

struct Layout {
    /// Indexed by room index of the program.
    rects: Vec<Rect>,
    shared: Vec<Shared>,
    satisfied: usize,
}

fn attempt(ctx: &Ctx, seed: u64, n: u32) -> Option<Layout> {
    let prog = ctx.prog;
    let mut rng = Rng(seed ^ (n as u64 + 1).wrapping_mul(0xD1B5_4A32_D192_ED03));
    let mut order: Vec<usize> = (0..prog.rooms.len()).collect();
    for i in (1..order.len()).rev() {
        order.swap(i, pick(&mut rng, i + 1));
    }
    let mut leaves = Vec::new();
    if !ctx.treemap(&order, ctx.g.f, &mut rng, &mut leaves) {
        return None;
    }
    let mut rects = vec![ctx.g.f; prog.rooms.len()];
    for (i, r) in &leaves {
        rects[*i] = *r;
    }
    for (i, r) in rects.iter().enumerate() {
        let f = ctx.g.floor_of(r);
        let ms = prog.rooms[i].min_side;
        let (lo, hi) = (f.width.min(f.height), f.width.max(f.height));
        if lo + 1e-9 < ms || hi > lo * MAX_ASPECT {
            return None;
        }
    }
    // The entrance room needs an exterior wall long enough for the door.
    let ent = prog.rooms.iter().position(|r| r.id == prog.entrance)?;
    let ef = ctx.g.floor_of(&rects[ent]);
    let door_fits = SIDES.iter().any(|(_, vertical, far)| {
        exterior_strip(&ctx.g, &rects[ent], *vertical, *far).is_some()
            && (if *vertical { ef.height } else { ef.width }) >= DOOR_WIDTH + 2.0 * DOOR_MARGIN
    });
    if !door_fits {
        return None;
    }
    let mut shared = Vec::new();
    for i in 0..rects.len() {
        for j in i + 1..rects.len() {
            if let Some(s) = shared_edge(&rects, i, j) {
                shared.push(s);
            }
        }
    }
    // Rooms must be connectable through door-wide walls.
    let doorable: Vec<&Shared> = shared
        .iter()
        .filter(|s| s.door_range(&ctx.g, &rects).is_some())
        .collect();
    let mut uf = Dsu::new(rects.len());
    for s in &doorable {
        uf.union(s.first, s.second);
    }
    if (1..rects.len()).any(|i| uf.find(i) != uf.find(0)) {
        return None;
    }
    let index = |id: &str| prog.rooms.iter().position(|r| r.id == id).unwrap_or(0);
    let satisfied = prog
        .adjacent
        .iter()
        .filter(|(a, b)| {
            let (ia, ib) = (index(a), index(b));
            doorable
                .iter()
                .any(|s| (s.first, s.second) == (ia, ib) || (s.first, s.second) == (ib, ia))
        })
        .count();
    Some(Layout {
        rects,
        shared,
        satisfied,
    })
}

struct Dsu(Vec<usize>);
impl Dsu {
    fn new(n: usize) -> Self {
        Dsu((0..n).collect())
    }
    fn find(&mut self, mut x: usize) -> usize {
        while self.0[x] != x {
            self.0[x] = self.0[self.0[x]];
            x = self.0[x];
        }
        x
    }
    fn union(&mut self, a: usize, b: usize) -> bool {
        let (ra, rb) = (self.find(a), self.find(b));
        if ra == rb {
            return false;
        }
        self.0[ra.max(rb)] = ra.min(rb);
        true
    }
}

const SIDES: [(&str, bool, bool); 4] = [
    // (name, vertical wall, at far side)
    ("s", false, true),
    ("w", true, false),
    ("e", true, true),
    ("n", false, false),
];

/// Exterior wall strip of cell `r` on a side, if the cell touches it.
fn exterior_strip(g: &Geom, r: &Rect, vertical: bool, far: bool) -> Option<Rect> {
    let f = &g.f;
    match (vertical, far) {
        (false, false) => (r.y == f.y).then(|| rect(r.x, f.y, r.width, g.te)),
        (false, true) => (r.y + r.height == f.y + f.height)
            .then(|| rect(r.x, f.y + f.height - g.te, r.width, g.te)),
        (true, false) => (r.x == f.x).then(|| rect(f.x, r.y, g.te, r.height)),
        (true, true) => (r.x + r.width == f.x + f.width)
            .then(|| rect(f.x + f.width - g.te, r.y, g.te, r.height)),
    }
}

/// Generate a plan. `furniture` are rectangles (in plan coordinates) that
/// windows must not sit behind. Deterministic in `(program, seed, prefix,
/// furniture)`.
pub fn generate_plan(
    program: &PlanProgram,
    seed: u64,
    prefix: &str,
    furniture: &[Rect],
) -> Result<FloorPlan, BuildingError> {
    generate_plan_ex(program, seed, prefix, furniture, true)
}

/// As [`generate_plan`]; `exterior_door: false` omits the entrance door
/// (upper storeys).
pub fn generate_plan_ex(
    program: &PlanProgram,
    seed: u64,
    prefix: &str,
    furniture: &[Rect],
    exterior_door: bool,
) -> Result<FloorPlan, BuildingError> {
    program.validate()?;
    if !id_ok(prefix) {
        return Err(invalid("prefix", format!("bad prefix {prefix:?}")));
    }
    let g = Geom {
        f: rect(0.0, 0.0, snap(program.width), snap(program.depth)),
        te: snap(program.exterior_wall),
        ti: snap(program.interior_wall),
    };
    let ctx = Ctx { prog: program, g };
    let mut best: Option<Layout> = None;
    for n in 0..MAX_ATTEMPTS {
        if let Some(l) = attempt(&ctx, seed, n) {
            let perfect = l.satisfied == program.adjacent.len();
            if perfect {
                best = Some(l);
                break;
            }
            if best.as_ref().is_none_or(|b| l.satisfied > b.satisfied) {
                best = Some(l);
            }
        }
    }
    let layout = best.ok_or(BuildingError::NoLayout {
        attempts: MAX_ATTEMPTS,
        reason: "no partition met the minimum sides and wall connectivity".into(),
    })?;
    build(&ctx, layout, seed, prefix, furniture, exterior_door)
}

fn build(
    ctx: &Ctx,
    layout: Layout,
    seed: u64,
    prefix: &str,
    furniture: &[Rect],
    exterior_door: bool,
) -> Result<FloorPlan, BuildingError> {
    let (prog, g) = (ctx.prog, ctx.g);
    let Layout { rects, shared, .. } = layout;
    let rid = |i: usize| prog.rooms[i].id.as_str();
    let mut issues = Vec::new();

    let mut rooms: Vec<PlacedRoom> = prog
        .rooms
        .iter()
        .enumerate()
        .map(|(i, r)| PlacedRoom {
            id: r.id.clone(),
            usage: r.usage,
            rect: rects[i],
            floor: g.floor_of(&rects[i]),
        })
        .collect();
    rooms.sort_by(|a, b| a.id.cmp(&b.id));

    // Walls.
    let mut walls = Vec::new();
    let mut interior_walls: BTreeMap<(usize, usize), (String, Shared)> = BTreeMap::new();
    for s in &shared {
        let (mut a, mut b) = (s.first, s.second);
        if rid(a) > rid(b) {
            std::mem::swap(&mut a, &mut b);
        }
        let id = format!("{prefix}.wall.{}.{}", rid(a), rid(b));
        walls.push(Wall {
            id: id.clone(),
            rect: s.strip(g.ti),
            rooms: (rid(a).to_owned(), Some(rid(b).to_owned())),
        });
        interior_walls.insert((a, b), (id, *s));
    }
    let mut ext_walls: BTreeMap<(usize, usize), (String, Rect)> = BTreeMap::new();
    for (i, r) in rects.iter().enumerate() {
        for (si, (name, vertical, far)) in SIDES.iter().enumerate() {
            if let Some(strip) = exterior_strip(&g, r, *vertical, *far) {
                let id = format!("{prefix}.wall.{}.{name}", rid(i));
                walls.push(Wall {
                    id: id.clone(),
                    rect: strip,
                    rooms: (rid(i).to_owned(), None),
                });
                ext_walls.insert((i, si), (id, strip));
            }
        }
    }

    // Interior doors: required adjacencies first, then a spanning tree.
    let index = |id: &str| prog.rooms.iter().position(|r| r.id == id).unwrap_or(0);
    let mut rng = Rng(seed ^ 0x00D0_0125);
    let mut doors = Vec::new();
    let mut uf = Dsu::new(rects.len());
    let mut done: BTreeMap<(usize, usize), ()> = BTreeMap::new();
    let place_door = |a: usize, b: usize, doors: &mut Vec<Door>, rng: &mut Rng| -> bool {
        let Some((wid, s)) = interior_walls.get(&(a, b)) else {
            return false;
        };
        let Some((lo, hi)) = s.door_range(&g, &rects) else {
            return false;
        };
        let cands = candidates(lo, hi, DOOR_WIDTH);
        if cands.is_empty() {
            return false;
        }
        let pos = cands[pick(rng, cands.len())];
        let r = if s.vertical {
            rect(s.line, pos, g.ti, DOOR_WIDTH)
        } else {
            rect(pos, s.line, DOOR_WIDTH, g.ti)
        };
        doors.push(Door {
            id: format!("{prefix}.door.{}.{}", rid(a), rid(b)),
            rect: r,
            wall: wid.clone(),
            between: (rid(a).to_owned(), Some(rid(b).to_owned())),
        });
        true
    };
    let norm = |a: usize, b: usize| if rid(a) <= rid(b) { (a, b) } else { (b, a) };
    let mut required: Vec<(usize, usize)> = prog
        .adjacent
        .iter()
        .map(|(a, b)| norm(index(a), index(b)))
        .collect();
    required.sort_by(|x, y| (rid(x.0), rid(x.1)).cmp(&(rid(y.0), rid(y.1))));
    required.dedup();
    for (a, b) in required {
        if place_door(a, b, &mut doors, &mut rng) {
            uf.union(a, b);
            done.insert((a, b), ());
        } else {
            issues.push(PlanIssue {
                code: PlanIssueCode::AdjacencyUnsatisfied,
                subject: format!("{}/{}", rid(a), rid(b)),
                detail: "no door-wide wall is shared by these rooms".into(),
                suggestion: format!(
                    "enlarge {} or {}, or swap room positions so they share a longer wall",
                    rid(a),
                    rid(b)
                ),
            });
        }
    }
    // Remaining pairs, halls first, then by id; add only tree edges.
    let mut rest: Vec<(usize, usize)> = interior_walls.keys().copied().collect();
    let hall = |i: usize| (prog.rooms[i].usage != RoomUse::Hall) as u8;
    rest.sort_by(|x, y| {
        (hall(x.0).min(hall(x.1)), rid(x.0), rid(x.1)).cmp(&(
            hall(y.0).min(hall(y.1)),
            rid(y.0),
            rid(y.1),
        ))
    });
    for (a, b) in rest {
        if done.contains_key(&(a, b)) || uf.find(a) == uf.find(b) {
            continue;
        }
        if place_door(a, b, &mut doors, &mut rng) {
            uf.union(a, b);
        }
    }
    if (1..rects.len()).any(|i| uf.find(i) != uf.find(0)) {
        return Err(BuildingError::NoLayout {
            attempts: MAX_ATTEMPTS,
            reason: "door placement could not connect every room".into(),
        });
    }

    // Exterior entrance door.
    let ent = index(&prog.entrance);
    let mut spots = Vec::new();
    for (si, (_, vertical, _)) in SIDES.iter().enumerate() {
        if let Some((wid, strip)) = ext_walls.get(&(ent, si)) {
            let f = g.floor_of(&rects[ent]);
            let (lo, hi) = if *vertical {
                (f.y, f.y + f.height)
            } else {
                (f.x, f.x + f.width)
            };
            for p in candidates(lo + DOOR_MARGIN, hi - DOOR_MARGIN, DOOR_WIDTH) {
                spots.push((wid.clone(), *strip, *vertical, p));
            }
        }
    }
    if exterior_door && spots.is_empty() {
        return Err(BuildingError::NoLayout {
            attempts: MAX_ATTEMPTS,
            reason: format!(
                "entrance room {} has no exterior wall for a door",
                prog.entrance
            ),
        });
    }
    if exterior_door {
        let (wid, strip, vertical, p) = spots[pick(&mut rng, spots.len())].clone();
        doors.push(Door {
            id: format!("{prefix}.door.entry"),
            rect: if vertical {
                rect(strip.x, p, strip.width, DOOR_WIDTH)
            } else {
                rect(p, strip.y, DOOR_WIDTH, strip.height)
            },
            wall: wid,
            between: (prog.entrance.clone(), None),
        });
    }

    // Windows on exterior walls only.
    let mut wrng = Rng(seed ^ 0x0005_71D0);
    let mut windows = Vec::new();
    for (i, room) in prog.rooms.iter().enumerate() {
        if !room.usage.wants_window() {
            continue;
        }
        let mut placed_here = 0;
        for (si, (_, vertical, far)) in SIDES.iter().enumerate() {
            let Some((wid, strip)) = ext_walls.get(&(i, si)) else {
                continue;
            };
            let f = g.floor_of(&rects[i]);
            let (lo, hi) = if *vertical {
                (f.y, f.y + f.height)
            } else {
                (f.x, f.x + f.width)
            };
            let wall_doors: Vec<(f64, f64)> = doors
                .iter()
                .filter(|d| &d.wall == wid)
                .map(|d| {
                    if *vertical {
                        (d.rect.y, d.rect.y + d.rect.height)
                    } else {
                        (d.rect.x, d.rect.x + d.rect.width)
                    }
                })
                .collect();
            let mk = |p: f64| {
                let w = if *vertical {
                    rect(strip.x, p, strip.width, WINDOW_WIDTH)
                } else {
                    rect(p, strip.y, WINDOW_WIDTH, strip.height)
                };
                // Clear zone inside the room in front of the window.
                let clear = match (*vertical, *far) {
                    (true, false) => rect(w.x + w.width, w.y, WINDOW_CLEAR_DEPTH, w.height),
                    (true, true) => {
                        rect(w.x - WINDOW_CLEAR_DEPTH, w.y, WINDOW_CLEAR_DEPTH, w.height)
                    }
                    (false, false) => rect(w.x, w.y + w.height, w.width, WINDOW_CLEAR_DEPTH),
                    (false, true) => {
                        rect(w.x, w.y - WINDOW_CLEAR_DEPTH, w.width, WINDOW_CLEAR_DEPTH)
                    }
                };
                (w, clear)
            };
            let mut valid: Vec<f64> =
                candidates(lo + WINDOW_MARGIN, hi - WINDOW_MARGIN, WINDOW_WIDTH)
                    .into_iter()
                    .filter(|p| {
                        let (w, clear) = mk(*p);
                        let _ = w;
                        let (a0, a1) = (*p, *p + WINDOW_WIDTH);
                        wall_doors
                            .iter()
                            .all(|(d0, d1)| a1 + WINDOW_MARGIN <= *d0 || *d1 + WINDOW_MARGIN <= a0)
                            && furniture.iter().all(|fr| !overlaps(&clear, fr))
                    })
                    .collect();
            let want = room.usage.max_windows().saturating_sub(placed_here);
            let mut chosen: Vec<f64> = Vec::new();
            while chosen.len() < want && !valid.is_empty() {
                let p = valid[pick(&mut wrng, valid.len())];
                chosen.push(p);
                valid.retain(|q| (q - p).abs() >= WINDOW_WIDTH + WINDOW_MARGIN);
            }
            chosen.sort_by(|a, b| a.total_cmp(b));
            for p in chosen {
                windows.push(Window {
                    id: String::new(),
                    rect: mk(p).0,
                    wall: wid.clone(),
                    room: room.id.clone(),
                });
                placed_here += 1;
            }
        }
        if placed_here == 0 && (0..4).any(|si| ext_walls.contains_key(&(i, si))) {
            issues.push(PlanIssue {
                code: PlanIssueCode::NoWindowSpace,
                subject: room.id.clone(),
                detail: "no exterior wall position is free of doors and furniture".into(),
                suggestion: "move furniture away from the exterior wall or widen the room".into(),
            });
        }
    }
    let mut counters: BTreeMap<String, usize> = BTreeMap::new();
    windows.sort_by(|a, b| {
        (&a.room, a.rect.x, a.rect.y)
            .partial_cmp(&(&b.room, b.rect.x, b.rect.y))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    for w in &mut windows {
        let c = counters.entry(w.room.clone()).or_insert(0);
        w.id = format!("{prefix}.window.{}.{}", w.room, c);
        *c += 1;
    }

    walls.sort_by(|a, b| a.id.cmp(&b.id));
    doors.sort_by(|a, b| a.id.cmp(&b.id));
    windows.sort_by(|a, b| a.id.cmp(&b.id));
    issues.sort();
    Ok(FloorPlan {
        prefix: prefix.to_owned(),
        footprint: g.f,
        exterior_wall: g.te,
        interior_wall: g.ti,
        entrance: prog.entrance.clone(),
        rooms,
        walls,
        doors,
        windows,
        issues,
    })
}

impl FloorPlan {
    pub fn room(&self, id: &str) -> Option<&PlacedRoom> {
        self.rooms.iter().find(|r| r.id == id)
    }

    /// Room ids reachable from the entrance through doors (sorted).
    pub fn reachable_rooms(&self) -> Vec<String> {
        let mut seen = vec![self.entrance.clone()];
        let mut i = 0;
        while i < seen.len() {
            let cur = seen[i].clone();
            i += 1;
            for d in &self.doors {
                let next = match (&d.between.0, &d.between.1) {
                    (a, Some(b)) if *a == cur => Some(b),
                    (a, Some(b)) if *b == cur => Some(a),
                    _ => None,
                };
                if let Some(n) = next {
                    if !seen.contains(n) {
                        seen.push(n.clone());
                    }
                }
            }
        }
        seen.sort();
        seen
    }

    /// Express the plan as a [`WorldModel`]: `room`, `floor` and `wall` zones,
    /// door sills as floor zones inside interior walls (so the walkable area
    /// is connected), door and window openings hosted by their wall, and
    /// `contains` / `adjacent` / `connects` arcs.
    pub fn to_world_model(&self, id: &str, seed: u64) -> Result<WorldModel, BuildingError> {
        let p = &self.prefix;
        let wall_fill = Some(Color {
            r: 225,
            g: 220,
            b: 208,
            a: 255,
        });
        let mut zones = Vec::new();
        let mut arcs: Vec<Arc> = Vec::new();
        let arc = |kind, from: &str, to: &str, arcs: &mut Vec<Arc>| {
            arcs.push(Arc {
                id: format!("{p}.arc.{}", arcs.len()),
                kind,
                from: from.to_owned(),
                to: to.to_owned(),
            });
        };
        for r in &self.rooms {
            let (zr, zf) = (format!("{p}.room.{}", r.id), format!("{p}.floor.{}", r.id));
            zones.push(Zone {
                id: zr.clone(),
                kind: ZoneKind::Room,
                rect: r.rect,
                fill: None,
            });
            zones.push(Zone {
                id: zf.clone(),
                kind: ZoneKind::Floor,
                rect: r.floor,
                fill: Some(r.usage.floor_color()),
            });
            arc(ArcKind::Contains, &zr, &zf, &mut arcs);
        }
        for w in &self.walls {
            zones.push(Zone {
                id: w.id.clone(),
                kind: ZoneKind::Wall,
                rect: w.rect,
                fill: wall_fill,
            });
            if let (a, Some(b)) = (&w.rooms.0, &w.rooms.1) {
                arc(
                    ArcKind::Adjacent,
                    &format!("{p}.room.{a}"),
                    &format!("{p}.room.{b}"),
                    &mut arcs,
                );
            }
        }
        let mut openings = Vec::new();
        for d in &self.doors {
            openings.push(Opening {
                id: d.id.clone(),
                kind: OpeningKind::Door,
                host: d.wall.clone(),
                rect: d.rect,
                fill: None,
            });
            arc(ArcKind::Contains, &d.wall, &d.id, &mut arcs);
            if let (a, Some(b)) = (&d.between.0, &d.between.1) {
                let sill = format!("{p}.sill.{a}.{b}");
                zones.push(Zone {
                    id: sill,
                    kind: ZoneKind::Floor,
                    rect: d.rect,
                    fill: None,
                });
                arc(
                    ArcKind::Connects,
                    &format!("{p}.room.{a}"),
                    &format!("{p}.room.{b}"),
                    &mut arcs,
                );
            }
        }
        for w in &self.windows {
            openings.push(Opening {
                id: w.id.clone(),
                kind: OpeningKind::Window,
                host: w.wall.clone(),
                rect: w.rect,
                fill: None,
            });
            arc(ArcKind::Contains, &w.wall, &w.id, &mut arcs);
        }
        let model = WorldModel {
            schema_version: WORLD_SCHEMA_VERSION,
            id: id.to_owned(),
            width: self.footprint.width,
            height: self.footprint.height,
            environment: Environment {
                seed,
                ..Environment::default()
            },
            zones,
            openings,
            entities: Vec::new(),
            arcs,
        };
        model.validate()?;
        Ok(model)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::nav::{NavGrid, DEFAULT_CELL};
    use crate::world::placement::{audit, Severity};

    fn inside(a: &Rect, b: &Rect) -> bool {
        a.x >= b.x
            && a.y >= b.y
            && a.x + a.width <= b.x + b.width
            && a.y + a.height <= b.y + b.height
    }

    fn check_structure(plan: &FloorPlan) {
        // Partition cells tile the footprint without overlap.
        let area: f64 = plan
            .rooms
            .iter()
            .map(|r| r.rect.width * r.rect.height)
            .sum();
        assert!((area - plan.footprint.width * plan.footprint.height).abs() < 1e-9);
        for (i, a) in plan.rooms.iter().enumerate() {
            assert!(inside(&a.rect, &plan.footprint) && inside(&a.floor, &a.rect));
            for b in &plan.rooms[i + 1..] {
                assert!(!overlaps(&a.rect, &b.rect), "{} / {}", a.id, b.id);
                assert!(!overlaps(&a.floor, &b.floor));
            }
            for w in &plan.walls {
                // Walls never cut into a floor.
                assert!(!overlaps(&w.rect, &a.floor), "{} / {}", w.id, a.id);
            }
        }
        assert_eq!(plan.reachable_rooms().len(), plan.rooms.len());
        for d in &plan.doors {
            let wall = plan.walls.iter().find(|w| w.id == d.wall).unwrap();
            assert!(inside(&d.rect, &wall.rect));
            if d.between.1.is_none() {
                assert!(wall.rooms.1.is_none() && d.id.ends_with(".door.entry"));
            } else {
                assert!(
                    wall.rooms.1.is_some(),
                    "door {} is not on a shared wall",
                    d.id
                );
            }
        }
        assert_eq!(
            plan.doors.iter().filter(|d| d.between.1.is_none()).count(),
            1
        );
        for w in &plan.windows {
            let wall = plan.walls.iter().find(|x| x.id == w.wall).unwrap();
            assert!(wall.rooms.1.is_none(), "window {} on interior wall", w.id);
            assert!(inside(&w.rect, &wall.rect));
            assert_eq!(wall.rooms.0, w.room);
            for d in plan.doors.iter().filter(|d| d.wall == w.wall) {
                assert!(!overlaps(&w.rect, &d.rect));
            }
        }
    }

    #[test]
    fn many_seeds_are_structurally_sound_and_deterministic() {
        let prog = PlanProgram::small_house();
        for seed in 0..1000u64 {
            let plan = generate_plan(&prog, seed, "l0", &[]).unwrap();
            assert_eq!(plan, generate_plan(&prog, seed, "l0", &[]).unwrap());
            check_structure(&plan);
            for r in &plan.rooms {
                for v in [
                    r.rect.x,
                    r.rect.y,
                    r.rect.width,
                    r.rect.height,
                    r.floor.x,
                    r.floor.width,
                ] {
                    assert_eq!(v, (v * 64.0).round() / 64.0);
                    assert_eq!(v, (v * 4.0).round() / 4.0);
                }
            }
        }
    }

    #[test]
    fn seeds_differ() {
        let prog = PlanProgram::small_house();
        let a = generate_plan(&prog, 1, "l0", &[]).unwrap();
        assert!((2..40).any(|s| generate_plan(&prog, s, "l0", &[]).unwrap() != a));
    }

    #[test]
    fn model_is_valid_walkable_and_audit_clean() {
        let prog = PlanProgram::small_house();
        for seed in 0..1000u64 {
            let plan = generate_plan(&prog, seed, "l0", &[]).unwrap();
            let model = plan.to_world_model("house", seed).unwrap();
            model.validate().unwrap();
            let errors: Vec<_> = audit(&model)
                .into_iter()
                .filter(|c| c.severity == Severity::Error)
                .collect();
            assert!(errors.is_empty(), "seed {seed}: {errors:?}");
            // Every room floor is reachable from the entrance room.
            let grid = NavGrid::from_model(&model, DEFAULT_CELL);
            let start = plan.room(&plan.entrance).unwrap().floor;
            let c = grid
                .cell_of((start.x + 0.375, start.y + 0.375))
                .expect("cell");
            let reach = grid.reachable_from(c);
            for r in &plan.rooms {
                assert!(
                    grid.rect_accessible(&reach, &r.floor) || {
                        let ctr = (r.floor.x + 0.375, r.floor.y + 0.375);
                        grid.cell_of(ctr)
                            .is_some_and(|(c, rr)| grid.is_reached(&reach, c, rr))
                    },
                    "seed {seed}: room {} unreachable",
                    r.id
                );
            }
            // JSON round trip.
            assert_eq!(
                WorldModel::from_json(&model.to_json().unwrap()).unwrap(),
                model
            );
        }
    }

    #[test]
    fn required_adjacency_gets_a_door_or_a_suggestion() {
        let prog = PlanProgram::small_house();
        for seed in 0..200u64 {
            let plan = generate_plan(&prog, seed, "l0", &[]).unwrap();
            for (a, b) in &prog.adjacent {
                let doored = plan.doors.iter().any(|d| {
                    d.between.1.as_ref().is_some_and(|x| {
                        (&d.between.0 == a && x == b) || (&d.between.0 == b && x == a)
                    })
                });
                let reported = plan
                    .issues
                    .iter()
                    .any(|i| i.code == PlanIssueCode::AdjacencyUnsatisfied);
                assert!(doored || reported, "seed {seed}: {a}/{b}");
            }
        }
    }

    #[test]
    fn windows_avoid_furniture() {
        let prog = PlanProgram::small_house();
        // A row of furniture along the whole north inside wall.
        let furn = [rect(0.25, 0.25, 11.5, 1.2)];
        for seed in 0..200u64 {
            let plan = generate_plan(&prog, seed, "l0", &furn).unwrap();
            for w in &plan.windows {
                assert!(
                    !(w.wall.ends_with(".n")),
                    "seed {seed}: window {} behind furniture",
                    w.id
                );
            }
            check_structure(&plan);
        }
    }

    #[test]
    fn invalid_programs_are_typed_errors() {
        let mut p = PlanProgram::small_house();
        p.width = f64::NAN;
        assert!(matches!(
            generate_plan(&p, 0, "l0", &[]),
            Err(BuildingError::Invalid { field: "width", .. })
        ));
        let mut p = PlanProgram::small_house();
        p.entrance = "nope".into();
        assert!(matches!(
            generate_plan(&p, 0, "l0", &[]),
            Err(BuildingError::UnknownRoom(_))
        ));
        let mut p = PlanProgram::small_house();
        p.rooms.push(p.rooms[0].clone());
        assert!(matches!(
            generate_plan(&p, 0, "l0", &[]),
            Err(BuildingError::DuplicateRoom(_))
        ));
        let mut p = PlanProgram::small_house();
        p.width = 4.0;
        p.depth = 4.0;
        assert!(matches!(
            generate_plan(&p, 0, "l0", &[]),
            Err(BuildingError::NoLayout { .. })
        ));
        assert!(matches!(
            generate_plan(&PlanProgram::small_house(), 0, "bad id", &[]),
            Err(BuildingError::Invalid {
                field: "prefix",
                ..
            })
        ));
    }

    #[test]
    fn offset_rect_shrinks_and_collapses() {
        let r = rect(0.0, 0.0, 4.0, 2.0);
        assert_eq!(offset_rect(&r, 0.25), Some(rect(0.25, 0.25, 3.5, 1.5)));
        assert_eq!(offset_rect(&r, -0.5), Some(rect(-0.5, -0.5, 5.0, 3.0)));
        assert_eq!(offset_rect(&r, 1.0), None);
    }

    #[test]
    fn single_room_plan_works() {
        let mut p = PlanProgram::small_house();
        p.rooms.truncate(1);
        p.adjacent.clear();
        let plan = generate_plan(&p, 3, "l0", &[]).unwrap();
        assert_eq!(plan.rooms.len(), 1);
        assert_eq!(plan.doors.len(), 1);
        check_structure(&plan);
    }
}
