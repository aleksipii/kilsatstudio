//! Minimal-change repair proposals for QC findings (workstream W8).
//!
//! [`plan_repairs`] never touches the model: it simulates on a clone and
//! returns a [`RepairPlan`] of concrete [`RepairAction`]s. Furniture is moved
//! first, then openings; each move is the smallest displacement (on a 0.25
//! lattice, quantised to 1/64) that strictly reduces the findings and removes
//! the targeted one. Locked ids are never moved. [`apply`] is atomic and
//! returns an [`Undo`] that [`undo`] reverses in one step.
use super::checks::{check, inside, is_fixture, q64, QcError, QcIssue, QcKind, QcOptions};
use super::model::{Opening, OpeningKind, WorldModel, ZoneKind};
use super::nav::overlaps;
use super::placement::Severity;
use motion_art::{Color, Rect};
use std::collections::BTreeSet;

/// Search lattice and radii (model units).
const STEP: f64 = 0.25;
const ENTITY_RADIUS: f64 = 3.0;
const OPENING_RADIUS: f64 = 8.0;
const MAX_ACTIONS: usize = 256;

/// One concrete change. Every action records the value it replaces, so it can
/// be verified (stale plans are rejected) and inverted exactly.
#[derive(Debug, Clone, PartialEq)]
pub enum RepairAction {
    MoveEntity {
        id: String,
        from: Rect,
        to: Rect,
    },
    MoveOpening {
        id: String,
        from: Rect,
        to: Rect,
        from_host: String,
        to_host: String,
    },
    SetAmbient {
        from: Option<(Color, f64)>,
        to: Option<(Color, f64)>,
    },
}

impl RepairAction {
    fn inverse(&self) -> RepairAction {
        match self {
            RepairAction::MoveEntity { id, from, to } => RepairAction::MoveEntity {
                id: id.clone(),
                from: *to,
                to: *from,
            },
            RepairAction::MoveOpening {
                id,
                from,
                to,
                from_host,
                to_host,
            } => RepairAction::MoveOpening {
                id: id.clone(),
                from: *to,
                to: *from,
                from_host: to_host.clone(),
                to_host: from_host.clone(),
            },
            RepairAction::SetAmbient { from, to } => RepairAction::SetAmbient {
                from: *to,
                to: *from,
            },
        }
    }

    /// Id the action changes (the model id for ambient light).
    fn target<'a>(&'a self, model: &'a WorldModel) -> &'a str {
        match self {
            RepairAction::MoveEntity { id, .. } | RepairAction::MoveOpening { id, .. } => id,
            RepairAction::SetAmbient { .. } => &model.id,
        }
    }

    /// Displacement in 1/64 units, squared (for ranking).
    fn cost(&self) -> i64 {
        match self {
            RepairAction::MoveEntity { from, to, .. }
            | RepairAction::MoveOpening { from, to, .. } => displacement(from, to),
            RepairAction::SetAmbient { .. } => 0,
        }
    }
}

fn displacement(a: &Rect, b: &Rect) -> i64 {
    let d = |p: f64, q: f64| ((q - p) * 64.0).round() as i64;
    let (dx, dy) = (d(a.x, b.x), d(a.y, b.y));
    dx * dx + dy * dy
}

/// A proposal. Nothing has changed in the model until [`apply`].
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RepairPlan {
    pub actions: Vec<RepairAction>,
    /// Findings the plan removes.
    pub resolved: Vec<QcIssue>,
    /// Findings left (locked, no legal position, or not auto-fixable).
    pub unresolved: Vec<QcIssue>,
}

/// Inverse of an applied plan.
#[derive(Debug, Clone, PartialEq)]
pub struct Undo {
    actions: Vec<RepairAction>,
}

fn score(issues: &[QcIssue]) -> (usize, usize) {
    let errors = issues
        .iter()
        .filter(|i| i.severity == Severity::Error)
        .count();
    (errors, issues.len() - errors)
}

fn rect_at(r: &Rect, dx: f64, dy: f64) -> Rect {
    Rect {
        x: q64(r.x + dx),
        y: q64(r.y + dy),
        width: r.width,
        height: r.height,
    }
}

