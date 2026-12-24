//! Dangles and bone-attached artwork through the real export and preview
//! paths: a built character (recipe version 3) runs and waves with a badge on
//! its right hand and a bow on its hair. Export frames equal a direct render,
//! the desktop preview queried in another order shows the same pixels, and the
//! badge sits on the hand joint as it turns.
//!
//! `DANGLE_FRAMES_OUT=<dir>` also writes the exported frames as PNG for review.
use super::*;
use motion_art::{BlendMode, Color, Content, Document, Layer, Plane, Rect};
use std::sync::Arc;

fn script() -> Script {
    let recipe = motion_library::character_builder::Recipe {
        hair: motion_library::character_builder::Hair::Long,
        neckwear: motion_library::character_builder::Neckwear::Scarf,
        top: motion_library::character_builder::Top::Tee,
        legs: motion_library::character_builder::Legs::Skirt,
        ..Default::default()
    };
    let mut script = motion_script::parse(
        "project: {fps: 24, width: 640, height: 480}\ncharacters: {}\nscenes: [{id: s, duration: 4, events: []}]\n",
    )
    .unwrap();
    let mut character: motion_script::Character =
        serde_yaml::from_str("{asset: characters/a-built-original, default_pose: idle}").unwrap();
    character.rig = Some(motion_library::character_builder::build_character("A", &recipe).unwrap());
    script.characters.insert("A".into(), character);
    script.scenes[0].events = serde_yaml::from_str(
        "[{type: move, at: 0.2, actor: A, x: 420, y: 400, duration: 1.2, gait: run}, \
          {type: gesture, at: 1.6, actor: A, value: wave, duration: 1.4}]",
    )
    .unwrap();
    motion_script::parse(&motion_script::to_source(&script).unwrap()).unwrap()
}

fn badge(id: &str, bone: &str, rect: Rect, color: Color) -> Layer {
    Layer {
        id: id.into(),
        scene_id: "s".into(),
        name: id.into(),
        visible: true,
        plane: Plane::Foreground,
        active: None,
        opacity: 1.0,
        attachment: Some("A".into()),
        bone: Some(bone.into()),
        clip: None,
        clip_shape: None,
        blend: BlendMode::Normal,
        angle: None,
        content: Content::Rectangle { rect, color },
    }
}

const RED: Color = Color {
    r: 255,
    g: 0,
    b: 0,
    a: 255,
};

fn art() -> ArtContext {
    let square = |x, y, w, h| Rect {
        x,
        y,
        width: w,
        height: h,
    };
    ArtContext {
        document: Document {
            layers: vec![
                badge("badge", "hand_r", square(-7.0, -7.0, 14.0, 14.0), RED),
                badge(
                    "bow",
                    "hair",
                    square(-10.0, 110.0, 20.0, 8.0),
                    Color {
                        r: 30,
                        g: 60,
                        b: 255,
                        a: 255,
                    },
                ),
            ],
            ..Document::default()
        },
        images: BTreeMap::new(),
        screen_videos: Default::default(),
    }
}

fn silent(script: &Script) -> RenderedScene {
    let samples = (script.scenes[0].duration * f64::from(SAMPLE_RATE)).round() as u64;
    RenderedScene {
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
    }
}

/// Centroid of the pure red pixels.
fn red_centroid(rgba: &[u8], width: u32) -> Option<(f64, f64)> {
    let (mut x, mut y, mut n) = (0.0, 0.0, 0.0);
    for (i, p) in rgba.as_chunks::<4>().0.iter().enumerate() {
        if p[0] > 230 && p[1] < 30 && p[2] < 30 {
            x += (i as u32 % width) as f64;
            y += (i as u32 / width) as f64;
            n += 1.0;
        }
    }
    (n > 20.0).then_some((x / n + 0.5, y / n + 0.5))
}

