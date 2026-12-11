//! Character builder: a handful of choices (body, head, hair, clothes, colours)
//! become one project-owned [`RigDefinition`] with every viseme (`rest` is the
//! base mouth), a blink, the four emotion expressions and five hand shapes.
//!
//! The output is a pure function of the recipe and the character id. The joint
//! ids and bone lengths equal the stick cast's, so authored FK clips and
//! hand-held props work on built characters. All shapes are original.
use motion_rig::{
    BlinkDefinition, EllipseDefinition, ExpressionVariant, EyesDefinition, HandShapesDefinition,
    HandsDefinition, OutlineDefinition, OutlineMode, PartVariantDefinition, RigDefinition,
    RigJointDefinition, RigidPartDefinition, VisemeMapDefinition, HAND_SHAPE_NAMES, VISEME_NAMES,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Longest accepted character id.
pub const MAX_BUILDER_ID: usize = 48;
/// Recipe schema version.
pub const RECIPE_VERSION: u32 = 1;

macro_rules! choice {
    ($(#[$doc:meta])* $name:ident { $($variant:ident => $label:literal),+ $(,)? }) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum $name { $($variant),+ }
        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$variant),+];
            /// Finnish name shown in the editor.
            pub fn label(self) -> &'static str {
                match self { $($name::$variant => $label),+ }
            }
        }
    };
}
choice!(Body { Slim => "Hoikka", Medium => "Tavallinen", Sturdy => "Tanakka" });
choice!(Head { Round => "Pyöreä", Oval => "Soikea", Square => "Kulmikas" });
choice!(Hair {
    Bald => "Kalju",
    Short => "Lyhyt",
    Bob => "Polkka",
    Long => "Pitkä",
    Bun => "Nuttura",
    Spiky => "Piikit",
});
choice!(Top {
    Tee => "T-paita",
    Sweater => "Neule",
    Jacket => "Takki",
    Dress => "Mekko",
});
choice!(Legs { Trousers => "Housut", Shorts => "Shortsit", Skirt => "Hame" });

pub type Rgb = [u8; 3];

