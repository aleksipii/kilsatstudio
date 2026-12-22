//! Integration of the world engine chain: W1 `WorldModel` -> W2 generated
//! server room -> W3 sun state and lights at the model's location and time.
//! All steps are pure functions of the seed, so repeated runs and out-of-order
//! ("seek") evaluation must agree exactly.

use motion_art::astronomy::{lights_for_sun, sun_state, GeoPosition, SunState, UtcInstant};
use motion_library::world::{generate_room, GeoPoint, NavGrid, RoomProgram, WorldModel};

const SEED: u64 = 20_261_222;

fn build(seed: u64) -> WorldModel {
    let room = generate_room(&RoomProgram::server_room(), seed).expect("server_room generates");
    assert!(!room.has_errors(), "conflicts: {:?}", room.conflicts);
    let mut model = room.model;
    model.environment.location = Some(GeoPoint {
        latitude: 60.1699,
        longitude: 24.9384,
    });
    model.environment.seed = seed;
    model
}

fn sun_on(model: &WorldModel, month: u8, day: u8, hour: f64) -> SunState {
    let loc = model.environment.location.expect("location set");
    let pos = GeoPosition::new(loc.latitude, loc.longitude).unwrap();
    sun_state(&UtcInstant::new(2024, month, day, hour).unwrap(), pos)
}

fn sun_at(model: &WorldModel, hour: f64) -> SunState {
    sun_on(model, 6, 21, hour)
}

#[test]
fn chain_is_deterministic_across_runs() {
    let a = build(SEED);
    let b = build(SEED);
    assert_eq!(a.to_json().unwrap(), b.to_json().unwrap());
    assert!(a.validate().is_ok());
    // Lights derived from the sun are identical for identical inputs.
    // Helsinki winter solstice, 15:00 UTC: sun well below the horizon, so
    // the lights are non-empty (full daylight yields no tint lights).
    let la = lights_for_sun(&sun_on(&a, 12, 21, 15.0), "scene");
    let lb = lights_for_sun(&sun_on(&b, 12, 21, 15.0), "scene");
    assert_eq!(la, lb);
    assert!(!la.is_empty());
    // Routing over the generated room is repeatable.
    let n1 = NavGrid::from_model(&a, 0.25);
    let n2 = NavGrid::from_model(&b, 0.25);
    let from = (a.width / 2.0, a.height / 2.0);
    let to = (a.width / 2.0, a.height / 2.0);
    assert_eq!(n1.find_path(from, to), n2.find_path(from, to));
}

#[test]
fn different_seeds_differ() {
    assert_ne!(
        build(SEED).to_json().unwrap(),
        build(SEED + 1).to_json().unwrap()
    );
}

#[test]
fn sun_seek_equals_sequential() {
    let model = build(SEED);
    let hours: Vec<f64> = (0..48).map(|i| f64::from(i) * 0.5).collect();
    let sequential: Vec<SunState> = hours.iter().map(|&h| sun_at(&model, h)).collect();
    // Seek: evaluate in reverse and strided orders, each from scratch.
    for (i, &h) in hours.iter().enumerate().rev() {
        assert_eq!(sun_at(&model, h), sequential[i], "hour {h}");
    }
    for i in (0..hours.len()).step_by(7) {
        assert_eq!(sun_at(&model, hours[i]), sequential[i]);
    }
    // Physically certain: midday altitude exceeds the early-morning altitude.
    assert!(sequential[20].altitude_deg > sequential[2].altitude_deg);
}
