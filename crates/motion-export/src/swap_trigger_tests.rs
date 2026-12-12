//! A recorded trigger take exports exactly what the desktop preview shows:
//! the swap events are ordinary screenplay data on the shared sample clock.
use super::*;
use std::sync::Arc;

fn take() -> (Script, RenderedScene) {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/swap-triggers/swap-demo.yaml");
    let mut empty = motion_script::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
    empty.scenes[0].events.clear();
    let source = motion_script::to_source(&empty).unwrap();
    let press = |key: &str, at: f64| motion_script::TriggerPress {
        actor: "SANNA".into(),
        key: key.into(),
        at,
    };
    let (source, added) = motion_script::record_take(
        &source,
        0,
        &[
            press("h", 0.52),
            press("2", 1.01),
            press("p", 2.0),
            press("k", 3.03),
            press("o", 3.5),
        ],
    )
    .unwrap();
    assert_eq!(added, 5);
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
    (script, rendered)
}

#[test]
fn recorded_take_exports_the_previewed_pixels() {
    let (script, rendered) = take();
    let art = ArtContext::default();
    let preview = ScenePreview::new(
        Arc::new(script.clone()),
        0,
        Arc::new(art.clone()),
        Some(Arc::new(rendered.manifest.clone())),
    )
    .unwrap();
    let cancel = CancellationToken::new();
    // Set `KILSAT_SWAP_FRAMES=<dir>` to keep the PNG frames for inspection.
    let keep = std::env::var_os("KILSAT_SWAP_FRAMES").map(std::path::PathBuf::from);
    let mut shown = Vec::new();
    for frame in [6u64, 12, 30, 60, 73, 84, 110] {
        let (sample, _, svg) =
            encode_frame(&script, 0, &rendered, frame, false, &cancel, Some(&art)).unwrap();
        let svg = std::str::from_utf8(&svg).unwrap();
        let pixels = preview.render(sample, 512, &cancel).unwrap();
        let exported = media::rasterize_scaled_pixmap(svg, Some(512)).unwrap();
        assert!(pixels.rgba == exported.data(), "frame {frame} differs");
        if let Some(dir) = &keep {
            std::fs::create_dir_all(dir).unwrap();
            std::fs::write(
                dir.join(format!("swap-{frame:03}.png")),
                rasterize_svg_png(svg).unwrap(),
            )
            .unwrap();
        }
        shown.push(pixels.rgba);
    }
    // Each swap changes the picture: no hat → cap → red shirt → crown → point.
    for pair in shown.windows(2).skip(1) {
        assert!(pair[0] != pair[1]);
    }
}
