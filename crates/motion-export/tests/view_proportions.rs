//! K18: one character keeps its proportions in the front, three-quarter, side
//! and back views. Covers every shipped stick character and each character
//! builder choice. All lengths are rig units (one unit is one pixel at actor
//! scale 1; the characters are about 340–410 units tall).

use motion_library::character_builder::*;
use motion_rig::{ActingInput, EvaluatedPart, FaceView, RigDefinition};
use std::{collections::BTreeSet, path::Path};

/// Skull, limbs and the floor contact are the same drawing in every view.
const SAME: f64 = 0.01;
/// Hair buns and tails move when the head turns sideways (largest shipped: 5).
const TOP_TURNED: f64 = 5.5;
/// From behind, a bun sits on top of the head (largest shipped: 20).
const TOP_BACK: f64 = 21.0;

const VIEWS: [FaceView; 3] = [FaceView::ThreeQuarter, FaceView::Side, FaceView::Back];
const LIMBS: [&str; 6] = ["upper_arm", "forearm", "hand", "thigh", "shin", "foot"];

fn pose(rig: &RigDefinition, emotion: &str, blink: bool, view: FaceView) -> Vec<EvaluatedPart> {
    rig.prepare()
        .unwrap()
        .evaluate_acting(
            &[],
            ActingInput {
                emotion,
                blink,
                view,
                hands: Default::default(),
            },
        )
        .unwrap()
        .0
}

/// `[top, bottom]` of the visible parts.
fn extent(parts: &[EvaluatedPart]) -> [f64; 2] {
    parts
        .iter()
        .filter(|p| p.color[3] > 0)
        .flat_map(|p| &p.points)
        .fold([f64::MAX, f64::MIN], |[lo, hi], q| {
            [lo.min(q.y), hi.max(q.y)]
        })
}

fn check(name: &str, rig: &RigDefinition) {
    // The face fill is the skull; limbs are every part on an arm or leg joint.
    let fixed: BTreeSet<&str> = rig
        .parts
        .iter()
        .filter(|p| p.id == "face" || LIMBS.iter().any(|l| p.joint.starts_with(l)))
        .map(|p| p.id.as_str())
        .collect();
    assert!(fixed.contains("face"), "{name}: no skull part");
    assert!(fixed.len() > LIMBS.len(), "{name}: limbs not found");
    for (emotion, blink) in [
        ("neutral", false),
        ("neutral", true),
        ("happy", false),
        ("sad", false),
        ("surprised", false),
        ("angry", false),
    ] {
        let front = pose(rig, emotion, blink, FaceView::Front);
        let [top, ground] = extent(&front);
        for view in VIEWS {
            let at = format!("{name} {emotion} blink={blink} {view:?}");
            let turned = pose(rig, emotion, blink, view);
            let [turned_top, turned_ground] = extent(&turned);
            assert!(
                (turned_ground - ground).abs() <= SAME,
                "{at}: ground {ground} -> {turned_ground}"
            );
            let limit = if view == FaceView::Back {
                TOP_BACK
            } else {
                TOP_TURNED
            };
            assert!(
                (turned_top - top).abs() <= limit,
                "{at}: top {top} -> {turned_top}"
            );
            for (a, b) in front.iter().zip(&turned) {
                if !fixed.contains(a.id.as_str()) {
                    continue;
                }
                // A hood may draw the head from behind instead of the face.
                if !(a.id == "face" && view == FaceView::Back) {
                    assert_eq!(b.color[3], a.color[3], "{at}: {} hidden", a.id);
                }
                assert_eq!(b.points.len(), a.points.len(), "{at}: {}", a.id);
                for (p, q) in a.points.iter().zip(&b.points) {
                    assert!(
                        (p.x - q.x).abs() <= SAME && (p.y - q.y).abs() <= SAME,
                        "{at}: {} moved from {p:?} to {q:?}",
                        a.id
                    );
                }
            }
        }
    }
}

#[test]
fn shipped_characters_keep_their_proportions_in_every_view() {
    let pack = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/stick-studio");
    let mut checked = 0;
    for dir in ["cast", "characters"] {
        for entry in std::fs::read_dir(pack.join(dir)).unwrap() {
            let path = entry.unwrap().path();
            let source = motion_project::load(&path).unwrap().source;
            for character in motion_script::parse(&source).unwrap().characters.values() {
                if let Some(rig) = &character.rig {
                    check(&path.display().to_string(), rig);
                    checked += 1;
                }
            }
        }
    }
    assert!(checked >= 45, "only {checked} characters found");
}

#[test]
fn builder_characters_keep_their_proportions_in_every_view() {
    let mut recipes = vec![Recipe::default()];
    // Every size combination, then every other choice once.
    for &body in Body::ALL {
        for &height in Height::ALL {
            for &head_size in HeadSize::ALL {
                recipes.push(Recipe {
                    body,
                    height,
                    head_size,
                    ..Default::default()
                });
            }
        }
    }
    macro_rules! each {
        ($($kind:ident $field:ident),+) => {$(
            recipes.extend($kind::ALL.iter().map(|&$field| Recipe { $field, ..Default::default() }));
        )+};
    }
    each!(Head head, Hair hair, Top top, Legs legs, Eyes eyes, Glasses glasses, Hat hat,
          Neckwear neckwear, FacialHair facial_hair);
    for recipe in recipes {
        let rig = build_character("k18", &recipe).unwrap();
        check(&format!("{recipe:?}"), &rig);
    }
}
