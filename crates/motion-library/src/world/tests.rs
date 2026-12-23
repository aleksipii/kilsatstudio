use super::*;
use crate::manifest::{Anchor, Depth};
use crate::room::{self, DoorSide, RoomSpec, TimeOfDay as RoomTime};
use motion_art::{Color, Document, Rect};

const WALL: Color = Color {
    r: 220,
    g: 214,
    b: 200,
    a: 255,
};
const FLOOR: Color = Color {
    r: 150,
    g: 120,
    b: 90,
    a: 255,
};

fn spec() -> RoomSpec {
    RoomSpec {
        width: 1920.0,
        height: 1080.0,
        floor_y: 700.0,
        wall: WALL,
        floor: FLOOR,
        windows: 2,
        time_of_day: RoomTime::Evening,
        door: DoorSide::Left,
    }
}

fn rect(x: f64, y: f64, width: f64, height: f64) -> Rect {
    Rect {
        x,
        y,
        width,
        height,
    }
}

fn sample() -> WorldModel {
    let mut m = WorldModel::try_from(&spec()).unwrap();
    m.environment.ambient = Some((WALL, 0.4));
    m.entities = vec![
        Entity {
            id: "lamp".into(),
            kind: EntityKind::Fixture,
            rect: rect(900.0, 400.0, 40.0, 60.0),
            depth: Depth::Mid,
            fill: Some(FLOOR),
            light: Some(EntityLight {
                color: WALL,
                radius: 300.0,
                intensity: 0.5,
            }),
        },
        Entity {
            id: "box".into(),
            kind: EntityKind::Prop,
            rect: rect(100.0, 800.0, 80.0, 80.0),
            depth: Depth::Near,
            fill: Some(WALL),
            light: None,
        },
    ];
    m
}

#[test]
fn room_spec_yields_semantic_zones_and_openings() {
    let m = WorldModel::try_from(&spec()).unwrap();
    let zones: Vec<_> = m.zones.iter().map(|z| (z.id.as_str(), z.kind)).collect();
    assert_eq!(
        zones,
        [
            ("room", ZoneKind::Room),
            ("wall", ZoneKind::Wall),
            ("floor", ZoneKind::Floor)
        ]
    );
    let openings: Vec<_> = m.openings.iter().map(|o| (o.id.as_str(), o.kind)).collect();
    assert_eq!(
        openings,
        [
            ("door", OpeningKind::Door),
            ("window_0", OpeningKind::Window),
            ("window_1", OpeningKind::Window)
        ]
    );
    let art = room::generate(&spec());
    let close = |a: Rect, b: Rect| {
        (a.x - b.x).abs() < 0.01
            && (a.y - b.y).abs() < 0.01
            && (a.width - b.width).abs() < 0.01
            && (a.height - b.height).abs() < 0.01
    };
    assert!(close(m.openings[0].rect, art.door.unwrap()));
    assert!(close(m.openings[1].rect, art.windows[0]));
    assert!(m.arcs.iter().any(|a| a.from == "wall" && a.to == "door"));
    assert_eq!(m.environment.time_of_day, motion_art::TimeOfDay::Evening);
}

#[test]
fn room_derived_view_matches_room_anchors() {
    let s = spec();
    let view = WorldModel::try_from(&s).unwrap().derive("scene").unwrap();
    let art = room::generate(&s);
    assert_eq!(view.windows.len(), art.windows.len());
    assert!((view.windows[0].x - art.windows[0].x).abs() < 0.01);
    let ground = view
        .anchors
        .iter()
        .find_map(|a| match a {
            Anchor::Ground { at, width, .. } => Some((at.y, *width)),
            _ => None,
        })
        .unwrap();
    assert_eq!(ground, (s.ground_y(), s.width));
    assert!(view.anchors.iter().any(
        |a| matches!(a, Anchor::Doorway { rect, .. } if (rect.x - art.door.unwrap().x).abs() < 0.01)
    ));
    assert_eq!(view.anchors.len(), 2, "windows get no anchor");
    let ids: Vec<_> = view.document.layers.iter().map(|l| l.id.as_str()).collect();
    assert_eq!(ids, ["floor", "wall"]);
}

#[test]
fn no_door_no_doorway() {
    let mut s = spec();
    s.door = DoorSide::None;
    let m = WorldModel::try_from(&s).unwrap();
    assert!(m.openings.iter().all(|o| o.kind == OpeningKind::Window));
    let v = m.derive("s").unwrap();
    assert_eq!(v.anchors.len(), 1);
}

