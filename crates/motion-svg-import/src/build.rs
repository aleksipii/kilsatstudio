//! Turns recognised shapes into a `motion_rig::RigDefinition`.

use crate::diag::{Code, Diagnostic};
use crate::naming::{describe, LimbKind, Role, Segment, Side, Simple};
use crate::shapes::{Collected, Item, Shape};
use motion_rig::{
    BlinkDefinition, EyesDefinition, OutlineDefinition, OutlineMode, PartVariantDefinition,
    RigDefinition, RigJointDefinition, RigidPartDefinition, VisemeMapDefinition,
};
use std::collections::BTreeMap;

/// Most parts one imported puppet may have.
pub const MAX_PARTS: usize = 128;
/// How far the pupils travel toward a gaze target, in rig units.
const GAZE_TRAVEL: f64 = 3.0;

#[derive(Debug, Clone, Copy, PartialEq)]
struct BBox {
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
}
impl BBox {
    fn of(shapes: &[&Shape]) -> Option<BBox> {
        let mut it = shapes.iter().flat_map(|s| s.points.iter());
        let first = it.next()?;
        let mut b = BBox {
            x0: first[0],
            y0: first[1],
            x1: first[0],
            y1: first[1],
        };
        for p in it {
            b.x0 = b.x0.min(p[0]);
            b.y0 = b.y0.min(p[1]);
            b.x1 = b.x1.max(p[0]);
            b.y1 = b.y1.max(p[1]);
        }
        Some(b)
    }
    fn cx(self) -> f64 {
        (self.x0 + self.x1) / 2.0
    }
    fn top(self) -> [f64; 2] {
        [self.cx(), self.y0]
    }
    fn bottom(self) -> [f64; 2] {
        [self.cx(), self.y1]
    }
    fn height(self) -> f64 {
        self.y1 - self.y0
    }
}

fn round(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}
fn round2(p: [f64; 2]) -> [f64; 2] {
    [round(p[0]), round(p[1])]
}

fn side_name(side: Side) -> char {
    side.letter()
}

fn joint_id(kind: LimbKind, seg: Segment, side: Side) -> String {
    let base = match (kind, seg) {
        (LimbKind::Arm, Segment::Upper) => "upper_arm",
        (LimbKind::Arm, Segment::Lower) => "forearm",
        (LimbKind::Arm, Segment::End) => "hand",
        (LimbKind::Leg, Segment::Upper) => "thigh",
        (LimbKind::Leg, Segment::Lower) => "shin",
        (LimbKind::Leg, Segment::End) => "foot",
    };
    format!("{base}_{}", side_name(side))
}

/// Joint and base part id that a role's shapes attach to.
fn attachment(role: &Role) -> Option<(String, String)> {
    let head = |id: String| Some(("head".to_string(), id));
    match role {
        Role::Simple(Simple::Body) => Some(("torso".into(), "body".into())),
        Role::Simple(s) => head(s.id().into()),
        Role::Brow(s) => head(format!("brow_{}", side_name(*s))),
        Role::Eye(s) => head(format!("eye_{}", side_name(*s))),
        Role::Pupil(s) => head(format!("pupil_{}", side_name(*s))),
        Role::Mouth | Role::MouthShape(_) => head("mouth".into()),
        Role::Limb(kind, side) => {
            let id = joint_id(*kind, Segment::Upper, *side);
            Some((id.clone(), id))
        }
        Role::LimbSegment(kind, side, seg) => {
            let id = joint_id(*kind, *seg, *side);
            Some((id.clone(), id))
        }
        Role::EyeClosed(_) | Role::Transparent => None,
    }
}

fn limb_of(role: &Role) -> Option<(LimbKind, Side)> {
    match role {
        Role::Limb(k, s) | Role::LimbSegment(k, s, _) => Some((*k, *s)),
        _ => None,
    }
}

fn local(point: [f64; 2], origin: [f64; 2]) -> [f64; 2] {
    round2([point[0] - origin[0], point[1] - origin[1]])
}

pub(crate) struct Built {
    pub rig: RigDefinition,
    pub parts_by_group: Vec<(String, Vec<String>)>,
}

