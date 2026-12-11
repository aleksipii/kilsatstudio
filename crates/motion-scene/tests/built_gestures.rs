//! Every library gesture, gait and pose on built characters of several body
//! shapes: it validates, evaluates, moves the body and not only the arms,
//! keeps the feet on the floor, and lands its contact (a hand on the face, on
//! the chin, clapping hands, crossed arms) on that body's own proportions.
use motion_library::character_builder::*;
use motion_rig::EvaluatedPart;
use motion_script::Script;

fn script_with(recipe: &Recipe, events: &str) -> Script {
    let mut script = motion_script::parse(
        "project: {fps: 24, width: 800, height: 900}\ncharacters: {}\nscenes: [{id: s, duration: 6, events: []}]\n",
    )
    .unwrap();
    let mut character: motion_script::Character =
        serde_yaml::from_str("{asset: characters/a-built-original, default_pose: idle}").unwrap();
    character.rig = Some(build_character("A", recipe).unwrap());
    script.characters.insert("A".into(), character);
    script.scenes[0].events = serde_yaml::from_str(&format!("[{events}]")).unwrap();
    // Round-trip through the source so the full validation runs.
    motion_script::parse(&motion_script::to_source(&script).unwrap())
        .unwrap_or_else(|e| panic!("{events}: {e}"))
}

fn parts(script: &Script, time: f64) -> Vec<EvaluatedPart> {
    let scene = motion_scene::evaluate(script, 0, time).unwrap();
    let actor = scene.actors.iter().find(|a| a.id == "A").unwrap();
    actor.rigid_parts.clone()
}

fn part<'a>(parts: &'a [EvaluatedPart], id: &str) -> &'a EvaluatedPart {
    parts
        .iter()
        .find(|p| p.id == id)
        .unwrap_or_else(|| panic!("{id}"))
}

fn centre(parts: &[EvaluatedPart], id: &str) -> (f64, f64) {
    let points = &part(parts, id).points;
    let n = points.len() as f64;
    let (x, y) = points
        .iter()
        .fold((0.0, 0.0), |(x, y), p| (x + p.x, y + p.y));
    (x / n, y / n)
}

fn bounds(parts: &[EvaluatedPart], id: &str) -> [f64; 4] {
    part(parts, id).points.iter().fold(
        [f64::MAX, f64::MAX, f64::MIN, f64::MIN],
        |[x0, y0, x1, y1], p| [x0.min(p.x), y0.min(p.y), x1.max(p.x), y1.max(p.y)],
    )
}

fn sole(parts: &[EvaluatedPart]) -> f64 {
    bounds(parts, "foot_l")[3].max(bounds(parts, "foot_r")[3])
}

fn moved(a: &[EvaluatedPart], b: &[EvaluatedPart], id: &str) -> f64 {
    part(a, id)
        .points
        .iter()
        .zip(&part(b, id).points)
        .map(|(p, q)| (p.x - q.x).hypot(p.y - q.y))
        .fold(0.0, f64::max)
}

fn recipes() -> Vec<(&'static str, Recipe)> {
    let base = Recipe::default();
    vec![
        ("default", base),
        (
            "tall sturdy big head",
            Recipe {
                body: Body::Sturdy,
                height: Height::Tall,
                head_size: HeadSize::Large,
                ..base
            },
        ),
        (
            "short slim small head",
            Recipe {
                body: Body::Slim,
                height: Height::Short,
                head_size: HeadSize::Small,
                ..base
            },
        ),
        (
            "short big head",
            Recipe {
                height: Height::Short,
                head_size: HeadSize::Large,
                ..base
            },
        ),
    ]
}

const DURATION: f64 = 2.0;

/// Samples across the gesture.
fn samples() -> impl Iterator<Item = f64> {
    (1..40).map(|i| f64::from(i) * DURATION / 40.0)
}

/// The face's half height in actor units.
fn face_radius(parts: &[EvaluatedPart]) -> f64 {
    let [_, y0, _, y1] = bounds(parts, "face");
    (y1 - y0) / 2.0
}

