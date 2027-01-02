//! Scene evaluation of `composition.props` (PRO P06): hide the parts the
//! prop's current state hides, and move its parts from the hand they are
//! attached to onto the carrier `motion_rig::PropTrack` names at that time.
//! A prop that passes between characters is also moved into the drawn pose of
//! the actor who has it, once every actor's pose is known.
use crate::{ActorPose, Error};
use motion_rig::{Affine2, HandSide, PropCarrier};
use motion_script::{ResolvedPropCue, Script};
use std::collections::BTreeMap;

pub(crate) type SceneProps = BTreeMap<String, ResolvedPropCue>;

/// Resolve every scene's prop cues once.
pub(crate) fn prepare(script: &Script) -> Result<Vec<SceneProps>, Error> {
    script
        .scenes
        .iter()
        .map(|scene| Ok(script.resolve_prop_cues(scene)?))
        .collect()
}

/// Actor-local frames of the left and right hand joints for this pose.
pub(crate) fn hand_frames(
    rig: &motion_rig::PreparedRig,
    offsets: &[(usize, motion_rig::Transform2)],
) -> Result<[Affine2; 2], Error> {
    let invalid = |e: String| Error::InvalidAnimation(format!("prop hands: {e}"));
    let world = rig
        .world_transforms(offsets)
        .map_err(|e| invalid(e.to_string()))?;
    let frame = |hand: HandSide| {
        rig.joint_index(hand.joint())
            .and_then(|index| world.get(index).copied())
            .ok_or_else(|| invalid(format!("rig has no {} joint", hand.joint())))
    };
    Ok([frame(HandSide::Left)?, frame(HandSide::Right)?])
}

fn side(hands: [Affine2; 2], hand: HandSide) -> Affine2 {
    match hand {
        HandSide::Left => hands[0],
        HandSide::Right => hands[1],
    }
}

fn root(pose: &ActorPose) -> Affine2 {
    motion_rig::Transform2 {
        translation: motion_rig::Vec2::new(pose.x, pose.y),
        rotation: pose.rotation,
        scale: pose.scale,
    }
    .affine()
}

fn determinant(frame: Affine2) -> f64 {
    frame.a * frame.d - frame.b * frame.c
}

/// Apply the cue to a finished pose (root transform included). Cues that pass
/// the prop to another character are left to `pass`.
pub(crate) fn apply(pose: &mut ActorPose, cue: &ResolvedPropCue, hands: [Affine2; 2], time: f64) {
    if !cue.receivers.is_empty() {
        return;
    }
    let start = cue.start();
    let prefix = motion_rig::held_part_id(start, &cue.item.id, "");
    let hidden: Vec<String> = cue
        .hidden_at(time)
        .iter()
        .map(|part| motion_rig::held_part_id(start, &cue.item.id, part))
        .collect();
    pose.rigid_parts.retain(|part| !hidden.contains(&part.id));
    if cue.track.is_static() {
        return;
    }
    // Anchors are scene-space; parts are actor-local under the root pose.
    let to_local = root(pose).inverse();
    let target = cue.track.frame(time, |carrier| match carrier {
        PropCarrier::Hand(hand) => side(hands, hand),
        PropCarrier::Anchor(index) => to_local.compose(cue.anchors[index]),
        PropCarrier::OtherHand(..) => unreachable!("handled by `pass`"),
    });
    let carry = target.compose(side(hands, start).inverse());
    for part in pose
        .rigid_parts
        .iter_mut()
        .filter(|part| part.id.starts_with(&prefix))
    {
        move_part(part, carry);
    }
}

fn move_part(part: &mut motion_rig::EvaluatedPart, carry: Affine2) {
    for point in &mut part.points {
        *point = carry.point(*point);
    }
    if let Some(texture) = &mut part.texture {
        texture.transform = carry.compose(texture.transform);
    }
}

