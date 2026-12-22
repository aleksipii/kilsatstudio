//! Astronomy and light for scenes: pure functions of a UTC instant and a
//! geographic position. There is no clock, no global state and no randomness;
//! the same inputs give bit-identical outputs, so seeking to a frame and
//! playing up to it agree.
//!
//! # Approximations (all documented, none hidden)
//! * Sun: Meeus, *Astronomical Algorithms* ch. 25 low-accuracy series
//!   (about 0.01 degree). Apparent longitude with nutation/aberration terms.
//! * Equation of time: Meeus ch. 28 relation `E = L0 - 0.0057183 - RA + dpsi cos(eps)`.
//! * Time scale: UT is used as if it were TT. The difference (about 69 s in
//!   2024) moves the Sun by ~0.003 degree and the Moon by ~0.04 degree.
//! * Moon: Astronomical Almanac low-precision series (six longitude terms,
//!   four latitude terms, four parallax terms), about 0.3 degree. Geocentric:
//!   no topocentric parallax (up to ~1 degree for the Moon) is applied.
//! * Moon phase: elongation of the ecliptic longitudes; illuminated fraction
//!   `(1 - cos elongation) / 2` ignores the Moon's ecliptic latitude and the
//!   phase angle's distance term (error well under 1 percent).
//! * No atmospheric refraction in `altitude`; sunrise/sunset use the standard
//!   -0.833 degree threshold (refraction 34' + solar semi-diameter 16').
//! * Valid for years 1583..=3000; accuracy is stated for roughly 1900..2100.
//! * Colour temperature, sky gradient and light strengths are stylised
//!   artistic tables (linear in sun altitude), not radiometric results.
use crate::{Color, Document, Error, Light, LightSource};
use serde::{Deserialize, Serialize};

/// Sun altitude (degrees) at which the upper limb touches the horizon.
pub const SUNRISE_ALTITUDE_DEG: f64 = -0.833;
const RAD: f64 = std::f64::consts::PI / 180.0;
const LIGHT_PREFIX: &str = "astro/";

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum AstronomyError {
    #[error("astronomy: {0}")]
    Invalid(String),
}
fn bad<T>(message: impl Into<String>) -> Result<T, AstronomyError> {
    Err(AstronomyError::Invalid(message.into()))
}

/// Geographic position: degrees, north and east positive.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct GeoPosition {
    pub latitude_deg: f64,
    pub longitude_deg: f64,
}
impl GeoPosition {
    pub fn new(latitude_deg: f64, longitude_deg: f64) -> Result<Self, AstronomyError> {
        if !latitude_deg.is_finite() || !(-90.0..=90.0).contains(&latitude_deg) {
            return bad("latitude must be finite and within -90..=90");
        }
        if !longitude_deg.is_finite() || !(-180.0..=180.0).contains(&longitude_deg) {
            return bad("longitude must be finite and within -180..=180");
        }
        Ok(Self {
            latitude_deg,
            longitude_deg,
        })
    }
}

/// A UTC instant as calendar fields; `hours` is the fractional hour 0..24.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct UtcInstant {
    pub year: i32,
    pub month: u8,
    pub day: u8,
    pub hours: f64,
}
fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        _ => 28,
    }
}
impl UtcInstant {
    pub fn new(year: i32, month: u8, day: u8, hours: f64) -> Result<Self, AstronomyError> {
        if !(1583..=3000).contains(&year) {
            return bad("year must be within 1583..=3000");
        }
        if !(1..=12).contains(&month) {
            return bad("month must be 1..=12");
        }
        if day < 1 || day > days_in_month(year, month) {
            return bad("day is outside the month");
        }
        if !hours.is_finite() || !(0.0..24.0).contains(&hours) {
            return bad("hours must be finite and within 0..24");
        }
        Ok(Self {
            year,
            month,
            day,
            hours,
        })
    }
    /// Julian Day (Meeus ch. 7, Gregorian calendar).
    pub fn julian_day(&self) -> f64 {
        let (mut y, mut m) = (self.year as f64, self.month as f64);
        if m <= 2.0 {
            y -= 1.0;
            m += 12.0;
        }
        let a = (y / 100.0).floor();
        let b = 2.0 - a + (a / 4.0).floor();
        (365.25 * (y + 4716.0)).floor() + (30.6001 * (m + 1.0)).floor() + self.day as f64 + b
            - 1524.5
            + self.hours / 24.0
    }
    /// Same date at 0h UTC shifted by `hours` (may leave the 0..24 range, so
    /// this returns a Julian Day, not an instant).
    fn jd_at(&self, hours: f64) -> f64 {
        Self {
            hours: 0.0,
            ..*self
        }
        .julian_day()
            + hours / 24.0
    }
}