fn check_gesture(name: &str, label: &str, recipe: &Recipe) {
    let still = script_with(recipe, "");
    let acting = script_with(
        recipe,
        &format!("{{type: gesture, actor: A, at: 0, value: {name}, duration: {DURATION}}}"),
    );
    let floor = sole(&parts(&still, 0.0));
    let (mut body, mut any) = (0.0_f64, 0.0_f64);
    for t in samples() {
        let (rest, now) = (parts(&still, t), parts(&acting, t));
        for p in &now {
            assert!(p.points.iter().all(|q| q.x.is_finite() && q.y.is_finite()));
        }
        // Head, chest or legs: the whole body takes part.
        for id in ["face", "chest", "thigh_l", "thigh_r", "shin_l", "shin_r"] {
            body = body.max(moved(&rest, &now, id));
        }
        for p in &now {
            any = any.max(moved(&rest, &now, &p.id));
        }
        // Feet stay on the floor, except in the air.
        if !matches!(name, "jump" | "stumble") {
            let s = sole(&now);
            assert!(
                (s - floor).abs() < 2.0,
                "{label} {name} t={t}: sole {s} vs {floor}"
            );
        }
    }
    assert!(any > 6.0, "{label} {name}: barely moves ({any})");
    assert!(body > 2.0, "{label} {name}: only the arms move ({body})");

    // What the gesture is for, on this body.
    let mid = parts(&acting, 1.0);
    let rest = parts(&still, 1.0);
    let r = face_radius(&mid);
    let face = centre(&mid, "face");
    let chest = bounds(&mid, "chest");
    let (hand_l, hand_r) = (centre(&mid, "hand_l"), centre(&mid, "hand_r"));
    let order = |id: &str| mid.iter().position(|p| p.id == id).unwrap();
    match name {
        "wave" => assert!(
            hand_r.1 < bounds(&mid, "face")[1],
            "{label}: hand above the head"
        ),
        "point" => assert!(
            hand_r.0 > chest[2] + 60.0 && hand_r.1 < chest[1] + 40.0,
            "{label}: arm out to the side"
        ),
        "nod" | "shake_head" | "bow" => {
            let range = samples().map(|t| centre(&parts(&acting, t), "face")).fold(
                (f64::MAX, f64::MIN, f64::MAX, f64::MIN),
                |(a, b, c, d), (x, y)| (a.min(x), b.max(x), c.min(y), d.max(y)),
            );
            let travel = (range.1 - range.0).max(range.3 - range.2);
            assert!(travel > 3.0, "{label} {name}: the head moves ({travel})");
            if name == "bow" {
                assert!(face.1 > centre(&rest, "face").1 + 8.0, "{label}: head dips");
            }
        }
        "shrug" => assert!(
            hand_l.1 < chest[3] && hand_r.1 < chest[3] && hand_r.0 - hand_l.0 > chest[2] - chest[0],
            "{label}: hands up and out"
        ),
        "facepalm" => {
            let d = (hand_r.0 - face.0).hypot(hand_r.1 - face.1);
            assert!(d < 0.8 * r, "{label}: hand on the face ({d} vs radius {r})");
            assert!(
                order("hand_r") > order("face"),
                "{label}: hand drawn over the face"
            );
        }
        "think" => {
            assert!(
                hand_r.1 > face.1 + 0.4 * r && hand_r.1 < face.1 + 1.5 * r,
                "{label}: fist at the chin ({hand_r:?}, face {face:?}, r {r})"
            );
            assert!(
                (hand_r.0 - face.0).abs() < 0.7 * r,
                "{label}: under the chin"
            );
            assert!(order("hand_r") > order("face"));
        }
        "arms_crossed" => {
            let middle = (chest[0] + chest[2]) / 2.0;
            assert!(
                hand_r.0 < middle && hand_l.0 > middle,
                "{label}: arms cross"
            );
            assert!(
                hand_r.1 > chest[1] && hand_r.1 < chest[3],
                "{label}: across the chest"
            );
        }
        "thumbs_up" => assert!(
            hand_r.1 < (chest[1] + chest[3]) / 2.0,
            "{label}: hand raised"
        ),
        "clap" => {
            let closest = samples()
                .map(|t| {
                    let p = parts(&acting, t);
                    let (a, b) = (centre(&p, "hand_l"), centre(&p, "hand_r"));
                    (a.0 - b.0).hypot(a.1 - b.1)
                })
                .fold(f64::MAX, f64::min);
            assert!(closest < 0.45 * r, "{label}: hands meet ({closest})");
        }
        "laugh" => {
            for hand in [hand_l, hand_r] {
                assert!(
                    hand.0 > chest[0]
                        && hand.0 < chest[2]
                        && hand.1 > chest[1]
                        && hand.1 < chest[3],
                    "{label}: hands on the belly"
                );
            }
        }
        "jump" => {
            let air = parts(&acting, 0.5 * DURATION);
            assert!(sole(&air) < floor - 30.0, "{label}: leaves the floor");
        }
        "stumble" => {
            let tilt = moved(&rest, &parts(&acting, 0.8), "face");
            assert!(tilt > 15.0, "{label}: pitches forward");
        }
        other => panic!("no coverage check for gesture {other}"),
    }
}