/// Lattice offsets ordered by distance, then `(dy, dx)`.
fn offsets(radius: f64) -> Vec<(f64, f64)> {
    let n = (radius / STEP).round() as i64;
    let mut v: Vec<(i64, i64)> = (-n..=n)
        .flat_map(|j| (-n..=n).map(move |i| (i, j)))
        .filter(|&(i, j)| (i, j) != (0, 0))
        .collect();
    v.sort_by_key(|&(i, j)| (i * i + j * j, j, i));
    v.into_iter()
        .map(|(i, j)| (i as f64 * STEP, j as f64 * STEP))
        .collect()
}

fn set_entity(model: &mut WorldModel, id: &str, rect: Rect) {
    if let Some(e) = model.entities.iter_mut().find(|e| e.id == id) {
        e.rect = rect;
    }
}

fn set_opening(model: &mut WorldModel, id: &str, rect: Rect, host: &str) {
    if let Some(o) = model.openings.iter_mut().find(|o| o.id == id) {
        o.rect = rect;
        o.host = host.to_owned();
    }
}

fn same(a: &QcIssue, b: &QcIssue) -> bool {
    a.kind == b.kind && a.subject == b.subject && a.related == b.related
}

/// Smallest lattice move of fixture `id` that removes `issue` and strictly
/// lowers the score.
fn best_entity_move(
    work: &WorldModel,
    opts: &QcOptions,
    issue: &QcIssue,
    id: &str,
    base: (usize, usize),
) -> Result<Option<RepairAction>, QcError> {
    let Some(e) = work.entities.iter().find(|e| e.id == id) else {
        return Ok(None);
    };
    let world = Rect {
        x: 0.0,
        y: 0.0,
        width: work.width,
        height: work.height,
    };
    for (dx, dy) in offsets(ENTITY_RADIUS) {
        let to = rect_at(&e.rect, dx, dy);
        if !inside(&to, &world)
            || !work
                .zones
                .iter()
                .any(|z| z.kind == ZoneKind::Floor && inside(&to, &z.rect))
            || work
                .entities
                .iter()
                .any(|o| o.id != id && is_fixture(o) && overlaps(&o.rect, &to))
        {
            continue;
        }
        let mut trial = work.clone();
        set_entity(&mut trial, id, to);
        let after = check(&trial, opts)?;
        if score(&after) < base && !after.iter().any(|a| same(a, issue)) {
            return Ok(Some(RepairAction::MoveEntity {
                id: id.to_owned(),
                from: e.rect,
                to,
            }));
        }
    }
    Ok(None)
}

fn fit_axis(pos: f64, size: f64, lo: f64, hi: f64) -> Option<f64> {
    let min_p = (lo * 64.0).ceil() / 64.0;
    let max_p = ((hi - size) * 64.0).floor() / 64.0;
    (min_p <= max_p).then(|| q64(pos).clamp(min_p, max_p))
}

fn fit_rect(r: &Rect, host: &Rect) -> Option<Rect> {
    Some(Rect {
        x: fit_axis(r.x, r.width, host.x, host.x + host.width)?,
        y: fit_axis(r.y, r.height, host.y, host.y + host.height)?,
        width: r.width,
        height: r.height,
    })
}

fn overlap_area(a: &Rect, b: &Rect) -> f64 {
    let w = (a.x + a.width).min(b.x + b.width) - a.x.max(b.x);
    let h = (a.y + a.height).min(b.y + b.height) - a.y.max(b.y);
    if w > 0.0 && h > 0.0 {
        w * h
    } else {
        0.0
    }
}