fn norm360(x: f64) -> f64 {
    x.rem_euclid(360.0)
}
fn norm180(x: f64) -> f64 {
    let r = norm360(x);
    if r > 180.0 {
        r - 360.0
    } else {
        r
    }
}
/// Round to a multiple of `step` (quantisation before values reach geometry).
pub fn quantize(value: f64, step: f64) -> f64 {
    (value / step).round() * step
}

/// Sun position on the ecliptic and equator.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SunEphemeris {
    /// Apparent ecliptic longitude, degrees 0..360.
    pub longitude_deg: f64,
    pub right_ascension_deg: f64,
    pub declination_deg: f64,
    /// Equation of time in minutes (apparent minus mean solar time).
    pub equation_of_time_min: f64,
}

fn centuries(jd: f64) -> f64 {
    (jd - 2_451_545.0) / 36_525.0
}

/// Sun ephemeris for a Julian Day (see module notes for accuracy).
pub fn sun_ephemeris_jd(jd: f64) -> SunEphemeris {
    let t = centuries(jd);
    let l0 = norm360(280.46646 + 36000.76983 * t + 0.0003032 * t * t);
    let m = norm360(357.52911 + 35999.05029 * t - 0.0001537 * t * t) * RAD;
    let c = (1.914602 - 0.004817 * t - 0.000014 * t * t) * m.sin()
        + (0.019993 - 0.000101 * t) * (2.0 * m).sin()
        + 0.000289 * (3.0 * m).sin();
    let true_long = l0 + c;
    let omega = (125.04 - 1934.136 * t) * RAD;
    let lambda = norm360(true_long - 0.00569 - 0.00478 * omega.sin());
    let eps = (23.439291 - 0.0130042 * t + 0.00256 * omega.cos()) * RAD;
    let lam = lambda * RAD;
    let ra = norm360((eps.cos() * lam.sin()).atan2(lam.cos()) / RAD);
    let dec = (eps.sin() * lam.sin()).asin() / RAD;
    let dpsi = -0.00478 * omega.sin();
    let eot_deg = norm180(l0 - 0.0057183 - ra + dpsi * eps.cos());
    SunEphemeris {
        longitude_deg: lambda,
        right_ascension_deg: ra,
        declination_deg: dec,
        equation_of_time_min: eot_deg * 4.0,
    }
}
pub fn sun_ephemeris(at: &UtcInstant) -> SunEphemeris {
    sun_ephemeris_jd(at.julian_day())
}

fn gmst_deg(jd: f64) -> f64 {
    let t = centuries(jd);
    norm360(280.46061837 + 360.98564736629 * (jd - 2_451_545.0) + 0.000387933 * t * t)
}

/// Horizontal coordinates: altitude above the horizon and azimuth measured
/// from north through east (both degrees), plus the local hour angle
/// (negative before the body crosses the meridian).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Horizontal {
    pub altitude_deg: f64,
    pub azimuth_deg: f64,
    pub hour_angle_deg: f64,
}

fn horizontal(jd: f64, pos: GeoPosition, ra_deg: f64, dec_deg: f64) -> Horizontal {
    let h = norm180(gmst_deg(jd) + pos.longitude_deg - ra_deg);
    let (lat, dec, hr) = (pos.latitude_deg * RAD, dec_deg * RAD, h * RAD);
    let sin_alt = lat.sin() * dec.sin() + lat.cos() * dec.cos() * hr.cos();
    let alt = sin_alt.clamp(-1.0, 1.0).asin() / RAD;
    // Azimuth from south, westward positive; +180 gives north-based.
    let az_south = hr.sin().atan2(hr.cos() * lat.sin() - dec.tan() * lat.cos());
    Horizontal {
        altitude_deg: alt,
        azimuth_deg: norm360(az_south / RAD + 180.0),
        hour_angle_deg: h,
    }
}

/// Sun altitude, azimuth and hour angle at an instant and place.
pub fn sun_horizontal(at: &UtcInstant, pos: GeoPosition) -> Horizontal {
    let jd = at.julian_day();
    let e = sun_ephemeris_jd(jd);
    horizontal(jd, pos, e.right_ascension_deg, e.declination_deg)
}

