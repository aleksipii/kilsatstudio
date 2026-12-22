//! Room programs and the room generator (workstream W2).
//!
//! A [`RoomProgram`] is a table row: size range, door/window counts and the
//! furniture to place with its hard [`Rule`]s and soft [`Goal`]s.
//! [`generate_room`] turns a program and a seed into a [`WorldModel`] (top-down
//! plan, units are metres, walls 0.25 thick) plus a conflict report.
use super::model::{
    quantize, Arc, ArcKind, Entity, EntityLight, Environment, Opening, OpeningKind, WorldModel,
    Zone, ZoneKind, WORLD_SCHEMA_VERSION,
};
use super::nav::DEFAULT_CELL;
use super::placement::{place, to_entity, Conflict, ConflictCode, Rng, Severity};
use super::validate::WorldError;
use motion_art::{Color, Rect};

/// Wall thickness in world units.
pub const WALL_THICKNESS: f64 = 0.25;
/// Window width in world units.
pub const WINDOW_WIDTH: f64 = 1.5;
/// Distance kept between an opening and a room corner.
const CORNER_MARGIN: f64 = 1.0;
pub const MAX_FURNITURE_KINDS: usize = 32;
pub const MAX_INSTANCES: u32 = 64;
pub const MAX_WINDOWS: u32 = 6;

/// Hard constraint: a candidate violating it is discarded.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Rule {
    /// Free space around the item towards other furniture (units). Joinable
    /// items of one kind may still touch edge to edge.
    MinGap(f64),
    /// A gap to the floor edge is either zero or at least this wide (no
    /// unusable slivers behind furniture).
    NoSliver(f64),
    /// Stay this far away from windows.
    KeepFromWindows(f64),
}

/// Soft goal with a weight; scored, never filtering.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Goal {
    AgainstWall(f64),
    FarFromDoor(f64),
    NearDoor(f64),
    /// Prefer joining or aligning with earlier items of the same kind.
    AlignRow(f64),
    Centred(f64),
}