#[test]
fn bone_layers_follow_dangling_rig_in_export_and_preview() {
    let script = script();
    let art = art();
    let rendered = silent(&script);
    let cancel = CancellationToken::new();
    let frames = [0u64, 10, 20, 30, 40, 48, 56, 64, 72, 90];
    let mut exported = Vec::new();
    for frame in frames {
        let (sample, time, svg) =
            encode_frame(&script, 0, &rendered, frame, false, &cancel, Some(&art)).unwrap();
        let pose = motion_scene::evaluate(&script, 0, time).unwrap();
        let direct = motion_render::render_svg_with_art(
            &pose,
            pose.width,
            pose.height,
            &[],
            "s",
            &art.document,
            &art.images,
        )
        .unwrap();
        let svg = String::from_utf8(svg).unwrap();
        assert_eq!(svg, direct, "frame {frame}");
        assert!(svg.contains("matrix("), "bone layers use a full transform");
        // The badge sits on the right hand joint, wherever the hand turns.
        let actor = pose.actors.iter().find(|a| a.id == "A").unwrap();
        let hand = motion_render::art_layer_transform(&pose, &art.document.layers[0]).unwrap();
        let joint = hand.point(motion_rig::Vec2::new(0.0, 0.0));
        let (px, py) = pose
            .camera
            .project(joint.x, joint.y, pose.width, pose.height);
        let pixmap = media::rasterize_scaled_pixmap(&svg, None).unwrap();
        let (cx, cy) = red_centroid(pixmap.data(), pixmap.width()).expect("badge visible");
        assert!(
            (cx - px).abs() < 1.5 && (cy - py).abs() < 1.5,
            "frame {frame}: badge at ({cx:.1}, {cy:.1}), hand joint at ({px:.1}, {py:.1}) of {}",
            actor.id
        );
        if let Ok(dir) = std::env::var("DANGLE_FRAMES_OUT") {
            let png = media::rasterize(&svg).unwrap();
            std::fs::write(Path::new(&dir).join(format!("frame-{frame:03}.png")), png).unwrap();
        }
        exported.push((sample, svg));
    }
    // The desktop preview evaluates frames backwards on its own snapshot and
    // still shows the exported pixels.
    let preview = ScenePreview::new(
        Arc::new(script.clone()),
        0,
        Arc::new(art.clone()),
        Some(Arc::new(rendered.manifest.clone())),
    )
    .unwrap();
    for (sample, svg) in exported.iter().rev() {
        let shown = preview.render(*sample, 640, &cancel).unwrap();
        let scaled = media::rasterize_scaled_pixmap(svg, Some(640)).unwrap();
        assert!(
            shown.rgba == scaled.data(),
            "preview differs at sample {sample}"
        );
    }
}

/// The "Pehmeä" spring on the head: the exported frame, the desktop preview
/// (queried in any order, on a snapshot rebuilt from the re-parsed source as
/// after apply/undo/redo) and a direct render show the same pixels, and the
/// spring visibly differs from the same scene without it.
#[test]
fn head_spring_preview_equals_export_in_any_order_and_after_reparse() {
    let off = script();
    let mut on = off.clone();
    let rig = on.characters.get_mut("A").unwrap().rig.as_mut().unwrap();
    // The "Gentle" (Pehmeä) profile: mass, stiffness, damping.
    let (mass, stiffness, damping) = (1.5, 100.0, 15.0);
    rig.dangles.push(motion_rig::DangleDefinition {
        joint: "head".into(),
        mass,
        stiffness,
        damping,
        tip: [0.0, 40.0],
        limit: 0.4,
    });
    let on = motion_script::parse(&motion_script::to_source(&on).unwrap()).unwrap();
    // Apply -> undo -> redo restores the source text, so a re-parse is the
    // whole of what the desktop rebuilds.
    let redone = motion_script::parse(&motion_script::to_source(&on).unwrap()).unwrap();
    assert_eq!(
        motion_script::to_source(&on).unwrap(),
        motion_script::to_source(&redone).unwrap()
    );

    let art = art();
    let rendered = silent(&on);
    let cancel = CancellationToken::new();
    let frames = [48u64, 60, 72, 90, 66, 48, 90, 0, 72];
    let mut differs = false;
    let preview = |script: &Script| {
        ScenePreview::new(
            Arc::new(script.clone()),
            0,
            Arc::new(art.clone()),
            Some(Arc::new(rendered.manifest.clone())),
        )
        .unwrap()
    };
    let (first, second) = (preview(&on), preview(&redone));
    for frame in frames {
        let (sample, _, svg) =
            encode_frame(&on, 0, &rendered, frame, false, &cancel, Some(&art)).unwrap();
        let (_, _, again) =
            encode_frame(&redone, 0, &rendered, frame, false, &cancel, Some(&art)).unwrap();
        assert_eq!(svg, again, "export frame {frame} after re-parse");
        let (_, _, without) =
            encode_frame(&off, 0, &rendered, frame, false, &cancel, Some(&art)).unwrap();
        differs |= svg != without;
        let svg = String::from_utf8(svg).unwrap();
        let scaled = media::rasterize_scaled_pixmap(&svg, Some(640)).unwrap();
        for p in [&first, &second] {
            let shown = p.render(sample, 640, &cancel).unwrap();
            assert!(shown.rgba == scaled.data(), "preview differs at {sample}");
        }
    }
    assert!(differs, "the head spring must change some frame");
}