/// Sunrise, sunset and solar noon for one local solar day.
///
/// Times are hours since 0h UTC of the given calendar date and may fall
/// outside 0..24 (the "date" is the local solar date: the day whose solar
/// noon is at about `12 - longitude / 15` UTC). Polar night and midnight sun
/// are ordinary variants, not errors.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SunEvents {
    Normal {
        rise_hours_utc: f64,
        transit_hours_utc: f64,
        set_hours_utc: f64,
    },
    /// The Sun stays below the -0.833 degree threshold all day.
    PolarNight { transit_hours_utc: f64 },
    /// The Sun stays above the threshold all day.
    MidnightSun { transit_hours_utc: f64 },
}

/// Sunrise and sunset by iteration on the declination and equation of time
/// at the event itself. `date.hours` is ignored.
pub fn sun_events(date: &UtcInstant, pos: GeoPosition) -> SunEvents {
    let lon = pos.longitude_deg;
    let mut transit = 12.0 - lon / 15.0;
    for _ in 0..3 {
        let e = sun_ephemeris_jd(date.jd_at(transit));
        transit = 12.0 - lon / 15.0 - e.equation_of_time_min / 60.0;
    }
    let lat = pos.latitude_deg * RAD;
    let threshold = |hours: f64| -> Result<f64, bool> {
        let dec = sun_ephemeris_jd(date.jd_at(hours)).declination_deg * RAD;
        let num = (SUNRISE_ALTITUDE_DEG * RAD).sin() - lat.sin() * dec.sin();
        let den = lat.cos() * dec.cos();
        if den.abs() < 1e-12 {
            // Exactly at a pole: altitude is constant (= declination sign).
            return Err(num < 0.0);
        }
        let c = num / den;
        if c > 1.0 {
            Err(false)
        } else if c < -1.0 {
            Err(true)
        } else {
            Ok(c.acos() / RAD / 15.0)
        }
    };
    match threshold(transit) {
        Err(true) => SunEvents::MidnightSun {
            transit_hours_utc: transit,
        },
        Err(false) => SunEvents::PolarNight {
            transit_hours_utc: transit,
        },
        Ok(mut half) => {
            let (mut rise, mut set) = (transit - half, transit + half);
            for _ in 0..3 {
                let hr = threshold(rise).unwrap_or(half);
                let hs = threshold(set).unwrap_or(half);
                let er = sun_ephemeris_jd(date.jd_at(rise)).equation_of_time_min;
                let es = sun_ephemeris_jd(date.jd_at(set)).equation_of_time_min;
                rise = 12.0 - lon / 15.0 - er / 60.0 - hr;
                set = 12.0 - lon / 15.0 - es / 60.0 + hs;
                half = (set - rise) / 2.0;
            }
            SunEvents::Normal {
                rise_hours_utc: rise,
                transit_hours_utc: transit,
                set_hours_utc: set,
            }
        }
    }
}

/// Moon geocentric position (low precision, about 0.3 degree).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MoonEphemeris {
    pub longitude_deg: f64,
    pub latitude_deg: f64,
    pub right_ascension_deg: f64,
    pub declination_deg: f64,
    pub distance_km: f64,
}
pub fn moon_ephemeris_jd(jd: f64) -> MoonEphemeris {
    let t = centuries(jd);
    let s = |a: f64, b: f64| ((a + b * t) * RAD).sin();
    let c = |a: f64, b: f64| ((a + b * t) * RAD).cos();
    let lon = norm360(
        218.32 + 481_267.881 * t + 6.29 * s(135.0, 477_198.87) - 1.27 * s(259.3, -413_335.36)
            + 0.66 * s(235.7, 890_534.22)
            + 0.21 * s(269.9, 954_397.74)
            - 0.19 * s(357.5, 35_999.05)
            - 0.11 * s(186.5, 966_404.03),
    );
    let lat = 5.13 * s(93.3, 483_202.02) + 0.28 * s(228.2, 960_400.89)
        - 0.28 * s(318.3, 6_003.15)
        - 0.17 * s(217.6, -407_332.21);
    let parallax = 0.9508
        + 0.0518 * c(135.0, 477_198.87)
        + 0.0095 * c(259.3, -413_335.36)
        + 0.0078 * c(235.7, 890_534.22)
        + 0.0028 * c(269.9, 954_397.74);
    let distance_km = 6378.14 / (parallax * RAD).sin();
    let eps = (23.439291 - 0.0130042 * t) * RAD;
    let (lr, br) = (lon * RAD, lat * RAD);
    let l = br.cos() * lr.cos();
    let m = eps.cos() * br.cos() * lr.sin() - eps.sin() * br.sin();
    let n = eps.sin() * br.cos() * lr.sin() + eps.cos() * br.sin();
    MoonEphemeris {
        longitude_deg: lon,
        latitude_deg: lat,
        right_ascension_deg: norm360(m.atan2(l) / RAD),
        declination_deg: n.clamp(-1.0, 1.0).asin() / RAD,
        distance_km,
    }
}
pub fn moon_ephemeris(at: &UtcInstant) -> MoonEphemeris {
    moon_ephemeris_jd(at.julian_day())
}
/// Moon altitude/azimuth (geocentric, no parallax, no refraction).
pub fn moon_horizontal(at: &UtcInstant, pos: GeoPosition) -> Horizontal {
    let jd = at.julian_day();
    let e = moon_ephemeris_jd(jd);
    horizontal(jd, pos, e.right_ascension_deg, e.declination_deg)
}

