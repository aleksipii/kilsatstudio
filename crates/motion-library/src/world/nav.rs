//! Walkable area, visibility graph and A* routing (workstream W2).
//!
//! The walkable area is `floor zones - fixtures - blocked zones`, rasterised
//! on a square grid whose cell size divides 1/64 exactly (default
//! [`DEFAULT_CELL`]). Everything is integer-costed and tie-broken by cell
//! index, so the same input always yields the same route.
use super::model::{EntityKind, WorldModel, ZoneKind};
use motion_art::Rect;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// Default grid resolution in world units (a quarter unit, binary-exact).
pub const DEFAULT_CELL: f64 = 0.25;
const COST_STRAIGHT: u64 = 10;
const COST_DIAGONAL: u64 = 14;
/// Overlap tolerance: rectangles touching within this are not overlapping.
const EPS: f64 = 1.0 / 4096.0;

/// A cell coordinate `(column, row)`.
pub type Cell = (usize, usize);
/// A world-space point `(x, y)`.
pub type Point = (f64, f64);

/// Positive-area overlap of two rectangles.
pub fn overlaps(a: &Rect, b: &Rect) -> bool {
    a.x + EPS < b.x + b.width
        && b.x + EPS < a.x + a.width
        && a.y + EPS < b.y + b.height
        && b.y + EPS < a.y + a.height
}

/// Rasterised walkable area.
#[derive(Debug, Clone, PartialEq)]
pub struct NavGrid {
    origin: Point,
    cell: f64,
    cols: usize,
    rows: usize,
    walkable: Vec<bool>,
}

impl NavGrid {
    /// An all-blocked grid covering `bounds` (extent rounded up to whole cells).
    pub fn empty(bounds: &Rect, cell: f64) -> NavGrid {
        let cols = ((bounds.width / cell).ceil() as usize).max(1);
        let rows = ((bounds.height / cell).ceil() as usize).max(1);
        NavGrid {
            origin: (bounds.x, bounds.y),
            cell,
            cols,
            rows,
            walkable: vec![false; cols * rows],
        }
    }

    /// Walkable area of a model: cells fully inside a `floor` zone and free of
    /// every entity and `blocked` zone.
    pub fn from_model(model: &WorldModel, cell: f64) -> NavGrid {
        let bounds = Rect {
            x: 0.0,
            y: 0.0,
            width: model.width,
            height: model.height,
        };
        let mut grid = NavGrid::empty(&bounds, cell);
        for z in model.zones.iter().filter(|z| z.kind == ZoneKind::Floor) {
            grid.set_rect(&z.rect, true, true);
        }
        for z in model.zones.iter().filter(|z| z.kind == ZoneKind::Blocked) {
            grid.set_rect(&z.rect, false, false);
        }
        for e in model
            .entities
            .iter()
            .filter(|e| matches!(e.kind, EntityKind::Fixture | EntityKind::Prop))
        {
            grid.set_rect(&e.rect, false, false);
        }
        grid
    }

    pub fn cell_size(&self) -> f64 {
        self.cell
    }
    pub fn cols(&self) -> usize {
        self.cols
    }
    pub fn rows(&self) -> usize {
        self.rows
    }

    fn idx(&self, c: usize, r: usize) -> usize {
        r * self.cols + c
    }
    fn cell_rect(&self, c: usize, r: usize) -> Rect {
        Rect {
            x: self.origin.0 + c as f64 * self.cell,
            y: self.origin.1 + r as f64 * self.cell,
            width: self.cell,
            height: self.cell,
        }
    }

    /// Set every cell touched by `rect` (`inside_only`: only cells entirely
    /// within it) to `value`.
    fn set_rect(&mut self, rect: &Rect, value: bool, inside_only: bool) {
        for r in 0..self.rows {
            for c in 0..self.cols {
                let cr = self.cell_rect(c, r);
                let hit = if inside_only {
                    cr.x >= rect.x - EPS
                        && cr.y >= rect.y - EPS
                        && cr.x + cr.width <= rect.x + rect.width + EPS
                        && cr.y + cr.height <= rect.y + rect.height + EPS
                } else {
                    overlaps(&cr, rect)
                };
                if hit {
                    let i = self.idx(c, r);
                    self.walkable[i] = value;
                }
            }
        }
    }

