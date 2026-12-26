//! A10: export and desktop preview evaluate the same frame at the same time with
//! the same evaluator and renderer. Uses the G2 minimal scene (A08).
use super::*;
use std::sync::Arc;

fn g2() -> (Script, ArtContext, RenderedScene) {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/g2-minimal-scene/scene.kilsat");
    let project = motion_project::load(&path).unwrap();
    let script = motion_script::parse(&project.source).unwrap();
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
        document: project.art,
        images: BTreeMap::new(),
        screen_videos: Default::default(),
    };
    (script, art, rendered)
}

#[test]
fn export_frames_use_frame_over_fps_and_match_the_preview_pixels() {
    let (script, art, rendered) = g2();
    let fps = script.project.fps;
    let preview = ScenePreview::new(
        Arc::new(script.clone()),
        0,
        Arc::new(art.clone()),
        Some(Arc::new(rendered.manifest.clone())),
    )
    .unwrap();
    let cancel = CancellationToken::new();
    for frame in [0u64, 1, 23, 47, 48, 72, 95] {
        let (sample, time, svg) =
            encode_frame(&script, 0, &rendered, frame, false, &cancel, Some(&art)).unwrap();
        // t = frame / fps on the canonical sample clock.
        assert_eq!(
            sample,
            motion_audio::clock::frame_to_sample(frame, fps).unwrap()
        );
        assert_eq!(time, frame as f64 / f64::from(fps));
        // Same evaluator and renderer as a direct evaluation at that time.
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
        assert_eq!(
            String::from_utf8(svg.clone()).unwrap(),
            direct,
            "frame {frame}"
        );
        // The desktop preview of the same sample is the exported SVG, scaled.
        let shown = preview.render(sample, 1024, &cancel).unwrap();
        let scaled =
            media::rasterize_scaled_pixmap(std::str::from_utf8(&svg).unwrap(), Some(1024)).unwrap();
        assert_eq!(
            (shown.width, shown.height),
            (scaled.width(), scaled.height())
        );
        assert!(
            shown.rgba == scaled.data(),
            "preview pixels differ at frame {frame}"
        );
    }
}

/// A rule camera move, a rule clip and a rule camera output suppressed by an
/// authored key: every path that draws or lists the screenplay agrees with the
/// flat, expanded one.
#[test]
fn rule_output_is_the_same_on_every_export_path() {
    let script = motion_script::parse(
        "project: {width: 320, height: 180, fps: 24}
animation_clips: {nod: {duration: 1, bone_tracks: {head: [{at: 0, x: 0}, {at: 1, x: 30}]}}}
characters: {A: {asset: a, voice: {provider: kokoro, preset: af_heart, language: en-us, speed: 1.0}}}
scenes:
  - id: s
    duration: 6
    events:
      - {type: speak, at: 1, actor: A, text: Hi}
      - {type: speak, at: 4, actor: A, text: Bye}
    composition: {camera: [{at: 4.5, x: 0, y: 0, zoom: 1}]}
rules:
  cam: {on: speak, then: {type: camera, preset: push_in, duration: 2}}
  head: {on: speak, then: {type: clip, clip: nod, duration: 1}, priority: 1}
",
    )
    .unwrap();
    let flat = script.expand_rules().unwrap();
    assert_eq!(
        flat.scenes[0].composition.camera.len(),
        3,
        "one applied move, one suppressed by the authored key"
    );
    assert_eq!(
        motion_script::shot_list(&script).unwrap(),
        motion_script::shot_list(&flat).unwrap()
    );
    let samples = (script.scenes[0].duration * f64::from(SAMPLE_RATE)) as u64;
    let rendered = RenderedScene {
        audio: motion_audio::AudioBuffer {
            sample_rate: SAMPLE_RATE,
            channels: 1,
            samples: vec![0.0; samples as usize],
        },
        manifest: SceneManifest {
            schema_version: 1,
            scene_id: "s".into(),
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
    let preview = ScenePreview::new(
        Arc::new(script.clone()),
        0,
        Arc::new(art.clone()),
        Some(Arc::new(rendered.manifest.clone())),
    )
    .unwrap();
    let cancel = CancellationToken::new();
    for frame in [0u64, 36, 48, 110] {
        let export = |source: &Script| {
            encode_frame(source, 0, &rendered, frame, false, &cancel, Some(&art)).unwrap()
        };
        let (sample, time, svg) = export(&script);
        assert_eq!(svg, export(&flat).2, "frame export, frame {frame}");
        let pose = motion_scene::evaluate(&script, 0, time).unwrap();
        assert_eq!(pose, motion_scene::evaluate(&flat, 0, time).unwrap());
        let shown = preview.render(sample, 320, &cancel).unwrap();
        let sequence = sequence::render_sequence_frame(
            &script,
            std::slice::from_ref(&rendered),
            None,
            sample,
            320,
            &cancel,
        )
        .unwrap();
        assert!(
            shown.rgba == sequence.rgba,
            "sequence preview, frame {frame}"
        );
        let exported =
            media::rasterize_scaled_pixmap(std::str::from_utf8(&svg).unwrap(), Some(320)).unwrap();
        assert!(
            shown.rgba == exported.data(),
            "scene preview, frame {frame}"
        );
    }
}
