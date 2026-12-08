//! A built background gets multiplane parallax through the ordinary entry
//! points that preview and export use.
use motion_art::background::{self, BackgroundSpec};
use motion_art::Document;
use motion_render::parallax::{render_svg_with_multiplane, Multiplane};
use motion_render::render_svg_with_art;
use motion_scene::{CameraPose, EvaluatedScene};
use std::collections::BTreeMap;

fn scene(x: f64) -> EvaluatedScene {
    EvaluatedScene {
        width: 640,
        height: 360,
        time: 0.0,
        camera: CameraPose {
            x,
            y: 0.0,
            zoom: 1.0,
            angle: Default::default(),
        },
        actors: Vec::new(),
        background_color: "#000000".into(),
        opacity: 1.0,
    }
}

fn document() -> Document {
    background::build(
        &Document::default(),
        "s",
        (640, 360),
        &BackgroundSpec::default(),
        |_, _| Ok(Vec::new()),
    )
    .unwrap()
}

#[test]
fn the_ordinary_renderer_applies_the_built_planes_only_when_the_camera_moves() {
    let document = document();
    let planes = Multiplane::of_built_background(&document).unwrap();
    assert!(Multiplane::of_built_background(&Document::default()).is_none());
    let images = BTreeMap::new();
    let ordinary =
        |x| render_svg_with_art(&scene(x), 640, 360, &[], "s", &document, &images).unwrap();
    let explicit = |x, planes: &Multiplane| {
        render_svg_with_multiplane(&scene(x), 640, 360, &[], "s", &document, &images, planes)
            .unwrap()
    };
    assert_eq!(ordinary(0.0), explicit(0.0, &Multiplane::default()));
    assert_eq!(ordinary(80.0), explicit(80.0, &planes));
    assert_ne!(ordinary(80.0), explicit(80.0, &Multiplane::default()));
}