#[test]
fn invalid_room_is_typed_error() {
    let mut s = spec();
    s.windows = 7;
    assert!(matches!(
        WorldModel::try_from(&s),
        Err(WorldError::InvalidRoom(_))
    ));
}

#[test]
fn derive_is_deterministic_and_sorted() {
    let m = sample();
    let a = m.derive("scene").unwrap();
    assert_eq!(a, m.derive("scene").unwrap());
    let ids: Vec<_> = a.document.layers.iter().map(|l| l.id.as_str()).collect();
    assert_eq!(ids, ["floor", "wall", "lamp", "box"]);
    let mut reversed = m.clone();
    reversed.entities.reverse();
    reversed.zones.reverse();
    reversed.openings.reverse();
    assert_eq!(a, reversed.derive("scene").unwrap());
    let lights: Vec<_> = a.document.lights.iter().map(|l| l.id.as_str()).collect();
    assert_eq!(lights, ["world/ambient", "world/lamp"]);
    a.document.validate().unwrap();
}

#[test]
fn serialization_round_trips_and_is_stable() {
    let m = sample();
    let json = m.to_json().unwrap();
    assert_eq!(json, m.to_json().unwrap());
    let back = WorldModel::from_json(&json).unwrap();
    assert_eq!(back, m);
    assert_eq!(back.to_json().unwrap(), json);
}