#[derive(Debug, Clone, PartialEq)]
pub struct FurnitureSpec {
    /// Id prefix; instances are `<kind>_00`, `<kind>_01`, ...
    pub kind: String,
    /// Footprint `(width, depth)` in units (multiples of the grid cell).
    pub size: (f64, f64),
    pub min: u32,
    pub max: u32,
    /// Same-kind items may sit edge to edge (rack rows).
    pub joinable: bool,
    pub rules: Vec<Rule>,
    pub goals: Vec<Goal>,
    pub fill: Color,
    pub light: Option<EntityLight>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoomKind {
    ServerRoom,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoomProgram {
    pub kind: RoomKind,
    pub id: String,
    /// Interior floor size range `(width, depth)`.
    pub min_size: (f64, f64),
    pub max_size: (f64, f64),
    pub door_width: f64,
    /// Number of windows (placed on the walls without the door).
    pub windows: u32,
    pub wall: Color,
    pub floor: Color,
    pub furniture: Vec<FurnitureSpec>,
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum InteriorError {
    #[error("invalid room program: {0}")]
    InvalidProgram(String),
    #[error(transparent)]
    World(#[from] WorldError),
}

/// A generated room and its conflict report (errors mean the program could not
/// be satisfied; the model is still structurally valid).
#[derive(Debug, Clone, PartialEq)]
pub struct GeneratedRoom {
    pub model: WorldModel,
    pub conflicts: Vec<Conflict>,
}

impl GeneratedRoom {
    pub fn has_errors(&self) -> bool {
        self.conflicts.iter().any(|c| c.severity == Severity::Error)
    }
}

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color { r, g, b, a: 255 }
}

impl RoomProgram {
    /// Data-centre server room: rack rows against the walls, a cooling unit and
    /// an operator desk near the entrance.
    pub fn server_room() -> RoomProgram {
        let spec =
            |kind: &str, size, min, max, joinable, rules, goals, fill, light| FurnitureSpec {
                kind: kind.to_owned(),
                size,
                min,
                max,
                joinable,
                rules,
                goals,
                fill,
                light,
            };
        RoomProgram {
            kind: RoomKind::ServerRoom,
            id: "server_room".into(),
            min_size: (8.0, 6.0),
            max_size: (14.0, 10.0),
            door_width: 1.25,
            windows: 0,
            wall: rgb(200, 204, 208),
            floor: rgb(90, 96, 104),
            furniture: vec![
                spec(
                    "rack",
                    (0.75, 1.25),
                    4,
                    10,
                    true,
                    vec![
                        Rule::MinGap(1.0),
                        Rule::NoSliver(1.0),
                        Rule::KeepFromWindows(1.0),
                    ],
                    vec![
                        Goal::AgainstWall(3.0),
                        Goal::AlignRow(2.0),
                        Goal::FarFromDoor(1.0),
                    ],
                    rgb(40, 44, 52),
                    None,
                ),
                spec(
                    "cooling",
                    (1.0, 0.75),
                    1,
                    2,
                    false,
                    vec![Rule::MinGap(1.0), Rule::NoSliver(1.0)],
                    vec![Goal::AgainstWall(3.0)],
                    rgb(150, 170, 190),
                    None,
                ),
                spec(
                    "console",
                    (1.5, 0.75),
                    1,
                    1,
                    false,
                    vec![Rule::MinGap(1.0), Rule::NoSliver(1.0)],
                    vec![Goal::NearDoor(3.0), Goal::AgainstWall(1.0)],
                    rgb(110, 90, 70),
                    Some(EntityLight {
                        color: rgb(120, 200, 255),
                        radius: 3.0,
                        intensity: 0.4,
                    }),
                ),
            ],
        }
    }

    pub fn validate(&self) -> Result<(), InteriorError> {
        let bad = |m: String| Err(InteriorError::InvalidProgram(m));
        let ok = |v: f64| v.is_finite() && v > 0.0 && v <= 1000.0;
        let on_grid = |v: f64| ((v / DEFAULT_CELL).round() * DEFAULT_CELL - v).abs() < 1e-9;
        for (name, v) in [
            ("min_size.0", self.min_size.0),
            ("min_size.1", self.min_size.1),
            ("max_size.0", self.max_size.0),
            ("max_size.1", self.max_size.1),
            ("door_width", self.door_width),
        ] {
            if !ok(v) || !on_grid(v) {
                return bad(format!(
                    "{name} must be a positive multiple of {DEFAULT_CELL}"
                ));
            }
        }
        if self.min_size.0 > self.max_size.0 || self.min_size.1 > self.max_size.1 {
            return bad("min_size exceeds max_size".into());
        }
        if self.min_size.0.min(self.min_size.1) < 2.0 * CORNER_MARGIN + self.door_width {
            return bad("rooms must be wide enough for a door and corner margins".into());
        }
        if self.windows > MAX_WINDOWS {
            return bad(format!("at most {MAX_WINDOWS} windows"));
        }
        if self.furniture.len() > MAX_FURNITURE_KINDS {
            return bad(format!("at most {MAX_FURNITURE_KINDS} furniture kinds"));
        }
        let mut kinds = std::collections::BTreeSet::new();
        for f in &self.furniture {
            let id_ok = !f.kind.is_empty()
                && f.kind.len() <= 64
                && f.kind
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_');
            if !id_ok || !kinds.insert(f.kind.as_str()) {
                return bad(format!(
                    "furniture kind {:?} is empty, malformed or duplicated",
                    f.kind
                ));
            }
            if !ok(f.size.0) || !ok(f.size.1) || !on_grid(f.size.0) || !on_grid(f.size.1) {
                return bad(format!(
                    "{}: size must be a positive multiple of {DEFAULT_CELL}",
                    f.kind
                ));
            }
            if f.min > f.max || f.max > MAX_INSTANCES {
                return bad(format!("{}: need min <= max <= {MAX_INSTANCES}", f.kind));
            }
            let nums = f.rules.iter().map(|r| match r {
                Rule::MinGap(v) | Rule::NoSliver(v) | Rule::KeepFromWindows(v) => *v,
            });
            let weights = f.goals.iter().map(|g| match g {
                Goal::AgainstWall(v)
                | Goal::FarFromDoor(v)
                | Goal::NearDoor(v)
                | Goal::AlignRow(v)
                | Goal::Centred(v) => *v,
            });
            if nums
                .chain(weights)
                .any(|v| !v.is_finite() || !(0.0..=1000.0).contains(&v))
            {
                return bad(format!(
                    "{}: rule and goal numbers must be finite and non-negative",
                    f.kind
                ));
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy)]
enum Side {
    North,
    East,
    South,
    West,
}
const SIDES: [Side; 4] = [Side::North, Side::East, Side::South, Side::West];

fn snap(v: f64) -> f64 {
    quantize((v / DEFAULT_CELL).round() * DEFAULT_CELL)
}

/// Opening rectangle of `width` on `side`, `offset` along the interior edge.
fn opening_rect(side: Side, w: f64, h: f64, offset: f64, width: f64) -> Rect {
    let t = WALL_THICKNESS;
    match side {
        Side::North => Rect {
            x: t + offset,
            y: 0.0,
            width,
            height: t,
        },
        Side::South => Rect {
            x: t + offset,
            y: h - t,
            width,
            height: t,
        },
        Side::West => Rect {
            x: 0.0,
            y: t + offset,
            width: t,
            height: width,
        },
        Side::East => Rect {
            x: w - t,
            y: t + offset,
            width: t,
            height: width,
        },
    }
}

fn wall_id(side: Side) -> &'static str {
    match side {
        Side::North => "wall_n",
        Side::East => "wall_e",
        Side::South => "wall_s",
        Side::West => "wall_w",
    }
}

/// Generate a room from `program` and `seed`. Same inputs, same model.
pub fn generate_room(program: &RoomProgram, seed: u64) -> Result<GeneratedRoom, InteriorError> {
    program.validate()?;
    let mut rng = Rng(seed);
    let cells = |lo: f64, hi: f64, rng: &mut Rng| {
        let n = ((hi - lo) / DEFAULT_CELL).round() as u64;
        lo + rng.below(n + 1) as f64 * DEFAULT_CELL
    };
    let iw = cells(program.min_size.0, program.max_size.0, &mut rng);
    let ih = cells(program.min_size.1, program.max_size.1, &mut rng);
    let t = WALL_THICKNESS;
    let (w, h) = (iw + 2.0 * t, ih + 2.0 * t);
    let floor = Rect {
        x: t,
        y: t,
        width: iw,
        height: ih,
    };
    let mut conflicts: Vec<Conflict> = Vec::new();

    let zone = |id: &str, kind, rect, fill| Zone {
        id: id.to_owned(),
        kind,
        rect,
        fill,
    };
    let wall = Some(program.wall);
    let mut model = WorldModel {
        schema_version: WORLD_SCHEMA_VERSION,
        id: program.id.clone(),
        width: w,
        height: h,
        environment: Environment {
            seed,
            ..Environment::default()
        },
        zones: vec![
            zone(
                "room",
                ZoneKind::Room,
                Rect {
                    x: 0.0,
                    y: 0.0,
                    width: w,
                    height: h,
                },
                None,
            ),
            zone("floor", ZoneKind::Floor, floor, Some(program.floor)),
            zone(
                "wall_n",
                ZoneKind::Wall,
                Rect {
                    x: 0.0,
                    y: 0.0,
                    width: w,
                    height: t,
                },
                wall,
            ),
            zone(
                "wall_s",
                ZoneKind::Wall,
                Rect {
                    x: 0.0,
                    y: h - t,
                    width: w,
                    height: t,
                },
                wall,
            ),
            zone(
                "wall_w",
                ZoneKind::Wall,
                Rect {
                    x: 0.0,
                    y: t,
                    width: t,
                    height: ih,
                },
                wall,
            ),
            zone(
                "wall_e",
                ZoneKind::Wall,
                Rect {
                    x: w - t,
                    y: t,
                    width: t,
                    height: ih,
                },
                wall,
            ),
        ],
        openings: Vec::new(),
        entities: Vec::new(),
        arcs: Vec::new(),
    };

    // Door: one wall, offset at least CORNER_MARGIN from the corners.
    let door_side = SIDES[rng.below(4) as usize];
    let edge = |s: Side| {
        if matches!(s, Side::North | Side::South) {
            iw
        } else {
            ih
        }
    };
    let along = |len: f64, width: f64, frac: Option<f64>, rng: &mut Rng| -> Option<f64> {
        let (lo, hi) = (CORNER_MARGIN, len - CORNER_MARGIN - width);
        if hi < lo {
            return None;
        }
        Some(match frac {
            Some(f) => snap((len * f - 0.5 * width).clamp(lo, hi)),
            None => cells(lo, snap(hi - 1e-9).min(hi), rng),
        })
    };
    let mut doors = Vec::new();
    let door_off = along(edge(door_side), program.door_width, None, &mut rng);
    match door_off {
        Some(off) => {
            let rect = opening_rect(door_side, w, h, off, program.door_width);
            model.openings.push(Opening {
                id: "door".into(),
                kind: OpeningKind::Door,
                host: wall_id(door_side).into(),
                rect,
                fill: Some(rgb(120, 80, 50)),
            });
            doors.push(rect);
        }
        None => conflicts.push(Conflict {
            severity: Severity::Error,
            code: ConflictCode::OpeningDoesNotFit,
            subject: "door".into(),
            detail: "wall too short for the door".into(),
        }),
    }

    // Windows: only on the walls without the door, spread evenly per wall.
    let start = rng.below(3) as usize;
    let others: Vec<Side> = SIDES
        .iter()
        .copied()
        .filter(|s| wall_id(*s) != wall_id(door_side))
        .collect();
    let mut per_wall = [0usize; 3];
    for i in 0..program.windows as usize {
        per_wall[(start + i) % 3] += 1;
    }
    let mut windows = Vec::new();
    let mut index = 0;
    for (k, side) in others.iter().enumerate() {
        for j in 0..per_wall[k] {
            let c = per_wall[k];
            let id = format!("window_{index}");
            index += 1;
            let frac = (j + 1) as f64 / (c + 1) as f64;
            match along(edge(*side), WINDOW_WIDTH, Some(frac), &mut rng) {
                Some(off) => {
                    let rect = opening_rect(*side, w, h, off, WINDOW_WIDTH);
                    model.openings.push(Opening {
                        id,
                        kind: OpeningKind::Window,
                        host: wall_id(*side).into(),
                        rect,
                        fill: Some(rgb(170, 210, 235)),
                    });
                    windows.push(rect);
                }
                None => conflicts.push(Conflict {
                    severity: Severity::Error,
                    code: ConflictCode::OpeningDoesNotFit,
                    subject: id,
                    detail: "wall too short for the window".into(),
                }),
            }
        }
    }
    // Overlapping windows on one wall (very short walls) are reported, not hidden.
    for i in 0..windows.len() {
        for j in (i + 1)..windows.len() {
            if super::nav::overlaps(&windows[i], &windows[j]) {
                conflicts.push(Conflict {
                    severity: Severity::Error,
                    code: ConflictCode::OpeningDoesNotFit,
                    subject: format!("window_{i}"),
                    detail: format!("overlaps window_{j}"),
                });
            }
        }
    }

    let placement = place(program, &floor, &doors, &windows, seed);
    conflicts.extend(placement.conflicts.iter().cloned());
    for p in &placement.items {
        let spec = program
            .furniture
            .iter()
            .find(|s| s.kind == p.kind)
            .expect("placed kind comes from the program");
        let e: Entity = to_entity(p, spec);
        model.arcs.push(Arc {
            id: format!("contains_{}", e.id),
            kind: ArcKind::Contains,
            from: "room".into(),
            to: e.id.clone(),
        });
        model.entities.push(e);
    }
    for (parent, id) in [
        ("room", "floor"),
        ("room", "wall_n"),
        ("room", "wall_s"),
        ("room", "wall_w"),
        ("room", "wall_e"),
    ] {
        model.arcs.push(Arc {
            id: format!("contains_{id}"),
            kind: ArcKind::Contains,
            from: parent.into(),
            to: id.into(),
        });
    }
    let hosted: Vec<(String, String)> = model
        .openings
        .iter()
        .map(|o| (o.host.clone(), o.id.clone()))
        .collect();
    for (host, id) in hosted {
        model.arcs.push(Arc {
            id: format!("contains_{id}"),
            kind: ArcKind::Contains,
            from: host,
            to: id,
        });
    }
    model.validate()?;
    conflicts.sort();
    Ok(GeneratedRoom { model, conflicts })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::Anchor;
    use crate::world::nav::{overlaps, path_length, NavGrid, VisibilityGraph};
    use crate::world::placement::{audit, door_geometry};
    use crate::world::{EntityKind, WorldModel};

    fn errors(room: &GeneratedRoom) -> Vec<&Conflict> {
        room.conflicts
            .iter()
            .filter(|c| c.severity == Severity::Error)
            .collect()
    }

    fn floor_of(m: &WorldModel) -> Rect {
        m.zones.iter().find(|z| z.id == "floor").unwrap().rect
    }

    fn door_approach(m: &WorldModel) -> (f64, f64) {
        let d = m.openings.iter().find(|o| o.id == "door").unwrap();
        door_geometry(&d.rect, &floor_of(m)).unwrap().1
    }

    #[test]
    fn thousand_seeds_are_structurally_sound() {
        let program = RoomProgram::server_room();
        for seed in 0..1000u64 {
            let room = generate_room(&program, seed).unwrap();
            let m = &room.model;
            assert!(
                errors(&room).is_empty(),
                "seed {seed}: {:?}",
                room.conflicts
            );
            assert_eq!(
                audit(m)
                    .iter()
                    .filter(|c| c.severity == Severity::Error)
                    .count(),
                0,
                "seed {seed}"
            );
            let floor = floor_of(m);
            let racks = m
                .entities
                .iter()
                .filter(|e| e.id.starts_with("rack_"))
                .count();
            assert!((4..=10).contains(&racks), "seed {seed}: {racks} racks");
            for (i, a) in m.entities.iter().enumerate() {
                assert!(a.rect.x >= floor.x && a.rect.y >= floor.y, "seed {seed}");
                assert!(
                    a.rect.x + a.rect.width <= floor.x + floor.width,
                    "seed {seed}"
                );
                assert!(
                    a.rect.y + a.rect.height <= floor.y + floor.height,
                    "seed {seed}"
                );
                for b in &m.entities[i + 1..] {
                    assert!(
                        !overlaps(&a.rect, &b.rect),
                        "seed {seed}: {} x {}",
                        a.id,
                        b.id
                    );
                }
                for v in [a.rect.x, a.rect.y, a.rect.width, a.rect.height] {
                    assert_eq!(v, (v * 64.0).round() / 64.0, "seed {seed}: not quantised");
                }
            }
            // Door not blocked: the keep-clear strip holds no furniture.
            let door = m.openings.iter().find(|o| o.id == "door").unwrap();
            let (clear, approach) = door_geometry(&door.rect, &floor).unwrap();
            assert!(
                m.entities.iter().all(|e| !overlaps(&e.rect, &clear)),
                "seed {seed}"
            );
            let grid = NavGrid::from_model(m, 0.25);
            let start = grid.cell_of(approach).unwrap();
            assert!(grid.is_walkable(start.0, start.1), "seed {seed}");
            // Every fixture reachable: a route exists to a cell beside it.
            let reach = grid.reachable_from(start);
            for e in &m.entities {
                assert!(
                    grid.rect_accessible(&reach, &e.rect),
                    "seed {seed}: {}",
                    e.id
                );
            }
            // The derived view yields the doorway and ground anchors.
            let view = m.derive("s").unwrap();
            assert!(view
                .anchors
                .iter()
                .any(|a| matches!(a, Anchor::Doorway { .. })));
            assert!(view
                .anchors
                .iter()
                .any(|a| matches!(a, Anchor::Ground { .. })));
        }
    }

    #[test]
    fn same_input_same_model_and_routes() {
        let program = RoomProgram::server_room();
        for seed in [0u64, 7, 42, 999] {
            let a = generate_room(&program, seed).unwrap();
            let b = generate_room(&program, seed).unwrap();
            assert_eq!(a, b);
            assert_eq!(a.model.to_json().unwrap(), b.model.to_json().unwrap());
            let ga = NavGrid::from_model(&a.model, 0.25);
            let gb = NavGrid::from_model(&b.model, 0.25);
            let from = door_approach(&a.model);
            let target = {
                let e = a.model.entities.last().unwrap();
                (e.rect.x + e.rect.width + 0.125, e.rect.y + 0.125)
            };
            assert_eq!(ga.find_path(from, target), gb.find_path(from, target));
        }
        let differs = (1..20u64).any(|s| {
            generate_room(&program, s).unwrap().model != generate_room(&program, 0).unwrap().model
        });
        assert!(differs, "the seed must matter");
    }

    #[test]
    fn grid_and_visibility_routes_agree() {
        let program = RoomProgram::server_room();
        for seed in (0..1000u64).step_by(25) {
            let room = generate_room(&program, seed).unwrap();
            let grid = NavGrid::from_model(&room.model, 0.25);
            let graph = VisibilityGraph::build(&grid);
            assert!(graph.node_count() > 0);
            let from = door_approach(&room.model);
            for e in &room.model.entities {
                // Stand on the first walkable cell beside the entity's corners.
                let reach = grid.reachable_from(grid.cell_of(from).unwrap());
                let spots = [
                    (e.rect.x - 0.125, e.rect.y - 0.125),
                    (e.rect.x + e.rect.width + 0.125, e.rect.y - 0.125),
                    (e.rect.x - 0.125, e.rect.y + e.rect.height + 0.125),
                    (
                        e.rect.x + e.rect.width + 0.125,
                        e.rect.y + e.rect.height + 0.125,
                    ),
                ];
                let Some(to) = spots.into_iter().find(|p| {
                    grid.cell_of(*p)
                        .is_some_and(|(c, r)| grid.is_reached(&reach, c, r))
                }) else {
                    continue;
                };
                let a = grid.find_path(from, to).expect("grid route");
                let b = graph.find_path(&grid, from, to).expect("visibility route");
                assert_eq!(a.first(), b.first());
                assert_eq!(a.last(), b.last());
                assert!(
                    path_length(&b) <= path_length(&a) + 1e-9,
                    "seed {seed} {}",
                    e.id
                );
                // Same input, same route.
                assert_eq!(b, graph.find_path(&grid, from, to).unwrap());
            }
        }
    }

    #[test]
    fn windows_follow_rules() {
        let mut program = RoomProgram::server_room();
        program.windows = 3;
        for seed in 0..200u64 {
            let room = generate_room(&program, seed).unwrap();
            assert!(
                errors(&room).is_empty(),
                "seed {seed}: {:?}",
                room.conflicts
            );
            let m = &room.model;
            let door = m.openings.iter().find(|o| o.id == "door").unwrap();
            let windows: Vec<_> = m
                .openings
                .iter()
                .filter(|o| o.id.starts_with("window_"))
                .collect();
            assert_eq!(windows.len(), 3);
            for w in &windows {
                assert_ne!(w.host, door.host, "seed {seed}: window on the door wall");
                assert!(!overlaps(&w.rect, &door.rect));
            }
            for e in m.entities.iter().filter(|e| e.id.starts_with("rack_")) {
                for w in &windows {
                    let grown = Rect {
                        x: e.rect.x - 1.0,
                        y: e.rect.y - 1.0,
                        width: e.rect.width + 2.0,
                        height: e.rect.height + 2.0,
                    };
                    assert!(
                        !overlaps(&grown, &w.rect),
                        "seed {seed}: rack too near a window"
                    );
                }
            }
        }
    }

    #[test]
    fn impossible_programs_are_reported_not_panicked() {
        let mut program = RoomProgram::server_room();
        program.furniture[0].min = 40;
        program.furniture[0].max = 40;
        let room = generate_room(&program, 3).unwrap();
        assert!(room.has_errors());
        assert!(room
            .conflicts
            .iter()
            .any(|c| c.code == ConflictCode::BelowMinimum && c.subject == "rack"));
        assert!(room
            .conflicts
            .iter()
            .any(|c| c.code == ConflictCode::ItemUnplaceable));
        // The model itself stays valid and conflict-free of overlaps.
        assert!(audit(&room.model)
            .iter()
            .all(|c| c.code != ConflictCode::Overlap));
    }

    #[test]
    fn invalid_programs_are_rejected() {
        let ok = RoomProgram::server_room();
        let mut p = ok.clone();
        p.min_size.0 = f64::NAN;
        assert!(matches!(
            generate_room(&p, 0),
            Err(InteriorError::InvalidProgram(_))
        ));
        let mut p = ok.clone();
        p.min_size = (20.0, 20.0);
        assert!(generate_room(&p, 0).is_err());
        let mut p = ok.clone();
        p.furniture[0].size = (0.3, 1.0);
        assert!(generate_room(&p, 0).is_err());
        let mut p = ok.clone();
        p.furniture[1].kind = p.furniture[0].kind.clone();
        assert!(generate_room(&p, 0).is_err());
        let mut p = ok;
        p.furniture[0].rules.push(Rule::MinGap(f64::INFINITY));
        assert!(generate_room(&p, 0).is_err());
    }

    #[test]
    fn audit_reports_conflicts() {
        let room = generate_room(&RoomProgram::server_room(), 5).unwrap();
        assert!(audit(&room.model).is_empty());

        // Blocking the door approach.
        let mut m = room.model.clone();
        let (ax, ay) = door_approach(&m);
        m.entities.push(Entity {
            id: "crate".into(),
            kind: EntityKind::Prop,
            rect: Rect {
                x: ax - 0.125,
                y: ay - 0.125,
                width: 0.25,
                height: 0.25,
            },
            depth: crate::manifest::Depth::Mid,
            fill: None,
            light: None,
        });
        let report = audit(&m);
        assert!(
            report.iter().any(|c| c.code == ConflictCode::DoorBlocked),
            "{report:?}"
        );

        // Overlap and off-floor fixtures.
        let mut m = room.model.clone();
        let mut twin = m.entities[0].clone();
        twin.id = "twin".into();
        m.entities.push(twin);
        m.entities[1].rect.x = 0.0;
        let report = audit(&m);
        assert!(report.iter().any(|c| c.code == ConflictCode::Overlap));
        assert!(report.iter().any(|c| c.code == ConflictCode::OutsideFloor));
        let mut sorted = report.clone();
        sorted.sort();
        assert_eq!(report, sorted, "reports are sorted");
    }

    #[test]
    fn walled_off_fixture_is_unreachable() {
        let room = generate_room(&RoomProgram::server_room(), 11).unwrap();
        let mut m = room.model.clone();
        let target = m.entities[0].rect;
        // Fence the first fixture in with four props that leave no access.
        let g = 0.25;
        let fence = [
            (target.x - g, target.y - g, target.width + 2.0 * g, g),
            (
                target.x - g,
                target.y + target.height,
                target.width + 2.0 * g,
                g,
            ),
            (target.x - g, target.y, g, target.height),
            (target.x + target.width, target.y, g, target.height),
        ];
        for (i, (x, y, width, height)) in fence.into_iter().enumerate() {
            m.entities.push(Entity {
                id: format!("fence_{i}"),
                kind: EntityKind::Prop,
                rect: Rect {
                    x,
                    y,
                    width,
                    height,
                },
                depth: crate::manifest::Depth::Mid,
                fill: None,
                light: None,
            });
        }
        let report = audit(&m);
        assert!(
            report
                .iter()
                .any(|c| c.code == ConflictCode::Unreachable && c.subject == m.entities[0].id),
            "{report:?}"
        );
    }

    #[test]
    fn legacy_room_spec_still_builds_a_navigable_model() {
        use crate::room::{DoorSide, RoomSpec, TimeOfDay};
        let spec = RoomSpec {
            width: 1920.0,
            height: 1080.0,
            floor_y: 700.0,
            wall: Color {
                r: 220,
                g: 214,
                b: 200,
                a: 255,
            },
            floor: Color {
                r: 150,
                g: 120,
                b: 90,
                a: 255,
            },
            windows: 2,
            time_of_day: TimeOfDay::Day,
            door: DoorSide::Left,
        };
        let m = WorldModel::try_from(&spec).unwrap();
        let grid = NavGrid::from_model(&m, 16.0);
        assert!(grid.walkable_count() > 0);
        let path = grid.find_path((100.0, 800.0), (1500.0, 900.0)).unwrap();
        assert!(path.len() > 1);
    }

    #[test]
    fn centred_tie_break_prefers_lowest_position() {
        // A square item with a symmetric goal: four equally good positions
        // exist by symmetry; the lowest (y, x) must win, every time.
        let mut program = RoomProgram::server_room();
        program.min_size = (8.0, 8.0);
        program.max_size = (8.0, 8.0);
        program.furniture = vec![FurnitureSpec {
            kind: "pillar".into(),
            size: (1.0, 1.0),
            min: 1,
            max: 1,
            joinable: false,
            rules: vec![],
            goals: vec![Goal::AgainstWall(1.0)],
            fill: rgb(1, 2, 3),
            light: None,
        }];
        let a = generate_room(&program, 1).unwrap();
        let b = generate_room(&program, 2).unwrap();
        let (ra, rb) = (a.model.entities[0].rect, b.model.entities[0].rect);
        // Against a wall in the top-left corner of the floor: smallest y, then x.
        assert_eq!((ra.x, ra.y), (0.25, 0.25));
        assert_eq!((rb.x, rb.y), (0.25, 0.25));
    }
}