fn opening_move(
    work: &WorldModel,
    opts: &QcOptions,
    issue: &QcIssue,
    o: &Opening,
    base: (usize, usize),
) -> Result<Option<RepairAction>, QcError> {
    let host_ok = work
        .zones
        .iter()
        .find(|z| z.id == o.host)
        .filter(|z| z.kind == ZoneKind::Wall);
    let Some(host) = host_ok else {
        // Re-home onto the wall it overlaps most (ties: lowest id), then clamp.
        let mut walls: Vec<_> = work
            .zones
            .iter()
            .filter(|z| z.kind == ZoneKind::Wall)
            .collect();
        walls.sort_by(|a, b| a.id.cmp(&b.id));
        let best = walls
            .iter()
            .map(|w| (overlap_area(&o.rect, &w.rect), *w))
            .fold(None::<(f64, _)>, |acc, (a, w)| match acc {
                Some((ba, _)) if ba >= a => acc,
                _ => Some((a, w)),
            });
        let Some((_, wall)) = best else {
            return Ok(None);
        };
        let Some(to) = fit_rect(&o.rect, &wall.rect) else {
            return Ok(None);
        };
        return Ok(Some(RepairAction::MoveOpening {
            id: o.id.clone(),
            from: o.rect,
            to,
            from_host: o.host.clone(),
            to_host: wall.id.clone(),
        }));
    };
    if issue.kind == QcKind::OpeningWithoutWall {
        return Ok(fit_rect(&o.rect, &host.rect)
            .filter(|to| *to != o.rect)
            .map(|to| RepairAction::MoveOpening {
                id: o.id.clone(),
                from: o.rect,
                to,
                from_host: o.host.clone(),
                to_host: o.host.clone(),
            }));
    }
    for (dx, dy) in offsets(OPENING_RADIUS) {
        let to = rect_at(&o.rect, dx, dy);
        if !inside(&to, &host.rect) {
            continue;
        }
        let mut trial = work.clone();
        set_opening(&mut trial, &o.id, to, &o.host);
        let after = check(&trial, opts)?;
        if score(&after) < base && !after.iter().any(|a| same(a, issue)) {
            return Ok(Some(RepairAction::MoveOpening {
                id: o.id.clone(),
                from: o.rect,
                to,
                from_host: o.host.clone(),
                to_host: o.host.clone(),
            }));
        }
    }
    Ok(None)
}

fn ambient_fix(work: &WorldModel) -> Option<RepairAction> {
    let (c, s) = work.environment.ambient?;
    let (lo, hi) = super::checks::ambient_range(work.environment.time_of_day);
    let to = q64(s.clamp(lo, hi)).clamp(lo, hi);
    // Snap inwards if quantisation fell outside the range.
    let to = if to < lo {
        (lo * 64.0).ceil() / 64.0
    } else if to > hi {
        (hi * 64.0).floor() / 64.0
    } else {
        to
    };
    Some(RepairAction::SetAmbient {
        from: Some((c, s)),
        to: Some((c, to)),
    })
}

fn apply_one(model: &mut WorldModel, action: &RepairAction) -> Result<(), QcError> {
    match action {
        RepairAction::MoveEntity { id, from, to } => {
            let e = model
                .entities
                .iter_mut()
                .find(|e| e.id == *id)
                .ok_or_else(|| QcError::UnknownId { id: id.clone() })?;
            if e.rect != *from {
                return Err(QcError::Stale { id: id.clone() });
            }
            e.rect = *to;
        }
        RepairAction::MoveOpening {
            id,
            from,
            to,
            from_host,
            to_host,
        } => {
            let o = model
                .openings
                .iter_mut()
                .find(|o| o.id == *id)
                .ok_or_else(|| QcError::UnknownId { id: id.clone() })?;
            if o.rect != *from || o.host != *from_host {
                return Err(QcError::Stale { id: id.clone() });
            }
            o.rect = *to;
            o.host = to_host.clone();
        }
        RepairAction::SetAmbient { from, to } => {
            if model.environment.ambient != *from {
                return Err(QcError::Stale {
                    id: model.id.clone(),
                });
            }
            model.environment.ambient = *to;
        }
    }
    Ok(())
}

fn is_locked(opts: &QcOptions, id: &str) -> bool {
    opts.locked.contains(id)
}

