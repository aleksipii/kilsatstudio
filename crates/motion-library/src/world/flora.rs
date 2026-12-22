//! Poisson-disk vegetation placement (workstream W6). Bridson sampling on a
//! seeded counter RNG; points are quantized *before* the distance test, so the
//! minimum-distance guarantee holds for the returned coordinates.
use super::model::quantize;
use super::terrain::{check_rect, finite_in, NatureError, Rng};
use motion_art::{Point, Rect};

pub const MAX_FLORA: usize = 20_000;
pub const MAX_SPECIES: usize = 32;

#[derive(Debug, Clone, PartialEq)]
pub struct FloraSpec {
    pub seed: u64,
    pub area: Rect,
    /// Minimum centre distance, > 0.
    pub min_distance: f64,
    /// Upper bound on returned plants, 1..=20000.
    pub max_plants: usize,
    /// `(species id, weight > 0)`; chosen per plant by weight.
    pub species: Vec<(String, f64)>,
    /// Plants never fall inside these rectangles (water, buildings).
    pub exclude: Vec<Rect>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Plant {
    pub species: String,
    pub position: Point,
    /// 0.75..=1.25, quantized.
    pub scale: f64,
}

fn inside(r: &Rect, p: Point) -> bool {
    p.x >= r.x && p.x <= r.x + r.width && p.y >= r.y && p.y <= r.y + r.height
}

/// Poisson-disk points in `area`, sorted by `(y, x)`.
pub fn poisson_disk(
    seed: u64,
    area: &Rect,
    min_distance: f64,
    max_points: usize,
    exclude: &[Rect],
) -> Result<Vec<Point>, NatureError> {
    check_rect(area, "area")?;
    finite_in(
        min_distance,
        1.0 / 64.0,
        area.width.max(area.height),
        "min_distance",
    )?;
    if max_points == 0 {
        return Err(NatureError::InvalidNumber {
            field: "max_points",
        });
    }
    if max_points > MAX_FLORA {
        return Err(NatureError::TooMany {
            what: "plants",
            count: max_points,
            max: MAX_FLORA,
        });
    }
    for r in exclude {
        check_rect(r, "exclude")?;
    }
    let cell = min_distance / std::f64::consts::SQRT_2;
    let (gw, gh) = (
        (area.width / cell).ceil() + 1.0,
        (area.height / cell).ceil() + 1.0,
    );
    if gw * gh > 4_000_000.0 {
        return Err(NatureError::TooMany {
            what: "poisson grid cells",
            count: (gw * gh) as usize,
            max: 4_000_000,
        });
    }
    let (gw, gh) = (gw as usize, gh as usize);
    let mut grid: Vec<Option<usize>> = vec![None; gw * gh];
    let mut pts: Vec<Point> = Vec::new();
    let mut active: Vec<usize> = Vec::new();
    let mut rng = Rng::new(seed, 100);
    let cell_of = |p: Point| {
        (
            (((p.x - area.x) / cell) as usize).min(gw - 1),
            (((p.y - area.y) / cell) as usize).min(gh - 1),
        )
    };
    let ok = |p: Point, pts: &[Point], grid: &[Option<usize>]| {
        if !inside(area, p) || exclude.iter().any(|r| inside(r, p)) {
            return false;
        }
        let (cx, cy) = cell_of(p);
        for y in cy.saturating_sub(2)..=(cy + 2).min(gh - 1) {
            for x in cx.saturating_sub(2)..=(cx + 2).min(gw - 1) {
                if let Some(i) = grid[y * gw + x] {
                    let (dx, dy) = (pts[i].x - p.x, pts[i].y - p.y);
                    if dx * dx + dy * dy < min_distance * min_distance {
                        return false;
                    }
                }
            }
        }
        true
    };
    let push =
        |p: Point, pts: &mut Vec<Point>, active: &mut Vec<usize>, grid: &mut Vec<Option<usize>>| {
            let (cx, cy) = cell_of(p);
            grid[cy * gw + cx] = Some(pts.len());
            active.push(pts.len());
            pts.push(p);
        };
    // Seed with a bounded number of attempts so a fully excluded area errors out empty.
    for _ in 0..64 {
        let p = Point {
            x: quantize(area.x + rng.next_f64() * area.width),
            y: quantize(area.y + rng.next_f64() * area.height),
        };
        if ok(p, &pts, &grid) {
            push(p, &mut pts, &mut active, &mut grid);
            break;
        }
    }
    while !active.is_empty() && pts.len() < max_points {
        let slot = (rng.next_u64() % active.len() as u64) as usize;
        let base = pts[active[slot]];
        let mut found = false;
        for _ in 0..30 {
            // Annulus sample using a square-root-free approximation: radius in
            // [d, 2d), angle by rejection-free unit-square direction.
            let r = min_distance * (1.0 + rng.next_f64());
            let (mut dx, mut dy) = (rng.next_f64() * 2.0 - 1.0, rng.next_f64() * 2.0 - 1.0);
            let n2 = dx * dx + dy * dy;
            if n2 < 1e-6 {
                continue;
            }
            let n = n2.sqrt();
            dx /= n;
            dy /= n;
            let p = Point {
                x: quantize(base.x + dx * r),
                y: quantize(base.y + dy * r),
            };
            if ok(p, &pts, &grid) {
                push(p, &mut pts, &mut active, &mut grid);
                found = true;
                break;
            }
        }
        if !found {
            active.swap_remove(slot);
        }
    }
    pts.sort_by(|a, b| {
        (a.y, a.x)
            .partial_cmp(&(b.y, b.x))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    Ok(pts)
}

/// Vegetation: Poisson points, each assigned a species by weight and a scale.
pub fn scatter_flora(spec: &FloraSpec) -> Result<Vec<Plant>, NatureError> {
    if spec.species.is_empty() {
        return Err(NatureError::Empty { what: "species" });
    }
    if spec.species.len() > MAX_SPECIES {
        return Err(NatureError::TooMany {
            what: "species",
            count: spec.species.len(),
            max: MAX_SPECIES,
        });
    }
    for (_, w) in &spec.species {
        finite_in(*w, f64::MIN_POSITIVE, 1e6, "species weight")?;
    }
    let pts = poisson_disk(
        spec.seed,
        &spec.area,
        spec.min_distance,
        spec.max_plants,
        &spec.exclude,
    )?;
    let total: f64 = spec.species.iter().map(|(_, w)| w).sum();
    let mut rng = Rng::new(spec.seed, 200);
    Ok(pts
        .into_iter()
        .map(|position| {
            let mut pick = rng.next_f64() * total;
            let mut name = &spec.species[spec.species.len() - 1].0;
            for (n, w) in &spec.species {
                if pick < *w {
                    name = n;
                    break;
                }
                pick -= w;
            }
            Plant {
                species: name.clone(),
                position,
                scale: quantize(0.75 + 0.5 * rng.next_f64()),
            }
        })
        .collect())
}
