//! Recipe version 2: height, head size, eye styles, accessories and the idle
//! layer, and the promise that version 1 recipes build their old rigs.
use motion_library::character_builder::*;
use motion_rig::{ActingInput, FaceView, EMOTION_NAMES, VISEME_NAMES};
use sha2::{Digest, Sha256};

fn version_1_recipes() -> impl Iterator<Item = Recipe> {
    Body::ALL.iter().flat_map(|&body| {
        Head::ALL.iter().flat_map(move |&head| {
            Hair::ALL.iter().flat_map(move |&hair| {
                Top::ALL.iter().flat_map(move |&top| {
                    Legs::ALL.iter().map(move |&legs| Recipe {
                        version: 1,
                        body,
                        head,
                        hair,
                        top,
                        legs,
                        ..Recipe::default()
                    })
                })
            })
        })
    })
}

/// Every new choice at least once, each on top of the default recipe.
fn version_2_recipes() -> Vec<Recipe> {
    let base = Recipe::default();
    let mut recipes = vec![base];
    recipes.extend(Height::ALL.iter().map(|&height| Recipe { height, ..base }));
    recipes.extend(
        HeadSize::ALL
            .iter()
            .map(|&head_size| Recipe { head_size, ..base }),
    );
    recipes.extend(Eyes::ALL.iter().map(|&eyes| Recipe { eyes, ..base }));
    recipes.extend(
        Glasses::ALL
            .iter()
            .map(|&glasses| Recipe { glasses, ..base }),
    );
    recipes.extend(Hat::ALL.iter().map(|&hat| Recipe { hat, ..base }));
    recipes.extend(
        Neckwear::ALL
            .iter()
            .map(|&neckwear| Recipe { neckwear, ..base }),
    );
    recipes.extend(FacialHair::ALL.iter().map(|&facial_hair| Recipe {
        facial_hair,
        ..base
    }));
    // Everything at once, on each head and hairstyle.
    for &head in Head::ALL {
        for &hair in Hair::ALL {
            recipes.push(Recipe {
                head,
                hair,
                height: Height::Tall,
                head_size: HeadSize::Large,
                eyes: Eyes::Lashes,
                glasses: Glasses::Square,
                hat: Hat::Beanie,
                neckwear: Neckwear::Scarf,
                facial_hair: FacialHair::Beard,
                ..base
            });
            recipes.push(Recipe {
                head,
                hair,
                height: Height::Short,
                head_size: HeadSize::Small,
                eyes: Eyes::Dots,
                glasses: Glasses::Round,
                hat: Hat::Cap,
                neckwear: Neckwear::Tie,
                facial_hair: FacialHair::Mustache,
                top: Top::Jacket,
                ..base
            });
        }
    }
    recipes
}

#[test]
fn version_1_recipes_build_exactly_the_old_rigs() {
    // SHA-256 of the YAML of every version 1 combination, recorded from the
    // builder before version 2 existed.
    let mut hasher = Sha256::new();
    for recipe in version_1_recipes() {
        let rig = build_character("TESTI", &recipe).unwrap();
        assert!(rig.idle.is_none());
        hasher.update(serde_yaml::to_string(&rig).unwrap().as_bytes());
    }
    assert_eq!(
        format!("{:x}", hasher.finalize()),
        "d0b7da809591dc410e8c89b09ba62961658b646c13c06736a935836eaa6d1128"
    );
    // A version 1 recipe written before the new fields existed still loads.
    let mut old = serde_json::to_value(Recipe {
        version: 1,
        ..Recipe::default()
    })
    .unwrap();
    for field in [
        "height",
        "head_size",
        "eyes",
        "glasses",
        "hat",
        "neckwear",
        "facial_hair",
        "accessory_color",
    ] {
        old.as_object_mut().unwrap().remove(field);
    }
    let old: Recipe = serde_json::from_value(old).unwrap();
    assert_eq!(old.version, 1);
    build_character("A", &old).unwrap();
    // Version 1 cannot ask for version 2 choices.
    let mixed = Recipe {
        hat: Hat::Cap,
        ..old
    };
    assert!(matches!(
        build_character("A", &mixed),
        Err(BuildError::NotInVersion1("hat"))
    ));
}

#[test]
fn version_2_defaults_keep_the_old_drawing_and_add_the_idle_layer() {
    for recipe in version_1_recipes().step_by(7) {
        let old = build_character("A", &recipe).unwrap();
        let new = build_character(
            "A",
            &Recipe {
                version: 2,
                ..recipe
            },
        )
        .unwrap();
        assert_eq!(old.joints, new.joints);
        // Same parts; only forearms and hands move in front of the face.
        let by_id = |parts: &[motion_rig::RigidPartDefinition]| {
            let mut parts = parts.to_vec();
            parts.sort_by(|a, b| a.id.cmp(&b.id));
            parts
        };
        assert_eq!(by_id(&old.parts), by_id(&new.parts));
        let last: Vec<_> = new.parts[new.parts.len() - 4..]
            .iter()
            .map(|p| p.id.as_str())
            .collect();
        assert_eq!(last, ["forearm_l", "hand_l", "forearm_r", "hand_r"]);
        assert_eq!(old.eyes, new.eyes);
        assert!(new.idle.is_some());
    }
}

