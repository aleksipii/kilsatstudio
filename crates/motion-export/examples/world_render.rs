//! Render the generated server room at several times of day to PNG files, so
//! a person can look at the result. Usage:
//! `cargo run -p motion-export --example world_render -- <output-dir> [seed]`
//! The output is a pure function of the seed.

use motion_art::astronomy::{lights_for_sun, sun_state, GeoPosition, UtcInstant};
use motion_library::world::{generate_room, GeoPoint, RoomProgram};
use motion_scene::{CameraPose, EvaluatedScene};
use std::collections::BTreeMap;
use std::path::PathBuf;

fn main() {
    let mut args = std::env::args().skip(1);
    let dir = PathBuf::from(
        args.next()
            .expect("usage: world_render <output-dir> [seed]"),
    );
    let seed: u64 = args.next().map_or(20_261_222, |s| s.parse().expect("seed"));
    std::fs::create_dir_all(&dir).expect("create output dir");

    let room = generate_room(&RoomProgram::server_room(), seed).expect("room generates");
    if room.has_errors() {
        eprintln!("generated room has conflicts: {:?}", room.conflicts);
        std::process::exit(1);
    }
    let mut model = room.model;
    let place = GeoPoint {
        latitude: 60.1699,
        longitude: 24.9384,
    };
    model.environment.location = Some(place);
    // The model is authored in metres; the renderer works in pixels.
    let model = model
        .scaled(1280.0 / model.width)
        .expect("scales to pixels");
    let pos = GeoPosition::new(place.latitude, place.longitude).unwrap();

    for (name, hour) in [
        ("morning", 7.0),
        ("noon", 10.0),
        ("evening", 14.5),
        ("night", 20.0),
    ] {
        let mut document = model.derive("world").expect("derives").document;
        let sun = sun_state(&UtcInstant::new(2024, 12, 21, hour).unwrap(), pos);
        document.lights.extend(lights_for_sun(&sun, "world"));
        let scene = EvaluatedScene {
            width: model.width.round() as u32,
            height: model.height.round() as u32,
            time: 0.0,
            camera: CameraPose {
                x: 0.0,
                y: 0.0,
                zoom: 1.0,
                angle: Default::default(),
            },
            actors: Vec::new(),
            background_color: "#000000".into(),
            opacity: 1.0,
        };
        let svg = motion_render::render_svg_with_art(
            &scene,
            scene.width,
            scene.height,
            &[],
            "world",
            &document,
            &BTreeMap::new(),
        )
        .expect("renders");
        let png = motion_export::rasterize_svg_png(&svg).expect("rasterises");
        let path = dir.join(format!("server-room-{name}.png"));
        std::fs::write(&path, png).expect("write png");
        println!(
            "{} (sun altitude {:.1} deg)",
            path.display(),
            sun.altitude_deg
        );
    }
}
