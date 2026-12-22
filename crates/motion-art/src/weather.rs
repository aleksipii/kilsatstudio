//! Procedural weather as pure functions of time: clouds, rain, snow, fog, wind.
//!
//! There is no simulation state. Every element is derived from
//! `hash(seed, index)` plus a velocity times `t`, wrapped to the frame, so
//! evaluating time `t` directly gives bit-identical results to stepping there
//! frame by frame (seek equals sequential playback). No clock, no globals.
//!
//! Limits (errors, never silent clipping): [`MAX_PARTICLES`] precipitation
//! particles, [`MAX_CLOUD_LAYERS`] layers, [`MAX_CLOUDS_PER_LAYER`] clouds per
//! layer, frame sides up to [`MAX_FRAME_SIDE`]. Output geometry is quantised to
//! 1/64 ([`GEOMETRY_STEP`]) like the world model.
//!
//! Fog: [`fog`] yields a [`Fog`] with the same shape as the renderer's
//! `Atmosphere` (colour + 0..=1 strength). motion-art cannot depend on
//! motion-render, so the consumer converts it (`Atmosphere { color, strength }`).
use crate::astronomy::{quantize, sky_gradient};
use crate::Color;

pub const GEOMETRY_STEP: f64 = 1.0 / 64.0;
pub const MAX_PARTICLES: usize = 50_000;
pub const MAX_CLOUD_LAYERS: usize = 8;
pub const MAX_CLOUDS_PER_LAYER: usize = 64;
pub const MAX_FRAME_SIDE: f64 = 16_384.0;

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum WeatherError {
    #[error("Weather: {0} must be finite")]
    NotFinite(&'static str),
    #[error("Weather: {0} out of range")]
    OutOfRange(&'static str),
    #[error("Weather: {what} {requested} exceeds limit {limit}")]
    LimitExceeded {
        what: &'static str,
        requested: usize,
        limit: usize,
    },
}

/// Wind: speed in px/s, direction in degrees (0 = +x/right, 90 = +y/down),
/// gustiness 0..=1 (only affects [`Wind::force_at`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wind {
    pub speed: f64,
    pub direction_deg: f64,
    pub gustiness: f64,
}
impl Wind {
    pub const CALM: Wind = Wind {
        speed: 0.0,
        direction_deg: 0.0,
        gustiness: 0.0,
    };
    fn validate(&self) -> Result<(), WeatherError> {
        if !(self.speed.is_finite() && self.direction_deg.is_finite() && self.gustiness.is_finite())
        {
            return Err(WeatherError::NotFinite("wind"));
        }
        if self.speed.abs() > 10_000.0 || !(0.0..=1.0).contains(&self.gustiness) {
            return Err(WeatherError::OutOfRange("wind"));
        }
        Ok(())
    }
    /// Mean velocity vector (px/s); drives clouds and particles.
    pub fn mean_velocity(&self) -> (f64, f64) {
        let r = self.direction_deg.to_radians();
        (self.speed * r.cos(), self.speed * r.sin())
    }
    /// Gusting velocity at `t` seconds for spring chains. Deterministic sum of
    /// incommensurate sines; mean over time equals [`Wind::mean_velocity`].
    pub fn force_at(&self, t: f64) -> Result<(f64, f64), WeatherError> {
        self.validate()?;
        check_time(t)?;
        let g = 1.0
            + self.gustiness
                * (0.6 * (t * 1.3).sin()
                    + 0.3 * (t * 2.9 + 1.0).sin()
                    + 0.1 * (t * 5.3 + 2.0).sin());
        let (vx, vy) = self.mean_velocity();
        Ok((
            quantize(vx * g, GEOMETRY_STEP),
            quantize(vy * g, GEOMETRY_STEP),
        ))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Precipitation {
    None,
    Rain,
    Snow,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WeatherParams {
    pub seed: u64,
    pub width: f64,
    pub height: f64,
    pub wind: Wind,
    /// 0..=1 sky coverage; scales cloud count and opacity.
    pub cloud_cover: f64,
    pub cloud_layers: usize,
    pub precipitation: Precipitation,
    /// 0..=1; fraction of `max_particles` that is active.
    pub intensity: f64,
    pub max_particles: usize,
    /// 0..=1 fog density.
    pub fog_density: f64,
}
impl WeatherParams {
    pub fn validate(&self) -> Result<(), WeatherError> {
        for (n, v) in [
            ("width", self.width),
            ("height", self.height),
            ("cloud_cover", self.cloud_cover),
            ("intensity", self.intensity),
            ("fog_density", self.fog_density),
        ] {
            if !v.is_finite() {
                return Err(WeatherError::NotFinite(n));
            }
        }
        if !(1.0..=MAX_FRAME_SIDE).contains(&self.width)
            || !(1.0..=MAX_FRAME_SIDE).contains(&self.height)
        {
            return Err(WeatherError::OutOfRange("frame size"));
        }
        for (n, v) in [
            ("cloud_cover", self.cloud_cover),
            ("intensity", self.intensity),
            ("fog_density", self.fog_density),
        ] {
            if !(0.0..=1.0).contains(&v) {
                return Err(WeatherError::OutOfRange(n));
            }
        }
        if self.cloud_layers > MAX_CLOUD_LAYERS {
            return Err(WeatherError::LimitExceeded {
                what: "cloud layers",
                requested: self.cloud_layers,
                limit: MAX_CLOUD_LAYERS,
            });
        }
        if self.max_particles > MAX_PARTICLES {
            return Err(WeatherError::LimitExceeded {
                what: "particles",
                requested: self.max_particles,
                limit: MAX_PARTICLES,
            });
        }
        self.wind.validate()
    }
}

fn check_time(t: f64) -> Result<(), WeatherError> {
    if !t.is_finite() {
        return Err(WeatherError::NotFinite("time"));
    }
    if t.abs() > 1.0e6 {
        return Err(WeatherError::OutOfRange("time"));
    }
    Ok(())
}

/// SplitMix64 finaliser; stable across platforms.
fn mix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}
/// Uniform in [0,1) from (seed, stream, index, channel).
fn unit(seed: u64, stream: u64, index: u64, channel: u64) -> f64 {
    let h = mix(mix(mix(seed ^ stream.wrapping_mul(0xD6E8_FEB8_6659_FD93)) ^ index) ^ channel);
    (h >> 11) as f64 / (1u64 << 53) as f64
}
fn wrap(v: f64, extent: f64) -> f64 {
    v.rem_euclid(extent)
}
fn q(v: f64) -> f64 {
    quantize(v, GEOMETRY_STEP)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cloud {
    pub layer: usize,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub opacity: f64,
}

/// Clouds at time `t`: layers drift with wind, far layers (low index) slower.
/// A cloud wraps with a margin of its own width so it enters/leaves smoothly.
pub fn clouds(p: &WeatherParams, t: f64) -> Result<Vec<Cloud>, WeatherError> {
    p.validate()?;
    check_time(t)?;
    let (vx, vy) = p.wind.mean_velocity();
    let per_layer =
        ((p.cloud_cover * MAX_CLOUDS_PER_LAYER as f64).round() as usize).min(MAX_CLOUDS_PER_LAYER);
    let mut out = Vec::with_capacity(per_layer * p.cloud_layers);
    for layer in 0..p.cloud_layers {
        let depth = (layer + 1) as f64 / p.cloud_layers as f64; // 0..1, 1 = near
        let drift = 0.2 + 0.8 * depth;
        let span_x = p.width * 1.5;
        for i in 0..per_layer {
            let idx = (layer * MAX_CLOUDS_PER_LAYER + i) as u64;
            let w = p.width * (0.15 + 0.25 * unit(p.seed, 1, idx, 0)) * (0.6 + 0.8 * depth);
            let h = w * (0.25 + 0.2 * unit(p.seed, 1, idx, 1));
            let x0 = unit(p.seed, 1, idx, 2) * span_x;
            let y0 = unit(p.seed, 1, idx, 3) * p.height * 0.5;
            let x = wrap(x0 + vx * drift * t, span_x) - p.width * 0.25;
            let y = y0 + vy * drift * t * 0.1;
            out.push(Cloud {
                layer,
                x: q(x),
                y: q(y),
                width: q(w),
                height: q(h),
                opacity: q((0.3 + 0.7 * unit(p.seed, 1, idx, 4)) * p.cloud_cover),
            });
        }
    }
    Ok(out)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Particle {
    pub x: f64,
    pub y: f64,
    /// Streak vector end offset (rain) or radius in x (snow, y = 0).
    pub dx: f64,
    pub dy: f64,
    pub alpha: f64,
}

/// Number of active particles for the parameters.
pub fn particle_count(p: &WeatherParams) -> usize {
    match p.precipitation {
        Precipitation::None => 0,
        _ => (p.intensity * p.max_particles as f64).round() as usize,
    }
}

/// Rain or snow at time `t`: `pos = hash(seed, i) + velocity * t` wrapped to
/// the frame. Rain falls fast with a streak along its velocity; snow falls
/// slowly with a deterministic sway. Sorted by index; no state.
pub fn precipitation(p: &WeatherParams, t: f64) -> Result<Vec<Particle>, WeatherError> {
    p.validate()?;
    check_time(t)?;
    let n = particle_count(p);
    let (wx, _) = p.wind.mean_velocity();
    let mut out = Vec::with_capacity(n);
    let rain = p.precipitation == Precipitation::Rain;
    for i in 0..n as u64 {
        let depth = 0.4 + 0.6 * unit(p.seed, 2, i, 0);
        let x0 = unit(p.seed, 2, i, 1) * p.width;
        let y0 = unit(p.seed, 2, i, 2) * p.height;
        if rain {
            let vy = 700.0 * depth + 300.0;
            let vx = wx * depth;
            let x = wrap(x0 + vx * t, p.width);
            let y = wrap(y0 + vy * t, p.height);
            let k = 0.02;
            out.push(Particle {
                x: q(x),
                y: q(y),
                dx: q(vx * k),
                dy: q(vy * k),
                alpha: q(0.25 + 0.5 * depth),
            });
        } else {
            let vy = 40.0 + 60.0 * depth;
            let phase = unit(p.seed, 2, i, 3) * std::f64::consts::TAU;
            let sway = 12.0 * depth * (t * (0.6 + unit(p.seed, 2, i, 4)) + phase).sin();
            let x = wrap(x0 + wx * depth * t + sway, p.width);
            let y = wrap(y0 + vy * t, p.height);
            out.push(Particle {
                x: q(x),
                y: q(y),
                dx: q(1.0 + 2.5 * depth),
                dy: 0.0,
                alpha: q(0.5 + 0.5 * depth),
            });
        }
    }
    Ok(out)
}

/// Fog layer description (same shape as the renderer's `Atmosphere`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fog {
    pub color: Color,
    pub strength: f64,
}

/// Fog tinted by the horizon colour of the sky at `sun_altitude_deg`, so it
/// darkens at dusk. Strength is the density scaled by cloud cover (overcast
/// air is slightly hazier), capped at 1 and quantised.
pub fn fog(p: &WeatherParams, sun_altitude_deg: f64) -> Result<Option<Fog>, WeatherError> {
    p.validate()?;
    if !sun_altitude_deg.is_finite() {
        return Err(WeatherError::NotFinite("sun altitude"));
    }
    if p.fog_density == 0.0 {
        return Ok(None);
    }
    let (r, g, b) = sky_gradient(sun_altitude_deg).horizon;
    let strength = q((p.fog_density * (0.9 + 0.1 * p.cloud_cover)).min(1.0));
    Ok(Some(Fog {
        color: Color { r, g, b, a: 255 },
        strength,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params(prec: Precipitation) -> WeatherParams {
        WeatherParams {
            seed: 42,
            width: 1920.0,
            height: 1080.0,
            wind: Wind {
                speed: 120.0,
                direction_deg: 20.0,
                gustiness: 0.5,
            },
            cloud_cover: 0.5,
            cloud_layers: 3,
            precipitation: prec,
            intensity: 0.5,
            max_particles: 20_000,
            fog_density: 0.4,
        }
    }

    #[test]
    fn deterministic_and_seed_sensitive() {
        let p = params(Precipitation::Rain);
        assert_eq!(
            precipitation(&p, 3.3).unwrap(),
            precipitation(&p, 3.3).unwrap()
        );
        assert_eq!(clouds(&p, 3.3).unwrap(), clouds(&p, 3.3).unwrap());
        let mut r = p;
        r.seed = 43;
        assert_ne!(
            precipitation(&p, 0.0).unwrap(),
            precipitation(&r, 0.0).unwrap()
        );
    }

    #[test]
    fn seek_equals_sequential_playback() {
        for prec in [Precipitation::Rain, Precipitation::Snow] {
            let p = params(prec);
            let mut last = None;
            for frame in 0..=120u32 {
                let t = frame as f64 / 24.0;
                last = Some((clouds(&p, t).unwrap(), precipitation(&p, t).unwrap()));
            }
            let seek = (
                clouds(&p, 120.0 / 24.0).unwrap(),
                precipitation(&p, 120.0 / 24.0).unwrap(),
            );
            assert_eq!(last.unwrap(), seek);
        }
    }

    #[test]
    fn particles_stay_in_frame_and_on_grid() {
        for prec in [Precipitation::Rain, Precipitation::Snow] {
            let p = params(prec);
            for t in [0.0, 0.7, 55.5, -3.2] {
                let v = precipitation(&p, t).unwrap();
                assert_eq!(v.len(), 10_000);
                for pt in v {
                    assert!((0.0..=p.width).contains(&pt.x) && (0.0..=p.height).contains(&pt.y));
                    assert_eq!(pt.x, q(pt.x));
                }
            }
        }
    }

    #[test]
    fn counts_and_none() {
        let mut p = params(Precipitation::None);
        assert!(precipitation(&p, 1.0).unwrap().is_empty());
        p.precipitation = Precipitation::Snow;
        p.intensity = 0.0;
        assert!(precipitation(&p, 1.0).unwrap().is_empty());
        p.cloud_cover = 0.0;
        assert!(clouds(&p, 1.0).unwrap().is_empty());
        p.cloud_cover = 1.0;
        assert_eq!(clouds(&p, 1.0).unwrap().len(), 3 * MAX_CLOUDS_PER_LAYER);
    }

    #[test]
    fn limits_and_invalid_inputs_error() {
        let mut p = params(Precipitation::Rain);
        p.max_particles = MAX_PARTICLES + 1;
        assert!(matches!(
            precipitation(&p, 0.0),
            Err(WeatherError::LimitExceeded { .. })
        ));
        let mut p = params(Precipitation::Rain);
        p.cloud_layers = MAX_CLOUD_LAYERS + 1;
        assert!(clouds(&p, 0.0).is_err());
        let mut p = params(Precipitation::Rain);
        p.intensity = 1.5;
        assert!(p.validate().is_err());
        p.intensity = f64::NAN;
        assert!(p.validate().is_err());
        let p = params(Precipitation::Rain);
        assert!(clouds(&p, f64::INFINITY).is_err());
        assert!(precipitation(&p, f64::NAN).is_err());
        assert!(fog(&p, f64::NAN).is_err());
        let mut p = params(Precipitation::Rain);
        p.width = 0.0;
        assert!(p.validate().is_err());
        p = params(Precipitation::Rain);
        p.wind.gustiness = 2.0;
        assert!(p.wind.force_at(0.0).is_err());
    }

    #[test]
    fn clouds_drift_with_wind() {
        let mut p = params(Precipitation::None);
        p.wind = Wind {
            speed: 100.0,
            direction_deg: 0.0,
            gustiness: 0.0,
        };
        let a = clouds(&p, 0.0).unwrap();
        let b = clouds(&p, 1.0).unwrap();
        // Near-layer cloud (drift 1.0) moves 100px unless it wrapped.
        let near = a
            .iter()
            .zip(&b)
            .find(|(c, d)| c.layer == 2 && d.x > c.x)
            .unwrap();
        assert!((near.1.x - near.0.x - 100.0).abs() < 0.02);
        p.wind = Wind::CALM;
        assert_eq!(clouds(&p, 0.0).unwrap(), clouds(&p, 50.0).unwrap());
    }

    #[test]
    fn wind_force_is_deterministic_and_calm_is_zero() {
        let p = params(Precipitation::None);
        assert_eq!(p.wind.force_at(2.0).unwrap(), p.wind.force_at(2.0).unwrap());
        assert_eq!(Wind::CALM.force_at(2.0).unwrap(), (0.0, 0.0));
    }

    #[test]
    fn fog_follows_sun_and_density() {
        let mut p = params(Precipitation::None);
        let day = fog(&p, 45.0).unwrap().unwrap();
        let night = fog(&p, -30.0).unwrap().unwrap();
        assert_ne!(day.color, night.color);
        assert!(day.strength > 0.0 && day.strength <= 1.0);
        p.fog_density = 0.0;
        assert_eq!(fog(&p, 45.0).unwrap(), None);
    }

    /// Prints timings (run with `--nocapture`); asserts only a very loose
    /// ceiling so noisy CI machines do not flake.
    #[test]
    fn full_hd_performance_measurement() {
        let mut p = params(Precipitation::Rain);
        p.intensity = 1.0;
        p.max_particles = MAX_PARTICLES;
        p.cloud_cover = 1.0;
        p.cloud_layers = MAX_CLOUD_LAYERS;
        let frames = 20;
        let start = std::time::Instant::now();
        let mut total = 0usize;
        for f in 0..frames {
            let t = f as f64 / 30.0;
            total += precipitation(&p, t).unwrap().len() + clouds(&p, t).unwrap().len();
        }
        let per_frame = start.elapsed() / frames;
        println!(
            "weather 1920x1080: {} elements/frame, {:?}/frame (debug={})",
            total / frames as usize,
            per_frame,
            cfg!(debug_assertions)
        );
        assert!(per_frame.as_millis() < 2_000);
    }
}