#[test]
fn every_new_choice_builds_a_complete_acting_rig() {
    for recipe in version_2_recipes() {
        let rig = build_character("UUSI", &recipe).unwrap_or_else(|e| panic!("{recipe:?}: {e}"));
        // The mouth stays the lip-sync part with every viseme but rest.
        let mouth = rig.parts.iter().find(|p| p.id == "mouth").unwrap();
        assert_eq!(mouth.joint, "head");
        assert_eq!(rig.visemes.as_ref().unwrap().part, "mouth");
        // Version 4 adds `grit`, the angry mouth, to smile and frown.
        let drawn = if recipe.version >= 4 { 3 } else { 2 };
        assert_eq!(mouth.variants.len(), VISEME_NAMES.len() - 1 + drawn);
        let prepared = rig.prepare().unwrap();
        for view in [
            FaceView::Front,
            FaceView::ThreeQuarter,
            FaceView::Side,
            FaceView::Back,
        ] {
            for emotion in EMOTION_NAMES {
                for blink in [false, true] {
                    let input = ActingInput {
                        emotion,
                        blink,
                        view,
                        hands: Default::default(),
                    };
                    let (_, mouth) = prepared.evaluate_acting(&[], input).unwrap();
                    assert_eq!(mouth.unwrap().shapes.len(), VISEME_NAMES.len() - 1);
                }
            }
        }
        let yaml = serde_yaml::to_string(&rig).unwrap();
        assert!(yaml.len() < 60_000, "{}", yaml.len());
    }
}

/// Lowest drawn point of the rest pose and the top of the head.
fn extent(recipe: &Recipe) -> (f64, f64) {
    let parts = build_character("A", recipe)
        .unwrap()
        .evaluate_parts()
        .unwrap();
    let ys = |id: &str| {
        parts
            .iter()
            .filter(|p| p.id == id)
            .flat_map(|p| p.points.iter().map(|q| q.y))
            .collect::<Vec<_>>()
    };
    let sole = ["foot_l", "foot_r"]
        .iter()
        .flat_map(|id| ys(id))
        .fold(f64::MIN, f64::max);
    let top = ys("face").into_iter().fold(f64::MAX, f64::min);
    (sole, top)
}

#[test]
fn height_and_head_size_change_proportions_with_the_feet_on_the_floor() {
    let base = Recipe::default();
    let (floor, top) = extent(&base);
    let mut tops = Vec::new();
    for &height in Height::ALL {
        let (sole, top) = extent(&Recipe { height, ..base });
        assert!(
            (sole - floor).abs() < 0.1,
            "{height:?}: soles at {sole}, not {floor}"
        );
        tops.push(top);
    }
    assert!(
        tops[0] > top && tops[2] < top,
        "short is lower, tall higher: {tops:?}"
    );
    let face_height = |head_size| {
        let parts = build_character("A", &Recipe { head_size, ..base })
            .unwrap()
            .evaluate_parts()
            .unwrap();
        let face = parts.iter().find(|p| p.id == "face").unwrap();
        let (lo, hi) = face
            .points
            .iter()
            .fold((f64::MAX, f64::MIN), |(lo, hi), p| {
                (lo.min(p.y), hi.max(p.y))
            });
        (hi - lo, hi)
    };
    let (small, small_chin) = face_height(HeadSize::Small);
    let (medium, medium_chin) = face_height(HeadSize::Medium);
    let (large, large_chin) = face_height(HeadSize::Large);
    assert!(small < medium && medium < large);
    // The chin stays where the neck meets it.
    assert!((small_chin - medium_chin).abs() < 0.5 && (large_chin - medium_chin).abs() < 0.5);
}

#[test]
fn accessories_and_eye_styles_change_the_drawing_and_blink() {
    let base = build_character("A", &Recipe::default()).unwrap();
    for recipe in version_2_recipes().into_iter().skip(1) {
        if recipe.height == Height::Medium
            && recipe.head_size == HeadSize::Medium
            && recipe.eyes == Eyes::Round
            && recipe.glasses == Glasses::None
            && recipe.hat == Hat::None
            && recipe.neckwear == Neckwear::None
            && recipe.facial_hair == FacialHair::None
        {
            continue;
        }
        assert_ne!(build_character("A", &recipe).unwrap(), base, "{recipe:?}");
    }
    let lashes = build_character(
        "A",
        &Recipe {
            eyes: Eyes::Lashes,
            ..Recipe::default()
        },
    )
    .unwrap();
    let blink = &lashes.eyes.as_ref().unwrap().blink.as_ref().unwrap().parts;
    assert!(blink.contains(&"lashes_l".to_string()) && blink.contains(&"lashes_r".to_string()));
    // Hats, glasses and facial hair sit between the face and the brows, so
    // the brows stay readable and the mouth stays over any beard.
    let all = build_character(
        "A",
        &Recipe {
            glasses: Glasses::Round,
            hat: Hat::Cap,
            facial_hair: FacialHair::Beard,
            ..Recipe::default()
        },
    )
    .unwrap();
    let at = |id: &str| all.parts.iter().position(|p| p.id == id).unwrap();
    assert!(at("beard") < at("mouth"));
    assert!(at("hat") < at("brow_l") && at("hat") > at("hair_front"));
    assert!(at("glasses_l") > at("eye_l"));
}
