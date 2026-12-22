//! Massing, roofs and multi-storey assembly (W5).
//!
//! [`generate_building`] stacks one [`FloorPlan`] per storey inside a shared
//! footprint, links consecutive storeys with a straight stair designed by
//! [`stairs`](super::stairs) (position chosen so that W2's
//! [`audit`](super::audit) stays clean on both levels), and adds a
//! [`Massing`] and a flat or gable [`Roof`]. Everything is deterministic in
//! `(program, seed)`; roof pitch is a rise-per-run ratio so no trigonometry
//! (and no platform-dependent maths) is involved.
use super::model::{Arc, ArcKind, Entity, EntityKind, WorldModel, Zone, ZoneKind};
use super::nav::overlaps;
use super::placement::{audit, door_geometry, Severity};
use super::plan::{
    generate_plan_ex, offset_rect, BuildingError, FloorPlan, PlanProgram, RoomUse, GRID,
};
use super::stairs::{check_headroom, design_stair, StairDesign};
use crate::manifest::Depth;
use motion_art::Rect;
use serde::{Deserialize, Serialize};

pub const MAX_LEVELS: usize = 4;
/// Landing depth kept free at both ends of a flight.
pub const LANDING: f64 = 1.0;
/// Upper-storey layouts tried for a stair before giving up.
pub const UPPER_VARIANTS: u64 = 8;
const MAX_STAIR_AUDITS: usize = 60;

