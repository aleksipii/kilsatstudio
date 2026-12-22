//! Integration of the world engine chain: W1 `WorldModel` -> W2 generated
//! server room -> W3 sun state and lights at the model's location and time.
//! All steps are pure functions of the seed, so repeated runs and out-of-order
//! ("seek") evaluation must agree exactly.

use motion_art::astronomy::{lights_for_sun, sun_state, GeoPosition, SunState, UtcInstant};
use motion_art::weather::{clouds, fog, precipitation, Precipitation, WeatherParams, Wind};
use motion_library::world::checks::{check, QcOptions};
use motion_library::world::plan::{generate_plan, PlanProgram};
use motion_library::world::repair::{apply, plan_repairs, undo};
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
    // Route between two distinct cells of the largest reachable region
    // (a degenerate from == to route would prove nothing).
    let (cols, rows) = (n1.cols(), n1.rows());
    let walkable: Vec<(usize, usize)> = (0..rows)
        .flat_map(|r| (0..cols).map(move |c| (c, r)))
        .filter(|&(c, r)| n1.is_walkable(c, r))
        .collect();
    let first = *walkable.first().expect("room has walkable cells");
    let reach = n1.reachable_from(first);
    let last = *walkable
        .iter()
        .rev()
        .find(|&&(c, r)| n1.is_reached(&reach, c, r))
        .unwrap();
    assert_ne!(first, last);
    let (from, to) = (n1.centre(first.0, first.1), n1.centre(last.0, last.1));
    let path = n1.find_path(from, to).expect("route exists");
    assert!(path.len() >= 2, "route has real length");
    assert_eq!(Some(path), n2.find_path(from, to));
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

fn weather(seed: u64) -> WeatherParams {
    WeatherParams {
        seed,
        width: 640.0,
        height: 360.0,
        wind: Wind {
            speed: 30.0,
            direction_deg: 20.0,
            gustiness: 0.4,
        },
        cloud_cover: 0.7,
        cloud_layers: 3,
        precipitation: Precipitation::Rain,
        intensity: 0.5,
        max_particles: 200,
        fog_density: 0.3,
    }
}

/// world -> building -> QC -> weather, one seed, identical when re-run and
/// when time is sampled out of order.
#[test]
fn world_building_qc_weather_chain() {
    let run = |seed: u64| {
        let plan = generate_plan(&PlanProgram::small_house(), seed, "h", &[]).expect("plan");
        let mut house = plan.to_world_model("house", seed).expect("building model");
        house.environment.location = Some(GeoPoint {
            latitude: 60.1699,
            longitude: 24.9384,
        });
        assert!(house.validate().is_ok());
        let opts = QcOptions::default();
        let issues = check(&house, &opts).expect("qc");
        // Repair is minimal and undoable: undo restores the exact model.
        let before = house.to_json().unwrap();
        let rp = plan_repairs(&house, &opts).expect("repair plan");
        let u = apply(&mut house, &rp, &opts).expect("apply");
        undo(&mut house, &u).expect("undo");
        assert_eq!(before, house.to_json().unwrap());
        // Weather conditioned on the sun at the building's location.
        let sun = sun_on(&house, 12, 21, 12.0);
        let w = weather(seed);
        let frame = |t: f64| {
            (
                clouds(&w, t).unwrap(),
                precipitation(&w, t).unwrap(),
                fog(&w, sun.altitude_deg).unwrap(),
            )
        };
        (before, format!("{issues:?}"), frame(1.0), frame(7.5))
    };
    let a = run(SEED);
    let b = run(SEED);
    assert_eq!(a.0, b.0);
    assert_eq!(a.1, b.1);
    assert_eq!(a.2, b.2);
    assert_eq!(a.3, b.3);
    assert_ne!(a.0, run(SEED + 1).0);

    // Weather seek: evaluating t=7.5 first, then t=1.0, gives the same frames.
    let w = weather(SEED);
    let late = precipitation(&w, 7.5).unwrap();
    let early = precipitation(&w, 1.0).unwrap();
    assert_eq!(early, a.2 .1);
    assert_eq!(late, a.3 .1);
}