/// Everything the builder needs; unknown fields and versions are rejected.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recipe {
    pub version: u32,
    pub body: Body,
    pub head: Head,
    pub hair: Hair,
    pub top: Top,
    /// Ignored under a dress.
    pub legs: Legs,
    pub skin_color: Rgb,
    pub hair_color: Rgb,
    pub top_color: Rgb,
    pub legs_color: Rgb,
    pub shoe_color: Rgb,
}
impl Default for Recipe {
    fn default() -> Self {
        Self {
            version: RECIPE_VERSION,
            body: Body::Medium,
            head: Head::Round,
            hair: Hair::Short,
            top: Top::Sweater,
            legs: Legs::Trousers,
            skin_color: [236, 194, 160],
            hair_color: [92, 62, 44],
            top_color: [74, 128, 150],
            legs_color: [58, 66, 92],
            shoe_color: [42, 40, 44],
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum BuildError {
    #[error("character id must be 1–{MAX_BUILDER_ID} ASCII letters, digits, `_` or `-`")]
    InvalidId,
    #[error("unsupported character recipe version {0}")]
    UnsupportedVersion(u32),
    #[error("built rig is invalid: {0:?}")]
    Rig(motion_rig::Error),
}

const INK: [u8; 4] = [36, 40, 45, 255];
const WHITE: [u8; 4] = [250, 249, 245, 255];
const HIDDEN: [u8; 4] = [0, 0, 0, 0];

fn rgba([r, g, b]: Rgb) -> [u8; 4] {
    [r, g, b, 255]
}
fn shade([r, g, b]: Rgb) -> [u8; 4] {
    let d = |v: u8| (u16::from(v) * 3 / 4) as u8;
    [d(r), d(g), d(b), 255]
}
fn outline(width: f64) -> OutlineDefinition {
    OutlineDefinition {
        color: INK,
        width,
        mode: OutlineMode::Behind,
    }
}
fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn ellipse(
    id: &str,
    joint: &str,
    [cx, cy, rx, ry]: [f64; 4],
    color: [u8; 4],
    line: f64,
) -> RigidPartDefinition {
    RigidPartDefinition {
        id: id.into(),
        joint: joint.into(),
        ellipse: Some(EllipseDefinition { cx, cy, rx, ry }),
        color,
        outline: (line > 0.0).then(|| outline(line)),
        ..Default::default()
    }
}
fn polygon(
    id: &str,
    joint: &str,
    points: &[[f64; 2]],
    color: [u8; 4],
    smooth: u32,
    line: f64,
) -> RigidPartDefinition {
    RigidPartDefinition {
        id: id.into(),
        joint: joint.into(),
        points: points.iter().map(|p| p.map(round2)).collect(),
        color,
        smooth,
        outline: (line > 0.0).then(|| outline(line)),
        ..Default::default()
    }
}
/// A limb with round caps reaching one radius past both pivots, so neighbouring
/// segments stay joined when bent.
fn capsule(id: &str, joint: &str, length: f64, radius: f64, color: [u8; 4]) -> RigidPartDefinition {
    use std::f64::consts::PI;
    let mut points = Vec::with_capacity(14);
    for (y, first) in [(0.0, PI), (length, 2.0 * PI)] {
        for step in 0..7 {
            let theta = first + PI * f64::from(step) / 6.0;
            // The first cap points up (-y), the second down.
            let (sin, cos) = theta.sin_cos();
            points.push([radius * cos, y + radius * sin]);
        }
    }
    polygon(id, joint, &points, color, 0, 1.6)
}
fn shape(points: &[[f64; 2]]) -> PartVariantDefinition {
    PartVariantDefinition {
        points: Some(points.iter().map(|p| p.map(round2)).collect()),
        ..Default::default()
    }
}
fn oval(cx: f64, cy: f64, rx: f64, ry: f64) -> PartVariantDefinition {
    PartVariantDefinition {
        ellipse: Some(EllipseDefinition { cx, cy, rx, ry }),
        ..Default::default()
    }
}
fn recolor(color: [u8; 4]) -> PartVariantDefinition {
    PartVariantDefinition {
        color: Some(color),
        ..Default::default()
    }
}
fn hidden_behind(mut part: RigidPartDefinition) -> RigidPartDefinition {
    part.views.insert("back".into(), recolor(HIDDEN));
    part
}

struct Widths {
    shoulder: f64,
    hip: f64,
    arm: f64,
    leg: f64,
}
fn widths(body: Body) -> Widths {
    let (shoulder, hip, arm, leg) = match body {
        Body::Slim => (22.0, 17.0, 6.0, 7.5),
        Body::Medium => (28.0, 23.0, 7.5, 9.0),
        Body::Sturdy => (37.0, 33.0, 9.5, 11.0),
    };
    Widths {
        shoulder,
        hip,
        arm,
        leg,
    }
}

fn joints(w: &Widths) -> Vec<RigJointDefinition> {
    let joint =
        |id: String, parent: Option<String>, x: f64, y: f64, rotation: f64| RigJointDefinition {
            id,
            parent,
            x,
            y,
            rotation,
            scale_x: 1.0,
            scale_y: 1.0,
        };
    let mut joints = vec![
        joint("root".into(), None, 0.0, 0.0, 0.0),
        joint("torso".into(), Some("root".into()), 0.0, -85.0, 0.0),
        joint("head".into(), Some("torso".into()), 0.0, -110.0, 0.0),
    ];
    for (side, sign) in [("l", -1.0), ("r", 1.0)] {
        let id = |name: &str| format!("{name}_{side}");
        joints.extend([
            joint(
                id("upper_arm"),
                Some("torso".into()),
                sign * w.shoulder,
                -58.0,
                -sign * 0.16,
            ),
            joint(id("forearm"), Some(id("upper_arm")), 0.0, 58.0, 0.0),
            joint(id("hand"), Some(id("forearm")), 0.0, 54.0, 0.0),
        ]);
    }
    for (side, sign) in [("l", -1.0), ("r", 1.0)] {
        let id = |name: &str| format!("{name}_{side}");
        joints.extend([
            joint(
                id("thigh"),
                Some("root".into()),
                sign * w.hip * 0.55,
                0.0,
                -sign * 0.055,
            ),
            joint(id("shin"), Some(id("thigh")), 0.0, 70.0, 0.0),
            joint(id("foot"), Some(id("shin")), 0.0, 62.0, 0.0),
        ]);
    }
    joints
}

fn legs(recipe: &Recipe, w: &Widths) -> Vec<RigidPartDefinition> {
    let skin = rgba(recipe.skin_color);
    let cloth = rgba(recipe.legs_color);
    let (thigh, shin) = match (recipe.top, recipe.legs) {
        (Top::Dress, _) | (_, Legs::Skirt) => (skin, skin),
        (_, Legs::Shorts) => (cloth, skin),
        (_, Legs::Trousers) => (cloth, cloth),
    };
    let mut parts = Vec::new();
    for (side, sign) in [("l", -1.0), ("r", 1.0)] {
        let id = |name: &str| format!("{name}_{side}");
        parts.push(capsule(&id("thigh"), &id("thigh"), 70.0, w.leg, thigh));
        parts.push(capsule(&id("shin"), &id("shin"), 62.0, w.leg - 1.0, shin));
        parts.push(ellipse(
            &id("foot"),
            &id("foot"),
            [sign * 5.0, 5.0, w.leg + 9.0, 8.0],
            rgba(recipe.shoe_color),
            1.6,
        ));
    }
    parts
}

fn torso(recipe: &Recipe, w: &Widths) -> Vec<RigidPartDefinition> {
    let top = rgba(recipe.top_color);
    let (s, h) = (w.shoulder, w.hip);
    let mut parts = Vec::new();
    if recipe.top != Top::Dress {
        let cloth = rgba(recipe.legs_color);
        parts.push(if recipe.legs == Legs::Skirt {
            polygon(
                "skirt",
                "root",
                &[[-h, -12.0], [h, -12.0], [h + 14.0, 48.0], [-h - 14.0, 48.0]],
                cloth,
                0,
                1.8,
            )
        } else {
            polygon(
                "hips",
                "root",
                &[[-h, -14.0], [h, -14.0], [h - 1.0, 12.0], [-h + 1.0, 12.0]],
                cloth,
                0,
                1.8,
            )
        });
    }
    parts.push(capsule("neck", "head", 40.0, 7.0, rgba(recipe.skin_color)));
    // The chest hangs from the torso joint and reaches down over the hips.
    let hem = if recipe.top == Top::Dress {
        // Torso y = 85 is the hip line.
        [[h + 20.0, 133.0], [-h - 20.0, 133.0]]
    } else {
        [[h, 78.0], [-h, 78.0]]
    };
    parts.push(polygon(
        "chest",
        "torso",
        &[
            [-s + 6.0, -70.0],
            [s - 6.0, -70.0],
            [s + 3.0, -55.0],
            [h - 3.0, 20.0],
            hem[0],
            hem[1],
            [-h + 3.0, 20.0],
            [-s - 3.0, -55.0],
        ],
        top,
        0,
        1.8,
    ));
    let trim = shade(recipe.top_color);
    match recipe.top {
        Top::Tee => {}
        Top::Sweater => {
            parts.push(ellipse(
                "collar",
                "torso",
                [0.0, -68.0, 12.0, 5.0],
                trim,
                1.0,
            ));
            parts.push(polygon(
                "waistband",
                "torso",
                &[[-h, 68.0], [h, 68.0], [h, 78.0], [-h, 78.0]],
                trim,
                0,
                1.0,
            ));
        }
        Top::Jacket => {
            parts.push(hidden_behind(polygon(
                "shirt_front",
                "torso",
                &[[-12.0, -69.0], [12.0, -69.0], [0.0, -24.0]],
                WHITE,
                0,
                1.2,
            )));
            parts.push(hidden_behind(polygon(
                "zipper",
                "torso",
                &[[-1.5, -24.0], [1.5, -24.0], [1.5, 76.0], [-1.5, 76.0]],
                trim,
                0,
                0.0,
            )));
        }
        Top::Dress => parts.push(polygon(
            "belt",
            "torso",
            &[
                [-h + 3.0, 18.0],
                [h - 3.0, 18.0],
                [h - 1.0, 28.0],
                [-h + 1.0, 28.0],
            ],
            trim,
            0,
            1.0,
        )),
    }
    parts
}

/// A mitten hand: fingers as one block, the thumb toward the body.
/// `bumps` are (angle°, length, half-width°) on a round palm of radius `base`.
fn hand_outline(bumps: &[(f64, f64, f64)], base: f64) -> PartVariantDefinition {
    let mut angles: Vec<f64> = (0..8).map(|k| f64::from(k) * 45.0).collect();
    for &(angle, _, half) in bumps {
        for f in [-1.0, -0.75, -0.4, 0.0, 0.4, 0.75, 1.0] {
            angles.push((angle + f * half).rem_euclid(360.0));
        }
    }
    angles.sort_by(f64::total_cmp);
    angles.dedup_by(|a, b| (*a - *b).abs() < 0.5);
    let points: Vec<[f64; 2]> = angles
        .into_iter()
        .map(|degrees| {
            let mut radius = base;
            for &(angle, length, half) in bumps {
                let u = ((degrees - angle + 180.0).rem_euclid(360.0) - 180.0) / half;
                if u.abs() < 1.0 {
                    radius = radius.max(base + length * (1.0 - u.powi(4)).sqrt());
                }
            }
            let (sin, cos) = degrees.to_radians().sin_cos();
            [radius * cos, 3.0 + radius * sin]
        })
        .collect();
    PartVariantDefinition {
        smooth: Some(2),
        ..shape(&points)
    }
}

fn arms(recipe: &Recipe, w: &Widths) -> Vec<RigidPartDefinition> {
    let skin = rgba(recipe.skin_color);
    let top = rgba(recipe.top_color);
    let forearm = match recipe.top {
        Top::Tee | Top::Dress => skin,
        Top::Sweater | Top::Jacket => top,
    };
    let mut parts = Vec::new();
    for (side, inward) in [("l", 1.0), ("r", -1.0)] {
        let id = |name: &str| format!("{name}_{side}");
        parts.push(capsule(
            &id("upper_arm"),
            &id("upper_arm"),
            58.0,
            w.arm,
            top,
        ));
        parts.push(capsule(
            &id("forearm"),
            &id("forearm"),
            54.0,
            w.arm - 1.0,
            forearm,
        ));
        let mut hand = ellipse(&id("hand"), &id("hand"), [0.0, 3.0, 8.0, 10.0], skin, 1.6);
        let thumb = 90.0 - inward * 60.0;
        for name in HAND_SHAPE_NAMES {
            let variant = match name {
                "fist" => oval(0.0, 3.0, 9.5, 9.0),
                "grip" => oval(0.0, 2.5, 10.0, 8.0),
                "open" => hand_outline(
                    &[(90.0, 9.0, 40.0), (thumb - inward * 25.0, 7.0, 16.0)],
                    8.0,
                ),
                "point" => hand_outline(
                    &[(90.0 + inward * 8.0, 12.0, 11.0), (thumb, 4.0, 18.0)],
                    8.4,
                ),
                _ => hand_outline(&[(90.0 + inward * 10.0, 9.0, 14.0)], 8.8),
            };
            hand.variants.insert(name.into(), variant);
        }
        parts.push(hand);
    }
    parts
}

fn head_half(head: Head) -> (f64, f64) {
    match head {
        Head::Round => (42.0, 42.0),
        Head::Oval => (37.0, 47.0),
        Head::Square => (40.0, 43.0),
    }
}

/// Hair covering the back of the head, down to `nape`.
fn hair_back(hw: f64, hh: f64, nape: f64) -> PartVariantDefinition {
    shape(&[
        [-hw - 3.0, nape],
        [-hw - 4.0, -hh * 0.35],
        [-hw * 0.7, -hh - 1.0],
        [0.0, -hh - 7.0],
        [hw * 0.7, -hh - 1.0],
        [hw + 4.0, -hh * 0.35],
        [hw + 3.0, nape],
        [0.0, nape + 6.0],
    ])
}

/// `(behind the face, in front of the face)`.
fn hair(recipe: &Recipe) -> (Vec<RigidPartDefinition>, Vec<RigidPartDefinition>) {
    if recipe.hair == Hair::Bald {
        return (Vec::new(), Vec::new());
    }
    let (hw, hh) = head_half(recipe.head);
    let color = rgba(recipe.hair_color);
    // A square head's corners need hair reaching further out and up.
    let (cx, cy) = if recipe.head == Head::Square {
        (hw + 2.0, -hh - 4.0)
    } else {
        (hw * 0.85, -hh * 0.82)
    };
    let fringe: Vec<[f64; 2]> = if recipe.hair == Hair::Spiky {
        vec![
            [-hw - 1.0, -hh * 0.3],
            [-hw - 4.0, -hh - 5.0],
            [-hw * 0.55, -hh - 4.0],
            [-hw * 0.45, -hh - 20.0],
            [-hw * 0.1, -hh - 6.0],
            [hw * 0.15, -hh - 23.0],
            [hw * 0.4, -hh - 6.0],
            [hw * 0.8, -hh - 18.0],
            [hw * 0.75, -hh - 5.0],
            [hw + 5.0, -hh - 4.0],
            [hw + 1.0, -hh * 0.3],
            [hw * 0.6, -hh * 0.8],
            [-hw * 0.6, -hh * 0.8],
        ]
    } else {
        vec![
            [-hw - 2.0, -hh * 0.2],
            [-cx, cy],
            [-hw * 0.35, -hh - 6.0],
            [hw * 0.35, -hh - 6.0],
            [cx, cy],
            [hw + 2.0, -hh * 0.2],
            // The fringe ends above the brows, even raised ones, so the
            // expressions stay readable under every hairstyle.
            [hw * 0.7, -hh * 0.74],
            [hw * 0.1, -hh * 0.84],
            [-hw * 0.6, -hh * 0.78],
        ]
    };
    let mut cap = polygon("hair_front", "head", &fringe, color, 0, 1.6);
    let nape = match recipe.hair {
        Hair::Long => hh + 16.0,
        Hair::Bob => hh * 0.65,
        _ => hh * 0.45,
    };
    cap.views.insert("back".into(), hair_back(hw, hh, nape));
    let behind = match recipe.hair {
        Hair::Bob => vec![polygon(
            "hair_rear",
            "head",
            &[
                [-hw - 9.0, hh * 0.7],
                [-hw - 8.0, -hh * 0.5],
                [-hw * 0.5, -hh - 6.0],
                [hw * 0.5, -hh - 6.0],
                [hw + 8.0, -hh * 0.5],
                [hw + 9.0, hh * 0.7],
            ],
            color,
            4,
            1.8,
        )],
        Hair::Long => vec![polygon(
            "hair_rear",
            "head",
            &[
                [-hw - 12.0, hh + 46.0],
                [-hw - 7.0, -hh * 0.5],
                [-hw * 0.5, -hh - 6.0],
                [hw * 0.5, -hh - 6.0],
                [hw + 7.0, -hh * 0.5],
                [hw + 12.0, hh + 46.0],
            ],
            color,
            4,
            1.8,
        )],
        Hair::Bun => vec![ellipse(
            "hair_rear",
            "head",
            [0.0, -hh - 12.0, 19.0, 17.0],
            color,
            1.8,
        )],
        _ => Vec::new(),
    };
    (behind, vec![cap])
}

/// Every viseme except `rest`, which is deliberately not mapped: scene
/// evaluation then leaves a silent mouth as drawn, so the base shape serves as
/// the rest mouth and an emotion's smile or frown stays visible between lines.
fn speaking_visemes() -> impl Iterator<Item = &'static str> {
    VISEME_NAMES.into_iter().filter(|name| *name != "rest")
}

/// Mouth radii of `speaking_visemes`, in the same order.
const MOUTHS: [[f64; 2]; 12] = [
    [10.0, 0.9],
    [9.0, 3.0],
    [9.0, 5.0],
    [11.0, 6.0],
    [12.0, 2.5],
    [8.0, 6.0],
    [9.0, 7.0],
    [11.0, 11.0],
    [13.0, 5.0],
    [14.0, 3.0],
    [7.0, 10.0],
    [5.0, 7.0],
];

/// `(face, brows)`: the brows are drawn over the fringe.
fn face(recipe: &Recipe) -> (Vec<RigidPartDefinition>, Vec<RigidPartDefinition>) {
    let (hw, hh) = head_half(recipe.head);
    let skin = rgba(recipe.skin_color);
    let mut parts = vec![if recipe.head == Head::Square {
        polygon(
            "face",
            "head",
            &[
                [-hw, -hh],
                [0.0, -hh - 2.0],
                [hw, -hh],
                [hw + 1.0, 0.0],
                [hw - 2.0, hh],
                [0.0, hh + 2.0],
                [-hw + 2.0, hh],
                [-hw - 1.0, 0.0],
            ],
            skin,
            4,
            2.2,
        )
    } else {
        ellipse("face", "head", [0.0, 0.0, hw, hh], skin, 2.2)
    }];
    let brow_color = shade(recipe.hair_color);
    let mut brows = Vec::new();
    for (side, cx) in [("l", -16.0), ("r", 16.0)] {
        let mut eye = ellipse(
            &format!("eye_{side}"),
            "head",
            [cx, -3.0, 8.0, 9.0],
            WHITE,
            1.2,
        );
        eye.variants.insert(
            "blink".into(),
            PartVariantDefinition {
                color: Some(INK),
                ..oval(cx, -3.0, 8.0, 1.1)
            },
        );
        let mut pupil = ellipse(
            &format!("pupil_{side}"),
            "head",
            [cx, -2.0, 3.1, 4.2],
            INK,
            0.0,
        );
        pupil.variants.insert("blink".into(), recolor(HIDDEN));
        let (x0, x1) = (cx - 9.0, cx + 9.0);
        // A bar from height `a` at the left end to `b` at the right end.
        let bar = |a: f64, b: f64| [[x0, a], [x1, b], [x1, b + 3.0], [x0, a + 3.0]];
        let mut brow = polygon(
            &format!("brow_{side}"),
            "head",
            &bar(-21.0, -21.0),
            brow_color,
            0,
            0.0,
        );
        let mirror = |a: f64, b: f64| if side == "l" { bar(a, b) } else { bar(b, a) };
        for (name, variant) in [
            (
                "happy",
                shape(&[
                    [x0, -25.0],
                    [cx, -28.0],
                    [x1, -25.0],
                    [x1, -22.0],
                    [cx, -25.0],
                    [x0, -22.0],
                ]),
            ),
            ("raised", shape(&bar(-31.0, -31.0))),
            ("worried", shape(&mirror(-20.0, -27.0))),
            ("angry", shape(&mirror(-27.0, -19.0))),
        ] {
            brow.variants.insert(name.into(), variant);
        }
        parts.extend([eye, pupil]);
        brows.push(hidden_behind(brow));
    }
    let mut mouth = ellipse("mouth", "head", [0.0, 21.0, 10.0, 1.6], INK, 0.0);
    for (name, [rx, ry]) in speaking_visemes().zip(MOUTHS) {
        mouth.variants.insert(name.into(), oval(0.0, 21.0, rx, ry));
    }
    if let Some(teeth) = mouth.variants.get_mut("teeth_lip") {
        teeth.color = Some(WHITE);
        teeth.outline = Some(OutlineDefinition {
            color: INK,
            width: 1.6,
            mode: OutlineMode::Behind,
        });
    }
    let curve = |points: [[f64; 2]; 8]| PartVariantDefinition {
        smooth: Some(2),
        ..shape(&points)
    };
    mouth.variants.insert(
        "smile".into(),
        curve([
            [-12.0, 17.0],
            [-6.0, 21.0],
            [0.0, 22.0],
            [6.0, 21.0],
            [12.0, 17.0],
            [7.0, 24.0],
            [0.0, 26.0],
            [-7.0, 24.0],
        ]),
    );
    mouth.variants.insert(
        "frown".into(),
        curve([
            [-11.0, 25.0],
            [-6.0, 21.0],
            [0.0, 20.0],
            [6.0, 21.0],
            [11.0, 25.0],
            [6.0, 24.0],
            [0.0, 23.0],
            [-6.0, 24.0],
        ]),
    );
    parts.push(mouth);
    (parts, brows)
}

fn expressions() -> BTreeMap<String, Vec<ExpressionVariant>> {
    [
        ("happy", "happy", "smile"),
        ("sad", "worried", "frown"),
        ("surprised", "raised", "o"),
        ("angry", "angry", "closed"),
    ]
    .into_iter()
    .map(|(emotion, brow, mouth)| {
        let entries = [("brow_l", brow), ("brow_r", brow), ("mouth", mouth)]
            .map(|(part, variant)| ExpressionVariant {
                part: part.into(),
                variant: variant.into(),
            })
            .into();
        (emotion.to_string(), entries)
    })
    .collect()
}

/// Build and validate the rig of character `id`.
pub fn build_character(id: &str, recipe: &Recipe) -> Result<RigDefinition, BuildError> {
    if id.is_empty()
        || id.len() > MAX_BUILDER_ID
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return Err(BuildError::InvalidId);
    }
    if recipe.version != RECIPE_VERSION {
        return Err(BuildError::UnsupportedVersion(recipe.version));
    }
    let w = widths(recipe.body);
    let (behind, front) = hair(recipe);
    // Part order is draw order.
    let mut parts = behind;
    parts.extend(legs(recipe, &w));
    parts.extend(torso(recipe, &w));
    parts.extend(arms(recipe, &w));
    let (face, brows) = face(recipe);
    parts.extend(face);
    parts.extend(front);
    parts.extend(brows);
    let hand = |side: &str| HandShapesDefinition {
        part: format!("hand_{side}"),
        shapes: HAND_SHAPE_NAMES
            .iter()
            .map(|name| (name.to_string(), name.to_string()))
            .collect(),
    };
    let rig = RigDefinition {
        version: 1,
        id: format!("{}_built", id.to_ascii_lowercase()),
        joints: joints(&w),
        parts,
        visemes: Some(VisemeMapDefinition {
            part: "mouth".into(),
            map: speaking_visemes()
                .map(|name| (name.to_string(), name.to_string()))
                .collect(),
        }),
        expressions: expressions(),
        eyes: Some(EyesDefinition {
            pupils: vec!["pupil_l".into(), "pupil_r".into()],
            travel: 3.4,
            blink: Some(BlinkDefinition {
                parts: ["eye_l", "eye_r", "pupil_l", "pupil_r"]
                    .map(String::from)
                    .into(),
                variant: "blink".into(),
                interval: 3.6,
                duration: 0.12,
            }),
        }),
        hands: Some(HandsDefinition {
            left: Some(hand("l")),
            right: Some(hand("r")),
        }),
        ..Default::default()
    };
    rig.validate().map_err(BuildError::Rig)?;
    Ok(rig)
}