/// The eight conventional phase names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MoonPhaseName {
    New,
    WaxingCrescent,
    FirstQuarter,
    WaxingGibbous,
    Full,
    WaningGibbous,
    LastQuarter,
    WaningCrescent,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MoonPhase {
    /// Moon minus Sun ecliptic longitude, 0..360 (0 new, 180 full).
    pub elongation_deg: f64,
    /// Illuminated fraction of the disc, 0..=1.
    pub illuminated_fraction: f64,
    pub name: MoonPhaseName,
}
pub fn moon_phase_jd(jd: f64) -> MoonPhase {
    let elong = norm360(moon_ephemeris_jd(jd).longitude_deg - sun_ephemeris_jd(jd).longitude_deg);
    let name = match ((elong + 22.5) / 45.0).floor() as u32 % 8 {
        0 => MoonPhaseName::New,
        1 => MoonPhaseName::WaxingCrescent,
        2 => MoonPhaseName::FirstQuarter,
        3 => MoonPhaseName::WaxingGibbous,
        4 => MoonPhaseName::Full,
        5 => MoonPhaseName::WaningGibbous,
        6 => MoonPhaseName::LastQuarter,
        _ => MoonPhaseName::WaningCrescent,
    };
    MoonPhase {
        elongation_deg: elong,
        illuminated_fraction: (1.0 - (elong * RAD).cos()) / 2.0,
        name,
    }
}
pub fn moon_phase(at: &UtcInstant) -> MoonPhase {
    moon_phase_jd(at.julian_day())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Season {
    Spring,
    Summer,
    Autumn,
    Winter,
}
/// Astronomical season from the Sun's apparent longitude (equinoxes and
/// solstices at 0/90/180/270 degrees), flipped for the southern hemisphere.
pub fn season_from_longitude(sun_longitude_deg: f64, latitude_deg: f64) -> Season {
    let north = match (norm360(sun_longitude_deg) / 90.0).floor() as u32 % 4 {
        0 => Season::Spring,
        1 => Season::Summer,
        2 => Season::Autumn,
        _ => Season::Winter,
    };
    if latitude_deg >= 0.0 {
        return north;
    }
    match north {
        Season::Spring => Season::Autumn,
        Season::Summer => Season::Winter,
        Season::Autumn => Season::Spring,
        Season::Winter => Season::Summer,
    }
}
pub fn season(at: &UtcInstant, latitude_deg: f64) -> Season {
    season_from_longitude(sun_ephemeris(at).longitude_deg, latitude_deg)
}

/// Stylised correlated colour temperature (kelvin) of the key light against
/// sun altitude: a warm low sun, ~5800 K high sun, cool twilight skylight
/// below the horizon. Linear between the table rows, clamped at the ends.
pub const CCT_TABLE: [(f64, f64); 8] = [
    (-18.0, 12000.0),
    (-12.0, 10500.0),
    (-6.0, 8000.0),
    (-0.833, 2000.0),
    (5.0, 3200.0),
    (15.0, 4600.0),
    (30.0, 5400.0),
    (60.0, 5800.0),
];
fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}
fn table_lookup(table: &[(f64, f64)], x: f64) -> f64 {
    if x <= table[0].0 {
        return table[0].1;
    }
    for w in table.windows(2) {
        if x <= w[1].0 {
            return lerp(w[0].1, w[1].1, (x - w[0].0) / (w[1].0 - w[0].0));
        }
    }
    table[table.len() - 1].1
}
pub fn cct_for_altitude(altitude_deg: f64) -> f64 {
    table_lookup(&CCT_TABLE, altitude_deg)
}
/// Black-body colour approximation (Tanner Helland's fit, 1000..40000 K).
pub fn cct_to_rgb(kelvin: f64) -> (u8, u8, u8) {
    let t = kelvin.clamp(1000.0, 40000.0) / 100.0;
    let r = if t <= 66.0 {
        255.0
    } else {
        329.698_727_446 * (t - 60.0).powf(-0.133_204_759_2)
    };
    let g = if t <= 66.0 {
        99.470_802_586_1 * t.ln() - 161.119_568_166_1
    } else {
        288.122_169_528_3 * (t - 60.0).powf(-0.075_514_849_2)
    };
    let b = if t >= 66.0 {
        255.0
    } else if t <= 19.0 {
        0.0
    } else {
        138.517_731_223_1 * (t - 10.0).ln() - 305.044_792_730_7
    };
    let q = |v: f64| v.clamp(0.0, 255.0).round() as u8;
    (q(r), q(g), q(b))
}

