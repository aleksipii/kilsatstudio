//! Reference-table and invariant tests for `astronomy`.
use super::*;

fn at(y: i32, mo: u8, d: u8, h: f64) -> UtcInstant {
    UtcInstant::new(y, mo, d, h).unwrap()
}
fn pos(lat: f64, lon: f64) -> GeoPosition {
    GeoPosition::new(lat, lon).unwrap()
}

/// Sunrise/sunset reference: U.S. Naval Observatory Astronomical
/// Applications Dept. API (`aa.usno.navy.mil/api/rstt/oneday`), fetched
/// for the 15th of each month of 2024, standard time (dst=false).
/// Fields: name, latitude, longitude, standard-time offset hours, month,
/// `Some((rise, set))` as local minutes since midnight (USNO rounds to the
/// whole minute), `None` where the Sun does not cross -0.833 degrees that
/// local day (midnight sun or polar night as noted). Rows where only one of
/// rise/set falls on the local date are omitted.
/// Allowed difference: 3 minutes below 55 degrees latitude, 8 minutes above
/// (the crossing is shallow there and sensitive to the 0.01 degree series).
type Row = (&'static str, f64, f64, i32, u8, Option<(i32, i32)>);
const USNO_2024: &[Row] = &[
    ("helsinki", 60.17, 24.94, 2, 1, Some((550, 949))),
    ("helsinki", 60.17, 24.94, 2, 2, Some((481, 1029))),
    ("helsinki", 60.17, 24.94, 2, 3, Some((396, 1103))),
    ("helsinki", 60.17, 24.94, 2, 4, Some((302, 1180))),
    ("helsinki", 60.17, 24.94, 2, 5, Some((221, 1254))),
    ("helsinki", 60.17, 24.94, 2, 6, Some((174, 1308))),
    ("helsinki", 60.17, 24.94, 2, 7, Some((203, 1288))),
    ("helsinki", 60.17, 24.94, 2, 8, Some((275, 1213))),
    ("helsinki", 60.17, 24.94, 2, 9, Some((349, 1120))),
    ("helsinki", 60.17, 24.94, 2, 10, Some((421, 1030))),
    ("helsinki", 60.17, 24.94, 2, 11, Some((500, 949))),
    ("helsinki", 60.17, 24.94, 2, 12, Some((559, 912))),
    ("reykjavik", 64.15, -21.94, 0, 1, Some((656, 979))),
    ("reykjavik", 64.15, -21.94, 0, 2, Some((565, 1080))),
    ("reykjavik", 64.15, -21.94, 0, 3, Some((465, 1170))),
    ("reykjavik", 64.15, -21.94, 0, 4, Some((354, 1263))),
    ("reykjavik", 64.15, -21.94, 0, 5, Some((252, 1359))),
    ("reykjavik", 64.15, -21.94, 0, 7, Some((222, 1403))),
    ("reykjavik", 64.15, -21.94, 0, 8, Some((320, 1302))),
    ("reykjavik", 64.15, -21.94, 0, 9, Some((412, 1192))),
    ("reykjavik", 64.15, -21.94, 0, 10, Some((499, 1086))),
    ("reykjavik", 64.15, -21.94, 0, 11, Some((598, 986))),
    ("reykjavik", 64.15, -21.94, 0, 12, Some((677, 929))),
    ("london", 51.51, -0.13, 0, 1, Some((480, 980))),
    ("london", 51.51, -0.13, 0, 2, Some((435, 1035))),
    ("london", 51.51, -0.13, 0, 3, Some((374, 1086))),
    ("london", 51.51, -0.13, 0, 4, Some((304, 1138))),
    ("london", 51.51, -0.13, 0, 5, Some((248, 1187))),
    ("london", 51.51, -0.13, 0, 6, Some((223, 1220))),
    ("london", 51.51, -0.13, 0, 7, Some((241, 1211))),
    ("london", 51.51, -0.13, 0, 8, Some((287, 1162))),
    ("london", 51.51, -0.13, 0, 9, Some((336, 1094))),
    ("london", 51.51, -0.13, 0, 10, Some((385, 1026))),
    ("london", 51.51, -0.13, 0, 11, Some((439, 971))),
    ("london", 51.51, -0.13, 0, 12, Some((480, 952))),
    ("newyork", 40.71, -74.01, -5, 1, Some((438, 1013))),
    ("newyork", 40.71, -74.01, -5, 2, Some((411, 1050))),
    ("newyork", 40.71, -74.01, -5, 3, Some((367, 1083))),
    ("newyork", 40.71, -74.01, -5, 4, Some((316, 1116))),
    ("newyork", 40.71, -74.01, -5, 5, Some((279, 1147))),
    ("newyork", 40.71, -74.01, -5, 6, Some((264, 1169))),
    ("newyork", 40.71, -74.01, -5, 7, Some((278, 1166))),
    ("newyork", 40.71, -74.01, -5, 8, Some((307, 1133))),
    ("newyork", 40.71, -74.01, -5, 9, Some((337, 1084))),
    ("newyork", 40.71, -74.01, -5, 10, Some((368, 1035))),
    ("newyork", 40.71, -74.01, -5, 11, Some((403, 998))),
    ("newyork", 40.71, -74.01, -5, 12, Some((433, 990))),
    ("sydney", -33.87, 151.21, 10, 1, Some((299, 1149))),
    ("sydney", -33.87, 151.21, 10, 2, Some((329, 1129))),
    ("sydney", -33.87, 151.21, 10, 3, Some((354, 1093))),
    ("sydney", -33.87, 151.21, 10, 4, Some((378, 1052))),
    ("sydney", -33.87, 151.21, 10, 5, Some((400, 1022))),
    ("sydney", -33.87, 151.21, 10, 6, Some((418, 1013))),
    ("sydney", -33.87, 151.21, 10, 7, Some((418, 1025))),
    ("sydney", -33.87, 151.21, 10, 8, Some((394, 1046))),
    ("sydney", -33.87, 151.21, 10, 9, Some((354, 1067))),
    ("sydney", -33.87, 151.21, 10, 10, Some((314, 1089))),
    ("sydney", -33.87, 151.21, 10, 11, Some((283, 1117))),
    ("sydney", -33.87, 151.21, 10, 12, Some((278, 1142))),
    ("singapore", 1.35, 103.82, 8, 1, Some((432, 1155))),
    ("singapore", 1.35, 103.82, 8, 2, Some((437, 1161))),
    ("singapore", 1.35, 103.82, 8, 3, Some((430, 1157))),
    ("singapore", 1.35, 103.82, 8, 4, Some((420, 1149))),
    ("singapore", 1.35, 103.82, 8, 5, Some((416, 1146))),
    ("singapore", 1.35, 103.82, 8, 6, Some((419, 1151))),
    ("singapore", 1.35, 103.82, 8, 7, Some((425, 1156))),
    ("singapore", 1.35, 103.82, 8, 8, Some((424, 1154))),
    ("singapore", 1.35, 103.82, 8, 9, Some((416, 1143))),
    ("singapore", 1.35, 103.82, 8, 10, Some((408, 1133))),
    ("singapore", 1.35, 103.82, 8, 11, Some((408, 1131))),
    ("singapore", 1.35, 103.82, 8, 12, Some((418, 1141))),
    ("quito", -0.18, -78.47, -5, 1, Some((379, 1107))),
    ("quito", -0.18, -78.47, -5, 2, Some((384, 1112))),
    ("quito", -0.18, -78.47, -5, 3, Some((379, 1106))),
    ("quito", -0.18, -78.47, -5, 4, Some((371, 1097))),
    ("quito", -0.18, -78.47, -5, 5, Some((367, 1094))),
    ("quito", -0.18, -78.47, -5, 6, Some((371, 1098))),
    ("quito", -0.18, -78.47, -5, 7, Some((377, 1103))),
    ("quito", -0.18, -78.47, -5, 8, Some((375, 1101))),
    ("quito", -0.18, -78.47, -5, 9, Some((366, 1092))),
    ("quito", -0.18, -78.47, -5, 10, Some((356, 1083))),
    ("quito", -0.18, -78.47, -5, 11, Some((355, 1082))),
    ("quito", -0.18, -78.47, -5, 12, Some((365, 1093))),
    ("capetown", -33.92, 18.42, 2, 1, Some((350, 1200))),
    ("capetown", -33.92, 18.42, 2, 2, Some((381, 1179))),
    ("capetown", -33.92, 18.42, 2, 3, Some((406, 1144))),
    ("capetown", -33.92, 18.42, 2, 4, Some((429, 1103))),
    ("capetown", -33.92, 18.42, 2, 5, Some((452, 1073))),
    ("capetown", -33.92, 18.42, 2, 6, Some((470, 1064))),
    ("capetown", -33.92, 18.42, 2, 7, Some((469, 1076))),
    ("capetown", -33.92, 18.42, 2, 8, Some((445, 1097))),
    ("capetown", -33.92, 18.42, 2, 9, Some((405, 1118))),
    ("capetown", -33.92, 18.42, 2, 10, Some((364, 1140))),
    ("capetown", -33.92, 18.42, 2, 11, Some((334, 1168))),
    ("capetown", -33.92, 18.42, 2, 12, Some((330, 1194))),
    ("tokyo", 35.68, 139.69, 9, 1, Some((411, 1010))),
    ("tokyo", 35.68, 139.69, 9, 2, Some((389, 1042))),
    ("tokyo", 35.68, 139.69, 9, 3, Some((352, 1069))),
    ("tokyo", 35.68, 139.69, 9, 4, Some((309, 1094))),
    ("tokyo", 35.68, 139.69, 9, 5, Some((276, 1119))),
    ("tokyo", 35.68, 139.69, 9, 6, Some((265, 1139))),
    ("tokyo", 35.68, 139.69, 9, 7, Some((277, 1137))),
    ("tokyo", 35.68, 139.69, 9, 8, Some((300, 1111))),
    ("tokyo", 35.68, 139.69, 9, 9, Some((324, 1068))),
    ("tokyo", 35.68, 139.69, 9, 10, Some((348, 1026))),
    ("tokyo", 35.68, 139.69, 9, 11, Some((377, 994))),
    ("tokyo", 35.68, 139.69, 9, 12, Some((404, 989))),
    ("tromso", 69.65, 18.96, 1, 1, Some((705, 722))),
    ("tromso", 69.65, 18.96, 1, 2, Some((497, 941))),
    ("tromso", 69.65, 18.96, 1, 3, Some((364, 1064))),
    ("tromso", 69.65, 18.96, 1, 4, Some((221, 1191))),
    ("tromso", 69.65, 18.96, 1, 5, Some((38, 1375))),
    ("tromso", 69.65, 18.96, 1, 6, None), // midnight sun
    ("tromso", 69.65, 18.96, 1, 7, None), // midnight sun
    ("tromso", 69.65, 18.96, 1, 8, Some((167, 1246))),
    ("tromso", 69.65, 18.96, 1, 9, Some((299, 1097))),
    ("tromso", 69.65, 18.96, 1, 10, Some((417, 961))),
    ("tromso", 69.65, 18.96, 1, 11, Some((568, 808))),
    ("tromso", 69.65, 18.96, 1, 12, None), // polar night
];

#[test]
fn sunrise_sunset_matches_usno_ten_places_twelve_months() {
    let mut checked = 0;
    for &(name, lat, lon, tz, month, expect) in USNO_2024 {
        let date = at(2024, month, 15, 0.0);
        let events = sun_events(&date, pos(lat, lon));
        let tol = if lat.abs() < 55.0 { 3.0 } else { 8.0 };
        match (expect, events) {
            (
                Some((rise, set)),
                SunEvents::Normal {
                    rise_hours_utc,
                    set_hours_utc,
                    ..
                },
            ) => {
                let r = (rise_hours_utc + tz as f64) * 60.0;
                let s = (set_hours_utc + tz as f64) * 60.0;
                assert!(
                    (r - rise as f64).abs() <= tol,
                    "{name} m{month} rise {r} vs {rise}"
                );
                assert!(
                    (s - set as f64).abs() <= tol,
                    "{name} m{month} set {s} vs {set}"
                );
                checked += 1;
            }
            (None, SunEvents::MidnightSun { .. }) | (None, SunEvents::PolarNight { .. }) => {
                checked += 1;
            }
            (e, got) => panic!("{name} m{month}: expected {e:?}, got {got:?}"),
        }
    }
    assert!(checked >= 110, "only {checked} rows checked");
}

#[test]
fn polar_cases_are_variants_not_errors() {
    let tromso = pos(69.65, 18.96);
    assert!(matches!(
        sun_events(&at(2024, 12, 15, 0.0), tromso),
        SunEvents::PolarNight { .. }
    ));
    assert!(matches!(
        sun_events(&at(2024, 6, 21, 0.0), tromso),
        SunEvents::MidnightSun { .. }
    ));
    // Exactly at the pole the formula's denominator vanishes: still no panic.
    let north = pos(90.0, 0.0);
    assert!(matches!(
        sun_events(&at(2024, 6, 21, 0.0), north),
        SunEvents::MidnightSun { .. }
    ));
    assert!(matches!(
        sun_events(&at(2024, 12, 21, 0.0), north),
        SunEvents::PolarNight { .. }
    ));
}

/// Meeus, Astronomical Algorithms 2nd ed., Example 25.a: 1992 Oct 13, 0h
/// (TD): apparent longitude 199.90895, declination -7.78507, apparent RA
/// 198.38083 degrees. Example 28.b: equation of time +13m42.6s.
/// Allowed: 0.01 degree for the angles (the series' stated accuracy; UT is
/// used as TD, 59 s difference = 0.0007 degree), 0.1 minute for E.
/// (Values recalled from the book, not re-fetched; the tolerance is
/// tight enough that a wrong recollection would fail.)
#[test]
fn sun_matches_meeus_examples() {
    let e = sun_ephemeris(&at(1992, 10, 13, 0.0));
    assert!(
        (e.longitude_deg - 199.90895).abs() < 0.01,
        "{}",
        e.longitude_deg
    );
    assert!(
        (e.declination_deg - -7.78507).abs() < 0.01,
        "{}",
        e.declination_deg
    );
    assert!(
        (e.right_ascension_deg - 198.38083).abs() < 0.01,
        "{}",
        e.right_ascension_deg
    );
    assert!(
        (e.equation_of_time_min - 13.7100).abs() < 0.1,
        "{}",
        e.equation_of_time_min
    );
    assert!((at(1992, 10, 13, 0.0).julian_day() - 2_448_908.5).abs() < 1e-9);
}

/// Meeus Example 47.a: 1992 April 12, 0h TD: longitude 133.162655,
/// latitude -3.229126, RA 134.688470, Dec 13.768368, distance 368409.7 km.
/// Allowed: 0.4 degree angles (series accuracy ~0.3), 1 percent distance.
#[test]
fn moon_matches_meeus_example() {
    let m = moon_ephemeris(&at(1992, 4, 12, 0.0));
    assert!(
        (m.longitude_deg - 133.162655).abs() < 0.4,
        "{}",
        m.longitude_deg
    );
    assert!(
        (m.latitude_deg - -3.229126).abs() < 0.4,
        "{}",
        m.latitude_deg
    );
    assert!(
        (m.right_ascension_deg - 134.688470).abs() < 0.4,
        "{}",
        m.right_ascension_deg
    );
    assert!(
        (m.declination_deg - 13.768368).abs() < 0.4,
        "{}",
        m.declination_deg
    );
    assert!(
        (m.distance_km / 368_409.7 - 1.0).abs() < 0.01,
        "{}",
        m.distance_km
    );
}

/// Moon phase instants (UT), USNO API `closestphase`/almanac values:
/// new moon 2024-04-08 18:21, first quarter 2024-04-15 19:13, full moon
/// 2024-06-22 01:08 (USNO printed 04:08 at tz=+3). Allowed: 2 degrees of
/// elongation (Moon moves ~0.55 degree/hour; series error ~0.3 degree).
#[test]
fn moon_phase_at_known_events() {
    let near = |y, mo, d, h, target: f64| {
        let p = moon_phase(&at(y, mo, d, h));
        let diff = norm180(p.elongation_deg - target).abs();
        assert!(
            diff < 2.0,
            "{y}-{mo}-{d} {h}: elongation {} vs {target}",
            p.elongation_deg
        );
        p
    };
    let new = near(2024, 4, 8, 18.35, 0.0);
    assert!(new.illuminated_fraction < 0.001);
    assert_eq!(new.name, MoonPhaseName::New);
    near(2024, 4, 15, 19.2167, 90.0);
    let full = near(2024, 6, 22, 1.1333, 180.0);
    assert!(full.illuminated_fraction > 0.999);
    assert_eq!(full.name, MoonPhaseName::Full);
}

/// USNO on 2024-06-21: Waxing Gibbous (waxing, before full), 99 percent illuminated (allowed 3
/// percentage points; evaluated at 12h UT).
#[test]
fn moon_phase_fraction_and_name_on_known_day() {
    let p = moon_phase(&at(2024, 6, 21, 12.0));
    // USNO labels this Waxing Gibbous (sign of change); our eight 45 degree
    // buckets call elongation 157.5..202.5 `Full`. Compare the waxing sense only.
    assert!(p.elongation_deg < 180.0);
    assert!(
        (p.illuminated_fraction - 0.99).abs() < 0.03,
        "{}",
        p.illuminated_fraction
    );
}

/// Equinoxes and solstices 2024 (UT): 03-20 03:06, 06-20 20:51, 09-22
/// 12:44, 12-21 09:20 (published almanac values, recalled, not re-fetched).
/// The Sun's longitude must be 0/90/180/270; allowed 0.05 degree (~1.2 h).
#[test]
fn seasons_start_at_known_instants() {
    for (mo, d, h, lon) in [
        (3u8, 20u8, 3.1, 0.0),
        (6, 20, 20.85, 90.0),
        (9, 22, 12.73, 180.0),
        (12, 21, 9.33, 270.0),
    ] {
        let e = sun_ephemeris(&at(2024, mo, d, h));
        assert!(
            norm180(e.longitude_deg - lon).abs() < 0.05,
            "{mo}-{d}: {}",
            e.longitude_deg
        );
    }
    assert_eq!(season(&at(2024, 7, 1, 12.0), 60.0), Season::Summer);
    assert_eq!(season(&at(2024, 7, 1, 12.0), -33.0), Season::Winter);
    assert_eq!(season(&at(2024, 4, 10, 12.0), 40.0), Season::Spring);
    assert_eq!(season(&at(2024, 10, 10, 12.0), 40.0), Season::Autumn);
    assert_eq!(season(&at(2024, 1, 10, 12.0), 40.0), Season::Winter);
}

/// Identities of the geometry: solstice declination is the obliquity, and
/// noon altitude = 90 - |lat - dec|.
#[test]
fn declination_and_noon_altitude_identities() {
    let e = sun_ephemeris(&at(2024, 6, 20, 20.85));
    assert!((e.declination_deg - 23.436).abs() < 0.01);
    let lat = 40.0;
    let SunEvents::Normal {
        transit_hours_utc, ..
    } = sun_events(&at(2024, 6, 20, 0.0), pos(lat, 0.0))
    else {
        panic!("expected normal day");
    };
    let t = at(2024, 6, 20, transit_hours_utc);
    let noon = sun_horizontal(&t, pos(lat, 0.0));
    assert!(
        (noon.altitude_deg - (90.0 - (lat - 23.44))).abs() < 0.05,
        "{}",
        noon.altitude_deg
    );
    assert!(
        (noon.azimuth_deg - 180.0).abs() < 0.5,
        "{}",
        noon.azimuth_deg
    );
    assert!(noon.hour_angle_deg.abs() < 0.1);
}

#[test]
fn azimuth_runs_east_in_morning_west_in_evening() {
    let p = pos(51.5, 0.0);
    let am = sun_horizontal(&at(2024, 3, 20, 7.0), p);
    let pm = sun_horizontal(&at(2024, 3, 20, 17.0), p);
    assert!(
        am.azimuth_deg > 60.0 && am.azimuth_deg < 120.0,
        "{}",
        am.azimuth_deg
    );
    assert!(
        pm.azimuth_deg > 240.0 && pm.azimuth_deg < 300.0,
        "{}",
        pm.azimuth_deg
    );
    assert!(am.hour_angle_deg < 0.0 && pm.hour_angle_deg > 0.0);
}

#[test]
fn shadow_is_height_over_tan_altitude() {
    assert!((shadow_length(2.0, 45.0).unwrap() - 2.0).abs() < 1e-12);
    assert!((shadow_length(1.0, 30.0).unwrap() - 3.0_f64.sqrt()).abs() < 1e-12);
    assert!(shadow_length(1.0, 0.0).is_none());
    assert!(shadow_length(1.0, -5.0).is_none());
    assert!(shadow_length(f64::NAN, 30.0).is_none());
    assert!(shadow_length(-1.0, 30.0).is_none());
    // Sun due south, camera facing north: the shadow falls north, away.
    let (right, away) = shadow_offset(1.0, 45.0, 180.0, 0.0).unwrap();
    assert!(right.abs() < 1e-9 && (away - 1.0).abs() < 1e-9);
    // Sun in the west, camera facing north: the shadow falls east = right.
    let (right, away) = shadow_offset(1.0, 45.0, 270.0, 0.0).unwrap();
    assert!((right - 1.0).abs() < 1e-9 && away.abs() < 1e-9);
}

#[test]
fn cct_table_and_rgb_are_monotone_and_warm_low() {
    assert_eq!(cct_for_altitude(90.0), 5800.0);
    assert_eq!(cct_for_altitude(-90.0), 12000.0);
    let mut last = 0.0;
    for a in [-0.833, 0.0, 5.0, 10.0, 15.0, 30.0, 60.0] {
        let k = cct_for_altitude(a);
        assert!(k >= last);
        last = k;
    }
    let low = cct_to_rgb(cct_for_altitude(1.0));
    let high = cct_to_rgb(5800.0);
    assert!(low.0 > low.2 && low.2 < high.2);
    assert_eq!(cct_to_rgb(6600.0), (255, 255, 255));
    assert_eq!(cct_to_rgb(0.0), cct_to_rgb(1000.0));
}

#[test]
fn sky_gradient_interpolates_and_clamps() {
    assert_eq!(sky_gradient(-90.0), SKY_STOPS[0].1);
    assert_eq!(sky_gradient(90.0), SKY_STOPS[5].1);
    assert_eq!(sky_gradient(0.0), SKY_STOPS[2].1);
    let mid = sky_gradient(5.0);
    let (a, b) = (SKY_STOPS[2].1.zenith.2, SKY_STOPS[3].1.zenith.2);
    assert!(mid.zenith.2 >= a.min(b) && mid.zenith.2 <= a.max(b));
    assert_eq!(sky_gradient(f64::NAN), SKY_STOPS[0].1);
}

#[test]
fn validation_rejects_bad_input() {
    assert!(GeoPosition::new(91.0, 0.0).is_err());
    assert!(GeoPosition::new(0.0, 181.0).is_err());
    assert!(GeoPosition::new(f64::NAN, 0.0).is_err());
    assert!(UtcInstant::new(2023, 2, 29, 0.0).is_err());
    assert!(UtcInstant::new(2024, 2, 29, 0.0).is_ok());
    assert!(UtcInstant::new(2024, 13, 1, 0.0).is_err());
    assert!(UtcInstant::new(1500, 1, 1, 0.0).is_err());
    assert!(UtcInstant::new(2024, 1, 1, 24.0).is_err());
    assert!(UtcInstant::new(2024, 1, 1, f64::INFINITY).is_err());
}

/// Seek equals sequential: the state is a pure function of the instant.
#[test]
fn same_frame_by_seek_and_in_sequence() {
    let p = pos(60.17, 24.94);
    let frames: Vec<f64> = (0..48).map(|i| i as f64 * 0.5).collect();
    let seq: Vec<SunState> = frames
        .iter()
        .map(|&h| sun_state(&at(2024, 6, 21, h), p))
        .collect();
    for &i in &[47usize, 3, 20, 3, 0, 33] {
        assert_eq!(sun_state(&at(2024, 6, 21, frames[i]), p), seq[i]);
    }
}

#[test]
fn state_is_quantised() {
    let s = sun_state(&at(2024, 5, 5, 9.123456), pos(48.1, 11.6));
    for v in [
        s.altitude_deg,
        s.azimuth_deg,
        s.hour_angle_deg,
        s.declination_deg,
    ] {
        assert!((v * 1000.0 - (v * 1000.0).round()).abs() < 1e-6, "{v}");
    }
    assert_eq!(s.cct_kelvin % 10.0, 0.0);
}

#[test]
fn time_of_day_mapping() {
    let p = pos(51.5, 0.0);
    assert_eq!(
        sun_state(&at(2024, 6, 21, 12.0), p).time_of_day(),
        crate::TimeOfDay::Day
    );
    assert_eq!(
        sun_state(&at(2024, 6, 21, 0.5), p).time_of_day(),
        crate::TimeOfDay::Night
    );
    assert_eq!(
        sun_state(&at(2024, 3, 20, 6.5), p).time_of_day(),
        crate::TimeOfDay::Morning
    );
    assert_eq!(
        sun_state(&at(2024, 3, 20, 17.5), p).time_of_day(),
        crate::TimeOfDay::Evening
    );
}

#[test]
fn sun_lights_are_derived_and_deterministic() {
    let p = pos(51.5, 0.0);
    let day = sun_state(&at(2024, 6, 21, 12.0), p);
    assert!(lights_for_sun(&day, "s").is_empty());
    let night = sun_state(&at(2024, 6, 21, 0.5), p);
    let lights = lights_for_sun(&night, "s");
    assert_eq!(lights.len(), 2);
    assert!(lights
        .iter()
        .all(|l| l.id.starts_with("astro/") && l.id.ends_with("/s")));
    assert_eq!(lights, lights_for_sun(&night, "s"));
    let dusk = sun_state(&at(2024, 3, 20, 17.9), p);
    let LightSource::Ambient { color, strength } = lights_for_sun(&dusk, "s")[0].source.clone()
    else {
        panic!("ambient first");
    };
    assert!(color.r >= color.b, "low sun is warm");
    assert!(strength > 0.0 && strength < 0.74);
}

#[test]
fn sun_lights_replace_each_other_and_keep_time_of_day_presets() {
    let p = pos(51.5, 0.0);
    let doc =
        crate::with_time_of_day(&Document::default(), "s", crate::TimeOfDay::Evening).unwrap();
    let night = sun_state(&at(2024, 6, 21, 0.5), p);
    let a = with_sun_lights(&doc, "s", &night).unwrap();
    assert_eq!(a.lights.len(), 4);
    let dusk = sun_state(&at(2024, 3, 20, 17.9), p);
    let b = with_sun_lights(&a, "s", &dusk).unwrap();
    assert_eq!(b.lights.len(), 4);
    assert_eq!(crate::scene_time_of_day(&b, "s"), crate::TimeOfDay::Evening);
    let day = sun_state(&at(2024, 6, 21, 12.0), p);
    assert_eq!(with_sun_lights(&b, "s", &day).unwrap().lights.len(), 2);
}
