//! Vienti view: dialogue, effects and music as separate WAVs
//! (`motion_voice::stems`). The folder panel and the preparation run off the UI
//! thread, and every export goes to a new folder, so nothing is overwritten.
use super::{projects, scene_worker, Studio};
use eframe::egui;
use motion_script::Script;
use motion_tts::{CancellationToken, KokoroConfig};
use motion_voice::stems::{mix_sequence_stems, render_scene_stems, SceneStems, Stems};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicUsize, Ordering},
        mpsc, Arc,
    },
    time::Duration,
};

/// Same limits as the sequence preparation: ten minutes out, twenty of source.
const MAX_SECONDS: f64 = 600.0;

/// A snapshot of what to export, taken when the button is pressed.
struct Job {
    script: Script,
    /// One scene, or `None` for the whole sequence.
    scene: Option<usize>,
    root: PathBuf,
    config: KokoroConfig,
    piper_config: Option<PathBuf>,
    policy: motion_project::ModelPolicy,
    cancel: CancellationToken,
}

struct Running {
    receiver: mpsc::Receiver<Result<PathBuf, String>>,
    completed: Arc<AtomicUsize>,
    scenes: usize,
}

#[derive(Default)]
pub(crate) struct State {
    picking: Option<(mpsc::Receiver<Option<PathBuf>>, Job)>,
    running: Option<Running>,
    cancel: Option<CancellationToken>,
    folder: Option<PathBuf>,
    error: Option<String>,
}

impl Drop for State {
    fn drop(&mut self) {
        if let Some(cancel) = &self.cancel {
            cancel.cancel();
        }
    }
}

fn scene_stems(job: &Job, index: usize) -> Result<SceneStems, String> {
    let localize = |e: motion_tts::SpeechError| crate::fi_errors::localize(&e.to_string());
    let provider = scene_worker::speech_provider(
        job.policy,
        &job.script,
        Some(index),
        &job.root,
        &job.config,
        job.piper_config.as_ref(),
    )?;
    // Mouth alignments never change the sound, so none are needed here.
    let prepared = motion_voice::scene_audio::prepare_scene_with_cancellation(
        &job.script,
        index,
        &job.root,
        provider.as_ref(),
        &BTreeMap::new(),
        &job.cancel,
        |_| {},
    )
    .map_err(localize)?;
    let scene = &job.script.scenes[index];
    render_scene_stems(
        &scene.id,
        scene.duration,
        &prepared.clips,
        &prepared.cues,
        &scene.composition.audio_mix,
    )
    .map_err(localize)
}

fn sequence_stems(job: &Job, completed: &AtomicUsize) -> Result<Stems, String> {
    let localize = |e: String| crate::fi_errors::localize(&e);
    let timeline = motion_scene::SequenceTimeline::compile(&job.script)
        .map_err(|e| localize(e.to_string()))?;
    let source: f64 = job.script.scenes.iter().map(|s| s.duration).sum();
    if timeline.total_samples() as f64 > MAX_SECONDS * 24_000.0 || source > 2.0 * MAX_SECONDS {
        return Err(
            "Projekti ylittää kymmenen minuutin tulos- tai kahdenkymmenen minuutin lähderajan"
                .into(),
        );
    }
    let budget = motion_jobs::process_budget();
    let mut reservations = Vec::new();
    let mut scenes = Vec::with_capacity(job.script.scenes.len());
    for index in 0..job.script.scenes.len() {
        job.cancel.check().map_err(|e| localize(e.to_string()))?;
        let scene = scene_stems(job, index)?;
        // The full mix and up to three stems are held until the join.
        reservations.push(
            budget
                .reserve_pcm(
                    "scene audio stems",
                    scene.mix.audio.frames() as u64 * 4,
                    scene.mix.audio.channels,
                )
                .map_err(|e| localize(e.to_string()))?,
        );
        scenes.push(scene);
        completed.store(index + 1, Ordering::Relaxed);
    }
    mix_sequence_stems(&timeline, &scenes, &job.cancel).map_err(|e| localize(e.to_string()))
}