/// Three-point sky gradient: zenith, middle and horizon colours.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SkyGradient {
    pub zenith: (u8, u8, u8),
    pub middle: (u8, u8, u8),
    pub horizon: (u8, u8, u8),
}
/// Stylised stops by sun altitude: night, deep twilight, civil twilight,
/// sunrise, low sun, high sun.
const SKY_STOPS: [(f64, SkyGradient); 6] = [
    (
        -18.0,
        SkyGradient {
            zenith: (6, 10, 28),
            middle: (10, 16, 40),
            horizon: (18, 26, 56),
        },
    ),
    (
        -6.0,
        SkyGradient {
            zenith: (28, 40, 92),
            middle: (82, 84, 128),
            horizon: (190, 120, 120),
        },
    ),
    (
        0.0,
        SkyGradient {
            zenith: (62, 96, 170),
            middle: (150, 150, 180),
            horizon: (250, 170, 110),
        },
    ),
    (
        10.0,
        SkyGradient {
            zenith: (66, 120, 196),
            middle: (140, 178, 224),
            horizon: (238, 214, 180),
        },
    ),
    (
        30.0,
        SkyGradient {
            zenith: (44, 112, 206),
            middle: (110, 172, 232),
            horizon: (200, 224, 244),
        },
    ),
    (
        60.0,
        SkyGradient {
            zenith: (30, 100, 210),
            middle: (96, 166, 236),
            horizon: (186, 220, 246),
        },
    ),
];
pub fn sky_gradient(altitude_deg: f64) -> SkyGradient {
    let x = if altitude_deg.is_finite() {
        altitude_deg
    } else {
        -18.0
    };
    let stops = &SKY_STOPS;
    let pick = |f: fn(&SkyGradient) -> (u8, u8, u8)| -> (u8, u8, u8) {
        let ch = |i: usize| {
            let tab: Vec<(f64, f64)> = stops
                .iter()
                .map(|(a, g)| {
                    let c = f(g);
                    (*a, [c.0, c.1, c.2][i] as f64)
                })
                .collect();
            table_lookup(&tab, x).round() as u8
        };
        (ch(0), ch(1), ch(2))
    };
    SkyGradient {
        zenith: pick(|g| g.zenith),
        middle: pick(|g| g.middle),
        horizon: pick(|g| g.horizon),
    }
}

/// Analytical cast shadow of a vertical object: `height / tan(altitude)`.
/// `None` when the Sun is at or below the horizon (no shadow to cast).
/// The caller clamps near-horizon lengths; this function does not.
pub fn shadow_length(height: f64, sun_altitude_deg: f64) -> Option<f64> {
    if !height.is_finite() || height < 0.0 || !sun_altitude_deg.is_finite() {
        return None;
    }
    if sun_altitude_deg <= 0.0 || sun_altitude_deg > 90.0 {
        return None;
    }
    Some(height / (sun_altitude_deg * RAD).tan())
}
/// Shadow offset on the ground as `(right, away)` seen by a camera facing
/// compass bearing `view_azimuth_deg`: `right` is toward the camera's right
/// edge, `away` toward the horizon. The shadow points away from the Sun.
pub fn shadow_offset(
    height: f64,
    sun_altitude_deg: f64,
    sun_azimuth_deg: f64,
    view_azimuth_deg: f64,
) -> Option<(f64, f64)> {
    let len = shadow_length(height, sun_altitude_deg)?;
    let rel = (sun_azimuth_deg + 180.0 - view_azimuth_deg) * RAD;
    Some((len * rel.sin(), len * rel.cos()))
}

