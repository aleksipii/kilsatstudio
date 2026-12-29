//! One persistent export thread. Progress is coalesced, never queued per frame.
use motion_export::{Progress, Report};
use motion_script::Script;
use motion_tts::CancellationToken;
use motion_voice::export::RenderedScene;
use std::{
    path::PathBuf,
    sync::{mpsc, Arc, Mutex},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Format {
    #[default]
    Svg,
    Png,
    Mp4,
    StreamingMp4,
}

impl Format {
    /// Name of the format as the user chose it.
    pub fn label(self) -> &'static str {
        match self {
            Format::Svg => "SVG",
            Format::Png => "PNG",
            Format::Mp4 => "MP4",
            Format::StreamingMp4 => "MP4 Full HD",
        }
    }
}

/// The scene's sound for an export.
pub enum Sound {
    /// Audio and manifest of a prepared scene: dialogue, cues and mouth timing.
    Prepared {
        audio: Arc<motion_audio::AudioBuffer>,
        manifest: Arc<motion_voice::export::SceneManifest>,
    },
    /// Motion only: no dialogue or cues are mixed and every mouth stays at
    /// rest. The audio track (WAV, MP4) is digital silence of the scene's
    /// length, rendered on the worker, and the manifest lists no clips.
    Silent,
}

pub struct Request {
    pub art: motion_export::ArtContext,
    pub format: Format,
    pub ffmpeg: PathBuf,
    pub script: Script,
    pub scene_index: usize,
    pub sound: Sound,
    pub destination: PathBuf,
    /// User-level caption choice, layered over the screenplay in the shared render path.
    pub captions: motion_script::CaptionMode,
    pub cancel: CancellationToken,
}

pub enum Update {
    Progress(Progress),
    Finished(Result<Report, String>),
}

#[derive(Default)]
struct State {
    // Kept until completion is consumed, bounding both requests and results.
    active: Option<CancellationToken>,
    progress: Option<Progress>,
}

pub struct Worker {
    tx: Option<mpsc::SyncSender<Request>>,
    rx: mpsc::Receiver<Result<Report, String>>,
    state: Arc<Mutex<State>>,
}

impl Worker {
    pub fn new() -> Self {
        Self::with_executor(|request, progress| {
            request.cancel.check().map_err(|error| error.to_string())?;
            // The mixed samples are copied (or the silence rendered) on this
            // worker, never on the UI thread.
            let rendered = match &request.sound {
                Sound::Prepared { audio, manifest } => RenderedScene {
                    audio: (**audio).clone(),
                    manifest: (**manifest).clone(),
                },
                Sound::Silent => {
                    let scene = request
                        .script
                        .scenes
                        .get(request.scene_index)
                        .ok_or("Kohtausta ei löytynyt")?;
                    motion_voice::export::render_scene(&scene.id, scene.duration, &[])
                        .map_err(|error| error.to_string())?
                }
            };
            request.cancel.check().map_err(|error| error.to_string())?;
            match request.format {
                Format::Svg => motion_export::export_scene_with_art_captions(
                    &request.script,
                    request.scene_index,
                    &rendered,
                    &request.art,
                    &request.destination,
                    &request.cancel,
                    progress,
                    request.captions,
                ),
                Format::Png => motion_export::export_png_scene_with_art_captions(
                    &request.script,
                    request.scene_index,
                    &rendered,
                    &request.art,
                    &request.destination,
                    &request.cancel,
                    progress,
                    request.captions,
                ),
                Format::StreamingMp4 => motion_export::export_mp4_scene_streaming(
                    &request.script,
                    request.scene_index,
                    &rendered,
                    Some(&request.art),
                    &request.destination,
                    &request.ffmpeg,
                    &motion_export::StreamingProfile::full_hd_24(),
                    &request.cancel,
                    progress,
                    request.captions,
                )
                .map(|r| Report {
                    frame_count: r.frame_count,
                    output_directory: r.output_directory,
                }),
                Format::Mp4 => motion_export::export_mp4_scene_with_art_captions(
                    &request.script,
                    request.scene_index,
                    &rendered,
                    &request.art,
                    &request.destination,
                    &request.ffmpeg,
                    &request.cancel,
                    progress,
                    request.captions,
                ),
            }
            .map_err(|error| match error {
                motion_export::Error::Cancelled => "Kohtauksen vienti peruttiin".to_string(),
                other => other.to_string(),
            })
        })
    }

