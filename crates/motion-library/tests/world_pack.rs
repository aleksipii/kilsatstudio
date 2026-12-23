//! The example pack `examples/world-server-room`: a location whose room is a
//! generated server room (`Manifest.world`) and a set on top of it. The test
//! loads it as a distribution pack, assembles it, and checks that the checked-in
//! manifests are exactly what the generator below produces.
//!
//! To regenerate after changing the generator or the world engine:
//! `KILSAT_WRITE_PACK=1 cargo test -p motion-library --test world_pack`

use motion_library::world::{generate_room, RoomProgram, ZoneKind};
use motion_library::{assemble_location, assemble_set, Anchor, Library, Policy};
use serde_json::{json, Value};
use std::path::PathBuf;

const SEED: u64 = 20_261_222;
const WIDTH_PX: f64 = 1920.0;
const LOCATION_ID: &str = "location.world.server_room_v1";
const SET_ID: &str = "set.world.server_room_v1";

fn pack_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/world-server-room")
}

fn license() -> Value {
    json!({"license": "MIT", "author": "Koeta Studio", "origin": "original", "redistribution": "allowed"})
}

/// `(location, set)` manifests, a pure function of the seed.
fn build() -> (Value, Value) {
    let room = generate_room(&RoomProgram::server_room(), SEED).expect("server room generates");
    assert!(!room.has_errors(), "conflicts: {:?}", room.conflicts);
    let model = room
        .model
        .scaled(WIDTH_PX / room.model.width)
        .expect("scales to pixels");
    let height = model.height.ceil();
    let bounds = json!({"x": 0, "y": 0, "width": WIDTH_PX, "height": height});

    let floor = model
        .zones
        .iter()
        .filter(|z| z.kind == ZoneKind::Floor)
        .min_by(|a, b| a.id.cmp(&b.id))
        .expect("the room has a floor");
    let door = model
        .openings
        .iter()
        .filter(|o| o.kind == motion_library::world::OpeningKind::Door)
        .min_by(|a, b| a.id.cmp(&b.id))
        .expect("the room has a door");

    let location = json!({
        "schema_version": 1,
        "id": LOCATION_ID,
        "kind": "location",
        "name": "Server room (generated)",
        "bounds": bounds,
        "depth": "far",
        "tags": ["world", "server_room", "interior"],
        "license": license(),
        "geometry": {"type": "composite"},
        "world": serde_json::to_value(&model).unwrap(),
    });
    let set = json!({
        "schema_version": 1,
        "id": SET_ID,
        "kind": "set",
        "name": "Server room set",
        "bounds": bounds,
        "depth": "far",
        "tags": ["world", "server_room"],
        "license": license(),
        "geometry": {"type": "composite"},
        "location": LOCATION_ID,
        "cameras": [
            {"id": "wide", "x": 0, "y": 0, "zoom": 1},
            {"id": "close", "x": -300, "y": 100, "zoom": 2.0}
        ],
        "marks": [
            {"id": "door", "kind": "stand", "anchor": format!("room/doorway/{}", door.id)},
            {"id": "floor_centre", "kind": "stand", "at": {
                "x": floor.rect.x + floor.rect.width / 2.0,
                "y": floor.rect.y + floor.rect.height / 2.0
            }}
        ]
    });
    (location, set)
}

fn files() -> [(PathBuf, Value); 2] {
    let (location, set) = build();
    let root = pack_root().join("library");
    [
        (
            root.join("locations").join(format!("{LOCATION_ID}.json")),
            location,
        ),
        (root.join("sets").join(format!("{SET_ID}.json")), set),
    ]
}

fn text(v: &Value) -> String {
    let mut s = serde_json::to_string_pretty(v).unwrap();
    s.push('\n');
    s
}

#[test]
fn checked_in_pack_matches_the_generator() {
    let write = std::env::var_os("KILSAT_WRITE_PACK").is_some();
    for (path, value) in files() {
        if write {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, text(&value)).unwrap();
            continue;
        }
        let on_disk = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("{}: {e}; run with KILSAT_WRITE_PACK=1", path.display()));
        assert_eq!(
            on_disk,
            text(&value),
            "{} is stale; regenerate with KILSAT_WRITE_PACK=1",
            path.display()
        );
    }
}

#[test]
fn pack_loads_as_a_distribution_pack_and_assembles() {
    let (lib, warnings) = Library::load(&pack_root(), Policy::Distribution)
        .expect("the example pack is a valid distribution pack");
    assert!(warnings.is_empty(), "{warnings:?}");

    let location = assemble_location(&lib, LOCATION_ID, None, "s1").unwrap();
    assert!(!location.document.layers.is_empty());
    assert!(!location.document.lights.is_empty());
    assert!(location
        .anchors
        .iter()
        .any(|w| matches!(w.anchor, Anchor::Ground { .. })));
    assert!(location
        .anchors
        .iter()
        .any(|w| matches!(w.anchor, Anchor::Doorway { .. })));

    let set = assemble_set(&lib, SET_ID, None, "s1").unwrap();
    assert_eq!(set.cameras.len(), 2);
    assert_eq!(set.marks.len(), 2);
    // The set shows the same room as its location.
    assert_eq!(set.document.layers.len(), location.document.layers.len());
    // Deterministic across loads.
    let (lib2, _) = Library::load(&pack_root(), Policy::Distribution).unwrap();
    assert_eq!(
        assemble_set(&lib2, SET_ID, None, "s1").unwrap(),
        assemble_set(&lib, SET_ID, None, "s1").unwrap()
    );
}