/// Propose minimal repairs. Pure: `model` is not modified.
pub fn plan_repairs(model: &WorldModel, opts: &QcOptions) -> Result<RepairPlan, QcError> {
    let initial = check(model, opts)?;
    let mut work = model.clone();
    let mut actions: Vec<RepairAction> = Vec::new();
    let mut skipped: Vec<QcIssue> = Vec::new();

    // Phase 1: ambient light and furniture. Phase 2: openings.
    for phase in 1..=2 {
        while actions.len() < MAX_ACTIONS {
            let issues = check(&work, opts)?;
            let base = score(&issues);
            let Some(issue) = issues
                .iter()
                .find(|i| !skipped.iter().any(|s| same(s, i)))
                .cloned()
            else {
                break;
            };
            let action = if phase == 1 {
                phase_one(&work, opts, &issue, base)?
            } else {
                phase_two(&work, opts, &issue, base)?
            };
            match action {
                Some(a) => {
                    apply_one(&mut work, &a)?;
                    actions.push(a);
                }
                None => skipped.push(issue),
            }
        }
        skipped.clear();
    }

    let unresolved = check(&work, opts)?;
    let resolved = initial
        .into_iter()
        .filter(|i| !unresolved.iter().any(|u| same(u, i)))
        .collect();
    Ok(RepairPlan {
        actions,
        resolved,
        unresolved,
    })
}

fn phase_one(
    work: &WorldModel,
    opts: &QcOptions,
    issue: &QcIssue,
    base: (usize, usize),
) -> Result<Option<RepairAction>, QcError> {
    if issue.kind == QcKind::AmbientMismatch {
        return Ok(if is_locked(opts, &work.id) {
            None
        } else {
            ambient_fix(work)
        });
    }
    let mut ids: BTreeSet<&str> = BTreeSet::new();
    for id in std::iter::once(&issue.subject).chain(issue.related.iter()) {
        if work.entities.iter().any(|e| e.id == *id && is_fixture(e)) && !is_locked(opts, id) {
            ids.insert(id);
        }
    }
    let mut best: Option<RepairAction> = None;
    for id in ids {
        if let Some(a) = best_entity_move(work, opts, issue, id, base)? {
            if best.as_ref().is_none_or(|b| a.cost() < b.cost()) {
                best = Some(a);
            }
        }
    }
    Ok(best)
}

fn phase_two(
    work: &WorldModel,
    opts: &QcOptions,
    issue: &QcIssue,
    base: (usize, usize),
) -> Result<Option<RepairAction>, QcError> {
    let Some(o) = work.openings.iter().find(|o| o.id == issue.subject) else {
        return Ok(None);
    };
    if is_locked(opts, &o.id) {
        return Ok(None);
    }
    // Windows cannot fix door findings and vice versa only matters for doors.
    if issue.kind != QcKind::OpeningWithoutWall && o.kind == OpeningKind::Window {
        return Ok(None);
    }
    opening_move(work, opts, issue, o, base)
}

/// Apply a plan atomically: either every action applies or the model is left
/// untouched. Rejects stale plans and any action on a locked id.
pub fn apply(model: &mut WorldModel, plan: &RepairPlan, opts: &QcOptions) -> Result<Undo, QcError> {
    let mut work = model.clone();
    for a in &plan.actions {
        let target = a.target(&work).to_owned();
        if is_locked(opts, &target) {
            return Err(QcError::Locked { id: target });
        }
        apply_one(&mut work, a)?;
    }
    *model = work;
    Ok(Undo {
        actions: plan.actions.iter().rev().map(|a| a.inverse()).collect(),
    })
}