/// Writes the stems into a new folder inside `parent`.
fn export(job: &Job, parent: &Path, completed: &AtomicUsize) -> Result<PathBuf, String> {
    let stems = match job.scene {
        Some(index) => scene_stems(job, index)?.stems,
        None => sequence_stems(job, completed)?,
    };
    job.cancel
        .check()
        .map_err(|e| crate::fi_errors::localize(&e.to_string()))?;
    let title = projects::safe_name(&job.script.project.title);
    let part = match job.scene {
        Some(index) => format!("kohtaus {}", index + 1),
        None => "koko jakso".into(),
    };
    let folder = projects::unused_path(parent, &format!("{title} ääniraidat {part}"))?;
    stems
        .write_wavs(&folder)
        .map_err(|e| crate::fi_errors::localize(&e.to_string()))?;
    Ok(folder)
}

impl Studio {
    /// The buttons, progress and outcome under the video export.
    pub(crate) fn stem_export_ui(&mut self, ui: &mut egui::Ui) {
        ui.strong("Ääniraidat (WAV)");
        ui.weak("Repliikit, tehosteet ja musiikki erillisinä tiedostoina uuteen kansioon valitsemaasi paikkaan. Mitään ei korvata.");
        let working = self.stems.picking.is_some() || self.stems.running.is_some();
        let enabled = !working
            && self.script.is_some()
            && !self.busy
            && !self.diagnostics_busy
            && !self.export_busy;
        let mut start = None;
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(enabled, egui::Button::new("Vie kohtauksen ääniraidat…"))
                .on_hover_text("Valitun kohtauksen ääniraidat")
                .clicked()
            {
                start = Some(Some(self.scene_index));
            }
            if ui
                .add_enabled(enabled, egui::Button::new("Vie koko jakson ääniraidat…"))
                .on_hover_text("Kaikki kohtaukset samassa aikajärjestyksessä kuin kohtauskooste")
                .clicked()
            {
                start = Some(None);
            }
        });
        if let Some(scene) = start {
            self.choose_stem_folder(scene);
        }
        if working {
            ui.horizontal_wrapped(|ui| {
                ui.spinner();
                if let Some(running) = &self.stems.running {
                    if running.scenes > 1 {
                        ui.label(format!(
                            "Ääniraidat: {} / {} kohtausta",
                            running.completed.load(Ordering::Relaxed),
                            running.scenes
                        ));
                    } else {
                        ui.label("Viedään ääniraitoja…");
                    }
                    if ui.button("Peruuta ääniraitojen vienti").clicked() {
                        if let Some(cancel) = &self.stems.cancel {
                            cancel.cancel();
                        }
                    }
                }
            });
        }
        if let Some(error) = &self.stems.error {
            ui.colored_label(ui.visuals().error_fg_color, error);
        }
        if let Some(folder) = self.stems.folder.clone().filter(|p| p.is_dir()) {
            if ui
                .button("Näytä ääniraidat Finderissa")
                .on_hover_text("Avaa viimeisimmän ääniraitaviennin kansio")
                .clicked()
            {
                if let Err(error) = projects::reveal(&folder) {
                    self.set_error(error);
                }
            }
        }
    }

    /// Opens the folder panel on its own thread. The app stays locked for
    /// other long jobs until the export ends or the panel is cancelled.
    fn choose_stem_folder(&mut self, scene: Option<usize>) {
        let Some(script) = self.script.clone() else {
            return;
        };
        self.stems.error = None;
        let Some(picker) = self.folder_picker else {
            self.stem_failure("kansionvalitsin ei ole käytössä");
            return;
        };
        let cancel = CancellationToken::new();
        let job = Job {
            script,
            scene,
            root: self.project_root.clone().into(),
            config: self.kokoro_config(),
            piper_config: self.piper_profile(),
            policy: self.model_policy,
            cancel: cancel.clone(),
        };
        let start = self.export_path.clone();
        let (sender, receiver) = mpsc::channel();
        if let Err(error) = std::thread::Builder::new()
            .name("stem-folder-picker".into())
            .spawn(move || {
                let _ = sender.send(picker(&start));
            })
        {
            self.stem_failure(&format!("kansionvalitsinta ei voitu avata: {error}"));
            return;
        }
        self.stems.cancel = Some(cancel);
        self.stems.picking = Some((receiver, job));
        self.busy = true;
    }

    fn stem_failure(&mut self, reason: &str) {
        let message = format!("Ääniraitojen vienti epäonnistui: {reason}");
        self.stems.error = Some(message.clone());
        self.set_error(message);
    }

    /// Starts the export once a folder is chosen and takes its result.
    pub(crate) fn poll_stems(&mut self, ctx: &egui::Context) {
        if let Some((receiver, _)) = &self.stems.picking {
            match receiver.try_recv() {
                Err(mpsc::TryRecvError::Empty) => {}
                choice => {
                    let Some((_, job)) = self.stems.picking.take() else {
                        return;
                    };
                    match choice.ok().flatten() {
                        Some(parent) => self.start_stem_export(job, parent),
                        None => self.busy = false,
                    }
                }
            }
        }
        if let Some(running) = &self.stems.running {
            match running.receiver.try_recv() {
                Err(mpsc::TryRecvError::Empty) => {}
                result => {
                    self.stems.running = None;
                    self.busy = false;
                    let cancelled = self
                        .stems
                        .cancel
                        .take()
                        .is_some_and(|token| token.is_cancelled());
                    match result {
                        Ok(Ok(folder)) => {
                            self.status = format!(
                                "Ääniraidat vietiin kansioon {}",
                                if self.automatic_paths() {
                                    projects::file_name(&folder)
                                } else {
                                    folder.display().to_string()
                                }
                            );
                            self.stems.folder = Some(folder);
                        }
                        _ if cancelled => self.status = "Ääniraitojen vienti peruttiin.".into(),
                        Ok(Err(error)) => self.stem_failure(&error),
                        Err(_) => self.stem_failure("taustatyö kaatui; yritä uudelleen"),
                    }
                }
            }
        }
        if self.stems.picking.is_some() || self.stems.running.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }

    fn start_stem_export(&mut self, job: Job, parent: PathBuf) {
        let (sender, receiver) = mpsc::channel();
        let completed = Arc::new(AtomicUsize::new(0));
        let scenes = match job.scene {
            Some(_) => 1,
            None => job.script.scenes.len(),
        };
        let progress = Arc::clone(&completed);
        match std::thread::Builder::new()
            .name("stem-export".into())
            .spawn(move || {
                let _ = sender.send(export(&job, &parent, &progress));
            }) {
            Ok(_) => {
                self.stems.running = Some(Running {
                    receiver,
                    completed,
                    scenes,
                });
            }
            Err(error) => {
                self.busy = false;
                self.stem_failure(&format!("taustatyötä ei voitu käynnistää: {error}"));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    const WITH_CUES: &str = "project: {title: Stemit}\ncharacters: {}\nscenes:\n  - {id: a, duration: 0.5, events: [], composition: {audio_cues: [{id: door, asset: door.wav, at: 0.1}, {id: theme, asset: door.wav, at: 0, track: music}]}}\n  - {id: b, duration: 0.25, events: []}\n";

    struct Folder(PathBuf);
    impl Folder {
        fn new(name: &str) -> Self {
            let path =
                std::env::temp_dir().join(format!("kilsat-stems-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).unwrap();
            motion_audio::write_wav(
                path.join("door.wav"),
                &motion_audio::AudioBuffer {
                    sample_rate: 24_000,
                    channels: 1,
                    samples: vec![0.5; 1200],
                },
            )
            .unwrap();
            Self(path)
        }
    }
    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn studio(folder: &Folder, source: &str) -> Studio {
        let mut studio = Studio::default();
        studio.script = Some(motion_script::parse(source).unwrap());
        studio.project_root = folder.0.to_string_lossy().into_owned();
        studio
    }

    fn frames(path: &Path) -> u32 {
        hound::WavReader::open(path).unwrap().duration()
    }

    fn finish(studio: &mut Studio) {
        let ctx = egui::Context::default();
        let deadline = Instant::now() + Duration::from_secs(10);
        while studio.stems.picking.is_some() || studio.stems.running.is_some() {
            studio.poll_stems(&ctx);
            assert!(Instant::now() < deadline, "stem export timed out");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    fn job(folder: &Folder, studio: &Studio, scene: Option<usize>) -> Job {
        Job {
            script: studio.script.clone().unwrap(),
            scene,
            root: folder.0.clone(),
            config: studio.kokoro_config(),
            piper_config: None,
            policy: Default::default(),
            cancel: CancellationToken::new(),
        }
    }

    #[test]
    fn scene_and_sequence_go_to_new_folders_without_overwriting() {
        let folder = Folder::new("write");
        let studio = studio(&folder, WITH_CUES);
        let done = AtomicUsize::new(0);

        let scene = export(&job(&folder, &studio, Some(0)), &folder.0, &done).unwrap();
        assert_eq!(projects::file_name(&scene), "Stemit ääniraidat kohtaus 1");
        for name in ["dialogue.wav", "effects.wav", "music.wav"] {
            assert_eq!(frames(&scene.join(name)), 12_000, "{name}");
        }
        std::fs::write(scene.join("effects.wav"), b"kept").unwrap();
        let again = export(&job(&folder, &studio, Some(0)), &folder.0, &done).unwrap();
        assert_ne!(again, scene);
        assert_eq!(std::fs::read(scene.join("effects.wav")).unwrap(), b"kept");

        let sequence = export(&job(&folder, &studio, None), &folder.0, &done).unwrap();
        assert_eq!(
            projects::file_name(&sequence),
            "Stemit ääniraidat koko jakso"
        );
        assert_eq!(frames(&sequence.join("music.wav")), 18_000);
        assert_eq!(done.load(Ordering::Relaxed), 2);
    }

    #[test]
    fn a_cancelled_export_creates_no_folder() {
        let folder = Folder::new("cancel");
        let studio = studio(&folder, WITH_CUES);
        let job = job(&folder, &studio, None);
        job.cancel.cancel();
        assert!(export(&job, &folder.0, &AtomicUsize::new(0)).is_err());
        assert_eq!(std::fs::read_dir(&folder.0).unwrap().count(), 1);
    }

    fn picked() -> PathBuf {
        std::env::temp_dir().join(format!("kilsat-stems-ui-{}", std::process::id()))
    }

    #[test]
    fn the_studio_exports_to_the_chosen_folder_and_recovers_from_errors() {
        let folder = Folder::new("ui");
        assert_eq!(folder.0, picked());
        let mut studio = studio(&folder, WITH_CUES);
        studio.folder_picker = Some(|_| Some(picked()));
        studio.choose_stem_folder(None);
        assert!(studio.busy, "other long jobs wait");
        finish(&mut studio);
        assert!(!studio.busy);
        assert!(studio.stems.error.is_none(), "{:?}", studio.stems.error);
        let written = studio.stems.folder.clone().unwrap();
        assert!(written.join("dialogue.wav").is_file());

        // A cancelled panel writes nothing and unlocks the app.
        studio.folder_picker = Some(|_| None);
        studio.choose_stem_folder(Some(0));
        finish(&mut studio);
        assert!(!studio.busy);
        assert!(studio.stems.error.is_none());

        // A missing source file is reported in Finnish and can be retried.
        std::fs::remove_file(folder.0.join("door.wav")).unwrap();
        studio.folder_picker = Some(|_| Some(picked()));
        studio.choose_stem_folder(Some(0));
        finish(&mut studio);
        assert!(!studio.busy);
        let error = studio.stems.error.clone().unwrap();
        assert!(
            error.starts_with("Ääniraitojen vienti epäonnistui: "),
            "{error}"
        );
        assert!(!folder.0.join("Stemit ääniraidat kohtaus 1").exists());
    }

    #[test]
    fn the_export_stage_offers_both_buttons() {
        let ctx = egui::Context::default();
        let mut studio = Studio::default();
        let output = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| studio.stem_export_ui(ui));
        });
        let text: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Text(t) => Some(t.galley.text().to_owned()),
                _ => None,
            })
            .collect();
        for button in ["Vie kohtauksen ääniraidat…", "Vie koko jakson ääniraidat…"] {
            assert!(text.iter().any(|t| t == button), "{button}: {text:?}");
        }
    }
}
