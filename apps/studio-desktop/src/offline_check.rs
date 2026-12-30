//! `studio-desktop --offline-check`: speech and export without a window.
//!
//! Runs the same actions as the buttons ("Luo animaatio oikealla puheella",
//! "Valmistele kohtauksen ääni", "Vie") with the speech engines that ship inside
//! this app, so `scripts/offline_check.py` can run the packaged binary with the
//! network denied. It never opens a window and writes only below `OUTPUT_DIR`
//! and the current `HOME`.
use super::{export_worker, Studio};
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

pub(crate) const FLAG: &str = "--offline-check";
const USAGE: &str = "usage: studio-desktop --offline-check OUTPUT_DIR [--ffmpeg PATH] STORY.yaml...";
const STEP_LIMIT: Duration = Duration::from_secs(900);

#[derive(Debug, PartialEq, Eq)]
struct Arguments {
    output: PathBuf,
    ffmpeg: Option<PathBuf>,
    stories: Vec<PathBuf>,
}

fn parse(args: impl IntoIterator<Item = String>) -> Result<Arguments, String> {
    let mut args = args.into_iter();
    let output = PathBuf::from(args.next().ok_or(USAGE)?);
    let mut ffmpeg = None;
    let mut stories = Vec::new();
    while let Some(arg) = args.next() {
        if arg == "--ffmpeg" {
            ffmpeg = Some(PathBuf::from(args.next().ok_or(USAGE)?));
        } else {
            stories.push(PathBuf::from(arg));
        }
    }
    if !output.is_absolute()
        || stories.is_empty()
        || ffmpeg.as_ref().is_some_and(|p| !p.is_absolute())
    {
        return Err(USAGE.into());
    }
    Ok(Arguments {
        output,
        ffmpeg,
        stories,
    })
}

/// Runs every story and prints one JSON report line per story on success.
pub(crate) fn run(args: impl IntoIterator<Item = String>) -> Result<(), String> {
    let args = parse(args)?;
    for (index, story) in args.stories.iter().enumerate() {
        let text = std::fs::read_to_string(story)
            .map_err(|e| format!("{}: {e}", story.display()))?;
        let report = check(&args.output.join(format!("story-{index}")), &text, &args)?;
        println!("{report}");
    }
    Ok(())
}

fn wait(studio: &mut Studio, what: &str, done: impl Fn(&Studio) -> bool) -> Result<(), String> {
    let deadline = Instant::now() + STEP_LIMIT;
    loop {
        studio.poll();
        if done(studio) {
            return Ok(());
        }
        if Instant::now() >= deadline {
            return Err(format!("{what}: aikaraja ylittyi ({})", studio.status));
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn check(folder: &Path, story: &str, args: &Arguments) -> Result<serde_json::Value, String> {
    let project = folder.join("project");
    if folder.exists() {
        return Err(format!("{} on jo olemassa", folder.display()));
    }
    std::fs::create_dir_all(&project).map_err(|e| format!("{}: {e}", project.display()))?;
    let started = Instant::now();
    let mut studio = Studio::default();
    studio.use_bundled_speech();
    let Some(speech) = studio.bundled_speech.clone() else {
        return Err(studio
            .bundled_error
            .clone()
            .unwrap_or_else(|| "Sovelluksen mukana ei ole puhepakettia".into()));
    };
    let ffmpeg = args
        .ffmpeg
        .clone()
        .or_else(|| speech.ffmpeg.as_ref().map(|(path, _)| path.clone()));
    studio.project_root = project.to_string_lossy().into_owned();
    studio.story_text = story.to_owned();

    studio.start_story_speech();
    wait(&mut studio, "Puhe", |s| !s.busy && s.story_pending.is_none())?;
    let speech_status = studio.status.clone();
    let scenes: Vec<(usize, usize)> = studio
        .script
        .as_ref()
        .filter(|_| studio.story_issues.is_empty())
        .filter(|_| speech_status.starts_with("Animaatio luotu käsikirjoituksesta"))
        .ok_or_else(|| format!("Puhetta ei tuotettu: {speech_status}"))?
        .scenes
        .iter()
        .enumerate()
        .map(|(index, scene)| {
            let lines = scene
                .events
                .iter()
                .filter(|e| matches!(e, motion_script::Event::Speak { .. }))
                .count();
            (index, lines)
        })
        .collect();

    let mut exports = Vec::new();
    for (scene, lines) in scenes {
        if scene != studio.scene_index {
            studio.scene_index = scene;
            studio.reset_scene();
        }
        studio.prepare_scene_audio();
        wait(&mut studio, "Kohtauksen ääni", |s| !s.busy)?;
        if !studio.prepared_for_export() {
            return Err(format!("Ääntä ei valmisteltu: {}", studio.status));
        }
        let destination = folder.join(format!("export-{scene}"));
        match &ffmpeg {
            Some(path) => {
                studio.export_format = export_worker::Format::Mp4;
                studio.ffmpeg_path = path.to_string_lossy().into_owned();
            }
            None => studio.export_format = export_worker::Format::Png,
        }
        studio.export_path = destination.to_string_lossy().into_owned();
        studio.start_export(false);
        if !studio.export_busy {
            return Err(format!("Vienti ei alkanut: {}", studio.status));
        }
        wait(&mut studio, "Vienti", |s| !s.export_busy)?;
        if !destination.exists() {
            return Err(format!("Vienti epäonnistui: {}", studio.status));
        }
        exports.push(serde_json::json!({
            "scene": scene,
            "lines": lines,
            "format": if ffmpeg.is_some() { "mp4" } else { "png" },
            "path": destination,
        }));
    }
    Ok(serde_json::json!({
        "bundle_id": speech.bundle_id,
        "python": speech.python,
        "runtime": studio.runtime,
        "ffmpeg": ffmpeg,
        "ffmpeg_bundled": speech.ffmpeg.is_some() && args.ffmpeg.is_none(),
        "seconds": (started.elapsed().as_secs_f64() * 10.0).round() / 10.0,
        "exports": exports,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Result<Arguments, String> {
        parse(list.iter().map(|s| s.to_string()))
    }

    #[test]
    fn arguments_need_an_absolute_output_and_at_least_one_story() {
        assert_eq!(
            args(&["/out", "--ffmpeg", "/bin/ffmpeg", "a.yaml"]).unwrap(),
            Arguments {
                output: "/out".into(),
                ffmpeg: Some("/bin/ffmpeg".into()),
                stories: vec!["a.yaml".into()],
            }
        );
        for bad in [
            &[][..],
            &["out", "a.yaml"],
            &["/out"],
            &["/out", "--ffmpeg"],
            &["/out", "--ffmpeg", "ffmpeg", "a.yaml"],
        ] {
            assert!(args(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn a_build_without_bundled_speech_refuses_and_writes_no_export() {
        let folder = std::env::temp_dir().join(format!(
            "kilsat-offline-check-none-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&folder);
        // A developer override would make this a real synthesis run.
        if std::env::var_os(crate::bundled_speech::ENV_OVERRIDE).is_some() {
            return;
        }
        let arguments = Arguments {
            output: folder.clone(),
            ffmpeg: None,
            stories: vec![],
        };
        let error = check(&folder, "", &arguments).unwrap_err();
        assert!(error.contains("puhepakettia"), "{error}");
        assert!(!folder.join("export-0").exists());
        std::fs::remove_dir_all(folder).unwrap();
    }
}
