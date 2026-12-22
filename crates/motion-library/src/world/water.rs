//! Water bands and the mirror layer (workstream W6).
use super::model::quantize;
use super::terrain::{check_rect, finite_in, hash, unit, NatureError};
use motion_art::{Point, Rect};

pub const MAX_WATER_BANDS: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WaterBand {
    pub rect: Rect,
    /// Camera-motion factor; nearer bands move more (0.6..=1.0).
    pub parallax: f64,
    /// 0..=1; deeper bands are more opaque.
    pub opacity: f64,
}

/// Split `surface` into `bands` horizontal strips, far (top) to near.
pub fn water_bands(surface: &Rect, bands: usize) -> Result<Vec<WaterBand>, NatureError> {
    check_rect(surface, "surface")?;
    if bands == 0 {
        return Err(NatureError::InvalidNumber { field: "bands" });
    }
    if bands > MAX_WATER_BANDS {
        return Err(NatureError::TooMany {
            what: "water bands",
            count: bands,
            max: MAX_WATER_BANDS,
        });
    }
    let h = surface.height / bands as f64;
    Ok((0..bands)
        .map(|i| {
            let t = if bands == 1 {
                1.0
            } else {
                i as f64 / (bands - 1) as f64
            };
            let y0 = quantize(surface.y + i as f64 * h);
            let y1 = if i + 1 == bands {
                quantize(surface.y + surface.height)
            } else {
                quantize(surface.y + (i + 1) as f64 * h)
            };
            WaterBand {
                rect: Rect {
                    x: quantize(surface.x),
                    y: y0,
                    width: quantize(surface.width),
                    height: y1 - y0,
                },
                parallax: quantize(0.6 + 0.4 * t),
                opacity: quantize(0.35 + 0.5 * t),
            }
        })
        .collect())
}

/// Mirror a ridge about `waterline_y`, with seeded horizontal ripple of at most
/// `ripple` units, clamped to the water's `bottom_y`. Order is preserved.
pub fn reflect_profile(
    seed: u64,
    points: &[Point],
    waterline_y: f64,
    bottom_y: f64,
    ripple: f64,
) -> Result<Vec<Point>, NatureError> {
    if points.is_empty() {
        return Err(NatureError::Empty { what: "profile" });
    }
    finite_in(waterline_y, -1e6, 1e6, "waterline_y")?;
    finite_in(bottom_y, waterline_y, 1e6, "bottom_y")?;
    finite_in(ripple, 0.0, 1e4, "ripple")?;
    for p in points {
        finite_in(p.x, -1e6, 1e6, "point")?;
        finite_in(p.y, -1e6, 1e6, "point")?;
    }
    Ok(points
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let dx = (unit(hash(seed, 300, i as u64)) - 0.5) * 2.0 * ripple;
            Point {
                x: quantize(p.x + dx),
                y: quantize((2.0 * waterline_y - p.y).clamp(waterline_y, bottom_y)),
            }
        })
        .collect())
}
