//! SRT and WebVTT sidecar files from the Export view.
//!
//! The folder panel, the cue plan and the write all run on one worker thread.
//! The file name is chosen by the app and an existing file is never replaced.
use super::{file_dialog, projects, sequence_worker, Studio};
use eframe::egui;
use motion_export::{SubtitleFormat, Subtitles};
use motion_script::Script;
use motion_voice::export::SceneManifest;
#[path = "subtitle_editor.rs"]
mod editor;

use std::{
    path::{Path, PathBuf},
    sync::{mpsc, Arc},
};

/// What to write, detached from the UI state.
enum Source {
    Scene {
        script: Box<Script>,
        index: usize,
        manifest: Option<Arc<SceneManifest>>,
    },
    Sequence(Arc<sequence_worker::Prepared>),
}

/// The written file, its cue count and how many cue ends are estimates.
type Written = (PathBuf, usize, usize);
/// `None` when the folder panel was cancelled.
type Outcome = Option<Result<Written, String>>;

#[derive(Default)]
pub(crate) struct State {
    webvtt: bool,
    pending: Option<mpsc::Receiver<Outcome>>,
    /// The last result, shown under the buttons.
    note: String,
    /// Unsaved caption edits of the shown scene.
    draft: Option<editor::Draft>,
}

fn extension(format: SubtitleFormat) -> &'static str {
    match format {
        SubtitleFormat::Srt => "srt",
        SubtitleFormat::WebVtt => "vtt",
    }
}

fn write_into(source: &Source, format: SubtitleFormat, folder: &Path) -> Result<Written, String> {
    let fail = |e: motion_export::Error| format!("Tekstityksiä ei voitu kirjoittaa: {e}");
    let (subtitles, title, part): (Subtitles, _, _) = match source {
        Source::Scene {
            script,
            index,
            manifest,
        } => (
            motion_export::scene_subtitles(script, *index, manifest.as_deref(), format)
                .map_err(fail)?,
            &script.project.title,
            format!("kohtaus {}", index + 1),
        ),
        Source::Sequence(prepared) => (
            motion_export::sequence_subtitles(&prepared.script, &prepared.rendered, format)
                .map_err(fail)?,
            &prepared.script.project.title,
            "koko projekti".to_owned(),
        ),
    };
    if subtitles.cue_count == 0 {
        return Err("Ei repliikkejä eikä äänikuvauksia, joten tekstitystiedostoa ei luotu.".into());
    }
    let stem = format!("{} - {part}", projects::safe_name(title));
    let path = projects::unused_file(folder, &stem, extension(format))?;
    // Creates the file exclusively, so a name taken meanwhile is an error.
    motion_export::write_subtitles(&subtitles, &path).map_err(fail)?;
    Ok((path, subtitles.cue_count, subtitles.estimated_count))
}

/// The Finnish result line; says so when cue ends are estimates.
fn result_text(path: &Path, cues: usize, estimated: usize) -> String {
    let mut text = format!(
        "Tekstitykset tallennettu tiedostoon {} ({cues} kpl).",
        projects::file_name(path)
    );
    if estimated > 0 {
        text.push_str(&format!(
            " Huom: {estimated} tekstityksen loppuaika on arvio tekstin pituudesta. Tarkan ajan saat valmistelemalla puheen ja antamalla äänivihjeelle keston."
        ));
    }
    text
}

