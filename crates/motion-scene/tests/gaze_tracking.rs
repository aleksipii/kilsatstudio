//! K16: gaze follows the speaker's current position, and compiled stories keep
//! listeners on the speaker until the next turn.
use motion_scene::{evaluate, ActorPose, EvaluatedScene};
use motion_script::story::{compile_story, CatalogCharacter, CatalogSet, StoryCatalog};
use motion_script::{ActorKey, Event, GazeKey, Script};

const ACTING: &str = include_str!("../../../examples/acting-rig.yaml");
const STARTER: &str = include_str!("../../../examples/stick-studio/stick-studio.kilsat");

fn actor<'a>(scene: &'a EvaluatedScene, id: &str) -> &'a ActorPose {
    scene.actors.iter().find(|actor| actor.id == id).unwrap()
}

/// Mean x (or y) of a part in actor space.
fn centre(pose: &ActorPose, part: &str) -> (f64, f64) {
    let part = pose.rigid_parts.iter().find(|p| p.id == part).unwrap();
    let n = part.points.len() as f64;
    (
        part.points.iter().map(|p| p.x).sum::<f64>() / n,
        part.points.iter().map(|p| p.y).sum::<f64>() / n,
    )
}

/// How far the left pupil sits from the middle of its eye, along x. It grows
/// with the target's distance up to the rig's travel of 4 units.
fn look_x(scene: &EvaluatedScene, id: &str) -> f64 {
    let pose = actor(scene, id);
    centre(pose, "pupil_l").0 - centre(pose, "eye_l").0
}

fn walk(actor: &str, at: f64, x: f64, duration: f64) -> Event {
    let source =
        format!("{{type: move, at: {at}, actor: {actor}, x: {x}, y: 180, duration: {duration}}}");
    serde_yaml::from_str(&source).unwrap()
}

/// Place an actor somewhere else from the start of the scene.
fn place(script: &mut Script, actor: &str, x: f64) {
    let event = walk(actor, 0.0, x, 0.01);
    let events = &mut script.scenes[0].events;
    events.retain(|e| !matches!(e, Event::Move { actor: a, .. } if a == actor));
    events.push(event);
}

/// Two eye-equipped puppets, A left of B, and A watching B.
fn pair() -> Script {
    let mut script = motion_script::parse(ACTING).unwrap();
    let mut puppet = script.characters.remove("PUPPET").unwrap();
    script.characters.remove("FRIEND");
    puppet.voice = None;
    script.characters.insert("A".into(), puppet.clone());
    script.characters.insert("B".into(), puppet);
    let scene = &mut script.scenes[0];
    scene.events.clear();
    scene.composition.gaze_tracks.clear();
    scene.composition.gaze_tracks.insert(
        "A".into(),
        vec![GazeKey {
            at: 0.0,
            x: None,
            y: None,
            target: Some("B".into()),
        }],
    );
    place(&mut script, "A", 64.0);
    place(&mut script, "B", 192.0);
    script.validate().unwrap();
    script
}

#[test]
fn gaze_follows_a_repositioned_speaker() {
    let right = evaluate(&pair(), 0, 1.0).unwrap();
    assert!(look_x(&right, "A") > 3.0, "{}", look_x(&right, "A"));

    // The speaker is placed on the other side.
    let mut moved = pair();
    place(&mut moved, "B", 8.0);
    assert!(look_x(&evaluate(&moved, 0, 1.0).unwrap(), "A") < -2.0);

    // The listener is placed on the other side.
    let mut listener = pair();
    place(&mut listener, "A", 250.0);
    assert!(look_x(&evaluate(&listener, 0, 1.0).unwrap(), "A") < -2.0);

    // Editor keys drag the speaker across during the scene.
    let mut keyed = pair();
    keyed.scenes[0].composition.actor_tracks.insert(
        "B".into(),
        vec![
            ActorKey {
                at: 1.0,
                ..Default::default()
            },
            ActorKey {
                at: 2.0,
                x: -184.0,
                ..Default::default()
            },
        ],
    );
    // A move command walks the speaker across.
    let mut walked = pair();
    walked.scenes[0].events.push(walk("B", 1.0, 8.0, 1.0));
    for script in [keyed, walked] {
        script.validate().unwrap();
        // Seek out of order: the gaze is a function of time alone.
        for (time, sign) in [(3.0, -1.0), (0.5, 1.0), (4.0, -1.0), (0.5, 1.0)] {
            let gaze = look_x(&evaluate(&script, 0, time).unwrap(), "A");
            assert!(gaze * sign > 2.0, "t={time}: {gaze}");
        }
    }
}

