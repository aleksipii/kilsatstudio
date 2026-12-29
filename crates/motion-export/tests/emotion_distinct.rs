//! K17: the five emotions must be told apart from a silent still. The measure
//! looks at the head only, aligned to the head's own position and tilt, so body
//! posture cannot hide two identical faces. It is a floor against faces that
//! look the same, not proof that viewers name the emotion
//! (docs/emotion-recognition-test.md).
use motion_library::character_builder::{build_character, Hat, Recipe};
use resvg::tiny_skia::Pixmap;
use std::path::Path;

const EMOTIONS: [&str; 5] = ["neutral", "happy", "sad", "surprised", "angry"];
const SIZE: u32 = 120;
/// Smallest share of head pixels that must differ between any two emotions.
const MIN_DIFFERENT: f64 = 0.005;

/// The head of `character` showing `emotion`, `radius` scene units each way.
fn head(character: &motion_script::Character, emotion: &str, radius: f64) -> Pixmap {
    let mut character = character.clone();
    if let Some(rig) = &mut character.rig {
        // Only what is drawn on the head: arms must not add to the difference.
        rig.parts.retain(|part| part.joint == "head");
        rig.hands = None;
    }
    let mut script = motion_script::parse(
        "project: {fps: 24, width: 400, height: 560}\ncharacters: {}\nscenes: [{id: s, duration: 6, events: []}]\n",
    )
    .unwrap();
    script.characters.insert("A".into(), character);
    script.scenes[0].events = serde_yaml::from_str(&format!(
        "[{{type: emotion, at: 0, actor: A, value: {emotion}}}]"
    ))
    .unwrap();
    let scene = motion_scene::evaluate(&script, 0, 2.0).unwrap();
    let actor = &scene.actors[0];
    let (x, y, turn) = match actor.bones.iter().find(|(name, _)| name == "head") {
        Some((_, m)) => (m.tx, m.ty, m.b.atan2(m.a)),
        None => {
            // `motion_animation::HEAD`, not a dependency of these tests.
            let p = actor.skeleton[2];
            (p.x, p.y, 0.0)
        }
    };
    let (x, y) = (actor.x + x, actor.y + y);
    let svg = motion_render::render_svg(&scene, 400, 560).unwrap();
    let inner = &svg[svg.find('>').unwrap() + 1..svg.rfind("</svg>").unwrap()];
    let framed = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{SIZE}\" height=\"{SIZE}\" viewBox=\"{} {} {} {}\"><g transform=\"rotate({} {x} {y})\">{inner}</g></svg>",
        x - radius,
        y - radius,
        2.0 * radius,
        2.0 * radius,
        -turn.to_degrees(),
    );
    Pixmap::decode_png(&motion_export::rasterize_svg_png(&framed).unwrap()).unwrap()
}

/// Share of pixels that differ clearly (more than 60/255 in some channel).
fn different(a: &Pixmap, b: &Pixmap) -> f64 {
    let count = a
        .data()
        .as_chunks::<4>()
        .0
        .iter()
        .zip(b.data().as_chunks::<4>().0)
        .filter(|(p, q)| p.iter().zip(*q).any(|(p, q)| p.abs_diff(*q) > 60))
        .count();
    count as f64 / f64::from(SIZE * SIZE)
}

/// Every pair of emotions below the floor, as readable text.
fn look_alikes(name: &str, character: &motion_script::Character, radius: f64) -> Vec<String> {
    let heads: Vec<_> = EMOTIONS
        .iter()
        .map(|emotion| head(character, emotion, radius))
        .collect();
    let mut found = Vec::new();
    for i in 0..EMOTIONS.len() {
        for j in i + 1..EMOTIONS.len() {
            let share = different(&heads[i], &heads[j]);
            if share < MIN_DIFFERENT {
                found.push(format!(
                    "{name}: {} / {} {:.4}",
                    EMOTIONS[i], EMOTIONS[j], share
                ));
            }
        }
    }
    found
}

fn declared(yaml: &str) -> motion_script::Character {
    serde_yaml::from_str(yaml).unwrap()
}

fn built(recipe: &Recipe) -> motion_script::Character {
    let mut character = declared("{asset: characters/a-built-original, default_pose: idle}");
    character.rig = Some(build_character("A", recipe).unwrap());
    character
}

#[test]
fn every_built_in_stick_character_shows_five_different_faces() {
    let pack = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/stick-studio");
    let mut files: Vec<_> = ["cast", "characters"]
        .iter()
        .flat_map(|dir| std::fs::read_dir(pack.join(dir)).unwrap())
        .map(|entry| entry.unwrap().path())
        .collect();
    files.sort();
    assert!(files.len() >= 45);
    let mut found = Vec::new();
    for file in files {
        let source = motion_project::load(&file).unwrap().source;
        let script = motion_script::parse(&source).unwrap();
        let character = script.characters.values().next().unwrap();
        let name = file.file_stem().unwrap().to_string_lossy().into_owned();
        found.extend(look_alikes(&name, character, 45.0));
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
}

#[test]
fn built_and_rigless_characters_show_five_different_faces() {
    let cap = Recipe {
        hat: Hat::Cap,
        ..Recipe::default()
    };
    let mut found = look_alikes("built", &built(&Recipe::default()), 55.0);
    found.extend(look_alikes("built with cap", &built(&cap), 55.0));
    found.extend(look_alikes(
        "rigless",
        &declared("{asset: emma, default_pose: idle}"),
        27.0,
    ));
    assert!(found.is_empty(), "{}", found.join("\n"));
}

#[test]
fn an_older_recipe_keeps_the_angry_face_it_was_saved_with() {
    let mouth = |version| {
        let rig = build_character(
            "A",
            &Recipe {
                version,
                ..Recipe::default()
            },
        )
        .unwrap();
        rig.expressions["angry"]
            .iter()
            .find(|entry| entry.part == "mouth")
            .unwrap()
            .variant
            .clone()
    };
    assert_eq!(mouth(3), "closed");
    assert_eq!(mouth(4), "grit");
}