    /// Make every cell fully inside `rect` walkable.
    pub fn open_rect(&mut self, rect: &Rect) {
        self.set_rect(rect, true, true);
    }

    /// Remove walkability under a rectangle (used while placing furniture).
    pub fn block_rect(&mut self, rect: &Rect) {
        self.set_rect(rect, false, false);
    }

    pub fn is_walkable(&self, c: usize, r: usize) -> bool {
        c < self.cols && r < self.rows && self.walkable[self.idx(c, r)]
    }
    fn walk_i(&self, c: i64, r: i64) -> bool {
        c >= 0 && r >= 0 && self.is_walkable(c as usize, r as usize)
    }
    pub fn walkable_count(&self) -> usize {
        self.walkable.iter().filter(|w| **w).count()
    }

    /// Cell containing a world point, if inside the grid.
    pub fn cell_of(&self, p: Point) -> Option<Cell> {
        let fx = (p.0 - self.origin.0) / self.cell;
        let fy = (p.1 - self.origin.1) / self.cell;
        if !(fx.is_finite() && fy.is_finite()) || fx < 0.0 || fy < 0.0 {
            return None;
        }
        let (c, r) = (fx.floor() as usize, fy.floor() as usize);
        (c < self.cols && r < self.rows).then_some((c, r))
    }
    /// World-space centre of a cell.
    pub fn centre(&self, c: usize, r: usize) -> Point {
        (
            self.origin.0 + (c as f64 + 0.5) * self.cell,
            self.origin.1 + (r as f64 + 0.5) * self.cell,
        )
    }

    /// Cells 4-connected to `from` through walkable cells (empty if `from` is
    /// not walkable). Diagonal moves never cut corners, so this is also the
    /// set A* can reach.
    pub fn reachable_from(&self, from: Cell) -> Vec<bool> {
        let mut seen = vec![false; self.walkable.len()];
        if !self.is_walkable(from.0, from.1) {
            return seen;
        }
        let mut stack = vec![from];
        seen[self.idx(from.0, from.1)] = true;
        while let Some((c, r)) = stack.pop() {
            for (dc, dr) in [(1i64, 0i64), (-1, 0), (0, 1), (0, -1)] {
                let (nc, nr) = (c as i64 + dc, r as i64 + dr);
                if self.walk_i(nc, nr) {
                    let i = self.idx(nc as usize, nr as usize);
                    if !seen[i] {
                        seen[i] = true;
                        stack.push((nc as usize, nr as usize));
                    }
                }
            }
        }
        seen
    }
    pub fn is_reached(&self, reach: &[bool], c: usize, r: usize) -> bool {
        c < self.cols && r < self.rows && reach[self.idx(c, r)]
    }