fn q(v: f64) -> f64 {
    (v * 64.0).round() / 64.0
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoofSpec {
    /// Flat roof with a parapet of the given height (0..=1.5 m).
    Flat { parapet: f64 },
    /// Gable roof; `pitch` is rise per unit of run (0.25..=1.5), `overhang`
    /// the eaves projection in metres (0..=1.5).
    Gable { pitch: f64, overhang: f64 },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BuildingProgram {
    pub plan: PlanProgram,
    /// Storeys (1..=4).
    pub levels: usize,
    /// Floor-to-floor height in metres (2.4..=4.0).
    pub storey_height: f64,
    /// Floor slab thickness (0.1..=0.5).
    pub slab_thickness: f64,
    pub stair_width: f64,
    pub roof: RoofSpec,
}

impl BuildingProgram {
    pub fn small_house() -> Self {
        BuildingProgram {
            plan: PlanProgram::small_house(),
            levels: 2,
            storey_height: 2.75,
            slab_thickness: 0.25,
            stair_width: 1.0,
            roof: RoofSpec::Gable {
                pitch: 0.5,
                overhang: 0.5,
            },
        }
    }

    pub fn validate(&self) -> Result<(), BuildingError> {
        self.plan.validate()?;
        let bad = |field, detail: String| BuildingError::Invalid { field, detail };
        if self.levels == 0 || self.levels > MAX_LEVELS {
            return Err(bad(
                "levels",
                format!("{} not in 1..={MAX_LEVELS}", self.levels),
            ));
        }
        for (field, v, lo, hi) in [
            ("storey_height", self.storey_height, 2.4, 4.0),
            ("slab_thickness", self.slab_thickness, 0.1, 0.5),
            ("stair_width", self.stair_width, 0.9, 2.0),
        ] {
            if !v.is_finite() || v < lo || v > hi {
                return Err(bad(field, format!("{v} is outside {lo}..={hi}")));
            }
        }
        match self.roof {
            RoofSpec::Flat { parapet }
                if !(parapet.is_finite() && (0.0..=1.5).contains(&parapet)) =>
            {
                Err(bad("roof.parapet", format!("{parapet} is outside 0..=1.5")))
            }
            RoofSpec::Gable { pitch, overhang }
                if !(pitch.is_finite()
                    && (0.25..=1.5).contains(&pitch)
                    && overhang.is_finite()
                    && (0.0..=1.5).contains(&overhang)) =>
            {
                Err(bad(
                    "roof",
                    format!("pitch {pitch} must be 0.25..=1.5 and overhang {overhang} 0..=1.5"),
                ))
            }
            _ => Ok(()),
        }
    }
}

/// One storey slab of the building volume.
#[derive(Debug, Clone, PartialEq)]
pub struct MassBox {
    pub level: usize,
    pub base: f64,
    pub top: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Massing {
    pub footprint: Rect,
    pub boxes: Vec<MassBox>,
    /// Height of the eaves / roof deck above ground.
    pub wall_height: f64,
    /// Highest point including roof.
    pub total_height: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum RoofKind {
    Flat {
        parapet: f64,
    },
    /// Ridge runs along x when `ridge_along_x`, else along y.
    Gable {
        ridge_along_x: bool,
        rise: f64,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Roof {
    pub kind: RoofKind,
    /// Plan extent including overhang.
    pub outline: Rect,
    /// Roof planes in plan (one for a flat roof, two for a gable).
    pub planes: Vec<Rect>,
    /// Cross-section across the span: `(position across the span, height
    /// above the eaves)`, starting at the outline edge.
    pub section: Vec<(f64, f64)>,
}

fn make_roof(footprint: &Rect, spec: RoofSpec) -> Result<(Roof, f64), BuildingError> {
    match spec {
        RoofSpec::Flat { parapet } => {
            let parapet = q(parapet);
            let section = vec![
                (0.0, 0.0),
                (0.0, parapet),
                (footprint.width.min(footprint.height), parapet),
                (footprint.width.min(footprint.height), 0.0),
            ];
            Ok((
                Roof {
                    kind: RoofKind::Flat { parapet },
                    outline: *footprint,
                    planes: vec![*footprint],
                    section,
                },
                parapet,
            ))
        }
        RoofSpec::Gable { pitch, overhang } => {
            let overhang = q(overhang);
            let outline = offset_rect(footprint, -overhang).ok_or(BuildingError::Invalid {
                field: "roof",
                detail: "overhang collapses the roof outline".into(),
            })?;
            let along_x = footprint.width >= footprint.height;
            let span = if along_x {
                outline.height
            } else {
                outline.width
            };
            let rise = q(pitch * 0.5 * span);
            let half = q(span * 0.5);
            let (a, b) = if along_x {
                (
                    Rect {
                        height: half,
                        ..outline
                    },
                    Rect {
                        y: outline.y + half,
                        height: outline.height - half,
                        ..outline
                    },
                )
            } else {
                (
                    Rect {
                        width: half,
                        ..outline
                    },
                    Rect {
                        x: outline.x + half,
                        width: outline.width - half,
                        ..outline
                    },
                )
            };
            Ok((
                Roof {
                    kind: RoofKind::Gable {
                        ridge_along_x: along_x,
                        rise,
                    },
                    outline,
                    planes: vec![a, b],
                    section: vec![(0.0, 0.0), (half, rise), (span, 0.0)],
                },
                rise,
            ))
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Climb {
    East,
    West,
    South,
    North,
}

impl Climb {
    const ALL: [Climb; 4] = [Climb::East, Climb::South, Climb::West, Climb::North];
    fn horizontal(self) -> bool {
        matches!(self, Climb::East | Climb::West)
    }
}

/// A flight between `lower_level` and the one above.
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedStair {
    pub id: String,
    pub lower_level: usize,
    pub climb: Climb,
    pub design: StairDesign,
    /// Footprint on the lower storey.
    pub footprint: Rect,
    /// Opening in the upper slab (covers the headroom zone at the top end).
    pub well: Rect,
}

impl PlacedStair {
    /// Section polyline `(coordinate along the cut axis, absolute height)`
    /// of the flight, in the direction of the climb. The cut axis is x for
    /// east/west flights and y for south/north ones.
    pub fn section_polyline(&self, base_height: f64) -> Vec<(f64, f64)> {
        let f = &self.footprint;
        let (start, length) = if self.climb.horizontal() {
            (f.x, f.width)
        } else {
            (f.y, f.height)
        };
        let forward = matches!(self.climb, Climb::East | Climb::South);
        self.design
            .section_profile()
            .into_iter()
            .map(|(x, h)| {
                let pos = if forward {
                    start + x
                } else {
                    start + length - x
                };
                (q(pos), q(base_height + h))
            })
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Level {
    pub index: usize,
    /// Floor height above ground.
    pub base_height: f64,
    pub plan: FloorPlan,
    /// Plan model including this level's stair (a fixture below, a blocked
    /// well above).
    pub model: WorldModel,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Building {
    pub levels: Vec<Level>,
    pub stairs: Vec<PlacedStair>,
    pub massing: Massing,
    pub roof: Roof,
}

fn inside(a: &Rect, b: &Rect) -> bool {
    a.x >= b.x && a.y >= b.y && a.x + a.width <= b.x + b.width && a.y + a.height <= b.y + b.height
}

fn union(a: &Rect, b: &Rect) -> Rect {
    let (x0, y0) = (a.x.min(b.x), a.y.min(b.y));
    let (x1, y1) = (
        (a.x + a.width).max(b.x + b.width),
        (a.y + a.height).max(b.y + b.height),
    );
    Rect {
        x: x0,
        y: y0,
        width: x1 - x0,
        height: y1 - y0,
    }
}

fn clear_of_doors(plan: &FloorPlan, r: &Rect) -> bool {
    plan.doors.iter().all(|d| {
        plan.rooms
            .iter()
            .filter_map(|room| door_geometry(&d.rect, &room.floor))
            .all(|(clear, _)| !overlaps(&clear, r))
    })
}

/// `(footprint, well, landing below, landing above)` for a climb at `(x, y)`.
fn stair_rects(design: &StairDesign, climb: Climb, x: f64, y: f64) -> (Rect, Rect, Rect, Rect) {
    let (len, w) = design.footprint();
    let well_len = design.well_length().min(len);
    let h = climb.horizontal();
    let fp = if h {
        Rect {
            x,
            y,
            width: len,
            height: w,
        }
    } else {
        Rect {
            x,
            y,
            width: w,
            height: len,
        }
    };
    let (well, below, above) = match climb {
        Climb::East => (
            Rect {
                x: x + len - well_len,
                width: well_len,
                ..fp
            },
            Rect {
                x: x - LANDING,
                width: LANDING,
                ..fp
            },
            Rect {
                x: x + len,
                width: LANDING,
                ..fp
            },
        ),
        Climb::West => (
            Rect {
                width: well_len,
                ..fp
            },
            Rect {
                x: x + len,
                width: LANDING,
                ..fp
            },
            Rect {
                x: x - LANDING,
                width: LANDING,
                ..fp
            },
        ),
        Climb::South => (
            Rect {
                y: y + len - well_len,
                height: well_len,
                ..fp
            },
            Rect {
                y: y - LANDING,
                height: LANDING,
                ..fp
            },
            Rect {
                y: y + len,
                height: LANDING,
                ..fp
            },
        ),
        Climb::North => (
            Rect {
                height: well_len,
                ..fp
            },
            Rect {
                y: y + len,
                height: LANDING,
                ..fp
            },
            Rect {
                y: y - LANDING,
                height: LANDING,
                ..fp
            },
        ),
    };
    (fp, well, below, above)
}

fn warnings(model: &WorldModel) -> (usize, usize) {
    let c = audit(model);
    let e = c.iter().filter(|c| c.severity == Severity::Error).count();
    (e, c.len() - e)
}

fn find_stair(
    lower: &Level,
    upper_plan: &FloorPlan,
    upper_model: &WorldModel,
    design: &StairDesign,
    id: &str,
) -> Option<(PlacedStair, WorldModel, WorldModel)> {
    let base_lower = warnings(&lower.model);
    let base_upper = warnings(upper_model);
    let mut rooms: Vec<_> = lower.plan.rooms.iter().collect();
    rooms.sort_by(|a, b| {
        ((a.usage != RoomUse::Hall) as u8, &a.id).cmp(&((b.usage != RoomUse::Hall) as u8, &b.id))
    });
    let mut audits = 0;
    for room in rooms {
        let f = room.floor;
        let mut y = f.y;
        while y < f.y + f.height {
            let mut x = f.x;
            while x < f.x + f.width {
                for climb in Climb::ALL {
                    let (fp, well, below, above) = stair_rects(design, climb, x, y);
                    let lower_zone = union(&fp, &below);
                    let upper_zone = union(&well, &above);
                    let fits_up = upper_plan
                        .rooms
                        .iter()
                        .any(|r| inside(&upper_zone, &r.floor));
                    let landing_ok = lower.plan.rooms.iter().any(|r| inside(&below, &r.floor));
                    if !inside(&fp, &f)
                        || !landing_ok
                        || !fits_up
                        || !clear_of_doors(&lower.plan, &lower_zone)
                        || !clear_of_doors(upper_plan, &upper_zone)
                    {
                        continue;
                    }
                    audits += 1;
                    if audits > MAX_STAIR_AUDITS {
                        return None;
                    }
                    let mut lm = lower.model.clone();
                    lm.entities.push(Entity {
                        id: id.to_owned(),
                        kind: EntityKind::Fixture,
                        rect: fp,
                        depth: Depth::Mid,
                        fill: None,
                        light: None,
                    });
                    lm.arcs.push(Arc {
                        id: format!("{id}.arc"),
                        kind: ArcKind::Contains,
                        from: format!("{}.room.{}", lower.plan.prefix, room.id),
                        to: id.to_owned(),
                    });
                    let mut um = upper_model.clone();
                    um.zones.push(Zone {
                        id: format!("{id}.well"),
                        kind: ZoneKind::Blocked,
                        rect: well,
                        fill: None,
                    });
                    if lm.validate().is_err() || um.validate().is_err() {
                        continue;
                    }
                    let (le, lw) = warnings(&lm);
                    let (ue, uw) = warnings(&um);
                    if le <= base_lower.0
                        && lw <= base_lower.1
                        && ue <= base_upper.0
                        && uw <= base_upper.1
                    {
                        if check_headroom(design, well.width.max(well.height)).is_err() {
                            continue;
                        }
                        return Some((
                            PlacedStair {
                                id: id.to_owned(),
                                lower_level: lower.index,
                                climb,
                                design: design.clone(),
                                footprint: fp,
                                well,
                            },
                            lm,
                            um,
                        ));
                    }
                }
                x += GRID;
            }
            y += GRID;
        }
    }
    None
}

/// Generate a building. Deterministic in `(program, seed)`.
pub fn generate_building(program: &BuildingProgram, seed: u64) -> Result<Building, BuildingError> {
    program.validate()?;
    let storey = q(program.storey_height);
    let design = design_stair(storey, program.slab_thickness, program.stair_width)?;
    let level_seed = |i: usize, variant: u64| {
        seed ^ (i as u64 + 1).wrapping_mul(0xA24B_AED4_963E_E407)
            ^ variant.wrapping_mul(0x9FB2_1C65_1E98_DF25)
    };
    let new_level = |i: usize, variant: u64| -> Result<Level, BuildingError> {
        let plan = generate_plan_ex(
            &program.plan,
            level_seed(i, variant),
            &format!("l{i}"),
            &[],
            i == 0,
        )?;
        let model = plan.to_world_model(&format!("level{i}"), seed)?;
        Ok(Level {
            index: i,
            base_height: q(storey * i as f64),
            plan,
            model,
        })
    };
    // Level 0 and each upper level are searched over a bounded number of
    // layout variants until a stair fits (search, not repair).
    let mut found_all = None;
    'outer: for v0 in 0..UPPER_VARIANTS {
        let mut levels = vec![new_level(0, v0)?];
        let mut stairs = Vec::new();
        for i in 1..program.levels {
            let id = format!("l{}.stair", i - 1);
            let mut found = None;
            for variant in 0..UPPER_VARIANTS {
                let upper = new_level(i, variant)?;
                if let Some((stair, lm, um)) =
                    find_stair(&levels[i - 1], &upper.plan, &upper.model, &design, &id)
                {
                    found = Some((stair, lm, Level { model: um, ..upper }));
                    break;
                }
            }
            let Some((stair, lm, upper)) = found else {
                continue 'outer;
            };
            levels[i - 1].model = lm;
            stairs.push(stair);
            levels.push(upper);
        }
        found_all = Some((levels, stairs));
        break;
    }
    let (levels, stairs) = found_all.ok_or(BuildingError::StairsDoNotFit { level: 0 })?;
    let footprint = levels[0].plan.footprint;
    let wall_height = q(storey * program.levels as f64);
    let (roof, rise) = make_roof(&footprint, program.roof)?;
    let boxes = (0..program.levels)
        .map(|i| MassBox {
            level: i,
            base: q(storey * i as f64),
            top: q(storey * (i + 1) as f64),
        })
        .collect();
    Ok(Building {
        levels,
        stairs,
        massing: Massing {
            footprint,
            boxes,
            wall_height,
            total_height: q(wall_height + rise),
        },
        roof,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::nav::{NavGrid, DEFAULT_CELL};
    use crate::world::stairs::{validate_design, MIN_HEADROOM};

    #[test]
    fn many_seeds_build_valid_deterministic_buildings() {
        let prog = BuildingProgram::small_house();
        for seed in 0..1000u64 {
            let b = generate_building(&prog, seed).unwrap();
            if seed % 10 == 0 {
                assert_eq!(b, generate_building(&prog, seed).unwrap());
            }
            assert_eq!(b.levels.len(), 2);
            assert_eq!(b.stairs.len(), 1);
            let s = &b.stairs[0];
            validate_design(&s.design).unwrap();
            check_headroom(&s.design, s.well.width.max(s.well.height)).unwrap();
            // Stair on a floor below, well on a floor above; both models valid
            // and audit-clean of errors.
            assert!(b.levels[0]
                .plan
                .rooms
                .iter()
                .any(|r| inside(&s.footprint, &r.floor)));
            assert!(b.levels[1]
                .plan
                .rooms
                .iter()
                .any(|r| inside(&s.well, &r.floor)));
            for l in &b.levels {
                l.model.validate().unwrap();
                let errs: Vec<_> = audit(&l.model)
                    .into_iter()
                    .filter(|c| c.severity == Severity::Error)
                    .collect();
                assert!(errs.is_empty(), "seed {seed} level {}: {errs:?}", l.index);
            }
            // Upper storey has no exterior entrance door.
            assert!(b.levels[1].plan.doors.iter().all(|d| d.between.1.is_some()));
            // Every storey reaches all its rooms, and the stair is reachable.
            for l in &b.levels {
                assert_eq!(l.plan.reachable_rooms().len(), l.plan.rooms.len());
            }
            let grid = NavGrid::from_model(&b.levels[0].model, DEFAULT_CELL);
            let e = b.levels[0]
                .plan
                .room(&b.levels[0].plan.entrance)
                .unwrap()
                .floor;
            let start = grid.cell_of((e.x + 0.375, e.y + 0.375)).unwrap();
            let reach = grid.reachable_from(start);
            assert!(grid.rect_accessible(&reach, &s.footprint), "seed {seed}");
        }
    }

    #[test]
    fn stair_section_matches_storey_height_and_headroom() {
        let prog = BuildingProgram::small_house();
        let b = generate_building(&prog, 7).unwrap();
        let s = &b.stairs[0];
        let pts = s.section_polyline(b.levels[0].base_height);
        assert_eq!(pts.first().unwrap().1, 0.0);
        assert_eq!(pts.last().unwrap().1, b.levels[1].base_height);
        let limit = prog.storey_height - prog.slab_thickness - MIN_HEADROOM;
        // Treads outside the well never exceed the headroom limit.
        let (lo, hi) = if s.climb.horizontal() {
            (s.well.x, s.well.x + s.well.width)
        } else {
            (s.well.y, s.well.y + s.well.height)
        };
        for (pos, h) in &pts {
            if *pos < lo - 1e-9 || *pos > hi + 1e-9 {
                assert!(*h <= limit + 1.0 / 16.0, "{pos} {h} {limit}");
            }
        }
    }

    #[test]
    fn massing_and_roofs() {
        let prog = BuildingProgram::small_house();
        let b = generate_building(&prog, 1).unwrap();
        assert_eq!(b.massing.boxes.len(), 2);
        assert_eq!(b.massing.wall_height, 5.5);
        match b.roof.kind {
            RoofKind::Gable {
                ridge_along_x,
                rise,
            } => {
                assert!(ridge_along_x);
                // span = 9 + 2*0.5, pitch 0.5
                assert_eq!(rise, 2.5);
                assert_eq!(b.massing.total_height, 8.0);
                assert_eq!(b.roof.planes.len(), 2);
                let area: f64 = b.roof.planes.iter().map(|p| p.width * p.height).sum();
                assert_eq!(area, b.roof.outline.width * b.roof.outline.height);
                assert!(!overlaps(&b.roof.planes[0], &b.roof.planes[1]));
                assert!(b.roof.outline.x < 0.0 && inside(&b.massing.footprint, &b.roof.outline));
            }
            _ => panic!("expected gable"),
        }
        let mut flat = prog.clone();
        flat.roof = RoofSpec::Flat { parapet: 0.5 };
        let f = generate_building(&flat, 1).unwrap();
        assert_eq!(f.massing.total_height, 6.0);
        assert_eq!(f.roof.planes, vec![f.massing.footprint]);
    }

    #[test]
    fn single_storey_has_no_stairs() {
        let mut prog = BuildingProgram::small_house();
        prog.levels = 1;
        let b = generate_building(&prog, 4).unwrap();
        assert!(b.stairs.is_empty() && b.levels.len() == 1);
    }

    #[test]
    fn invalid_programs_are_typed_errors() {
        let mut p = BuildingProgram::small_house();
        p.levels = 0;
        assert!(matches!(
            generate_building(&p, 0),
            Err(BuildingError::Invalid {
                field: "levels",
                ..
            })
        ));
        let mut p = BuildingProgram::small_house();
        p.storey_height = f64::INFINITY;
        assert!(matches!(
            generate_building(&p, 0),
            Err(BuildingError::Invalid {
                field: "storey_height",
                ..
            })
        ));
        let mut p = BuildingProgram::small_house();
        p.roof = RoofSpec::Gable {
            pitch: 5.0,
            overhang: 0.0,
        };
        assert!(matches!(
            generate_building(&p, 0),
            Err(BuildingError::Invalid { field: "roof", .. })
        ));
        // A footprint too small for a stair reports it instead of panicking.
        let mut p = BuildingProgram::small_house();
        p.plan.width = 6.0;
        p.plan.depth = 6.0;
        p.plan.rooms.truncate(2);
        p.plan.adjacent.clear();
        p.stair_width = 2.0;
        let r = generate_building(&p, 0);
        assert!(
            r.is_ok()
                || matches!(
                    r,
                    Err(BuildingError::StairsDoNotFit { .. }) | Err(BuildingError::NoLayout { .. })
                )
        );
    }
}
