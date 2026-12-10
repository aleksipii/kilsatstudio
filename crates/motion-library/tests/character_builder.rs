use motion_library::character_builder::*;
use motion_rig::{ActingInput, FaceView, EMOTION_NAMES, VISEME_NAMES};

fn all_recipes() -> impl Iterator<Item = Recipe> {
    Body::ALL.iter().flat_map(|&body| {
        Head::ALL.iter().flat_map(move |&head| {
            Hair::ALL.iter().flat_map(move |&hair| {
                Top::ALL.iter().flat_map(move |&top| {
                    Legs::ALL.iter().map(move |&legs| Recipe {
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

#[test]
fn every_combination_builds_a_complete_acting_rig() {
    let mut count = 0;
    for recipe in all_recipes() {
        let rig = build_character("TESTI", &recipe).unwrap_or_else(|e| panic!("{recipe:?}: {e}"));
        let visemes = rig.visemes.as_ref().unwrap();
        // Every viseme but `rest`, which is the base mouth itself.
        assert_eq!(visemes.map.len(), VISEME_NAMES.len() - 1);
        assert!(!visemes.map.contains_key("rest"));
        for emotion in EMOTION_NAMES.iter().filter(|e| **e != "neutral") {
            assert!(rig.expressions.contains_key(*emotion), "{emotion}");
        }
        assert!(rig.eyes.as_ref().unwrap().blink.is_some());
        count += 1;
    }
    assert_eq!(count, 3 * 3 * 6 * 4 * 3);
}

#[test]
fn every_view_emotion_blink_and_mouth_evaluates() {
    for &head in Head::ALL {
        for &hair in Hair::ALL {
            let recipe = Recipe {
                head,
                hair,
                ..Recipe::default()
            };
            let prepared = build_character("A", &recipe).unwrap().prepare().unwrap();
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
        }
    }
}

#[test]
fn same_recipe_gives_the_same_rig_and_the_recipe_round_trips() {
    let recipe = Recipe {
        hair: Hair::Long,
        top: Top::Dress,
        ..Recipe::default()
    };
    let a = build_character("Minttu", &recipe).unwrap();
    assert_eq!(a, build_character("Minttu", &recipe).unwrap());
    assert_eq!(a.id, "minttu_built");
    let json = serde_json::to_string(&recipe).unwrap();
    assert_eq!(serde_json::from_str::<Recipe>(&json).unwrap(), recipe);
    let yaml = serde_yaml::to_string(&a).unwrap();
    assert_eq!(
        serde_yaml::from_str::<motion_rig::RigDefinition>(&yaml).unwrap(),
        a
    );
    // One built character stays well inside the editor's 100 kB rig draft limit.
    assert!(yaml.len() < 40_000, "{}", yaml.len());
}

#[test]
fn choices_and_colours_change_the_drawing() {
    let base = build_character("A", &Recipe::default()).unwrap();
    let mut recipes = vec![Recipe::default(); 10];
    recipes[0].body = Body::Sturdy;
    recipes[1].head = Head::Square;
    recipes[2].hair = Hair::Bun;
    recipes[3].top = Top::Jacket;
    recipes[4].legs = Legs::Skirt;
    recipes[5].skin_color = [90, 60, 40];
    recipes[6].hair_color = [200, 200, 200];
    recipes[7].top_color = [200, 20, 20];
    recipes[8].legs_color = [20, 200, 20];
    recipes[9].shoe_color = [20, 20, 200];
    for recipe in recipes {
        assert_ne!(build_character("A", &recipe).unwrap(), base, "{recipe:?}");
    }
}

#[test]
fn rejects_bad_ids_versions_and_unknown_fields() {
    for id in ["", "ä", "two words", &"x".repeat(MAX_BUILDER_ID + 1)] {
        assert!(matches!(
            build_character(id, &Recipe::default()),
            Err(BuildError::InvalidId)
        ));
    }
    let recipe = Recipe {
        version: 2,
        ..Recipe::default()
    };
    assert!(matches!(
        build_character("A", &recipe),
        Err(BuildError::UnsupportedVersion(2))
    ));
    let mut value = serde_json::to_value(Recipe::default()).unwrap();
    value["tail"] = true.into();
    assert!(serde_json::from_value::<Recipe>(value).is_err());
}

#[test]
fn brows_stay_above_every_fringe_and_hide_from_behind() {
    for &hair in Hair::ALL {
        for &head in Head::ALL {
            let recipe = Recipe {
                hair,
                head,
                ..Recipe::default()
            };
            let rig = build_character("BROW", &recipe).unwrap();
            let index = |id: &str| rig.parts.iter().position(|p| p.id == id);
            for brow in ["brow_l", "brow_r"] {
                let at = index(brow).unwrap();
                if let Some(fringe) = index("hair_front") {
                    assert!(at > fringe, "{hair:?} {head:?}: {brow} under the fringe");
                }
                let part = &rig.parts[at];
                assert_eq!(part.views["back"].color, Some([0, 0, 0, 0]), "{brow}");
            }
        }
    }
}
