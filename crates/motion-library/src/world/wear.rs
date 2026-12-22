//! Material age: palette fade, stains and facade layers (workstream W6).
use super::model::quantize;
use super::terrain::{check_rect, finite_in, hash, unit, NatureError};
use motion_art::{Color, Rect};

pub const MAX_STAINS: usize = 256;
pub const MAX_FLOORS: usize = 64;
pub const MAX_PALETTE: usize = 64;

/// Age in `0..=1`; 0 is new.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Age(f64);
impl Age {
    pub fn new(v: f64) -> Result<Self, NatureError> {
        finite_in(v, 0.0, 1.0, "age")?;
        Ok(Self(quantize(v)))
    }
    pub fn value(self) -> f64 {
        self.0
    }
}

/// Fade each colour toward a warm grey by up to 60% and darken slightly.
pub fn age_palette(palette: &[Color], age: Age) -> Result<Vec<Color>, NatureError> {
    if palette.len() > MAX_PALETTE {
        return Err(NatureError::TooMany {
            what: "palette colours",
            count: palette.len(),
            max: MAX_PALETTE,
        });
    }
    // Integer arithmetic: age in 1/64 steps.
    let a = (age.0 * 64.0).round() as u32;
    let mix = |c: u8, grey: u32| {
        let fade = a * 38 / 64; // 0..=38 of 64 (about 60%)
        let v = (u32::from(c) * (64 - fade) + grey * fade) / 64;
        (v * (256 - a * 24 / 64) / 256) as u8
    };
    let (gr, gg, gb) = (140, 132, 118);
    Ok(palette
        .iter()
        .map(|c| Color {
            r: mix(c.r, gr),
            g: mix(c.g, gg),
            b: mix(c.b, gb),
            a: c.a,
        })
        .collect())
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stain {
    pub rect: Rect,
    /// 0..=0.5
    pub opacity: f64,
}

/// Stain count grows with age (`round(age * max)`); each stain lies inside `area`.
pub fn stains(seed: u64, area: &Rect, age: Age, max: usize) -> Result<Vec<Stain>, NatureError> {
    check_rect(area, "area")?;
    if max > MAX_STAINS {
        return Err(NatureError::TooMany {
            what: "stains",
            count: max,
            max: MAX_STAINS,
        });
    }
    let n = (age.0 * max as f64).round() as usize;
    let mut out: Vec<Stain> = (0..n)
        .map(|i| {
            let i = i as u64;
            let w = quantize(area.width * (0.05 + 0.15 * unit(hash(seed, 400, i))));
            let h = quantize(area.height * (0.05 + 0.2 * unit(hash(seed, 401, i))));
            let x = quantize(area.x + (area.width - w) * unit(hash(seed, 402, i)));
            let y = quantize(area.y + (area.height - h) * unit(hash(seed, 403, i)));
            Stain {
                rect: Rect {
                    x,
                    y,
                    width: w,
                    height: h,
                },
                opacity: quantize(0.1 + 0.4 * age.0 * unit(hash(seed, 404, i))),
            }
        })
        .collect();
    out.sort_by(|a, b| {
        (a.rect.y, a.rect.x)
            .partial_cmp(&(b.rect.y, b.rect.x))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    Ok(out)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FacadeLayerKind {
    Wall,
    Trim,
    Window,
    Stain,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FacadeLayer {
    pub kind: FacadeLayerKind,
    pub rect: Rect,
    pub color: Color,
}

/// Facade as ordered layers (back to front): wall, floor trims, windows, stains.
/// `windows_per_floor` windows sit evenly on every floor; colours age with `age`.
pub fn facade_layers(
    seed: u64,
    area: &Rect,
    floors: usize,
    windows_per_floor: usize,
    wall: Color,
    age: Age,
) -> Result<Vec<FacadeLayer>, NatureError> {
    check_rect(area, "area")?;
    if floors == 0 || windows_per_floor == 0 {
        return Err(NatureError::InvalidNumber {
            field: "floors/windows",
        });
    }
    if floors > MAX_FLOORS || windows_per_floor > MAX_FLOORS {
        return Err(NatureError::TooMany {
            what: "facade floors or windows",
            count: floors.max(windows_per_floor),
            max: MAX_FLOORS,
        });
    }
    let aged = age_palette(
        &[
            wall,
            Color {
                r: 40,
                g: 52,
                b: 70,
                a: 255,
            },
        ],
        age,
    )?;
    let (wall_c, glass) = (aged[0], aged[1]);
    let trim_c = age_palette(
        &[Color {
            r: 200,
            g: 196,
            b: 188,
            a: 255,
        }],
        age,
    )?[0];
    let mut out = vec![FacadeLayer {
        kind: FacadeLayerKind::Wall,
        rect: *area,
        color: wall_c,
    }];
    let fh = area.height / floors as f64;
    for f in 0..floors {
        let fy = area.y + f as f64 * fh;
        out.push(FacadeLayer {
            kind: FacadeLayerKind::Trim,
            rect: Rect {
                x: quantize(area.x),
                y: quantize(fy + fh * 0.92),
                width: quantize(area.width),
                height: quantize(fh * 0.08),
            },
            color: trim_c,
        });
    }
    let cw = area.width / windows_per_floor as f64;
    for f in 0..floors {
        for w in 0..windows_per_floor {
            out.push(FacadeLayer {
                kind: FacadeLayerKind::Window,
                rect: Rect {
                    x: quantize(area.x + w as f64 * cw + cw * 0.25),
                    y: quantize(area.y + f as f64 * fh + fh * 0.2),
                    width: quantize(cw * 0.5),
                    height: quantize(fh * 0.5),
                },
                color: glass,
            });
        }
    }
    for s in stains(seed, area, age, 12)? {
        let c = Color {
            r: 30,
            g: 28,
            b: 24,
            a: (s.opacity * 255.0).round() as u8,
        };
        out.push(FacadeLayer {
            kind: FacadeLayerKind::Stain,
            rect: s.rect,
            color: c,
        });
    }
    Ok(out)
}