#[test]
fn minimal_json_uses_defaults() {
    let m =
        WorldModel::from_json(r#"{"schema_version":1,"id":"w","width":100,"height":100}"#).unwrap();
    assert!(m.zones.is_empty());
    assert_eq!(m.environment, Environment::default());
    let v = m.derive("s").unwrap();
    assert_eq!(v.document, Document::default());
}

#[test]
fn rejects_unknown_fields_and_bad_json() {
    assert!(matches!(
        WorldModel::from_json(r#"{"schema_version":1,"id":"w","width":1,"height":1,"x":1}"#),
        Err(WorldError::Serde(_))
    ));
    assert!(matches!(
        WorldModel::from_json("not json"),
        Err(WorldError::Serde(_))
    ));
}

#[test]
fn validation_error_paths() {
    let ok = sample();
    ok.validate().unwrap();

    let mut m = ok.clone();
    m.schema_version = 2;
    assert_eq!(
        m.validate(),
        Err(WorldError::UnsupportedVersion { found: 2 })
    );

    let mut m = ok.clone();
    m.entities[0].id = "wall".into();
    assert!(matches!(m.validate(), Err(WorldError::DuplicateId { .. })));

    for bad in ["", "has space", "ä", &"x".repeat(129)] {
        let mut m = ok.clone();
        m.entities[0].id = bad.into();
        assert!(
            matches!(m.validate(), Err(WorldError::InvalidId { .. })),
            "{bad:?}"
        );
    }

    let mut m = ok.clone();
    m.entities[0].rect.x = f64::NAN;
    assert!(matches!(m.validate(), Err(WorldError::InvalidRect { .. })));

    let mut m = ok.clone();
    m.entities[0].rect.width = 0.0;
    assert!(matches!(m.validate(), Err(WorldError::InvalidRect { .. })));

    let mut m = ok.clone();
    m.entities[0].rect = rect(1900.0, 0.0, 100.0, 10.0);
    assert!(matches!(m.validate(), Err(WorldError::InvalidRect { .. })));

    let mut m = ok.clone();
    m.width = f64::INFINITY;
    assert!(matches!(
        m.validate(),
        Err(WorldError::InvalidNumber { .. })
    ));

    let mut m = ok.clone();
    m.environment.location = Some(GeoPoint {
        latitude: 91.0,
        longitude: 0.0,
    });
    assert!(matches!(
        m.validate(),
        Err(WorldError::InvalidNumber { .. })
    ));
    m.environment.location = Some(GeoPoint {
        latitude: 60.0,
        longitude: f64::NAN,
    });
    assert!(m.validate().is_err());

    let mut m = ok.clone();
    m.environment.ambient = Some((WALL, 1.5));
    assert!(matches!(
        m.validate(),
        Err(WorldError::InvalidNumber { .. })
    ));

    let mut m = ok.clone();
    m.entities[0].light.as_mut().unwrap().intensity = 2.0;
    assert!(matches!(
        m.validate(),
        Err(WorldError::InvalidNumber { .. })
    ));

    let mut m = ok.clone();
    m.openings[0].host = "nope".into();
    assert!(matches!(
        m.validate(),
        Err(WorldError::UnknownReference { .. })
    ));
    m.openings[0].host = "floor".into();
    assert!(matches!(m.validate(), Err(WorldError::HostNotWall { .. })));

    let mut m = ok.clone();
    m.openings[0].rect = rect(0.0, 600.0, 50.0, 200.0);
    assert!(matches!(m.validate(), Err(WorldError::OutsideHost { .. })));

    let mut m = ok.clone();
    m.arcs[0].to = "ghost".into();
    assert!(matches!(
        m.validate(),
        Err(WorldError::UnknownReference { .. })
    ));
    let mut m = ok.clone();
    m.arcs[0].to = m.arcs[0].from.clone();
    assert!(matches!(m.validate(), Err(WorldError::SelfArc { .. })));
}

#[test]
fn count_limits() {
    let mut m =
        WorldModel::from_json(r#"{"schema_version":1,"id":"w","width":100,"height":100}"#).unwrap();
    m.entities = (0..=MAX_ENTITIES)
        .map(|i| Entity {
            id: format!("e{i}"),
            kind: EntityKind::Prop,
            rect: rect(0.0, 0.0, 1.0, 1.0),
            depth: Depth::Mid,
            fill: None,
            light: None,
        })
        .collect();
    assert!(matches!(
        m.validate(),
        Err(WorldError::TooMany { what: "entity", .. })
    ));
    m.entities.truncate(20);
    for e in &mut m.entities {
        e.light = Some(EntityLight {
            color: WALL,
            radius: 10.0,
            intensity: 0.5,
        });
    }
    assert!(matches!(
        m.validate(),
        Err(WorldError::TooMany { what: "light", .. })
    ));
    m.entities.truncate(15);
    m.derive("s").unwrap();
}

#[test]
fn legacy_artifacts_are_byte_identical() {
    // Documents and room specs without any world data keep their exact bytes
    // and the world module does not alter room generation.
    let legacy = r#"{"layers":[]}"#;
    let doc: Document = serde_json::from_str(legacy).unwrap();
    assert_eq!(serde_json::to_string(&doc).unwrap(), legacy);

    let s = spec();
    let json = serde_json::to_string(&s).unwrap();
    let before = room::generate(&s);
    let _ = WorldModel::try_from(&s).unwrap();
    assert_eq!(room::generate(&s), before);
    let back: RoomSpec = serde_json::from_str(&json).unwrap();
    assert_eq!(serde_json::to_string(&back).unwrap(), json);
    assert!(!json.contains("world"));
}

#[test]
fn scaling_multiplies_every_length_and_keeps_ids_and_relations() {
    let m = sample();
    let s = m.scaled(4.0).unwrap();
    assert_eq!((s.width, s.height), (m.width * 4.0, m.height * 4.0));
    assert_eq!(s.arcs, m.arcs);
    assert_eq!(s.environment, m.environment);
    for (a, b) in m.zones.iter().zip(&s.zones) {
        assert_eq!(a.id, b.id);
        assert_eq!(b.rect.width, a.rect.width * 4.0);
        assert_eq!(b.rect.x, a.rect.x * 4.0);
    }
    for (a, b) in m.entities.iter().zip(&s.entities) {
        assert_eq!(a.light.map(|l| l.radius * 4.0), b.light.map(|l| l.radius));
    }
    // Identity factor is exact, and the scaled model still derives.
    assert_eq!(m.scaled(1.0).unwrap(), m);
    s.derive("s").unwrap();
}

#[test]
fn scaling_rejects_bad_factors() {
    let m = sample();
    for bad in [0.0, -1.0, f64::NAN, f64::INFINITY, 1e300] {
        assert!(
            matches!(m.scaled(bad), Err(WorldError::InvalidNumber { .. })),
            "{bad}"
        );
    }
}

#[test]
fn scaling_a_generated_room_by_awkward_factors_stays_valid() {
    // Rounding at the world edge used to push rectangles a hair outside the
    // world (InvalidRect); snapped edges keep containment exact.
    let room = generate_room(&RoomProgram::server_room(), 20_261_222).unwrap();
    for target in [640.0, 1280.0, 1920.0, 2560.0, 3840.0, 1000.0 / 3.0] {
        let s = room.model.scaled(target / room.model.width).unwrap();
        s.validate().unwrap();
        s.derive("s").unwrap();
    }
}
