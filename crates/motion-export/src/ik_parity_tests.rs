//! Keyed IK targets export exactly what the desktop preview shows: for every
//! checked frame the exported SVG equals a direct evaluation and render, the
//! preview pixels equal the rasterized export, and the IK key visibly moves
//! the built character's hand compared with the same scene without it.
use super::*;
use std::sync::Arc;

fn scene(with_ik: bool) -> (Script, ArtContext, RenderedScene) {
    let built = motion_library::character_builder::build_character(
        "built",
        &motion_library::character_builder::Recipe::default(),
    )
    .unwrap();
    let source = format!(
        "project: {{fps: 24, width: 640, height: 480}}\ncharacters:\n  P: {{asset: custom, rig: {}}}\nscenes:\n  - id: reach\n    duration: 2.0\n    events: [{{type: gesture, actor: P, at: 0.2, value: wave, duration: 1.2}}]\n",
        serde_json::to_value(&built).unwrap()
    );
    let mut source = motion_script::to_source(&motion_script::parse(&source).unwrap()).unwrap();
    if with_ik {
        for (at, x, y) in [
            (0.0, 40.0, -120.0),
            (1.0, 10.0, -200.0),
            (2.0, 60.0, -150.0),
        ] {
            source = motion_script::set_ik_key(
                &source,
                0,
                "P",
                "hand_r",
                motion_script::IkKey::new(at, x, y),
            )
            .unwrap();
        }
    }
    let script = motion_script::parse(&source).unwrap();
    let samples = (script.scenes[0].duration * f64::from(SAMPLE_RATE)).round() as u64;
    let rendered = RenderedScene {
        audio: motion_audio::AudioBuffer {
            sample_rate: SAMPLE_RATE,
            channels: 1,
            samples: vec![0.0; samples as usize],
        },
        manifest: SceneManifest {
            schema_version: 1,
            scene_id: script.scenes[0].id.clone(),
            sample_rate: SAMPLE_RATE,
            channels: 1,
            total_frames: samples,
            dialogue: vec![],
            cues: vec![],
        },
    };
    let art = ArtContext {
        document: Default::default(),
        images: BTreeMap::new(),
        screen_videos: Default::default(),
    };
    (script, art, rendered)
}

#[test]
fn ik_keys_export_the_previewed_frames() {
    let (script, art, rendered) = scene(true);
    let (plain, _, plain_rendered) = scene(false);
    let preview = ScenePreview::new(
        Arc::new(script.clone()),
        0,
        Arc::new(art.clone()),
        Some(Arc::new(rendered.manifest.clone())),
    )
    .unwrap();
    let cancel = CancellationToken::new();
    for frame in [0u64, 5, 12, 24, 31, 47, 48] {
        let (sample, time, svg) =
            encode_frame(&script, 0, &rendered, frame, false, &cancel, Some(&art)).unwrap();
        let pose = motion_scene::evaluate(&script, 0, time).unwrap();
        let direct = motion_render::render_svg_with_art(
            &pose,
            pose.width,
            pose.height,
            &[],
            &script.scenes[0].id,
            &art.document,
            &art.images,
        )
        .unwrap();
        let svg_text = String::from_utf8(svg.clone()).unwrap();
        assert_eq!(svg_text, direct, "frame {frame}");
        let (_, _, without) = encode_frame(
            &plain,
            0,
            &plain_rendered,
            frame,
            false,
            &cancel,
            Some(&art),
        )
        .unwrap();
        assert_ne!(svg, without, "the IK key changes frame {frame}");
        let shown = preview.render(sample, 640, &cancel).unwrap();
        let scaled = media::rasterize_scaled_pixmap(&svg_text, Some(640)).unwrap();
        assert!(
            shown.rgba == scaled.data(),
            "preview pixels differ at frame {frame}"
        );
    }
}
