//! Every frame of a `.kilsat` project as PNG and MP4, for a visual quality review.
//!
//! usage: review_sequence PROJECT.kilsat NEW_OUTPUT_DIRECTORY ABSOLUTE_FFMPEG
//!
//! Speech is not synthesized: the sequence is silent. Unlike the held-panel
//! animatic of the `storyboard` example, the frames come from the export renderer,
//! so gait, gestures and cuts can be looked at.
use motion_export::ArtContext;
use motion_tts::CancellationToken;
use std::{collections::BTreeMap, error::Error, path::Path};

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 3 {
        return Err(
            "usage: review_sequence PROJECT.kilsat NEW_OUTPUT_DIRECTORY ABSOLUTE_FFMPEG".into(),
        );
    }
    let project = Path::new(&args[0]);
    let document = motion_project::load(project)?;
    let script = motion_script::parse(&document.source)?;
    let mut art = ArtContext {
        document: document.art.clone(),
        images: BTreeMap::new(),
        screen_videos: Default::default(),
    };
    for asset in &document.assets {
        if asset.kind == motion_project::AssetKind::Image {
            let path = motion_project::resolve_asset(project, asset)?;
            art.images
                .insert(asset.id.clone(), motion_art::load_image(&path)?);
        }
    }
    let rendered = script
        .scenes
        .iter()
        .map(|s| motion_voice::export::render_scene(&s.id, s.duration, &[]))
        .collect::<Result<Vec<_>, _>>()?;
    let report = motion_export::export_mp4_sequence(
        &script,
        &rendered,
        Some(&art),
        Path::new(&args[1]),
        Path::new(&args[2]),
        &CancellationToken::new(),
        |_| {},
    )?;
    println!("{} frames in {}", report.frame_count, args[1]);
    Ok(())
}