    fn with_executor(
        execute: impl Fn(Request, &mut dyn FnMut(Progress)) -> Result<Report, String> + Send + 'static,
    ) -> Self {
        let (tx, requests) = mpsc::sync_channel::<Request>(1);
        let (finished, rx) = mpsc::sync_channel(1);
        let state = Arc::new(Mutex::new(State::default()));
        let worker_state = Arc::clone(&state);
        std::thread::spawn(move || {
            while let Ok(request) = requests.recv() {
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    request.cancel.check().map_err(|error| error.to_string())?;
                    execute(request, &mut |progress| {
                        if let Ok(mut state) = worker_state.lock() {
                            state.progress = Some(progress);
                        }
                    })
                }))
                .unwrap_or_else(|_| {
                    Err("Vientityöntekijä kaatui; tarkista syötteet ja yritä uudelleen".into())
                });
                // Only one accepted job can be outstanding. Never block shutdown
                // on a UI that has stopped polling, even if that invariant changes.
                if finished.try_send(result).is_err() {
                    break;
                }
            }
        });
        Self {
            tx: Some(tx),
            rx,
            state,
        }
    }

    pub fn submit(&self, request: Request) -> Result<(), String> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| "Viennin tila ei ole saatavilla")?;
        if state.active.is_some() {
            return Err("Vienti on jo kesken; odota sen tulosta".into());
        }
        state.active = Some(request.cancel.clone());
        state.progress = None;
        let result = self
            .tx
            .as_ref()
            .ok_or_else(|| "Vientityöntekijä pysähtyi".to_string())?
            .try_send(request)
            .map_err(|error| format!("Vientijono: {error}"));
        if result.is_err() {
            state.active = None;
        }
        result
    }

    pub fn poll(&self) -> Option<Update> {
        match self.rx.try_recv() {
            Ok(result) => {
                if let Ok(mut state) = self.state.lock() {
                    state.active = None;
                    state.progress = None;
                }
                Some(Update::Finished(result))
            }
            Err(mpsc::TryRecvError::Empty) => self
                .state
                .lock()
                .ok()?
                .progress
                .take()
                .map(Update::Progress),
            Err(mpsc::TryRecvError::Disconnected) => {
                let mut state = self.state.lock().ok()?;
                state.progress = None;
                state.active.take().map(|_| {
                    Update::Finished(Err(
                        "Vientityöntekijä pysähtyi odottamatta; avaa sovellus uudelleen".into(),
                    ))
                })
            }
        }
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        if let Ok(state) = self.state.lock() {
            if let Some(cancel) = &state.active {
                cancel.cancel();
            }
        }
        // Closing the queue wakes an idle worker. Active exports check cancellation
        // cooperatively; do not join filesystem work on the UI thread.
        self.tx.take();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn request() -> Request {
        let rendered = motion_voice::export::render_scene("test", 0.1, &[]).unwrap();
        Request {
            art: Default::default(),
            format: Format::Svg,
            ffmpeg: PathBuf::new(),
            script: Script {
                rig_clips: Default::default(),
                pronunciations: Default::default(),
                rules: Default::default(),
                project: Default::default(),
                characters: Default::default(),
                animation_clips: Default::default(),
                scenes: vec![],
            },
            scene_index: 0,
            sound: Sound::Prepared {
                audio: Arc::new(rendered.audio),
                manifest: Arc::new(rendered.manifest),
            },
            destination: PathBuf::from("unused-worker-test-output"),
            captions: Default::default(),
            cancel: CancellationToken::new(),
        }
    }

    fn finished(worker: &Worker) -> Result<Report, String> {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if let Some(Update::Finished(result)) = worker.poll() {
                return result;
            }
            assert!(Instant::now() < deadline, "worker did not finish");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn worker_receives_and_applies_the_same_caption_mode_as_preview() {
        // The executor sees exactly the mode the request carried.
        let (seen_tx, seen) = mpsc::channel();
        let worker = Worker::with_executor(move |request, _| {
            seen_tx.send(request.captions).unwrap();
            Err("stop".into())
        });
        let mut hidden = request();
        hidden.captions = motion_script::CaptionMode::Hide;
        worker.submit(hidden).unwrap();
        assert_eq!(
            seen.recv_timeout(Duration::from_secs(5)).unwrap(),
            motion_script::CaptionMode::Hide
        );
        let _ = finished(&worker);

        // The real worker: Show changes exported pixels over a screenplay that
        // disables captions; Hide and Follow equal each other; source untouched.
        let source = "project: {fps: 10, width: 320, height: 180, captions: {enabled: false, font_size: 24}}\ncharacters: {EMMA: {asset: characters/emma}}\nscenes: [{id: test, duration: 0.1, events: [{type: speak, at: 0, actor: EMMA, text: Hello, audio: a.wav}]}]\n".replace("\\n", "\n");
        let script = motion_script::parse(&source).unwrap();
        let before = serde_json::to_string(&script).unwrap();
        let mut frames = Vec::new();
        for mode in [
            motion_script::CaptionMode::Follow,
            motion_script::CaptionMode::Show,
            motion_script::CaptionMode::Hide,
        ] {
            let worker = Worker::new();
            let mut request = request();
            request.format = Format::Png;
            request.script = script.clone();
            request.captions = mode;
            request.destination = std::env::temp_dir().join(format!(
                "kilsat-worker-captions-{mode:?}-{}",
                std::process::id()
            ));
            let _ = std::fs::remove_dir_all(&request.destination);
            let destination = request.destination.clone();
            worker.submit(request).unwrap();
            finished(&worker).unwrap();
            frames.push(std::fs::read(destination.join("frame_000000.png")).unwrap());
            std::fs::remove_dir_all(destination).unwrap();
        }
        assert_ne!(frames[0], frames[1], "Show must change pixels");
        assert_eq!(
            frames[0], frames[2],
            "Follow of a disabled style equals Hide"
        );
        assert_eq!(serde_json::to_string(&script).unwrap(), before);
    }

    #[test]
    fn silent_export_writes_motion_frames_and_true_silence_on_the_worker() {
        let source = "project: {fps: 10, width: 96, height: 64}\ncharacters: {EMMA: {asset: characters/emma}}\nscenes: [{id: walk, duration: 0.5, events: [{type: move, at: 0, actor: EMMA, x: 80, y: 50, duration: 0.5}, {type: speak, at: 0.1, actor: EMMA, text: Hei, audio: a.wav}]}]\n";
        let script = motion_script::parse(source).unwrap();
        let destination = std::env::temp_dir().join(format!(
            "kilsat-worker-silent-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let export = |destination: &std::path::Path| {
            let worker = Worker::new();
            let mut request = request();
            request.format = Format::Png;
            request.script = script.clone();
            request.sound = Sound::Silent;
            request.destination = destination.to_path_buf();
            worker.submit(request).unwrap();
            finished(&worker).unwrap()
        };
        let report = export(&destination);
        assert_eq!(report.frame_count, 5);
        let first = std::fs::read(destination.join("frame_000000.png")).unwrap();
        let last = std::fs::read(destination.join("frame_000004.png")).unwrap();
        assert_ne!(first, last, "the character moves");
        // Determinism: a second export gives the same pixels.
        let again = destination.with_extension("again");
        export(&again);
        assert_eq!(
            first,
            std::fs::read(again.join("frame_000000.png")).unwrap()
        );
        // The sound files say exactly what happened: no dialogue, only silence.
        let manifest: motion_voice::export::SceneManifest =
            serde_json::from_slice(&std::fs::read(destination.join("scene.json")).unwrap())
                .unwrap();
        assert!(manifest.dialogue.is_empty());
        assert_eq!(manifest.total_frames, 12_000);
        let wav = hound::WavReader::open(destination.join("scene.wav")).unwrap();
        assert!(wav.into_samples::<i16>().all(|s| s.unwrap() == 0));
        std::fs::remove_dir_all(destination).unwrap();
        std::fs::remove_dir_all(again).unwrap();
    }

    #[test]
    fn png_dispatch_writes_real_image_on_worker() {
        let worker = Worker::new();
        let mut request = request();
        request.format = Format::Png;
        request.script = motion_script::parse("project: {fps: 10, width: 64, height: 64}\ncharacters: {}\nscenes: [{id: test, duration: 0.1, events: []}]\n").unwrap();
        request.destination = std::env::temp_dir().join(format!(
            "kilsat-worker-png-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let destination = request.destination.clone();
        worker.submit(request).unwrap();
        let report = finished(&worker).unwrap();
        assert_eq!(report.frame_count, 1);
        let frame = destination.join("frame_000000.png");
        let bytes = std::fs::read(frame).unwrap();
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
        std::fs::remove_dir_all(destination).unwrap();
    }

    #[test]
    fn progress_does_not_require_polling_and_completion_bounds_requests() {
        let (ready, observed) = mpsc::channel();
        let worker = Worker::with_executor(move |request, progress| {
            for completed_frames in 1..=10_000 {
                progress(Progress {
                    completed_frames,
                    total_frames: 10_000,
                    encoded_frames: 0,
                });
            }
            ready.send(()).unwrap();
            Ok(Report {
                frame_count: 10_000,
                output_directory: request.destination,
            })
        });
        worker.submit(request()).unwrap();
        observed.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(worker.submit(request()).is_err());
        assert_eq!(finished(&worker).unwrap().frame_count, 10_000);
        worker.submit(request()).unwrap();
        assert_eq!(finished(&worker).unwrap().frame_count, 10_000);
    }

    #[test]
    fn cancellation_before_execution_is_recoverable() {
        let worker = Worker::with_executor(|request, _| {
            Ok(Report {
                frame_count: 1,
                output_directory: request.destination,
            })
        });
        let cancelled = request();
        cancelled.cancel.cancel();
        worker.submit(cancelled).unwrap();
        assert!(finished(&worker).err().unwrap().contains("cancelled"));
        worker.submit(request()).unwrap();
        assert_eq!(finished(&worker).unwrap().frame_count, 1);
    }

    #[test]
    fn drop_cancels_active_job_without_waiting_for_completion_poll() {
        let (started, running) = mpsc::channel();
        let (stopped, cancelled) = mpsc::channel();
        let worker = Worker::with_executor(move |request, _| {
            started.send(()).unwrap();
            while !request.cancel.is_cancelled() {
                std::thread::sleep(Duration::from_millis(1));
            }
            stopped.send(()).unwrap();
            Err("cancelled".into())
        });
        worker.submit(request()).unwrap();
        running.recv_timeout(Duration::from_secs(5)).unwrap();
        drop(worker);
        cancelled.recv_timeout(Duration::from_secs(5)).unwrap();
    }

    #[test]
    fn executor_panic_reports_failure_and_allows_retry() {
        let attempts = std::sync::atomic::AtomicUsize::new(0);
        let worker = Worker::with_executor(move |request, _| {
            if attempts.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0 {
                panic!("simulated renderer failure");
            }
            Ok(Report {
                frame_count: 2,
                output_directory: request.destination,
            })
        });
        worker.submit(request()).unwrap();
        assert!(finished(&worker).err().unwrap().contains("kaatui"));
        worker.submit(request()).unwrap();
        assert_eq!(finished(&worker).unwrap().frame_count, 2);
    }
}

/// Episodes exactly as the line editor builds them ("Tee jakso" with estimated
/// durations), taken through the real exporter.
#[cfg(test)]
mod episode_tests {
    use motion_export::{ArtContext, Error};
    use motion_script::{dialogue, story};
    use motion_tts::CancellationToken;
    use std::path::{Path, PathBuf};

    pub(crate) fn episode(
        speakers: &[&str],
        scenes: usize,
        lines: usize,
        text: &str,
    ) -> crate::story_import::Built {
        let (characters, sets, _) = crate::story_import::choices(None, None);
        let mut rows = Vec::new();
        for scene in 0..scenes {
            rows.push(dialogue::Row::Scene {
                set: sets[scene % sets.len()].clone(),
            });
            rows.extend((0..lines).map(|line| dialogue::Row::Line {
                speaker: speakers[line % speakers.len()].into(),
                text: text.into(),
                emotion: None,
            }));
        }
        let planned = dialogue::plan(&rows, "Jakso", "fi", &sets[0], &characters, &sets).unwrap();
        let text = dialogue::story_text(&planned.story).unwrap();
        assert!(text.len() <= story::MAX_STORY_BYTES);
        crate::story_import::build(&text, None).unwrap()
    }

    fn temp(name: &str) -> PathBuf {
        let path =
            std::env::temp_dir().join(format!("koeta-episode-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        path
    }

    /// Runs every preflight and renders the first frames, then cancels: the
    /// export was accepted if it ends as cancelled rather than invalid.
    fn accepted(built: &crate::story_import::Built, scene: usize, png: bool, output: &Path) {
        let script = &built.compilation.script;
        let rendered = motion_voice::export::render_scene(
            &script.scenes[scene].id,
            script.scenes[scene].duration,
            &[],
        )
        .unwrap();
        let art = ArtContext {
            document: built.document.art.clone(),
            ..Default::default()
        };
        let cancel = CancellationToken::new();
        let export = if png {
            motion_export::export_png_scene_with_art_captions
        } else {
            motion_export::export_scene_with_art_captions
        };
        let result = export(
            script,
            scene,
            &rendered,
            &art,
            output,
            &cancel,
            |progress: motion_export::Progress| {
                if progress.completed_frames > 0 {
                    cancel.cancel();
                }
            },
            Default::default(),
        );
        assert!(
            matches!(result, Err(Error::Cancelled)),
            "scene {} of {:.1} s: {result:?}",
            scene,
            script.scenes[scene].duration
        );
        assert!(!output.exists());
    }

    const LINE: &str = "Kuka söi viimeisen palan mustikkapiirakkaa?";

    #[test]
    fn a_ten_line_episode_passes_export_preflight() {
        let built = episode(&["VEIKKO", "SISU"], 1, 10, LINE);
        assert!(built.compilation.duration > 20.0);
        for png in [false, true] {
            accepted(&built, 0, png, &temp("ten"));
        }
    }

    #[test]
    fn the_longest_scene_the_line_editor_allows_passes_export_preflight() {
        // 48 lines of six speakers, just under the 180 s scene limit.
        let built = episode(
            &["VEIKKO", "SISU", "PASMA", "VEIKKO", "SISU", "PASMA"],
            1,
            48,
            LINE,
        );
        assert!(built.compilation.duration > 120.0);
        for png in [false, true] {
            accepted(&built, 0, png, &temp("max"));
        }
    }

    #[test]
    fn a_long_episode_passes_whole_project_export_preflight() {
        // Twelve scenes (the most a story has), about five minutes in all.
        let built = episode(&["VEIKKO", "SISU"], 12, 8, LINE);
        let script = &built.compilation.script;
        assert!(built.compilation.duration > 250.0);
        let rendered: Vec<_> = script
            .scenes
            .iter()
            .map(|scene| {
                motion_voice::export::render_scene(&scene.id, scene.duration, &[]).unwrap()
            })
            .collect();
        let art = ArtContext {
            document: built.document.art.clone(),
            ..Default::default()
        };
        for svg in [false, true] {
            let output = temp("project");
            let cancel = CancellationToken::new();
            let export = if svg {
                motion_export::export_svg_sequence
            } else {
                motion_export::export_png_sequence
            };
            let result = export(
                script,
                &rendered,
                Some(&art),
                &output,
                &cancel,
                |progress: motion_export::Progress| {
                    if progress.completed_frames > 0 {
                        cancel.cancel();
                    }
                },
            );
            assert!(matches!(result, Err(Error::Cancelled)), "{result:?}");
            assert!(!output.exists());
        }
    }

    #[test]
    #[ignore = "measurement: run with --release and KOETA_EPISODE=lines,scenes,format"]
    fn measure_episode_export() {
        let spec = std::env::var("KOETA_EPISODE").unwrap_or_else(|_| "10,1,png".into());
        let mut parts = spec.split(',');
        let lines = parts.next().unwrap().parse().unwrap();
        let scenes: usize = parts.next().unwrap().parse().unwrap();
        let format = parts.next().unwrap();
        let built = episode(&["VEIKKO", "SISU"], scenes, lines, LINE);
        let script = &built.compilation.script;
        let art = ArtContext {
            document: built.document.art.clone(),
            ..Default::default()
        };
        let output = temp("measure");
        let cancel = CancellationToken::new();
        let rendered: Vec<_> = script
            .scenes
            .iter()
            .map(|scene| {
                motion_voice::export::render_scene(&scene.id, scene.duration, &[]).unwrap()
            })
            .collect();
        let started = std::time::Instant::now();
        let report = match format {
            "svg" => motion_export::export_scene_with_art_captions(
                script,
                0,
                &rendered[0],
                &art,
                &output,
                &cancel,
                |_| {},
                Default::default(),
            ),
            "png" => motion_export::export_png_scene_with_art_captions(
                script,
                0,
                &rendered[0],
                &art,
                &output,
                &cancel,
                |_| {},
                Default::default(),
            ),
            "mp4" => motion_export::export_mp4_scene_with_art_captions(
                script,
                0,
                &rendered[0],
                &art,
                &output,
                Path::new("/opt/homebrew/bin/ffmpeg"),
                &cancel,
                |_| {},
                Default::default(),
            ),
            "streaming" => motion_export::export_mp4_scene_streaming(
                script,
                0,
                &rendered[0],
                Some(&art),
                &output,
                Path::new("/opt/homebrew/bin/ffmpeg"),
                &motion_export::StreamingProfile::full_hd_24(),
                &cancel,
                |_| {},
                Default::default(),
            )
            .map(|r| motion_export::Report {
                frame_count: r.frame_count,
                output_directory: r.output_directory,
            }),
            "project-png" => motion_export::export_png_sequence(
                script,
                &rendered,
                Some(&art),
                &output,
                &cancel,
                |_| {},
            ),
            "project-mp4" => motion_export::export_mp4_sequence(
                script,
                &rendered,
                Some(&art),
                &output,
                Path::new("/opt/homebrew/bin/ffmpeg"),
                &cancel,
                |_| {},
            ),
            other => panic!("unknown format {other}"),
        };
        let elapsed = started.elapsed().as_secs_f64();
        let report = report.unwrap_or_else(|e| panic!("{spec}: {e}"));
        let bytes: u64 = std::fs::read_dir(&output)
            .unwrap()
            .map(|entry| entry.unwrap().metadata().unwrap().len())
            .sum();
        println!(
            "{spec}: {:.1} s of video, {} frames, {elapsed:.1} s, {:.1} MiB on disk",
            built.compilation.duration,
            report.frame_count,
            bytes as f64 / 1048576.0
        );
        // Set KOETA_KEEP to a new path to inspect the export with ffprobe.
        match std::env::var_os("KOETA_KEEP") {
            Some(keep) => std::fs::rename(output, keep).unwrap(),
            None => std::fs::remove_dir_all(output).unwrap(),
        }
    }
}
