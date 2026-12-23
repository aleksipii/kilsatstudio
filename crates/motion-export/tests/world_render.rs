//! The world engine reaches the ordinary renderer: a generated server room is
//! derived to a `motion_art::Document`, lit by the sun at the model's place
//! and time, and rendered with the same entry point and rasteriser that
//! preview and export use. Structural and determinism checks only; whether the
//! picture looks right is a human judgement (see `examples/world_render.rs`).

use motion_art::astronomy::{lights_for_sun, sun_state, GeoPosition, UtcInstant};
use motion_art::Document;
use motion_export::rasterize_svg_png;
use motion_library::world::{generate_room, GeoPoint, RoomProgram, WorldModel};
use motion_render::render_svg_with_art;
use motion_scene::{CameraPose, EvaluatedScene};
use std::collections::BTreeMap;

const SEED: u64 = 20_261_222;
const SCENE: &str = "world";
/// Output width in pixels; the model is authored in metres.
const WIDTH_PX: f64 = 1280.0;

fn model() -> WorldModel {
    let room = generate_room(&RoomProgram::server_room(), SEED).expect("server_room generates");
    assert!(!room.has_errors(), "conflicts: {:?}", room.conflicts);
    let mut model = room.model;
    model.environment.location = Some(GeoPoint {
        latitude: 60.1699,
        longitude: 24.9384,
    });
    let factor = WIDTH_PX / model.width;
    model.scaled(factor).expect("model scales to pixels")
}

fn scene(model: &WorldModel) -> EvaluatedScene {
    EvaluatedScene {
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
    }
}

/// World -> layers and lights, plus the sun's lights at `month/day hour` UTC.
fn document(model: &WorldModel, month: u8, day: u8, hour: f64) -> Document {
    let mut document = model.derive(SCENE).expect("model derives").document;
    let at = model.environment.location.expect("location");
    let pos = GeoPosition::new(at.latitude, at.longitude).unwrap();
    let sun = sun_state(&UtcInstant::new(2024, month, day, hour).unwrap(), pos);
    document.lights.extend(lights_for_sun(&sun, SCENE));
    document
}

fn svg(model: &WorldModel, document: &Document) -> String {
    let scene = scene(model);
    render_svg_with_art(
        &scene,
        scene.width,
        scene.height,
        &[],
        SCENE,
        document,
        &BTreeMap::new(),
    )
    .expect("the renderer accepts the derived document")
}

#[test]
fn a_generated_room_renders_through_the_ordinary_pipeline() {
    let model = model();
    let doc = document(&model, 6, 21, 10.0);
    assert!(!doc.layers.is_empty(), "the room must have artwork");
    assert_eq!(scene(&model).width, 1280);
    assert!(scene(&model).height > 300, "{}", scene(&model).height);
    let svg = svg(&model, &doc);
    assert!(svg.starts_with("<svg"), "got {}", &svg[..svg.len().min(40)]);
    let png = rasterize_svg_png(&svg).expect("rasterises");
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    assert!(png.len() > 1_000, "suspiciously small image: {}", png.len());
}

#[test]
fn rendering_is_deterministic_and_independent_of_evaluation_order() {
    let model = model();
    let hours = [3.0, 10.0, 15.0, 22.0];
    let forward: Vec<String> = hours
        .iter()
        .map(|&h| svg(&model, &document(&model, 12, 21, h)))
        .collect();
    // Seek: evaluate the same instants in reverse order from a fresh model.
    let fresh = self::model();
    let mut backward: Vec<String> = hours
        .iter()
        .rev()
        .map(|&h| svg(&fresh, &document(&fresh, 12, 21, h)))
        .collect();
    backward.reverse();
    assert_eq!(forward, backward);
    // Rasterising twice gives identical bytes.
    assert_eq!(
        rasterize_svg_png(&forward[0]).unwrap(),
        rasterize_svg_png(&forward[0]).unwrap()
    );
}

#[test]
fn sun_position_changes_the_picture() {
    // Helsinki, winter solstice: 10:00 UTC is low daylight, 20:00 UTC is night.
    let model = model();
    let day = svg(&model, &document(&model, 12, 21, 10.0));
    let night = svg(&model, &document(&model, 12, 21, 20.0));
    assert_ne!(day, night, "light must depend on the sun");
    let (a, b) = (
        rasterize_svg_png(&day).unwrap(),
        rasterize_svg_png(&night).unwrap(),
    );
    assert_ne!(a, b, "the rasterised pictures must differ");
}

#[test]
fn an_invalid_world_is_refused_before_rendering() {
    let mut model = model();
    model.width = f64::NAN;
    assert!(model.derive(SCENE).is_err());
}
