//! One lip sync for every puppet type, on the dialogue sample clock.
//!
//! Each puppet speaks all 13 visemes from a manual-provenance dialogue manifest,
//! one viseme per frame. For every frame the exported SVG and the desktop
//! preview (which reads the same manifest at the same sample) give identical
//! pixels, and the mouth changes between visemes. No audio is synthesized or
//! played: the clip is silent PCM with hand-authored timing.
//!
//! `LIPSYNC_OUT=<dir>` writes one contact sheet per puppet (silent frame, then
//! the 13 visemes, cropped to the face) as PNG for visual review.
use super::*;
use motion_lipsync::mouth_chart::{viseme_name, ALL_VISEMES};
use motion_voice::export::{DialogueManifest, SampleViseme};
use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::sync::Arc;

const FPS: u32 = 24;
const HEADER: &str = "project: {fps: 24, width: 960, height: 720}\n";
const SCENE: &str = "scenes:\n  - id: talk\n    duration: 1.0\n    events: []\n";

fn examples() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples")
}

/// A one-character script; `character` is the YAML mapping of `P`.
fn script(character: &str) -> Script {
    motion_script::parse(&format!("{HEADER}characters:\n  P: {character}\n{SCENE}")).unwrap()
}
fn rig_script(rig: &serde_json::Value) -> Script {
    script(&format!("{{asset: custom, rig: {rig}}}"))
}
/// The rig of `id` in a saved project's screenplay.
fn project_rig(path: &Path, id: &str) -> serde_json::Value {
    let project: serde_json::Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let source: serde_json::Value =
        serde_yaml::from_str(project["source"].as_str().unwrap()).unwrap();
    source["characters"][id]["rig"].clone()
}

/// Every puppet type the studio ships or accepts, with its name.
fn puppets() -> Vec<(&'static str, Script)> {
    let built = motion_library::character_builder::build_character(
        "built",
        &motion_library::character_builder::Recipe::default(),
    )
    .unwrap();
    let library = {
        let dir = examples().join("stick-studio");
        let manifest: serde_json::Value = serde_json::from_slice(
            &std::fs::read(dir.join("library/characters/character.family.aava_v1.json")).unwrap(),
        )
        .unwrap();
        project_rig(
            &dir.join(manifest["geometry"]["path"].as_str().unwrap()),
            manifest["character"]["id"].as_str().unwrap(),
        )
    };
    let acting: serde_json::Value = {
        let yaml: serde_json::Value = serde_yaml::from_str(
            &std::fs::read_to_string(examples().join("acting-rig.yaml")).unwrap(),
        )
        .unwrap();
        yaml["characters"]["PUPPET"]["rig"].clone()
    };
    let head = r#"{version: 1, id: plain, joints: [{id: root, parent: null}, {id: head, parent: root, y: -120}], parts: [{id: body, joint: root, points: [[-30, 0], [30, 0], [0, -90]], color: [70, 110, 160, 255]}, {id: head, joint: head, points: [[-40, -40], [40, -40], [40, 40], [-40, 40]], color: [240, 200, 160, 255]}"#;
    vec![
        ("stick", script("{asset: characters/emma}")),
        ("builder", rig_script(&serde_json::to_value(&built).unwrap())),
        (
            "cutout",
            rig_script(&project_rig(
                &examples().join("cutout-cast/characters/ilona.kilsat"),
                "ILONA",
            )),
        ),
        ("library", rig_script(&library)),
        ("albus", rig_script(&project_rig(&examples().join("albus/albus.kilsat"), "ALBUS"))),
        ("partial", rig_script(&acting)),
        (
            "named",
            script(&format!(
                "{{asset: custom, rig: {head}, {{id: mouth, joint: head, points: [[-14, 18], [14, 18], [14, 22], [-14, 22]], color: [110, 30, 40, 255]}}]}}}}"
            )),
        ),
        ("headonly", script(&format!("{{asset: custom, rig: {head}]}}}}"))),
    ]
}

/// Silent PCM with one manually timed viseme per frame from frame 1 on.
fn spoken(script: &Script) -> RenderedScene {
    let samples = (script.scenes[0].duration * f64::from(SAMPLE_RATE)).round() as u64;
    let at = |frame: usize| motion_audio::clock::frame_to_sample(frame as u64, FPS).unwrap();
    let visemes = ALL_VISEMES
        .iter()
        .enumerate()
        .map(|(i, v)| SampleViseme {
            start_frame: at(i + 1),
            end_frame: at(i + 2),
            viseme: *v,
        })
        .collect();
    RenderedScene {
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
            dialogue: vec![DialogueManifest {
                actor: "P".into(),
                // Frame 0 lies before the line: no viseme reaches the actor.
                start_frame: at(1),
                duration_frames: samples - at(1),
                trim_start_frame: 0,
                gain: 1.0,
                alignment_source: Some(AlignmentSource::Manual),
                visemes,
            }],
            cues: vec![],
        },
    }
}

