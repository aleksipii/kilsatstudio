//! Seeded 1D ridge profiles per depth band and the street graph (workstream W6).
//!
//! Pure functions of `(seed, parameters)`: integer hashing, basic float
//! arithmetic only, sorted output, coordinates quantized to 1/64 unit.
//! A structural test does not establish that a profile looks good.
use super::model::quantize;
use crate::manifest::{Atmosphere, Depth};
use motion_art::{Color, Point, Rect, MAX_COORDINATE};

pub const MAX_RIDGE_SAMPLES: usize = 4096;
pub const MAX_STREET_DIM: usize = 32;

/// Typed errors shared by the W6 nature modules.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum NatureError {
    #[error("{field} must be finite and within bounds")]
    InvalidNumber { field: &'static str },
    #[error("{what} count {count} exceeds the limit {max}")]
    TooMany {
        what: &'static str,
        count: usize,
        max: usize,
    },
    #[error("{what} must not be empty")]
    Empty { what: &'static str },
}

pub(super) fn finite_in(v: f64, lo: f64, hi: f64, field: &'static str) -> Result<(), NatureError> {
    if v.is_finite() && (lo..=hi).contains(&v) {
        Ok(())
    } else {
        Err(NatureError::InvalidNumber { field })
    }
}

pub(super) fn check_rect(r: &Rect, field: &'static str) -> Result<(), NatureError> {
    for v in [r.x, r.y, r.width, r.height] {
        finite_in(v, -MAX_COORDINATE, MAX_COORDINATE, field)?;
    }
    if r.width > 0.0 && r.height > 0.0 {
        Ok(())
    } else {
        Err(NatureError::InvalidNumber { field })
    }
}

/// splitmix64 finalizer over `(seed, salt, index)`.
pub(super) fn hash(seed: u64, salt: u64, index: u64) -> u64 {
    let mut z = seed
        .wrapping_add(salt.wrapping_mul(0x9E37_79B9_7F4A_7C15))
        .wrapping_add(index.wrapping_mul(0xBF58_476D_1CE4_E5B9))
        .wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Uniform in `[0, 1)` with 24 bits, exactly representable.
pub(super) fn unit(h: u64) -> f64 {
    (h >> 40) as f64 / (1u64 << 24) as f64
}

/// Small deterministic generator (counter-based).
pub(super) struct Rng {
    seed: u64,
    salt: u64,
    n: u64,
}
impl Rng {
    pub(super) fn new(seed: u64, salt: u64) -> Self {
        Self { seed, salt, n: 0 }
    }
    pub(super) fn next_u64(&mut self) -> u64 {
        self.n += 1;
        hash(self.seed, self.salt, self.n)
    }
    pub(super) fn next_f64(&mut self) -> f64 {
        unit(self.next_u64())
    }
}

/// Parameters of a set of three ridge lines (far, mid, near).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RidgeSpec {
    pub seed: u64,
    pub width: f64,
    pub height: f64,
    /// Horizon baseline of the far ridge.
    pub horizon_y: f64,
    /// Peak-to-valley height of the far ridge.
    pub amplitude: f64,
    /// Octave gain 0..=1; higher is rougher.
    pub roughness: f64,
    /// 1..=6.
    pub octaves: u32,
    /// Points per ridge, 2..=4096.
    pub samples: usize,
    /// Aerial-perspective colour; strength falls toward the viewer.
    pub haze: Color,
}

/// One ridge line at a depth band. `points` run left to right.
#[derive(Debug, Clone, PartialEq)]
pub struct RidgeBand {
    pub depth: Depth,
    /// Camera-motion factor from the existing [`Depth::default_parallax`].
    pub parallax: f64,
    pub atmosphere: Atmosphere,
    pub points: Vec<Point>,
}

impl RidgeBand {
    /// Closed fill outline: the ridge plus the bottom edge at `height`.
    pub fn polygon(&self, height: f64) -> Vec<Point> {
        let mut out = self.points.clone();
        if let (Some(first), Some(last)) = (self.points.first(), self.points.last()) {
            out.push(Point {
                x: last.x,
                y: quantize(height),
            });
            out.push(Point {
                x: first.x,
                y: quantize(height),
            });
        }
        out
    }
}

fn smooth(t: f64) -> f64 {
    t * t * (3.0 - 2.0 * t)
}

fn fbm(seed: u64, salt: u64, x: f64, octaves: u32, gain: f64) -> f64 {
    let (mut sum, mut amp, mut norm, mut freq) = (0.0, 1.0, 0.0, 1.0);
    for o in 0..octaves {
        let p = x * freq;
        let i = p.floor();
        let t = smooth(p - i);
        let k = i as i64 as u64;
        let a = unit(hash(seed, salt.wrapping_add(u64::from(o) << 8), k));
        let b = unit(hash(
            seed,
            salt.wrapping_add(u64::from(o) << 8),
            k.wrapping_add(1),
        ));
        sum += amp * (a + (b - a) * t);
        norm += amp;
        amp *= gain;
        freq *= 2.0;
    }
    sum / norm
}

/// Far, mid and near ridge lines for the spec, in that order.
pub fn ridge_bands(spec: &RidgeSpec) -> Result<Vec<RidgeBand>, NatureError> {
    finite_in(spec.width, 1.0, MAX_COORDINATE, "width")?;
    finite_in(spec.height, 1.0, MAX_COORDINATE, "height")?;
    finite_in(spec.horizon_y, 0.0, spec.height, "horizon_y")?;
    finite_in(spec.amplitude, 0.0, spec.height, "amplitude")?;
    finite_in(spec.roughness, 0.0, 1.0, "roughness")?;
    if !(1..=6).contains(&spec.octaves) {
        return Err(NatureError::InvalidNumber { field: "octaves" });
    }
    if spec.samples < 2 {
        return Err(NatureError::InvalidNumber { field: "samples" });
    }
    if spec.samples > MAX_RIDGE_SAMPLES {
        return Err(NatureError::TooMany {
            what: "ridge samples",
            count: spec.samples,
            max: MAX_RIDGE_SAMPLES,
        });
    }
    // (depth, baseline fraction toward the bottom, amplitude scale, lattice cells, haze)
    const BANDS: [(Depth, f64, f64, f64, f64); 3] = [
        (Depth::Far, 0.0, 1.0, 3.0, 0.6),
        (Depth::Mid, 0.25, 0.7, 5.0, 0.35),
        (Depth::Near, 0.5, 0.45, 8.0, 0.1),
    ];
    let mut out = Vec::with_capacity(BANDS.len());
    for (idx, (depth, drop, amp_scale, cells, haze)) in BANDS.into_iter().enumerate() {
        let base = spec.horizon_y + drop * (spec.height - spec.horizon_y);
        let amp = spec.amplitude * amp_scale;
        let points = (0..spec.samples)
            .map(|i| {
                let t = i as f64 / (spec.samples - 1) as f64;
                let n = fbm(
                    spec.seed,
                    idx as u64 + 1,
                    t * cells,
                    spec.octaves,
                    spec.roughness,
                );
                Point {
                    x: quantize(t * spec.width),
                    y: quantize((base - amp * n).clamp(0.0, spec.height)),
                }
            })
            .collect();
        out.push(RidgeBand {
            depth,
            parallax: depth.default_parallax(),
            atmosphere: Atmosphere {
                color: spec.haze,
                strength: haze,
            },
            points,
        });
    }
    Ok(out)
}

/// Street network parameters: a jittered grid inside `area`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StreetSpec {
    pub seed: u64,
    pub area: Rect,
    /// Nodes per axis, 2..=32.
    pub cols: usize,
    pub rows: usize,
    /// Node jitter as a fraction of a cell, 0..=0.4.
    pub jitter: f64,
    /// Probability 0..=1 of keeping a grid edge beyond the spanning tree.
    pub extra_edges: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StreetGraph {
    pub nodes: Vec<Point>,
    /// `(a, b)` with `a < b`, sorted and unique.
    pub edges: Vec<(u32, u32)>,
}

impl StreetGraph {
    pub fn is_connected(&self) -> bool {
        if self.nodes.is_empty() {
            return true;
        }
        let mut adj = vec![Vec::new(); self.nodes.len()];
        for &(a, b) in &self.edges {
            adj[a as usize].push(b as usize);
            adj[b as usize].push(a as usize);
        }
        let mut seen = vec![false; self.nodes.len()];
        let mut stack = vec![0usize];
        seen[0] = true;
        let mut count = 1;
        while let Some(n) = stack.pop() {
            for &m in &adj[n] {
                if !seen[m] {
                    seen[m] = true;
                    count += 1;
                    stack.push(m);
                }
            }
        }
        count == self.nodes.len()
    }
}

fn find(parent: &mut [usize], mut x: usize) -> usize {
    while parent[x] != x {
        parent[x] = parent[parent[x]];
        x = parent[x];
    }
    x
}

/// Connected street graph: a seeded random spanning tree of the grid plus
/// extra edges. Node ids are row-major, so output order is canonical.
pub fn street_graph(spec: &StreetSpec) -> Result<StreetGraph, NatureError> {
    check_rect(&spec.area, "area")?;
    finite_in(spec.jitter, 0.0, 0.4, "jitter")?;
    finite_in(spec.extra_edges, 0.0, 1.0, "extra_edges")?;
    for (v, what) in [(spec.cols, "street columns"), (spec.rows, "street rows")] {
        if v < 2 {
            return Err(NatureError::InvalidNumber { field: "grid size" });
        }
        if v > MAX_STREET_DIM {
            return Err(NatureError::TooMany {
                what,
                count: v,
                max: MAX_STREET_DIM,
            });
        }
    }
    let (cw, ch) = (
        spec.area.width / (spec.cols - 1) as f64,
        spec.area.height / (spec.rows - 1) as f64,
    );
    let mut nodes = Vec::with_capacity(spec.cols * spec.rows);
    for r in 0..spec.rows {
        for c in 0..spec.cols {
            let id = (r * spec.cols + c) as u64;
            let edge = c == 0 || c == spec.cols - 1;
            let edge_r = r == 0 || r == spec.rows - 1;
            let jx = if edge {
                0.0
            } else {
                (unit(hash(spec.seed, 11, id)) - 0.5) * 2.0 * spec.jitter * cw
            };
            let jy = if edge_r {
                0.0
            } else {
                (unit(hash(spec.seed, 12, id)) - 0.5) * 2.0 * spec.jitter * ch
            };
            nodes.push(Point {
                x: quantize(spec.area.x + c as f64 * cw + jx),
                y: quantize(spec.area.y + r as f64 * ch + jy),
            });
        }
    }
    let mut grid_edges = Vec::new();
    for r in 0..spec.rows {
        for c in 0..spec.cols {
            let a = (r * spec.cols + c) as u32;
            if c + 1 < spec.cols {
                grid_edges.push((a, a + 1));
            }
            if r + 1 < spec.rows {
                grid_edges.push((a, a + spec.cols as u32));
            }
        }
    }
    let mut order: Vec<usize> = (0..grid_edges.len()).collect();
    order.sort_by_key(|&i| (hash(spec.seed, 13, i as u64), i));
    let mut parent: Vec<usize> = (0..nodes.len()).collect();
    let mut edges = Vec::new();
    for i in order {
        let (a, b) = grid_edges[i];
        let (ra, rb) = (find(&mut parent, a as usize), find(&mut parent, b as usize));
        if ra != rb {
            parent[ra] = rb;
            edges.push((a, b));
        } else if unit(hash(spec.seed, 14, i as u64)) < spec.extra_edges {
            edges.push((a, b));
        }
    }
    edges.sort_unstable();
    Ok(StreetGraph { nodes, edges })
}