#[test]
fn a_manual_point_gaze_stays_on_its_point_when_actors_move() {
    let mut script = pair();
    script.scenes[0]
        .composition
        .gaze_tracks
        .get_mut("A")
        .unwrap()[0] = GazeKey {
        at: 0.0,
        x: Some(256.0),
        y: Some(100.0),
        target: None,
    };
    place(&mut script, "B", 8.0);
    assert!(look_x(&evaluate(&script, 0, 1.0).unwrap(), "A") > 3.0);
}

fn catalog() -> StoryCatalog {
    let document: serde_json::Value = serde_json::from_str(STARTER).unwrap();
    let script = motion_script::parse(document["source"].as_str().unwrap()).unwrap();
    let characters = script
        .characters
        .iter()
        .map(|(id, character)| {
            let entry = CatalogCharacter {
                name: id.to_lowercase(),
                description: "test character".into(),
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
        name: "toimisto".into(),
        description: "test set".into(),
        background_color: "#eddec9".into(),
        angles: vec!["front".into()],
    };
    StoryCatalog {
        characters,
        sets: [("toimisto".to_string(), set)].into(),
    }
}

/// Three speakers, long lines, listeners on both sides of each other.
const THREE: &str = "kilsat_story: 1
title: Gaze
language: en
cast: {VEIKKO: {}, SISU: {}, PASMA: {}}
scenes:
  - id: one
    set: toimisto
    positions: {VEIKKO: left, SISU: center, PASMA: right}
    beats:
      - {say: SISU, line: 'I have been thinking about this for a very long time now.'}
      - {say: PASMA, line: 'And I have been waiting for you to finally say something.'}
      - {say: VEIKKO, line: 'Both of you could have simply asked me in the morning.'}
      - {say: SISU, line: 'We did ask you, but you were still fast asleep then.'}
";

#[test]
fn listeners_stay_on_the_speaker_and_turn_only_at_the_new_turn() {
    let compiled = compile_story(THREE, &catalog(), None).unwrap();
    let script = compiled.script;
    let lines = &compiled.lines;
    assert_eq!(lines.len(), 4);
    for (index, line) in lines.iter().enumerate() {
        for listener in ["VEIKKO", "SISU", "PASMA"] {
            if listener == line.actor {
                continue;
            }
            // What the pupils would show if the listener only ever watched the speaker.
            let mut watching = script.clone();
            watching.scenes[0].composition.gaze_tracks.insert(
                listener.into(),
                vec![GazeKey {
                    at: 0.0,
                    x: None,
                    y: None,
                    target: Some(line.actor.clone()),
                }],
            );
            // From shortly after the line starts until just before the next one.
            let next = lines
                .get(index + 1)
                .map_or(line.at + line.duration, |l| l.at);
            for step in 0..=8 {
                let time = line.at + 0.45 + (next - line.at - 0.5) * f64::from(step) / 8.0;
                let shown = evaluate(&script, 0, time).unwrap();
                let wanted = evaluate(&watching, 0, time).unwrap();
                assert_eq!(
                    centre(actor(&shown, listener), "pupil_l"),
                    centre(actor(&wanted, listener), "pupil_l"),
                    "line {index}: {listener} is not on {} at {time}",
                    line.actor
                );
            }
        }
    }
}