impl Studio {
    pub(crate) fn subtitle_export_ui(&mut self, ui: &mut egui::Ui) {
        ui.separator();
        self.subtitle_editor_ui(ui);
        ui.strong("Tekstitystiedostot");
        ui.weak(
            "Valitse kansio, niin sovellus kirjoittaa sinne uuden tiedoston. Mitään ei korvata.",
        );
        let idle = self.subtitles.pending.is_none()
            && !self.busy
            && !self.diagnostics_busy
            && !self.export_busy;
        let prepared = self.sequence_panel.prepared().is_some();
        let mut whole_project = None;
        ui.add_enabled_ui(idle, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut self.subtitles.webvtt, false, "SRT")
                    .on_hover_text("Yleisin tekstitysmuoto videosoittimille");
                ui.selectable_value(&mut self.subtitles.webvtt, true, "WebVTT")
                    .on_hover_text("Verkkovideon tekstitysmuoto");
            });
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        self.script.is_some(),
                        egui::Button::new("Vie kohtauksen tekstitykset…"),
                    )
                    .on_hover_text("Valitun kohtauksen repliikit, ajat kohtauksen alusta")
                    .clicked()
                {
                    whole_project = Some(false);
                }
                if ui
                    .add_enabled(
                        prepared,
                        egui::Button::new("Vie koko projektin tekstitykset…"),
                    )
                    .on_hover_text("Kaikkien kohtausten repliikit koko videon aikajanalla")
                    .on_disabled_hover_text("Valmistele ensin koko projekti alempana.")
                    .clicked()
                {
                    whole_project = Some(true);
                }
            });
        });
        if !prepared {
            ui.weak("Koko projektin tekstitykset: valmistele ensin Koko projekti / kohtauskooste.");
        }
        if self.subtitles.pending.is_some() {
            ui.spinner();
        } else if !self.subtitles.note.is_empty() {
            ui.add(egui::Label::new(&self.subtitles.note).wrap());
        }
        if let Some(whole_project) = whole_project {
            self.start_subtitle_export(whole_project);
        }
    }

    fn start_subtitle_export(&mut self, whole_project: bool) {
        if self.subtitles.pending.is_some() {
            return;
        }
        let Some(picker) = self.folder_picker else {
            self.set_error("Kansionvalitsin ei ole käytössä, joten tekstityksiä ei voi viedä.");
            return;
        };
        let source = if whole_project {
            self.sequence_panel.prepared().map(Source::Sequence)
        } else {
            let manifest = self
                .scene_preview
                .as_ref()
                .filter(|_| self.prepared_for_export())
                .map(|preview| Arc::clone(&preview.manifest));
            self.script.clone().map(|script| Source::Scene {
                script: Box::new(script),
                index: self.scene_index,
                manifest,
            })
        };
        let Some(source) = source else {
            return;
        };
        let format = if self.subtitles.webvtt {
            SubtitleFormat::WebVtt
        } else {
            SubtitleFormat::Srt
        };
        // The panel opens in the folder that would hold this never-created name.
        let start = self
            .exports_dir()
            .map(|dir| dir.join("tekstitykset").to_string_lossy().into_owned())
            .unwrap_or_default();
        self.spawn_subtitle_export(picker, start, source, format);
    }

    fn spawn_subtitle_export(
        &mut self,
        picker: file_dialog::FolderPicker,
        start: String,
        source: Source,
        format: SubtitleFormat,
    ) {
        self.subtitles.note.clear();
        let (sender, receiver) = mpsc::channel();
        match std::thread::Builder::new()
            .name("subtitle-export".into())
            .spawn(move || {
                let outcome = picker(&start).map(|folder| write_into(&source, format, &folder));
                let _ = sender.send(outcome);
            }) {
            Ok(_) => self.subtitles.pending = Some(receiver),
            Err(error) => {
                self.set_error(format!("Tekstitysten vientiä ei voitu aloittaa: {error}"))
            }
        }
    }

    pub(crate) fn poll_subtitle_export(&mut self) {
        let Some(receiver) = &self.subtitles.pending else {
            return;
        };
        let outcome = match receiver.try_recv() {
            Ok(outcome) => outcome,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => {
                Some(Err("Tekstitysten vientityö kaatui.".into()))
            }
        };
        self.subtitles.pending = None;
        match outcome {
            Some(Ok((path, cues, estimated))) => {
                self.subtitles.note = result_text(&path, cues, estimated);
                self.status = self.subtitles.note.clone();
            }
            Some(Err(error)) => {
                self.subtitles.note = error.clone();
                self.set_error(error);
            }
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    const SCRIPT: &str = "project: {title: Testi, fps: 24, width: 320, height: 180}\ncharacters:\n  EMMA: {asset: characters/emma}\nscenes:\n  - id: intro\n    duration: 3.0\n    events:\n      - {type: speak, actor: EMMA, at: 0, text: Hei, audio: a.wav}\n";

    struct Folder(PathBuf);
    impl Folder {
        fn new(name: &str) -> Self {
            let path =
                std::env::temp_dir().join(format!("koeta-subs-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn pick_start(current: &str) -> Option<PathBuf> {
        Path::new(current).parent().map(Path::to_path_buf)
    }
    fn cancel(_: &str) -> Option<PathBuf> {
        None
    }

    fn scene(script: &str) -> Source {
        Source::Scene {
            script: Box::new(motion_script::parse(script).unwrap()),
            index: 0,
            manifest: None,
        }
    }

    fn finish(studio: &mut Studio) {
        let deadline = Instant::now() + Duration::from_secs(30);
        while studio.subtitles.pending.is_some() && Instant::now() < deadline {
            studio.poll_subtitle_export();
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(studio.subtitles.pending.is_none());
    }

    #[test]
    fn repeated_export_adds_a_numbered_file_and_reports_estimates() {
        let folder = Folder::new("repeat");
        let start = folder.0.join("tekstitykset").to_string_lossy().into_owned();
        let mut studio = Studio::default();
        for _ in 0..2 {
            studio.spawn_subtitle_export(
                pick_start,
                start.clone(),
                scene(SCRIPT),
                SubtitleFormat::Srt,
            );
            finish(&mut studio);
        }
        let first = std::fs::read_to_string(folder.0.join("Testi - kohtaus 1.srt")).unwrap();
        assert!(first.contains("EMMA: Hei"), "{first}");
        assert!(folder.0.join("Testi - kohtaus 1 2.srt").is_file());
        assert!(studio.status.contains("arvio"), "{}", studio.status);
    }

    #[test]
    fn a_cancelled_panel_changes_nothing() {
        let mut studio = Studio::default();
        let before = studio.status.clone();
        studio.spawn_subtitle_export(cancel, String::new(), scene(SCRIPT), SubtitleFormat::WebVtt);
        finish(&mut studio);
        assert!(studio.subtitles.note.is_empty());
        assert_eq!(studio.status, before);
    }

    #[test]
    fn a_scene_without_lines_creates_no_file() {
        let folder = Folder::new("empty");
        let mut script = motion_script::parse(SCRIPT).unwrap();
        script.scenes[0].events.clear();
        let source = Source::Scene {
            script: Box::new(script),
            index: 0,
            manifest: None,
        };
        let error = write_into(&source, SubtitleFormat::Srt, &folder.0).unwrap_err();
        assert!(error.contains("Ei repliikkejä"), "{error}");
        assert_eq!(std::fs::read_dir(&folder.0).unwrap().count(), 0);
    }

    #[test]
    fn the_estimate_warning_appears_only_with_estimates() {
        let path = Path::new("/x/a.vtt");
        assert!(!result_text(path, 2, 0).contains("arvio"));
        assert!(result_text(path, 2, 1).contains("1 tekstityksen loppuaika on arvio"));
    }

    #[test]
    fn the_section_offers_scene_and_project_export() {
        let mut studio = Studio::default();
        let ctx = egui::Context::default();
        let output = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| studio.subtitle_export_ui(ui));
        });
        let text = format!("{:?}", output.shapes);
        assert!(text.contains("Vie kohtauksen tekstitykset"));
        assert!(text.contains("Vie koko projektin tekstitykset"));
    }
}
