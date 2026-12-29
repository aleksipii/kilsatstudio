//! K15: the compiled listener keys move the head through the one evaluator
//! that preview and export share, at any seek order.
use motion_script::story::*;
use motion_script::Script;

const STARTER: &str = include_str!("../../../examples/stick-studio/stick-studio.kilsat");
const STORY: &str = include_str!("../../../examples/story/kahvitauko.yaml");

fn compiled() -> Script {
    let document: serde_json::Value = serde_json::from_str(STARTER).unwrap();
    let script = motion_script::parse(document["source"].as_str().unwrap()).unwrap();
    let characters = script
        .characters
        .iter()
        .map(|(id, character)| {
            let entry = CatalogCharacter {
                name: id.to_lowercase(),
                description: "test".into(),
                character: character.clone(),
                accent: "#5e91ae".into(),
                english_voice: "am_michael".into(),
                finnish_voice: "piper_harri".into(),
                speed: 1.0,
            };
            (id.clone(), entry)
        })
        .collect();
    let set = CatalogSet {
        name: "kahvila".into(),
        description: "test".into(),
        background_color: "#eddec9".into(),
        angles: vec!["front".into()],
    };
    let catalog = StoryCatalog {
        characters,
        sets: [("kahvila".to_string(), set)].into(),
    };
    compile_story(STORY, &catalog, None).unwrap().script
}

#[test]
fn listener_keys_move_the_head_identically_at_any_seek_order() {
    let script = compiled();
    // The first scene with listener keys, and the middle of one movement.
    let (index, actor, at) = script
        .scenes
        .iter()
        .enumerate()
        .find_map(|(index, scene)| {
            let (actor, tracks) = scene.composition.joint_tracks.iter().next()?;
            let key = tracks["head"]
                .iter()
                .find(|k| k.x != 0.0 || k.y != 0.0 || k.rotation != 0.0)?;
            Some((index, actor.clone(), key.at))
        })
        .expect("the example story has listener reactions");
    let head = |script: &Script, time: f64| {
        let scene = motion_scene::evaluate(script, index, time).unwrap();
        let found = scene.actors.into_iter().find(|a| a.id == actor).unwrap();
        found.bones.into_iter().find(|b| b.0 == "head").unwrap().1
    };
    let mut without = script.clone();
    without.scenes[index].composition.joint_tracks.clear();
    assert_ne!(head(&script, at), head(&without, at));

    let times: Vec<f64> = (0..48)
        .map(|frame| at - 1.0 + f64::from(frame) / 24.0)
        .collect();
    let forward: Vec<_> = times.iter().map(|&t| head(&script, t.max(0.0))).collect();
    let mut backward: Vec<_> = times
        .iter()
        .rev()
        .map(|&t| head(&script, t.max(0.0)))
        .collect();
    backward.reverse();
    assert_eq!(forward, backward);
}