/// Move every prop that passes between characters, in scene space, and hand its
/// parts to the pose of the actor drawing it. `clock` is an actor's sample
/// time and `facing` the sign of its horizontal facing at a time.
pub(crate) fn pass(
    actors: &mut [ActorPose],
    cues: &SceneProps,
    hands: &BTreeMap<String, [Affine2; 2]>,
    clock: impl Fn(&str) -> f64,
    facing: impl Fn(&str, f64) -> f64,
) {
    let index_of = |actors: &[ActorPose], id: &str| actors.iter().position(|a| a.id == id);
    // Take every prop off its owner first, so one actor's incoming prop is
    // never mistaken for the one it is giving away.
    let mut moved = Vec::new();
    for (owner, cue) in cues.iter().filter(|(_, cue)| !cue.receivers.is_empty()) {
        let (Some(from), Some(&owner_hands)) = (index_of(actors, owner), hands.get(owner)) else {
            continue;
        };
        let time = clock(owner);
        let start = cue.start();
        let prefix = motion_rig::held_part_id(start, &cue.item.id, "");
        let hidden: Vec<String> = cue
            .hidden_at(time)
            .iter()
            .map(|part| motion_rig::held_part_id(start, &cue.item.id, part))
            .collect();
        let carrier_actor = |carrier: PropCarrier| match carrier {
            PropCarrier::OtherHand(index, _) => cue.receivers[index].as_str(),
            _ => owner.as_str(),
        };
        let host_id = carrier_actor(cue.track.drawn_with(time));
        let Some(host) = index_of(actors, host_id) else {
            continue;
        };
        // From the first pass on, the prop keeps the handedness it had then:
        // a receiver facing the other way must not turn it inside out, which
        // would collapse it to a line halfway.
        let handedness = cue
            .track
            .first_handover_at()
            .filter(|at| time >= *at)
            .map(|at| (facing(owner, at) * determinant(side(owner_hands, start))).signum());
        let owner_root = root(&actors[from]);
        let target = cue.track.frame(time, |carrier| {
            let frame = match carrier {
                PropCarrier::Hand(hand) => owner_root.compose(side(owner_hands, hand)),
                PropCarrier::OtherHand(index, hand) => {
                    let receiver = cue.receivers[index].as_str();
                    match (index_of(actors, receiver), hands.get(receiver)) {
                        (Some(at), Some(&h)) => root(&actors[at]).compose(side(h, hand)),
                        _ => owner_root.compose(side(owner_hands, start)),
                    }
                }
                PropCarrier::Anchor(index) => cue.anchors[index],
            };
            match handedness {
                Some(sign) if determinant(frame).signum() != sign => frame.compose(Affine2 {
                    a: -1.0,
                    b: 0.0,
                    c: 0.0,
                    d: 1.0,
                    tx: 0.0,
                    ty: 0.0,
                }),
                _ => frame,
            }
        });
        let carry = root(&actors[host])
            .inverse()
            .compose(target)
            .compose(side(owner_hands, start).inverse());
        // Outline widths are actor-local: keep their size on screen unchanged
        // when the prop changes the actor that draws it.
        let width = determinant(carry).abs().sqrt();
        let pose = &mut actors[from];
        let speech_part = pose.mouth.as_ref().map(|mouth| mouth.part);
        let (mut kept, mut parts, mut removed_before_mouth) = (Vec::new(), Vec::new(), 0);
        for (index, part) in std::mem::take(&mut pose.rigid_parts)
            .into_iter()
            .enumerate()
        {
            if !part.id.starts_with(&prefix) {
                kept.push(part);
                continue;
            }
            if speech_part.is_some_and(|mouth| index < mouth) {
                removed_before_mouth += 1;
            }
            if !hidden.contains(&part.id) {
                parts.push(part);
            }
        }
        pose.rigid_parts = kept;
        if let Some(mouth) = &mut pose.mouth {
            mouth.part -= removed_before_mouth;
        }
        for part in &mut parts {
            move_part(part, carry);
            if let Some(outline) = &mut part.outline {
                outline.width *= width;
            }
        }
        moved.push((host, parts));
    }
    for (host, parts) in moved {
        actors[host].rigid_parts.extend(parts);
    }
}

#[cfg(test)]
mod tests {
    use crate::ValidatedScript;