macro_rules! gesture_tests {
    ($($test:ident => $name:literal),+ $(,)?) => {
        $(
            #[test]
            fn $test() {
                for (label, recipe) in recipes() {
                    check_gesture($name, label, &recipe);
                }
            }
        )+
        /// Every gesture has its own test above.
        #[test]
        fn each_gesture_has_a_coverage_test() {
            let covered = [$($name),+];
            assert_eq!(covered.len(), motion_animation::GESTURES.len());
            for name in motion_animation::GESTURES {
                assert!(covered.contains(&name), "{name} has no coverage test");
            }
        }
    };
}
gesture_tests!(
    wave_works_on_built_bodies => "wave",
    point_works_on_built_bodies => "point",
    nod_works_on_built_bodies => "nod",
    shrug_works_on_built_bodies => "shrug",
    shake_head_works_on_built_bodies => "shake_head",
    facepalm_works_on_built_bodies => "facepalm",
    arms_crossed_works_on_built_bodies => "arms_crossed",
    thumbs_up_works_on_built_bodies => "thumbs_up",
    bow_works_on_built_bodies => "bow",
    jump_works_on_built_bodies => "jump",
    clap_works_on_built_bodies => "clap",
    think_works_on_built_bodies => "think",
    stumble_works_on_built_bodies => "stumble",
    laugh_works_on_built_bodies => "laugh",
);

#[test]
fn every_named_library_motion_works_on_built_characters() {
    for (label, recipe) in recipes() {
        let script = script_with(&recipe, "");
        for motion in motion_script::NAMED_MOTIONS {
            motion_script::check_named_motion(&script, "A", motion.id)
                .unwrap_or_else(|e| panic!("{label} {}: {e}", motion.id));
            let event = match motion.kind {
                motion_script::MotionKind::Gesture(value) => format!(
                    "{{type: gesture, actor: A, at: 0, value: {value}, duration: {DURATION}}}"
                ),
                motion_script::MotionKind::Gait(gait) => format!(
                    "{{type: move, actor: A, at: 0, x: 120, y: 0, duration: {DURATION}, gait: {gait}}}"
                ),
                motion_script::MotionKind::Pose(value) => {
                    format!("{{type: pose, actor: A, at: 0, value: {value}}}")
                }
            };
            let acting = script_with(&recipe, &event);
            let changed = [0.5, 0.8, 1.0, 1.3].into_iter().any(|t| {
                let (rest, now) = (parts(&script, t), parts(&acting, t));
                now.iter().any(|p| moved(&rest, &now, &p.id) > 5.0)
            });
            assert!(changed, "{label} {}: nothing moves", motion.id);
        }
    }
}

#[test]
fn poses_keep_tall_and_short_bodies_on_the_floor() {
    for (label, recipe) in recipes() {
        let still = script_with(&recipe, "");
        let floor = sole(&parts(&still, 0.0));
        // Kneeling folds the shins under the body, so only these keep the soles down.
        for pose in ["sit", "crouch"] {
            let posed = script_with(
                &recipe,
                &format!("{{type: pose, actor: A, at: 0, value: {pose}}}"),
            );
            let s = sole(&parts(&posed, 2.0));
            assert!(
                (s - floor).abs() < 4.0,
                "{label} {pose}: soles at {s}, floor {floor}"
            );
        }
        // Lying down rests the body on the floor line.
        let lying = script_with(&recipe, "{type: pose, actor: A, at: 0, value: lie}");
        let lowest = parts(&lying, 3.0)
            .iter()
            .flat_map(|p| p.points.iter().map(|q| q.y))
            .fold(f64::MIN, f64::max);
        assert!(
            (lowest - floor).abs() < 12.0,
            "{label} lie: lowest {lowest}, floor {floor}"
        );
    }
}

#[test]
fn built_characters_breathe_and_sway_with_planted_feet() {
    let recipe = Recipe::default();
    let still = script_with(&recipe, "");
    let floor = sole(&parts(&still, 0.0));
    let (mut lo, mut hi, mut sway) = (f64::MAX, f64::MIN, 0.0_f64);
    let first = parts(&still, 0.0);
    for i in 0..=120 {
        let t = f64::from(i) * 0.05;
        let now = parts(&still, t);
        let chest = centre(&now, "chest").1;
        lo = lo.min(chest);
        hi = hi.max(chest);
        sway = sway.max((centre(&now, "chest").0 - centre(&first, "chest").0).abs());
        assert!((sole(&now) - floor).abs() < 1.0, "feet planted at {t}");
        // Deterministic: evaluating again gives the same picture.
        assert_eq!(now, parts(&still, t));
    }
    assert!(hi - lo > 1.0, "breathes ({})", hi - lo);
    assert!(sway > 1.0, "shifts its weight ({sway})");
    // A version 1 rig (as saved in existing projects) has no idle layer and
    // stands exactly still, as before.
    let old = script_with(
        &Recipe {
            version: 1,
            ..recipe
        },
        "",
    );
    assert_eq!(parts(&old, 0.0), parts(&old, 3.7));
}