    /// True when some reached cell is edge-adjacent to `rect` (someone can
    /// stand next to it).
    pub fn rect_accessible(&self, reach: &[bool], rect: &Rect) -> bool {
        let g = self.cell;
        let ring = Rect {
            x: rect.x - g,
            y: rect.y - g,
            width: rect.width + 2.0 * g,
            height: rect.height + 2.0 * g,
        };
        for r in 0..self.rows {
            for c in 0..self.cols {
                if !reach[self.idx(c, r)] {
                    continue;
                }
                let cr = self.cell_rect(c, r);
                if overlaps(&cr, &ring) && !overlaps(&cr, rect) {
                    // Exclude ring corners (diagonal-only contact).
                    let cx = cr.x + 0.5 * cr.width;
                    let cy = cr.y + 0.5 * cr.height;
                    let in_x = cx > rect.x && cx < rect.x + rect.width;
                    let in_y = cy > rect.y && cy < rect.y + rect.height;
                    if in_x || in_y {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// Conservative grid line of sight between two cell centres: every cell
    /// the segment touches must be walkable, and a segment passing exactly
    /// through a corner needs both neighbouring cells free.
    pub fn line_of_sight(&self, a: Cell, b: Cell) -> bool {
        let (mut x, mut y) = (a.0 as i64, a.1 as i64);
        let (x1, y1) = (b.0 as i64, b.1 as i64);
        let (dx, dy) = ((x1 - x).abs(), (y1 - y).abs());
        let (sx, sy) = (if x1 > x { 1 } else { -1 }, if y1 > y { 1 } else { -1 });
        let mut err = dx - dy;
        let (dx2, dy2) = (dx * 2, dy * 2);
        let mut n = 1 + dx + dy;
        while n > 0 {
            if !self.walk_i(x, y) {
                return false;
            }
            if n == 1 {
                break;
            }
            if err > 0 {
                x += sx;
                err -= dy2;
                n -= 1;
            } else if err < 0 {
                y += sy;
                err += dx2;
                n -= 1;
            } else {
                if !self.walk_i(x + sx, y) || !self.walk_i(x, y + sy) {
                    return false;
                }
                x += sx;
                y += sy;
                err += dx2 - dy2;
                n -= 2;
            }
        }
        true
    }

    /// Shortest 8-connected route (no corner cutting) between two world points,
    /// as cell centres. `None` when an end is not walkable or they are
    /// disconnected.
    pub fn find_path(&self, from: Point, to: Point) -> Option<Vec<Point>> {
        let a = self.cell_of(from)?;
        let b = self.cell_of(to)?;
        if !self.is_walkable(a.0, a.1) || !self.is_walkable(b.0, b.1) {
            return None;
        }
        let cols = self.cols;
        let goal = self.idx(b.0, b.1);
        let octile = |i: usize| -> u64 {
            let (c, r) = ((i % cols) as i64, (i / cols) as i64);
            let (dx, dy) = (
                (c - b.0 as i64).unsigned_abs(),
                (r - b.1 as i64).unsigned_abs(),
            );
            COST_STRAIGHT * (dx + dy) - (2 * COST_STRAIGHT - COST_DIAGONAL) * dx.min(dy)
        };
        let path = astar(
            self.walkable.len(),
            self.idx(a.0, a.1),
            goal,
            |i| {
                let (c, r) = ((i % cols) as i64, (i / cols) as i64);
                let mut out = Vec::with_capacity(8);
                for (dc, dr) in [
                    (0i64, -1i64),
                    (-1, 0),
                    (1, 0),
                    (0, 1),
                    (-1, -1),
                    (1, -1),
                    (-1, 1),
                    (1, 1),
                ] {
                    let (nc, nr) = (c + dc, r + dr);
                    if !self.walk_i(nc, nr) {
                        continue;
                    }
                    let diagonal = dc != 0 && dr != 0;
                    if diagonal && !(self.walk_i(c + dc, r) && self.walk_i(c, r + dr)) {
                        continue;
                    }
                    let cost = if diagonal {
                        COST_DIAGONAL
                    } else {
                        COST_STRAIGHT
                    };
                    out.push((nr as usize * cols + nc as usize, cost));
                }
                out
            },
            octile,
        )?;
        Some(
            path.into_iter()
                .map(|i| self.centre(i % cols, i / cols))
                .collect(),
        )
    }
}

/// Generic deterministic A*: ties on `f` break on lower `h`, then lower index.
/// `h` must be admissible and consistent.
fn astar(
    n: usize,
    start: usize,
    goal: usize,
    neighbours: impl Fn(usize) -> Vec<(usize, u64)>,
    h: impl Fn(usize) -> u64,
) -> Option<Vec<usize>> {
    let mut g = vec![u64::MAX; n];
    let mut parent = vec![usize::MAX; n];
    let mut closed = vec![false; n];
    let mut open = BinaryHeap::new();
    g[start] = 0;
    open.push(Reverse((h(start), h(start), start)));
    while let Some(Reverse((_, _, i))) = open.pop() {
        if closed[i] {
            continue;
        }
        closed[i] = true;
        if i == goal {
            let mut path = vec![i];
            let mut cur = i;
            while parent[cur] != usize::MAX {
                cur = parent[cur];
                path.push(cur);
            }
            path.reverse();
            return Some(path);
        }
        for (j, cost) in neighbours(i) {
            let ng = g[i] + cost;
            if !closed[j] && ng < g[j] {
                g[j] = ng;
                parent[j] = i;
                open.push(Reverse((ng + h(j), h(j), j)));
            }
        }
    }
    None
}

/// Visibility graph over the walkable grid: nodes are walkable cells hugging a
/// convex obstacle corner; edges join nodes with mutual line of sight.
#[derive(Debug, Clone, PartialEq)]
pub struct VisibilityGraph {
    nodes: Vec<Cell>,
    edges: Vec<Vec<(usize, u64)>>,
}

/// Euclidean distance between cells scaled by 64 and rounded: integer costs
/// keep A* exact.
fn dist64(a: Cell, b: Cell) -> u64 {
    let dx = a.0 as f64 - b.0 as f64;
    let dy = a.1 as f64 - b.1 as f64;
    ((dx * dx + dy * dy).sqrt() * 64.0).round() as u64
}

impl VisibilityGraph {
    pub fn build(grid: &NavGrid) -> VisibilityGraph {
        let mut nodes = Vec::new();
        for r in 0..grid.rows {
            for c in 0..grid.cols {
                if !grid.is_walkable(c, r) {
                    continue;
                }
                let (ci, ri) = (c as i64, r as i64);
                let corner =
                    [(1i64, 1i64), (-1, 1), (1, -1), (-1, -1)]
                        .into_iter()
                        .any(|(dc, dr)| {
                            !grid.walk_i(ci + dc, ri + dr)
                                && grid.walk_i(ci + dc, ri)
                                && grid.walk_i(ci, ri + dr)
                        });
                if corner {
                    nodes.push((c, r));
                }
            }
        }
        let mut edges = vec![Vec::new(); nodes.len()];
        for i in 0..nodes.len() {
            for j in (i + 1)..nodes.len() {
                if grid.line_of_sight(nodes[i], nodes[j]) {
                    let d = dist64(nodes[i], nodes[j]);
                    edges[i].push((j, d));
                    edges[j].push((i, d));
                }
            }
        }
        VisibilityGraph { nodes, edges }
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }
    pub fn edge_count(&self) -> usize {
        self.edges.iter().map(Vec::len).sum::<usize>() / 2
    }

    /// Shortest any-angle route between two world points through the graph
    /// (A* over corner nodes plus the two ends). Returns cell centres.
    pub fn find_path(&self, grid: &NavGrid, from: Point, to: Point) -> Option<Vec<Point>> {
        let a = grid.cell_of(from)?;
        let b = grid.cell_of(to)?;
        if !grid.is_walkable(a.0, a.1) || !grid.is_walkable(b.0, b.1) {
            return None;
        }
        if a == b {
            return Some(vec![grid.centre(a.0, a.1)]);
        }
        let k = self.nodes.len();
        let (s, t) = (k, k + 1);
        if grid.line_of_sight(a, b) {
            return Some(vec![grid.centre(a.0, a.1), grid.centre(b.0, b.1)]);
        }
        let from_s: Vec<bool> = self
            .nodes
            .iter()
            .map(|n| grid.line_of_sight(a, *n))
            .collect();
        let to_t: Vec<bool> = self
            .nodes
            .iter()
            .map(|n| grid.line_of_sight(*n, b))
            .collect();
        let cell_of_node = |i: usize| {
            if i < k {
                self.nodes[i]
            } else if i == s {
                a
            } else {
                b
            }
        };
        let path = astar(
            k + 2,
            s,
            t,
            |i| {
                let mut out = Vec::new();
                if i == s {
                    for j in 0..k {
                        if from_s[j] {
                            out.push((j, dist64(a, self.nodes[j])));
                        }
                    }
                } else if i < k {
                    out.extend(self.edges[i].iter().copied());
                    if from_s[i] {
                        out.push((s, dist64(a, self.nodes[i])));
                    }
                    if to_t[i] {
                        out.push((t, dist64(self.nodes[i], b)));
                    }
                }
                out
            },
            |i| dist64(cell_of_node(i), b),
        )?;
        Some(
            path.into_iter()
                .map(|i| {
                    let (c, r) = cell_of_node(i);
                    grid.centre(c, r)
                })
                .collect(),
        )
    }
}

/// Length of a polyline.
pub fn path_length(path: &[Point]) -> f64 {
    path.windows(2)
        .map(|w| ((w[1].0 - w[0].0).powi(2) + (w[1].1 - w[0].1).powi(2)).sqrt())
        .sum()
}