/// Reverse an applied plan in one step. Atomic like [`apply`].
pub fn undo(model: &mut WorldModel, undo: &Undo) -> Result<(), QcError> {
    let mut work = model.clone();
    for a in &undo.actions {
        apply_one(&mut work, a)?;
    }
    *model = work;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::Depth;
    use crate::world::checks::QcKind::*;
    use crate::world::model::{
        Entity, EntityKind, EntityLight, Environment, WorldModel, Zone, WORLD_SCHEMA_VERSION,
    };
    use motion_art::TimeOfDay;

    const C: Color = Color {
        r: 200,
        g: 200,
        b: 200,
        a: 255,
    };

    fn rc(x: f64, y: f64, width: f64, height: f64) -> Rect {
        Rect {
            x,
            y,
            width,
            height,
        }
    }

    fn prop(id: &str, r: Rect) -> Entity {
        Entity {
            id: id.into(),
            kind: EntityKind::Fixture,
            rect: r,
            depth: Depth::Mid,
            fill: None,
            light: None,
        }
    }

    /// 10 x 8 room, wall on top (y 0..2), floor below, a door at the left.
    fn base() -> WorldModel {
        WorldModel {
            schema_version: WORLD_SCHEMA_VERSION,
            id: "w".into(),
            width: 10.0,
            height: 8.0,
            environment: Environment::default(),
            zones: vec![
                Zone {
                    id: "wall".into(),
                    kind: ZoneKind::Wall,
                    rect: rc(0.0, 0.0, 10.0, 2.0),
                    fill: None,
                },
                Zone {
                    id: "floor".into(),
                    kind: ZoneKind::Floor,
                    rect: rc(0.0, 2.0, 10.0, 6.0),
                    fill: None,
                },
            ],
            openings: vec![Opening {
                id: "door".into(),
                kind: OpeningKind::Door,
                host: "wall".into(),
                rect: rc(1.0, 0.0, 1.0, 2.0),
                fill: None,
            }],
            entities: vec![],
            arcs: vec![],
        }
    }

    fn kinds(m: &WorldModel) -> Vec<QcKind> {
        check(m, &QcOptions::default())
            .unwrap()
            .iter()
            .map(|i| i.kind)
            .collect()
    }

    fn has(m: &WorldModel, k: QcKind) -> bool {
        kinds(m).contains(&k)
    }

    #[test]
    fn clean_model_has_no_issues() {
        let mut m = base();
        m.entities = vec![prop("a", rc(6.0, 5.0, 2.0, 1.0))];
        assert!(check(&m, &QcOptions::default()).unwrap().is_empty());
    }

    #[test]
    fn finds_overlap() {
        let mut m = base();
        m.entities = vec![
            prop("a", rc(6.0, 5.0, 2.0, 1.0)),
            prop("b", rc(7.0, 5.5, 2.0, 1.0)),
        ];
        assert!(has(&m, Overlap));
    }

    #[test]
    fn finds_unreachable_fixture_and_pocket() {
        let mut m = base();
        // A walled-in pocket of floor around a crate: four blockers enclose it.
        m.entities = vec![
            prop("n", rc(5.0, 5.0, 3.0, 0.5)),
            prop("s", rc(5.0, 7.0, 3.0, 1.0)),
            prop("w", rc(5.0, 5.5, 0.5, 1.5)),
            prop("e", rc(7.5, 5.5, 0.5, 1.5)),
            prop("in", rc(6.0, 6.0, 1.0, 0.5)),
        ];
        let k = kinds(&m);
        assert!(
            k.contains(&Unreachable) || k.contains(&FloorPocket),
            "{k:?}"
        );
    }

    #[test]
    fn finds_blocked_door() {
        let mut m = base();
        m.entities = vec![prop("crate", rc(1.0, 2.0, 1.0, 1.0))];
        let issues = check(&m, &QcOptions::default()).unwrap();
        let d = issues.iter().find(|i| i.kind == BlockedDoor).unwrap();
        assert_eq!(d.subject, "door");
        assert_eq!(d.related, vec!["crate".to_string()]);
    }

    #[test]
    fn finds_narrow_passage_but_not_flush_or_wide() {
        let mut m = base();
        m.entities = vec![
            prop("a", rc(5.0, 5.0, 1.0, 1.0)),
            prop("b", rc(6.5, 5.0, 1.0, 1.0)),
        ];
        assert!(has(&m, NarrowPassage));
        m.entities[1].rect.x = 6.0; // flush
        assert!(!has(&m, NarrowPassage));
        m.entities[1].rect.x = 6.75; // exactly the minimum
        assert!(!has(&m, NarrowPassage));
    }

    #[test]
    fn finds_opening_without_wall() {
        let mut m = base();
        m.openings[0].rect = rc(1.0, 3.0, 1.0, 2.0); // on the floor, outside the wall
        assert!(has(&m, OpeningWithoutWall));
        let mut m2 = base();
        m2.openings[0].host = "ghost".into();
        assert!(has(&m2, OpeningWithoutWall));
        let mut m3 = base();
        m3.openings[0].host = "floor".into();
        assert!(has(&m3, OpeningWithoutWall));
    }

    #[test]
    fn finds_light_inconsistencies() {
        let mut m = base();
        m.environment.time_of_day = TimeOfDay::Day;
        m.environment.ambient = Some((C, 0.9));
        assert!(has(&m, AmbientMismatch));
        m.environment.ambient = Some((C, 0.1));
        assert!(!has(&m, AmbientMismatch));

        let mut lamp = prop("lamp", rc(6.5, 5.25, 0.5, 0.5));
        lamp.light = Some(EntityLight {
            color: C,
            radius: 3.0,
            intensity: 0.5,
        });
        m.entities = vec![prop("cab", rc(6.0, 5.0, 2.0, 1.0)), lamp];
        assert!(has(&m, LampShadowed));
    }

    #[test]
    fn rejects_bad_input() {
        let mut m = base();
        m.entities = vec![prop("a", rc(f64::NAN, 5.0, 1.0, 1.0))];
        assert!(matches!(
            check(&m, &QcOptions::default()),
            Err(QcError::NonFinite { .. })
        ));
        let o = QcOptions {
            min_passage: f64::NAN,
            ..QcOptions::default()
        };
        assert_eq!(check(&base(), &o), Err(QcError::InvalidOptions));
    }

    fn fixed(m: &WorldModel, opts: &QcOptions) -> (WorldModel, RepairPlan, Undo) {
        let plan = plan_repairs(m, opts).unwrap();
        let mut after = m.clone();
        let u = apply(&mut after, &plan, opts).unwrap();
        (after, plan, u)
    }

    #[test]
    fn plan_does_not_mutate_and_repair_removes_defects_and_undoes_exactly() {
        let mut m = base();
        m.entities = vec![
            prop("a", rc(6.0, 5.0, 2.0, 1.0)),
            prop("b", rc(7.0, 5.5, 2.0, 1.0)),
            prop("crate", rc(1.0, 2.0, 1.0, 1.0)),
            prop("n1", rc(3.0, 5.0, 1.0, 1.0)),
            prop("n2", rc(4.5, 5.0, 1.0, 1.0)),
        ];
        m.openings.push(Opening {
            id: "win".into(),
            kind: OpeningKind::Window,
            host: "wall".into(),
            rect: rc(9.5, 0.5, 1.0, 1.0), // sticks out of the wall
            fill: None,
        });
        m.environment.time_of_day = TimeOfDay::Day;
        m.environment.ambient = Some((C, 0.9));
        let original = m.clone();
        let opts = QcOptions::default();
        let before = check(&m, &opts).unwrap();
        for k in [
            Overlap,
            BlockedDoor,
            NarrowPassage,
            OpeningWithoutWall,
            AmbientMismatch,
        ] {
            assert!(before.iter().any(|i| i.kind == k), "missing {k:?}");
        }

        let plan = plan_repairs(&m, &opts).unwrap();
        assert_eq!(m, original, "planning must not change the model");
        assert!(!plan.actions.is_empty());

        let mut after = m.clone();
        let u = apply(&mut after, &plan, &opts).unwrap();
        assert!(
            check(&after, &opts).unwrap().is_empty(),
            "{:?}",
            plan.unresolved
        );
        assert!(plan.unresolved.is_empty());
        assert!(!plan.resolved.is_empty());
        undo(&mut after, &u).unwrap();
        assert_eq!(after, original);
    }

    #[test]
    fn furniture_moves_before_openings_and_moves_are_minimal() {
        let mut m = base();
        m.entities = vec![
            prop("a", rc(6.0, 5.0, 2.0, 1.0)),
            prop("b", rc(7.0, 5.0, 2.0, 1.0)),
        ];
        m.openings[0].rect = rc(1.0, 0.0, 1.0, 2.0);
        let (_, plan, _) = fixed(&m, &QcOptions::default());
        assert_eq!(plan.actions.len(), 1);
        match &plan.actions[0] {
            RepairAction::MoveEntity { id, from, to } => {
                assert_eq!(id, "a"); // equal cost: the lowest id wins
                assert_eq!(displacement(from, to), 64 * 64); // 1.0 unit: minimal
            }
            a => panic!("{a:?}"),
        }
        let mut m = base();
        m.entities = vec![prop("crate", rc(1.0, 2.0, 1.0, 1.0))];
        m.openings.push(Opening {
            id: "win".into(),
            kind: OpeningKind::Window,
            host: "wall".into(),
            rect: rc(9.5, 0.5, 1.0, 1.0),
            fill: None,
        });
        let plan = plan_repairs(&m, &QcOptions::default()).unwrap();
        let first_opening = plan
            .actions
            .iter()
            .position(|a| matches!(a, RepairAction::MoveOpening { .. }))
            .unwrap();
        let last_entity = plan
            .actions
            .iter()
            .rposition(|a| matches!(a, RepairAction::MoveEntity { .. }))
            .unwrap();
        assert!(last_entity < first_opening);
    }

    #[test]
    fn locked_ids_are_never_changed() {
        let mut m = base();
        m.entities = vec![
            prop("a", rc(6.0, 5.0, 2.0, 1.0)),
            prop("b", rc(7.0, 5.0, 2.0, 1.0)),
        ];
        let mut opts = QcOptions::default();
        opts.locked.insert("b".into());
        let (after, plan, _) = fixed(&m, &opts);
        assert!(plan.actions.iter().all(|a| a.target(&m) == "a"));
        assert_eq!(
            after.entities.iter().find(|e| e.id == "b"),
            m.entities.iter().find(|e| e.id == "b")
        );
        // Both locked: nothing moves, the overlap stays reported.
        opts.locked.insert("a".into());
        let plan = plan_repairs(&m, &opts).unwrap();
        assert!(plan.actions.is_empty());
        assert!(plan.unresolved.iter().any(|i| i.kind == Overlap));
        // A hand-made plan touching a locked id is refused and changes nothing.
        let forged = RepairPlan {
            actions: vec![RepairAction::MoveEntity {
                id: "a".into(),
                from: m.entities[0].rect,
                to: rc(1.0, 5.0, 2.0, 1.0),
            }],
            ..RepairPlan::default()
        };
        let mut t = m.clone();
        assert_eq!(
            apply(&mut t, &forged, &opts),
            Err(QcError::Locked { id: "a".into() })
        );
        assert_eq!(t, m);
        // Locked opening and locked model id (environment).
        let mut m = base();
        m.openings[0].rect = rc(1.0, 3.0, 1.0, 2.0);
        m.environment.ambient = Some((C, 0.9));
        let mut opts = QcOptions::default();
        opts.locked.insert("door".into());
        opts.locked.insert("w".into());
        let plan = plan_repairs(&m, &opts).unwrap();
        assert!(plan.actions.is_empty());
    }

    #[test]
    fn stale_plan_is_rejected_atomically() {
        let mut m = base();
        m.entities = vec![
            prop("a", rc(6.0, 5.0, 2.0, 1.0)),
            prop("b", rc(7.0, 5.0, 2.0, 1.0)),
        ];
        let opts = QcOptions::default();
        let plan = plan_repairs(&m, &opts).unwrap();
        let mut moved = m.clone();
        moved.entities[0].rect.x += 0.5;
        let snapshot = moved.clone();
        assert!(matches!(
            apply(&mut moved, &plan, &opts),
            Err(QcError::Stale { .. })
        ));
        assert_eq!(moved, snapshot);
    }

    #[test]
    fn repairs_a_blocked_door_by_moving_the_crate_and_is_deterministic() {
        let mut m = base();
        m.entities = vec![prop("crate", rc(1.0, 2.0, 1.0, 1.0))];
        let opts = QcOptions::default();
        let (after, plan, u) = fixed(&m, &opts);
        assert!(!has(&after, BlockedDoor));
        assert_eq!(plan, plan_repairs(&m, &opts).unwrap());
        let mut back = after.clone();
        undo(&mut back, &u).unwrap();
        assert_eq!(back, m);
        for a in &plan.actions {
            if let RepairAction::MoveEntity { to, .. } = a {
                for v in [to.x, to.y] {
                    assert_eq!(v, q64(v));
                }
            }
        }
    }

    #[test]
    fn rehomes_opening_with_bad_host() {
        let mut m = base();
        m.openings[0].host = "ghost".into();
        let opts = QcOptions::default();
        let (after, _, u) = fixed(&m, &opts);
        assert_eq!(after.openings[0].host, "wall");
        assert!(after.validate().is_ok());
        let mut back = after;
        undo(&mut back, &u).unwrap();
        assert_eq!(back, m);
    }
}