    fn veikko_source() -> String {
        let project: serde_json::Value = serde_json::from_str(include_str!(
            "../../../examples/stick-studio/characters/veikko.kilsat"
        ))
        .unwrap();
        project["source"].as_str().unwrap().to_owned()
    }
    /// Veikko with the coffee cup in the right hand and the given prop cues.
    /// The actor walks right during the scene, so hand frames keep changing.
    fn script(composition: &str) -> ValidatedScript {
        let mut value: serde_yaml::Value = serde_yaml::from_str(&veikko_source()).unwrap();
        value["characters"]["VEIKKO"]["holds"] =
            serde_yaml::from_str("{item: kahvikuppi, hand: right}").unwrap();
        let extra: serde_yaml::Mapping = serde_yaml::from_str(composition).unwrap();
        let target = value["scenes"][0]["composition"].as_mapping_mut().unwrap();
        for (key, entry) in extra {
            target.insert(key, entry);
        }
        value["scenes"][0]["events"] = serde_yaml::from_str(
            "[{type: move, at: 0, actor: VEIKKO, x: 520, y: 760, duration: 4}]",
        )
        .unwrap();
        let script = motion_script::parse(&serde_yaml::to_string(&value).unwrap()).unwrap();
        ValidatedScript::new(std::sync::Arc::new(script)).unwrap()
    }
    const CUES: &str = r#"
anchors: {table.top: {x: 300, y: 600}}
props:
  - actor: VEIKKO
    item: kahvikuppi
    actions:
      - {at: 1.0, hand_off: {from: right, to: left}, duration: 0.5}
      - {at: 2.0, prop_state: empty}
      - {at: 2.5, set_down: {anchor: table.top}, duration: 0.8}
"#;
    /// World-space points of the cup's parts at `time`, by part id.
    fn cup(script: &ValidatedScript, time: f64) -> Vec<(String, Vec<motion_rig::Vec2>)> {
        let scene = script.evaluate(0, time).unwrap();
        let actor = scene.actors.iter().find(|a| a.id == "VEIKKO").unwrap();
        actor
            .rigid_parts
            .iter()
            .filter(|p| p.id.starts_with("heldprop_r_kahvikuppi_"))
            .map(|p| {
                (
                    p.id.clone(),
                    p.points.iter().map(|q| actor.local_to_world(*q)).collect(),
                )
            })
            .collect()
    }

    #[test]
    fn scenes_without_cues_are_unchanged_and_static_cues_only_hide() {
        let plain = script("{}");
        let with_cue = script("props: [{actor: VEIKKO, item: kahvikuppi}]");
        for time in [0.0, 1.3, 4.9] {
            assert_eq!(
                plain.evaluate(0, time).unwrap(),
                with_cue.evaluate(0, time).unwrap()
            );
        }
    }

    #[test]
    fn cup_follows_carriers_and_lands_on_the_anchor() {
        let script = script(CUES);
        let before = cup(&script, 0.5);
        assert!(!before.is_empty());
        // On the table the cup's grip point (joint-local origin) sits on the anchor,
        // even while the actor keeps walking.
        let rest_on_table = cup(&script, 3.5);
        let later = cup(&script, 3.9);
        assert_eq!(rest_on_table.len(), later.len());
        for ((_, a), (_, b)) in rest_on_table.iter().zip(&later) {
            for (p, q) in a.iter().zip(b) {
                assert!((p.x - q.x).abs() < 1e-6 && (p.y - q.y).abs() < 1e-6);
            }
        }
        // `empty` hides at least one cup part.
        assert!(cup(&script, 2.1).len() < cup(&script, 1.9).len());
    }