pub(crate) fn build(id: &str, collected: &Collected, out: &mut Vec<Diagnostic>) -> Option<Built> {
    let items = &collected.items;
    let shapes_of = |role: &Role| -> Vec<&Shape> {
        items
            .iter()
            .filter(|i| &i.role == role)
            .map(|i| &i.shape)
            .collect()
    };
    let head_shapes = shapes_of(&Role::Simple(Simple::Head));
    let body_shapes = shapes_of(&Role::Simple(Simple::Body));
    for (shapes, simple) in [(&head_shapes, Simple::Head), (&body_shapes, Simple::Body)] {
        if shapes.is_empty() {
            let present = collected.roles_seen.contains_key(&Role::Simple(simple));
            out.push(Diagnostic::error(
                Code::MissingPart,
                simple.id(),
                if present {
                    format!(
                        "Ryhmä «{}» on tyhjä. Lisää siihen vähintään yksi suljettu muoto.",
                        simple.id()
                    )
                } else {
                    format!(
                        "Pakollinen osa puuttuu: ryhmä «{0}» ({1}). Nimeä vastaava ryhmä «{0}» tai «{1}».",
                        simple.id(),
                        if simple == Simple::Head { "pää" } else { "vartalo" }
                    )
                },
            ));
        }
    }
    let (Some(head_box), Some(body_box)) = (BBox::of(&head_shapes), BBox::of(&body_shapes)) else {
        return None;
    };

    // Roles that are recognised but contain no shape.
    for (role, name) in &collected.roles_seen {
        let used = items.iter().any(|i| &i.role == role);
        let structural = matches!(role, Role::Limb(..) | Role::Eye(_) | Role::Mouth);
        if !used && !(structural && items.iter().any(|i| scope_matches(role, &i.role))) {
            if matches!(role, Role::Simple(Simple::Head | Simple::Body)) {
                continue;
            }
            out.push(Diagnostic::warning(
                Code::EmptyGroup,
                format!("«{name}»"),
                "Ryhmässä ei ole yhtään käyttökelpoista muotoa, joten se jää pois.",
            ));
        }
    }

    // Limbs present in the drawing.
    let mut limbs: Vec<(LimbKind, Side)> = Vec::new();
    for kind in [LimbKind::Arm, LimbKind::Leg] {
        for side in [Side::Left, Side::Right] {
            if items.iter().any(|i| limb_of(&i.role) == Some((kind, side))) {
                limbs.push((kind, side));
            } else {
                out.push(Diagnostic::warning(
                    Code::MissingLimb,
                    describe(&Role::Limb(kind, side)),
                    format!(
                        "Raaja «{}» puuttuu. Hahmo toimii ilman sitä, mutta sen ohjaus, IK ja kädessä pidettävät esineet eivät ole käytössä.",
                        describe(&Role::Limb(kind, side))
                    ),
                ));
            }
        }
    }

    // Joint world positions at rest (document space), rotation always zero.
    let mut world: Vec<(String, Option<String>, [f64; 2])> = Vec::new();
    let root = round2([body_box.cx(), body_box.y1]);
    let torso = round2([body_box.cx(), body_box.y0 + body_box.height() * 0.1]);
    let neck = round2(head_box.bottom());
    world.push(("root".into(), None, root));
    world.push(("torso".into(), Some("root".into()), torso));
    world.push(("head".into(), Some("torso".into()), neck));
    let mut ordered = limbs.clone();
    ordered.sort_by_key(|(kind, side)| (matches!(kind, LimbKind::Leg), *side));
    for (kind, side) in &ordered {
        let seg_shapes = |seg| shapes_of(&Role::LimbSegment(*kind, *side, seg));
        let direct = shapes_of(&Role::Limb(*kind, *side));
        let upper_all: Vec<&Shape> = direct
            .iter()
            .copied()
            .chain(seg_shapes(Segment::Upper))
            .collect();
        let all: Vec<&Shape> = upper_all
            .iter()
            .copied()
            .chain(seg_shapes(Segment::Lower))
            .chain(seg_shapes(Segment::End))
            .collect();
        let overall = BBox::of(&all)?;
        let upper = BBox::of(&upper_all);
        let lower = BBox::of(&seg_shapes(Segment::Lower));
        let end = BBox::of(&seg_shapes(Segment::End));
        let (p0, p1, p2) = if lower.is_none() && end.is_none() {
            (
                overall.top(),
                [overall.cx(), overall.y0 + 0.55 * overall.height()],
                [overall.cx(), overall.y0 + 0.9 * overall.height()],
            )
        } else {
            let p0 = upper.unwrap_or(overall).top();
            let p1 = lower
                .map(BBox::top)
                .or(upper.map(BBox::bottom))
                .unwrap_or(p0);
            let p2 = end
                .map(BBox::top)
                .or(lower.map(BBox::bottom))
                .or(upper.map(BBox::bottom))
                .unwrap_or(p1);
            (p0, p1, p2)
        };
        let parent = if *kind == LimbKind::Arm {
            "torso"
        } else {
            "root"
        };
        let ids =
            [Segment::Upper, Segment::Lower, Segment::End].map(|seg| joint_id(*kind, seg, *side));
        world.push((ids[0].clone(), Some(parent.into()), round2(p0)));
        world.push((ids[1].clone(), Some(ids[0].clone()), round2(p1)));
        world.push((ids[2].clone(), Some(ids[1].clone()), round2(p2)));
    }
    let position: BTreeMap<&str, [f64; 2]> =
        world.iter().map(|(id, _, p)| (id.as_str(), *p)).collect();
    let joints: Vec<RigJointDefinition> = world
        .iter()
        .map(|(id, parent, p)| {
            let base = parent.as_deref().map_or([0.0, 0.0], |par| position[par]);
            RigJointDefinition {
                id: id.clone(),
                parent: parent.clone(),
                x: round(p[0] - base[0]),
                y: round(p[1] - base[1]),
                rotation: 0.0,
                scale_x: 1.0,
                scale_y: 1.0,
            }
        })
        .collect();

    // Mouth: base drawing plus one variant per remaining mouth shape.
    let mouth_base_role = if items.iter().any(|i| i.role == Role::Mouth) {
        Some(Role::Mouth)
    } else {
        ["rest", "closed"]
            .iter()
            .map(|v| Role::MouthShape(v))
            .find(|r| items.iter().any(|i| &i.role == r))
    };
    let has_shapes = items.iter().any(|i| matches!(i.role, Role::MouthShape(_)));
    if mouth_base_role.is_none() && has_shapes {
        out.push(Diagnostic::error(
            Code::MissingMouth,
            "mouth",
            "Suun muodot löytyivät, mutta perusmuoto puuttuu. Lisää suuhun omat muodot (mouth) tai muoto «mouth/rest» (lepo) tai «mouth/closed» (kiinni).",
        ));
        return None;
    }
    if mouth_base_role.is_none() {
        out.push(Diagnostic::warning(
            Code::MissingMouth,
            "mouth",
            "Suuta ei löytynyt. Puhe käyttää pään johdettua suuta, kunnes lisäät ryhmän «mouth» (suu).",
        ));
    }

    // Parts in drawing order.
    let mut parts: Vec<RigidPartDefinition> = Vec::new();
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut by_group: Vec<(String, Vec<String>)> = Vec::new();
    let mut first_part_of: BTreeMap<Role, usize> = BTreeMap::new();
    for Item { role, shape } in items {
        let effective = match (&mouth_base_role, role) {
            (Some(base), Role::MouthShape(_)) if role == base => Role::Mouth,
            _ => role.clone(),
        };
        let Some((joint, base_id)) = attachment(&effective) else {
            continue;
        };
        if matches!(effective, Role::MouthShape(_)) {
            continue;
        }
        let n = counts.entry(base_id.clone()).or_insert(0);
        *n += 1;
        let part_id = if *n == 1 {
            base_id.clone()
        } else {
            format!("{base_id}_{n}")
        };
        let origin = position[joint.as_str()];
        first_part_of
            .entry(effective.clone())
            .or_insert(parts.len());
        parts.push(RigidPartDefinition {
            id: part_id.clone(),
            joint,
            points: shape.points.iter().map(|p| local(*p, origin)).collect(),
            color: shape.color,
            outline: shape.outline.map(|(color, width)| OutlineDefinition {
                color,
                width,
                mode: OutlineMode::Over,
            }),
            ..Default::default()
        });
        by_group.push((describe(role), vec![part_id]));
    }
    if parts.len() > MAX_PARTS {
        out.push(Diagnostic::error(
            Code::TooManyParts,
            "",
            format!(
                "Kuvituksessa on liian monta muotoa ({}, enintään {MAX_PARTS}). Yhdistä muotoja ryhmän sisällä.",
                parts.len()
            ),
        ));
        return None;
    }

    // Mouth variants.
    let mut visemes = BTreeMap::new();
    for role in items.iter().map(|i| &i.role) {
        let Role::MouthShape(name) = role else {
            continue;
        };
        if Some(role) == mouth_base_role.as_ref() || visemes.contains_key(*name) {
            continue;
        }
        let mine: Vec<&Shape> = shapes_of(role);
        if mine.len() != 1 {
            out.push(Diagnostic::error(
                Code::MultipleMouthShapes,
                describe(role),
                format!(
                    "Suun muoto «{}» koostuu {} muodosta. Yksi suun muoto voi olla vain yksi suljettu polku: yhdistä muodot.",
                    describe(role),
                    mine.len()
                ),
            ));
            continue;
        }
        let origin = position["head"];
        let shape = mine[0];
        let Some(mouth) = parts.iter_mut().find(|p| p.id == "mouth") else {
            continue;
        };
        mouth.variants.insert(
            (*name).to_string(),
            PartVariantDefinition {
                points: Some(shape.points.iter().map(|p| local(*p, origin)).collect()),
                color: Some(shape.color),
                ..Default::default()
            },
        );
        visemes.insert((*name).to_string(), (*name).to_string());
        by_group.push((describe(role), vec!["mouth".into()]));
    }

    // Closed eyes: blink variants.
    let mut blink_parts = Vec::new();
    for side in [Side::Left, Side::Right] {
        let closed = Role::EyeClosed(side);
        let shapes = shapes_of(&closed);
        if shapes.is_empty() {
            continue;
        }
        let eye_id = format!("eye_{}", side_name(side));
        let Some(eye) = parts.iter_mut().find(|p| p.id == eye_id) else {
            out.push(Diagnostic::error(
                Code::OrphanVariant,
                describe(&closed),
                format!(
                    "«{}» tarvitsee silmän «{eye_id}», jota ei löytynyt. Lisää silmän perusmuoto.",
                    describe(&closed)
                ),
            ));
            continue;
        };
        if shapes.len() != 1 {
            out.push(Diagnostic::error(
                Code::MultipleMouthShapes,
                describe(&closed),
                format!(
                    "«{}» saa olla vain yksi suljettu polku; yhdistä muodot.",
                    describe(&closed)
                ),
            ));
            continue;
        }
        let origin = position["head"];
        eye.variants.insert(
            "blink".into(),
            PartVariantDefinition {
                points: Some(shapes[0].points.iter().map(|p| local(*p, origin)).collect()),
                color: Some(shapes[0].color),
                ..Default::default()
            },
        );
        blink_parts.push(eye_id);
    }
    let pupils: Vec<String> = parts
        .iter()
        .filter(|p| p.id.starts_with("pupil_"))
        .map(|p| p.id.clone())
        .collect();
    let eyes = (!pupils.is_empty() || !blink_parts.is_empty()).then(|| EyesDefinition {
        pupils,
        travel: GAZE_TRAVEL,
        blink: (!blink_parts.is_empty()).then(|| BlinkDefinition {
            parts: blink_parts,
            variant: "blink".into(),
            interval: 4.0,
            duration: 0.12,
        }),
    });

    if out.iter().any(|d| d.severity == crate::Severity::Error) {
        return None;
    }
    Some(Built {
        rig: RigDefinition {
            version: 1,
            id: id.to_string(),
            joints,
            parts,
            visemes: (!visemes.is_empty()).then(|| VisemeMapDefinition {
                part: "mouth".into(),
                map: visemes,
            }),
            eyes,
            ..Default::default()
        },
        parts_by_group: by_group,
    })
}

/// A structural group (limb, eye, mouth) counts as used when any of its
/// sub-roles holds shapes.
fn scope_matches(group: &Role, item: &Role) -> bool {
    match (group, item) {
        (Role::Limb(k, s), Role::LimbSegment(k2, s2, _)) => k == k2 && s == s2,
        (Role::Eye(s), Role::EyeClosed(s2)) => s == s2,
        (Role::Mouth, Role::MouthShape(_)) => true,
        _ => false,
    }
}