/// Square `[x, y, side]` around the face in canvas pixels (default camera).
fn face_crop(script: &Script) -> [f64; 3] {
    let scene = motion_scene::evaluate(script, 0, 0.0).unwrap();
    let mut points = Vec::new();
    for viseme in ALL_VISEMES {
        let mut spoken = scene.clone();
        motion_scene::apply_speech(&mut spoken, &[("P", viseme)]);
        let actor = &spoken.actors[0];
        match &actor.mouth {
            Some(m) => {
                let part = &actor.rigid_parts[m.part];
                let part = match m.kind {
                    motion_rig::SpeechMouthKind::Head => &actor.rigid_parts[m.part + 1],
                    _ => part,
                };
                points.extend(part.points.iter().map(|p| actor.local_to_world(*p)));
            }
            None => {
                let head = actor.skeleton[motion_scene::HEAD];
                points.push(actor.local_to_world(motion_scene::Vec2::new(head.x, head.y)));
            }
        }
    }
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for p in points {
        x0 = x0.min(p.x);
        y0 = y0.min(p.y);
        x1 = x1.max(p.x);
        y1 = y1.max(p.y);
    }
    let side = ((x1 - x0).max(y1 - y0) * 3.0).max(80.0);
    [(x0 + x1 - side) * 0.5, (y0 + y1 - side) * 0.5, side]
}

/// One row of face crops: the silent frame, then the 13 visemes.
fn contact_sheet(frames: &[String], crop: [f64; 3]) -> String {
    const CELL: f64 = 140.0;
    let width = CELL * frames.len() as f64;
    let mut sheet = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{}\"><rect width=\"100%\" height=\"100%\" fill=\"white\"/>",
        CELL + 24.0
    );
    for (i, svg) in frames.iter().enumerate() {
        let body = &svg[svg.find('>').unwrap() + 1..svg.rfind("</svg>").unwrap()];
        let x = CELL * i as f64;
        write!(
            sheet,
            "<svg x=\"{x}\" y=\"0\" width=\"{CELL}\" height=\"{CELL}\" viewBox=\"{} {} {} {}\">{body}</svg>",
            crop[0], crop[1], crop[2], crop[2]
        )
        .unwrap();
        let label = if i == 0 {
            "silent"
        } else {
            viseme_name(ALL_VISEMES[i - 1])
        };
        write!(
            sheet,
            "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-family=\"sans-serif\" font-size=\"15\">{label}</text>",
            x + CELL / 2.0,
            CELL + 18.0
        )
        .unwrap();
    }
    sheet.push_str("</svg>\n");
    sheet
}

#[test]
fn every_puppet_type_speaks_every_viseme_identically_in_preview_and_export() {
    let out = std::env::var_os("LIPSYNC_OUT").map(PathBuf::from);
    let cancel = CancellationToken::new();
    let art = ArtContext::default();
    for (name, script) in puppets() {
        let rendered = spoken(&script);
        let preview = ScenePreview::new(
            Arc::new(script.clone()),
            0,
            Arc::new(art.clone()),
            Some(Arc::new(rendered.manifest.clone())),
        )
        .unwrap_or_else(|e| panic!("{name}: {e}"));
        let mut frames = Vec::new();
        for frame in 0..=ALL_VISEMES.len() as u64 {
            let (sample, _, svg) =
                encode_frame(&script, 0, &rendered, frame, false, &cancel, Some(&art))
                    .unwrap_or_else(|e| panic!("{name} frame {frame}: {e}"));
            let svg = String::from_utf8(svg).unwrap();
            let shown = preview.render(sample, 1024, &cancel).unwrap();
            let scaled = media::rasterize_scaled_pixmap(&svg, Some(1024)).unwrap();
            assert!(
                shown.rgba == scaled.data(),
                "{name}: preview and export differ at frame {frame}"
            );
            frames.push(svg);
        }
        // The silent frame matches a pose that was never given a viseme.
        let silent = motion_scene::evaluate(&script, 0, 0.0).unwrap();
        let direct = motion_render::render_svg_with_art(
            &silent,
            silent.width,
            silent.height,
            &[],
            "talk",
            &art.document,
            &art.images,
        )
        .unwrap();
        assert_eq!(frames[0], direct, "{name}: silent frame");
        let spoken = &frames[1..];
        let index = |v: Viseme| ALL_VISEMES.iter().position(|x| *x == v).unwrap();
        let open = &spoken[index(Viseme::A)];
        assert_ne!(open, &spoken[index(Viseme::Closed)], "{name}: A vs closed");
        assert_ne!(open, &spoken[index(Viseme::Rest)], "{name}: A vs rest");
        assert_ne!(
            &spoken[index(Viseme::O)],
            &spoken[index(Viseme::E)],
            "{name}: O vs E"
        );
        let distinct: BTreeSet<&String> = spoken.iter().collect();
        // Stick figures and derived mouths draw 13 shapes; drawn sets draw at
        // least the nine classic chart shapes, the partial set fewer.
        let wanted = match name {
            "stick" | "named" | "headonly" => 13,
            "partial" => 7,
            _ => 9,
        };
        assert!(
            distinct.len() >= wanted,
            "{name}: {} distinct mouths",
            distinct.len()
        );
        if let Some(dir) = &out {
            std::fs::create_dir_all(dir).unwrap();
            let sheet = contact_sheet(&frames, face_crop(&script));
            std::fs::write(
                dir.join(format!("lipsync-{name}.png")),
                media::rasterize(&sheet).unwrap(),
            )
            .unwrap();
        }
    }
}
