//! World data model and the `RoomSpec` conversion.
use super::validate::WorldError;
use crate::manifest::Depth;
use crate::room::{self, DoorSide, RoomSpec};
use motion_art::{Color, Rect, TimeOfDay};
use serde::{Deserialize, Serialize};

pub const WORLD_SCHEMA_VERSION: u32 = 1;
pub const MAX_ID_LEN: usize = 128;
pub const MAX_ENTITIES: usize = 512;
pub const MAX_ZONES: usize = 128;
pub const MAX_OPENINGS: usize = 128;
pub const MAX_ARCS: usize = 2048;

/// Persistent semantic description of one place. Ids are stable strings that
/// share one namespace across entities, zones, openings and arcs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorldModel {
    pub schema_version: u32,
    pub id: String,
    /// World extent in location-local units (origin top-left, y down).
    pub width: f64,
    pub height: f64,
    #[serde(default)]
    pub environment: Environment,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub zones: Vec<Zone>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub openings: Vec<Opening>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub entities: Vec<Entity>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub arcs: Vec<Arc>,
}

/// Minimal environment: where and when, a seed for later generators and an
/// optional ambient tint.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Environment {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<GeoPoint>,
    #[serde(default)]
    pub time_of_day: TimeOfDay,
    #[serde(default)]
    pub seed: u64,
    /// Ambient multiply tint `(color, strength 0..=1)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ambient: Option<(Color, f64)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeoPoint {
    /// Degrees, -90..=90.
    pub latitude: f64,
    /// Degrees, -180..=180.
    pub longitude: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ZoneKind {
    /// Enclosing space.
    Room,
    Wall,
    /// Standable floor; yields a ground anchor.
    Floor,
    /// Region actors must not enter.
    Blocked,
}

/// Semantic region. `fill` is the optional visual; the rect is the geometry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Zone {
    pub id: String,
    pub kind: ZoneKind,
    pub rect: Rect,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill: Option<Color>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OpeningKind {
    /// Yields a doorway anchor.
    Door,
    /// Display-free glass; deliberately yields no anchor.
    Window,
}

/// Door or window in the wall zone `host`; its rect must lie inside the host.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Opening {
    pub id: String,
    pub kind: OpeningKind,
    pub host: String,
    pub rect: Rect,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill: Option<Color>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntityKind {
    Prop,
    /// Furniture or fixture.
    Fixture,
}

/// Radial light emitted from the entity's rect centre.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EntityLight {
    pub color: Color,
    pub radius: f64,
    /// 0..=1.
    pub intensity: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entity {
    pub id: String,
    pub kind: EntityKind,
    pub rect: Rect,
    pub depth: Depth,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill: Option<Color>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub light: Option<EntityLight>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArcKind {
    Contains,
    Adjacent,
    /// Traversable link (e.g. between rooms through a door).
    Connects,
    Supports,
}

/// Directed relation between two existing ids.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Arc {
    pub id: String,
    pub kind: ArcKind,
    pub from: String,
    pub to: String,
}

impl WorldModel {
    pub fn to_json(&self) -> Result<String, WorldError> {
        serde_json::to_string(self).map_err(|e| WorldError::Serde(e.to_string()))
    }
    /// Parse and validate.
    pub fn from_json(text: &str) -> Result<Self, WorldError> {
        let model: Self =
            serde_json::from_str(text).map_err(|e| WorldError::Serde(e.to_string()))?;
        model.validate()?;
        Ok(model)
    }
}

/// Snap to 1/64 unit so derived geometry is binary-exact and survives a JSON
/// round trip bit-for-bit.
pub(super) fn quantize(v: f64) -> f64 {
    (v * 64.0).round() / 64.0
}
fn quantize_rect(r: Rect) -> Rect {
    Rect {
        x: quantize(r.x),
        y: quantize(r.y),
        width: quantize(r.width),
        height: quantize(r.height),
    }
}

impl TryFrom<&RoomSpec> for WorldModel {
    type Error = WorldError;
    /// A room becomes a `room` zone containing `wall` and `floor` zones, plus
    /// `door` and `window_<i>` openings hosted by the wall (opening geometry is
    /// quantized to 1/64 unit). The door and
    /// windows are linked to the wall by `contains` arcs.
    fn try_from(spec: &RoomSpec) -> Result<Self, WorldError> {
        spec.validate()
            .map_err(|e| WorldError::InvalidRoom(e.to_string()))?;
        let art = room::generate(spec);
        let (w, h, f) = (spec.width, spec.height, spec.floor_y);
        let r = |x, y, width, height| Rect {
            x,
            y,
            width,
            height,
        };
        let zone = |id: &str, kind, rect, fill| Zone {
            id: id.to_owned(),
            kind,
            rect,
            fill,
        };
        let mut model = WorldModel {
            schema_version: WORLD_SCHEMA_VERSION,
            id: "world".into(),
            width: w,
            height: h,
            environment: Environment {
                time_of_day: match spec.time_of_day {
                    room::TimeOfDay::Day => TimeOfDay::Day,
                    room::TimeOfDay::Evening => TimeOfDay::Evening,
                    room::TimeOfDay::Night => TimeOfDay::Night,
                },
                ..Environment::default()
            },
            zones: vec![
                zone("room", ZoneKind::Room, r(0.0, 0.0, w, h), None),
                zone("wall", ZoneKind::Wall, r(0.0, 0.0, w, f), Some(spec.wall)),
                zone(
                    "floor",
                    ZoneKind::Floor,
                    r(0.0, f, w, h - f),
                    Some(spec.floor),
                ),
            ],
            openings: Vec::new(),
            entities: Vec::new(),
            arcs: Vec::new(),
        };
        let mut contain = |to: &str| {
            model.arcs.push(Arc {
                id: format!("contains_{to}"),
                kind: ArcKind::Contains,
                from: if to == "wall" || to == "floor" {
                    "room".into()
                } else {
                    "wall".into()
                },
                to: to.to_owned(),
            });
        };
        contain("wall");
        contain("floor");
        let mut openings = Vec::new();
        if let (Some(rect), true) = (art.door, spec.door != DoorSide::None) {
            openings.push(("door".to_owned(), OpeningKind::Door, quantize_rect(rect)));
        }
        for (i, rect) in art.windows.iter().enumerate() {
            openings.push((
                format!("window_{i}"),
                OpeningKind::Window,
                quantize_rect(*rect),
            ));
        }
        for (id, kind, rect) in openings {
            contain(&id);
            model.openings.push(Opening {
                id,
                kind,
                host: "wall".into(),
                rect,
                fill: None,
            });
        }
        model.arcs.push(Arc {
            id: "wall_floor".into(),
            kind: ArcKind::Adjacent,
            from: "wall".into(),
            to: "floor".into(),
        });
        model.validate()?;
        Ok(model)
    }
}