/// Everything a scene needs about the Sun at one instant and place, with
/// angles quantised to 0.001 degree.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SunState {
    pub altitude_deg: f64,
    pub azimuth_deg: f64,
    pub hour_angle_deg: f64,
    pub declination_deg: f64,
    pub cct_kelvin: f64,
    pub sky: SkyGradient,
    pub season: Season,
}
pub fn sun_state(at: &UtcInstant, pos: GeoPosition) -> SunState {
    let jd = at.julian_day();
    let e = sun_ephemeris_jd(jd);
    let h = horizontal(jd, pos, e.right_ascension_deg, e.declination_deg);
    let alt = quantize(h.altitude_deg, 0.001);
    SunState {
        altitude_deg: alt,
        azimuth_deg: quantize(h.azimuth_deg, 0.001),
        hour_angle_deg: quantize(h.hour_angle_deg, 0.001),
        declination_deg: quantize(e.declination_deg, 0.001),
        cct_kelvin: quantize(cct_for_altitude(alt), 10.0),
        sky: sky_gradient(alt),
        season: season_from_longitude(e.longitude_deg, pos.latitude_deg),
    }
}

impl SunState {
    /// The nearest `TimeOfDay` preset: used where only a preset is wanted.
    pub fn time_of_day(&self) -> crate::TimeOfDay {
        if self.altitude_deg >= 20.0 {
            crate::TimeOfDay::Day
        } else if self.altitude_deg < -6.0 {
            crate::TimeOfDay::Night
        } else if self.hour_angle_deg < 0.0 {
            crate::TimeOfDay::Morning
        } else {
            crate::TimeOfDay::Evening
        }
    }
}

/// Scene lights derived from a sun state: an ambient tint (sky/sun colour,
/// strength rising toward night) and a vignette. Ids are
/// `astro/<part>/<scene id>`, so they never collide with `TimeOfDay` presets
/// (`tod/...`), which remain valid and can be used as overrides.
pub fn lights_for_sun(state: &SunState, scene_id: &str) -> Vec<Light> {
    let alt = state.altitude_deg;
    // Ambient strength: 0 in full day, 0.74 deep night (the Night preset's
    // value), linear over altitude 30 .. -12.
    let dark = ((30.0 - alt) / 42.0).clamp(0.0, 1.0);
    let strength = quantize(0.74 * dark, 0.01);
    let vignette = quantize(0.55 * dark, 0.01);
    let (r, g, b) = if alt > -0.833 {
        cct_to_rgb(state.cct_kelvin)
    } else {
        state.sky.middle
    };
    let light = |part: &str, source| Light {
        id: format!("{LIGHT_PREFIX}{part}/{scene_id}"),
        scene_id: scene_id.to_string(),
        visible: true,
        active: None,
        flicker: None,
        behind_actors: false,
        source,
    };
    if strength <= 0.0 {
        return Vec::new();
    }
    vec![
        light(
            "ambient",
            LightSource::Ambient {
                color: Color { r, g, b, a: 255 },
                strength,
            },
        ),
        light(
            "vignette",
            LightSource::Vignette {
                strength: vignette,
                inner: quantize(0.7 - 0.28 * dark, 0.01),
            },
        ),
    ]
}

/// `document` with the scene's astronomical lights replaced by those of
/// `state`. Other lights, including `TimeOfDay` presets, stay.
pub fn with_sun_lights(
    document: &Document,
    scene_id: &str,
    state: &SunState,
) -> Result<Document, Error> {
    let mut next = document.clone();
    next.lights
        .retain(|l| !(l.scene_id == scene_id && l.id.starts_with(LIGHT_PREFIX)));
    next.lights.extend(lights_for_sun(state, scene_id));
    next.validate()?;
    Ok(next)
}

#[cfg(test)]
mod tests;
