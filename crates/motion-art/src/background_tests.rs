use super::*;
use crate::{scene_time_of_day, Group};

fn no_items(_: &Item, _: ItemPlacement) -> Result<Vec<Layer>, String> {
    Err("no props".into())
}
fn built(document: &Document, spec: &BackgroundSpec) -> Document {
    build(document, "s", (1280, 720), spec, no_items).unwrap()
}
fn stripe(id: &str) -> Layer {
    Layer {
        id: id.into(),
        scene_id: "s".into(),
        name: id.into(),
        visible: true,
        plane: Plane::Background,
        active: None,
        opacity: 1.0,
        attachment: None,
        bone: None,
        clip: None,
        clip_shape: None,
        blend: Default::default(),
        content: Content::Rectangle {
            rect: Rect {
                x: 0.0,
                y: 0.0,
                width: 10.0,
                height: 10.0,
            },
            color: rgb(1, 2, 3),
        },
        angle: None,
    }
}

#[test]
fn every_place_and_palette_builds_a_valid_deterministic_document() {
    for place in Place::ALL {
        for (_, palette) in Palette::PRESETS {
            let spec = BackgroundSpec {
                place,
                palette,
                time: TimeOfDay::Night,
                ..Default::default()
            };
            let document = built(&Document::default(), &spec);
            document.validate().unwrap();
            assert_eq!(document, built(&Document::default(), &spec));
            assert_eq!(scene_time_of_day(&document, "s"), TimeOfDay::Night);
            for band in [Band::Sky, Band::Far, Band::Mid, Band::Ground, Band::Front] {
                assert!(
                    document.layers.iter().any(|l| band_of(&l.id) == Some(band)),
                    "{place:?} {band:?}"
                );
            }
            assert!(document.layers.iter().all(|l| {
                (l.plane == Plane::Foreground) == (band_of(&l.id) == Some(Band::Front))
            }));
        }
    }
}

#[test]
fn planes_can_be_left_out_but_the_ground_stays() {
    let spec = BackgroundSpec {
        planes: Planes {
            sky: false,
            far: false,
            mid: false,
            front: false,
        },
        ..Default::default()
    };
    let document = built(&Document::default(), &spec);
    assert!(!document.layers.is_empty());
    assert!(document
        .layers
        .iter()
        .all(|l| band_of(&l.id) == Some(Band::Ground)));
}

#[test]
fn rebuilding_replaces_only_this_scene_and_stays_below_other_art() {
    let mut start = Document {
        layers: vec![stripe("own")],
        ..Default::default()
    };
    start
        .apply(Command::CreateGroup(Group {
            id: "g".into(),
            scene_id: "s".into(),
            plane: Plane::Background,
            name: "g".into(),
            visible: true,
            opacity: 1.0,
            blend: Default::default(),
            children: Vec::new(),
        }))
        .unwrap();
    let spec = BackgroundSpec::default();
    let first = built(&start, &spec);
    let other = build(&first, "t", (1280, 720), &spec, no_items).unwrap();
    let again = built(
        &other,
        &BackgroundSpec {
            place: Place::Forest,
            ..Default::default()
        },
    );
    assert_eq!(again.layers.last().unwrap().id, "own");
    assert!(matches!(&again.order[0], ArtUnit::Layer(id) if id.starts_with("bgb3_sky_")));
    let of = |d: &Document, scene: &str| {
        d.layers
            .iter()
            .filter(|l| l.scene_id == scene)
            .cloned()
            .collect::<Vec<_>>()
    };
    assert_eq!(of(&again, "t"), of(&other, "t"));
    assert!(!again.layers.iter().any(|l| l.id.starts_with("bgb1_")));
    let cleared = remove(&remove(&again, "s").unwrap(), "t").unwrap();
    assert_eq!(cleared.layers, start.layers);
    assert!(!has_background(&cleared, "s"));
}

#[test]
fn items_keep_the_character_plane_and_report_failures() {
    let item = |prop: &str, front| Item {
        prop: prop.into(),
        x: 0.25,
        height: 0.5,
        front,
    };
    let spec = BackgroundSpec {
        items: vec![item("a", false), item("b", true)],
        ..Default::default()
    };
    let mut seen = Vec::new();
    let document = build(&Document::default(), "s", (1000, 500), &spec, |i, at| {
        seen.push((i.prop.clone(), at));
        Ok(vec![stripe("prop")])
    })
    .unwrap();
    assert_eq!(seen[0].1.foot, Point { x: 250.0, y: 390.0 });
    assert_eq!(seen[0].1.height, 250.0);
    assert_eq!(seen[1].1.plane, Plane::Foreground);
    let items: Vec<_> = document
        .layers
        .iter()
        .filter(|l| band_of(&l.id) == Some(Band::Item))
        .collect();
    assert_eq!(items.len(), 2);
    assert!(items.iter().all(|l| parallax_factor(&l.id).is_none()));

    let error = build(&Document::default(), "s", (1000, 500), &spec, no_items).unwrap_err();
    assert!(error.to_string().contains("item 0 (`a`): no props"));
}

#[test]
fn invalid_requests_are_rejected() {
    let run = |spec: &BackgroundSpec, size| build(&Document::default(), "s", size, spec, no_items);
    let spec = BackgroundSpec::default();
    assert!(matches!(
        run(&spec, (0, 720)),
        Err(BackgroundError::Canvas(0, 720))
    ));
    assert!(matches!(
        build(&Document::default(), "", (640, 360), &spec, no_items),
        Err(BackgroundError::Scene)
    ));
    let mut clear = spec.clone();
    clear.palette.ground.a = 0;
    assert!(matches!(
        run(&clear, (640, 360)),
        Err(BackgroundError::Palette("ground"))
    ));
    for (x, height) in [
        (f64::NAN, 0.5),
        (1.5, 0.5),
        (0.5, 0.0),
        (0.5, f64::INFINITY),
    ] {
        let bad = BackgroundSpec {
            items: vec![Item {
                prop: "p".into(),
                x,
                height,
                front: false,
            }],
            ..spec.clone()
        };
        assert!(matches!(
            run(&bad, (640, 360)),
            Err(BackgroundError::Item { index: 0, .. })
        ));
    }
}

#[test]
fn only_builder_ids_carry_parallax() {
    assert_eq!(parallax_factor("bgb1_sky_0"), Some(0.0));
    assert_eq!(parallax_factor("bgb12_far_3"), Some(0.3));
    assert_eq!(parallax_factor("bgb1_front_9"), Some(1.25));
    for id in [
        "dress1_0",
        "sky",
        "bgb_far_0",
        "bgb1_far",
        "bgb1_far_x",
        "bgb1_moon_0",
        "bgb1_far_0_extra",
        "bgb1_ground_0",
    ] {
        assert_eq!(parallax_factor(id), None, "{id}");
    }
}

#[test]
fn built_layers_have_distinct_readable_names() {
    let spec = BackgroundSpec {
        items: vec![Item {
            prop: "bench".into(),
            x: 0.5,
            height: 0.3,
            front: false,
        }],
        ..Default::default()
    };
    let document = build(&Document::default(), "s", (1280, 720), &spec, |_, _| {
        Ok(vec![stripe("Penkki")])
    })
    .unwrap();
    let names: Vec<&str> = document.layers.iter().map(|l| l.name.as_str()).collect();
    let unique: std::collections::HashSet<_> = names.iter().collect();
    assert_eq!(unique.len(), names.len(), "{names:?}");
    assert!(names.contains(&"Tausta: Taivas 1"), "{names:?}");
    assert!(names.contains(&"Tausta: Penkki"), "{names:?}");
}