    #[test]
    fn cup_never_jumps_while_hands_and_actor_move() {
        let script = script(CUES);
        // Sample at 2400 Hz across both transfers; with the actor walking, per-sample
        // motion stays tiny wherever the carrier changes. Compare the parts present
        // in both samples (the `empty` state removes some at 2.0 s).
        let step = 1.0 / 2400.0;
        let mut previous = cup(&script, 0.8);
        let mut time = 0.8;
        let mut largest: f64 = 0.0;
        while time < 3.6 {
            time += step;
            let current = cup(&script, time);
            for (id, points) in &current {
                if let Some((_, old)) = previous.iter().find(|(o, _)| o == id) {
                    for (p, q) in points.iter().zip(old) {
                        largest = largest.max((p.x - q.x).hypot(p.y - q.y));
                    }
                }
            }
            previous = current;
        }
        assert!(largest < 1.0, "cup moved {largest} px in one 1/2400 s step");
    }

    /// `script` plus SISU, a copy of Veikko with empty hands on the right who
    /// faces back towards him, so the two hand frames are mirror images.
    fn pair(actions: &str) -> ValidatedScript {
        let mut value: serde_yaml::Value = serde_yaml::from_str(&veikko_source()).unwrap();
        let mut sisu = value["characters"]["VEIKKO"].clone();
        sisu["asset"] = "characters/sisu".into();
        value["characters"]
            .as_mapping_mut()
            .unwrap()
            .insert("SISU".into(), sisu);
        value["characters"]["VEIKKO"]["holds"] =
            serde_yaml::from_str("{item: kahvikuppi, hand: right}").unwrap();
        let composition = value["scenes"][0]["composition"].as_mapping_mut().unwrap();
        let extra: serde_yaml::Mapping = serde_yaml::from_str(&format!(
            "anchors: {{table.top: {{x: 700, y: 600}}}}\nprops: [{{actor: VEIKKO, item: kahvikuppi, actions: {actions}}}]"
        ))
        .unwrap();
        composition.extend(extra);
        // Same size as Veikko, so the cup should keep its size too.
        if let Some(track) = composition
            .get("actor_tracks")
            .and_then(|tracks| tracks.get("VEIKKO"))
            .cloned()
        {
            composition["actor_tracks"]["SISU"] = track;
        }
        // Both keep walking through the pass (a walk's own end would move the
        // hands), and Veikko turns away after it.
        value["scenes"][0]["events"] = serde_yaml::from_str(
            "[{type: move, at: 0, actor: VEIKKO, x: 420, y: 760, duration: 0.1},
              {type: move, at: 0, actor: SISU, x: 700, y: 760, duration: 0.1},
              {type: face, at: 0, actor: SISU, value: left},
              {type: move, at: 0.2, actor: VEIKKO, x: 480, y: 760, duration: 4},
              {type: move, at: 0.2, actor: SISU, x: 640, y: 760, duration: 4},
              {type: face, at: 2.5, actor: VEIKKO, value: left}]",
        )
        .unwrap();
        let script = motion_script::parse(&serde_yaml::to_string(&value).unwrap()).unwrap();
        ValidatedScript::new(std::sync::Arc::new(script)).unwrap()
    }
    const PASS: &str =
        "[{at: 1.0, hand_off: {from: right, to: left, to_actor: SISU}, duration: 0.5}]";

    struct Cup {
        owner: String,
        parts: Vec<(String, Vec<motion_rig::Vec2>)>,
    }
    /// The cup in world space and who draws it; exactly one actor must.
    fn passed(script: &ValidatedScript, time: f64) -> Cup {
        let scene = script.evaluate(0, time).unwrap();
        let mut drawing = scene.actors.iter().filter_map(|actor| {
            let parts: Vec<_> = actor
                .rigid_parts
                .iter()
                .filter(|p| p.id.starts_with("heldprop_r_kahvikuppi_"))
                .map(|p| {
                    let points = p.points.iter().map(|q| actor.local_to_world(*q)).collect();
                    (p.id.clone(), points)
                })
                .collect();
            (!parts.is_empty()).then(|| Cup {
                owner: actor.id.clone(),
                parts,
            })
        });
        let cup = drawing.next().expect("cup is drawn");
        assert!(drawing.next().is_none(), "cup drawn twice at {time}");
        cup
    }
    fn distance(a: &Cup, b: &Cup) -> f64 {
        assert_eq!(a.parts.len(), b.parts.len());
        a.parts
            .iter()
            .zip(&b.parts)
            .flat_map(|((i, p), (j, q))| {
                assert_eq!(i, j);
                p.iter().zip(q).map(|(p, q)| (p.x - q.x).hypot(p.y - q.y))
            })
            .fold(0.0, f64::max)
    }
    /// Unsigned shoelace area of all cup parts.
    fn area(cup: &Cup) -> f64 {
        cup.parts
            .iter()
            .map(|(_, points)| {
                (0..points.len())
                    .map(|i| {
                        let (p, q) = (points[i], points[(i + 1) % points.len()]);
                        p.x * q.y - q.x * p.y
                    })
                    .sum::<f64>()
                    .abs()
                    / 2.0
            })
            .sum()
    }

    #[test]
    fn a_prop_passes_to_another_character_without_a_jump() {
        let script = pair(PASS);
        let keeps = pair("[]");
        // Before the pass the giver holds it exactly as without one.
        for time in [0.0, 0.6, 0.999] {
            let cup = passed(&script, time);
            assert_eq!(cup.owner, "VEIKKO");
            assert!(distance(&cup, &passed(&keeps, time)) < 1e-6);
        }
        // The drawing actor changes at the midpoint, the position does not.
        assert_eq!(passed(&script, 1.249).owner, "VEIKKO");
        assert_eq!(passed(&script, 1.25).owner, "SISU");
        assert_eq!(passed(&script, 4.0).owner, "SISU");

        // Continuous playback: tiny steps across the whole pass, the change of
        // actor, both walks and the giver turning away afterwards. The cup
        // also keeps its size instead of collapsing through a mirror image.
        let full = area(&passed(&script, 0.5));
        let step = 1.0 / 2400.0;
        let mut previous = passed(&script, 0.9);
        let (mut time, mut largest) = (0.9, 0.0_f64);
        while time < 2.8 {
            time += step;
            let current = passed(&script, time);
            largest = largest.max(distance(&previous, &current));
            assert!(
                (area(&current) - full).abs() < 0.02 * full,
                "cup area {} of {full} at {time}",
                area(&current)
            );
            previous = current;
        }
        assert!(largest < 1.0, "cup moved {largest} px in one 1/2400 s step");
    }

    #[test]
    fn seeking_to_the_change_matches_playing_up_to_it() {
        let played = pair(PASS);
        for frame in 0..=96 {
            let time = f64::from(frame) / 24.0;
            let sequential = played.evaluate(0, time).unwrap();
            if [0, 23, 24, 29, 30, 31, 36, 61, 96].contains(&frame) {
                assert_eq!(sequential, pair(PASS).evaluate(0, time).unwrap(), "{frame}");
            }
        }
        // Seeking backwards after playing to the end gives the same frame.
        assert_eq!(
            played.evaluate(0, 1.25).unwrap(),
            pair(PASS).evaluate(0, 1.25).unwrap()
        );
    }

    #[test]
    fn the_receiver_can_pass_back_or_set_the_prop_down() {
        let back = pair("[{at: 0.5, hand_off: {from: right, to: left, to_actor: SISU}}, {at: 1.5, hand_off: {from: left, to: right, to_actor: VEIKKO}}]");
        assert_eq!(passed(&back, 1.2).owner, "SISU");
        assert_eq!(passed(&back, 3.0).owner, "VEIKKO");
        let down = pair("[{at: 0.5, hand_off: {from: right, to: left, to_actor: SISU}}, {at: 1.5, set_down: {anchor: table.top}}]");
        assert_eq!(passed(&down, 3.0).owner, "SISU");
        assert!(distance(&passed(&down, 2.5), &passed(&down, 4.0)) < 1e-6);
        for script in [back, down] {
            let mut previous = passed(&script, 0.4);
            // Up to just before Veikko's turn, which flips his hands at once.
            for sample in 1..4900 {
                let current = passed(&script, 0.4 + f64::from(sample) / 2400.0);
                assert!(distance(&previous, &current) < 1.0, "sample {sample}");
                previous = current;
            }
        }
    }
}
