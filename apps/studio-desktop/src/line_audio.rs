//! Scene audio inside the export view, and the WAV fallback for lines whose
//! voice cannot speak on this Mac. Preparation and file copying run on the
//! existing workers; this module only draws and edits the screenplay.
use super::{a11y::Named, asset_worker, file_dialog, settings, Studio};
use eframe::egui;
use motion_script::Event;

/// The line that the running asset import belongs to.
#[derive(Clone, Debug)]
pub(crate) struct PendingLine {
    pub(crate) scene: usize,
    pub(crate) event: usize,
    pub(crate) asset_id: String,
}

impl Studio {
    /// "Prepare speech" without leaving the export view. Scenes without
    /// dialogue or sound cues need nothing.
    pub(crate) fn export_audio_ui(&mut self, ui: &mut egui::Ui) {
        let has_sound = self
            .script
            .as_ref()
            .and_then(|script| script.scenes.get(self.scene_index))
            .is_some_and(|scene| {
                !scene.composition.audio_cues.is_empty()
                    || scene
                        .events
                        .iter()
                        .any(|event| matches!(event, Event::Speak { .. }))
            });
        if !has_sound {
            return;
        }
        if self.prepared_for_export() {
            ui.colored_label(
                settings::accent_color(ui.visuals()),
                "Kohtauksen ääni on valmis vientiin.",
            );
            return;
        }
        ui.label("Kohtauksen ääntä ei ole vielä valmisteltu.");
        let idle = self.editing_idle() && !self.setup_busy;
        if ui
            .add_enabled(idle, egui::Button::new("Valmistele kohtauksen ääni"))
            .on_hover_text("Tekee kohtauksen kaikkien repliikkien puheen tällä koneella")
            .clicked()
        {
            self.prepare_scene_audio();
        }
        self.missing_speech_ui(ui);
    }

    /// For each line without a recording whose speech cannot be made: the
    /// reason and a WAV import button. Draws nothing when speech works.
    pub(crate) fn missing_speech_ui(&mut self, ui: &mut egui::Ui) {
        let Some(scene) = self
            .script
            .as_ref()
            .and_then(|script| script.scenes.get(self.scene_index))
        else {
            return;
        };
        let failure = self
            .speech_failed
            .as_ref()
            .filter(|(id, _)| *id == scene.id)
            .map(|(_, message)| message.clone());
        let strict = self.model_policy.is_strict();
        let mut problems = Vec::new();
        let mut lines = Vec::new();
        for (index, event) in scene.events.iter().enumerate() {
            let Event::Speak {
                actor,
                text,
                audio: None,
                ..
            } = event
            else {
                continue;
            };
            let problem = self
                .script
                .as_ref()
                .and_then(|script| script.characters.get(actor)?.voice.as_ref())
                .and_then(|voice| self.voice_problem(voice));
            if !(strict || failure.is_some() || problem.is_some()) {
                continue;
            }
            if let Some(problem) = problem {
                if !problems.contains(&problem) {
                    problems.push(problem);
                }
            }
            let mut short: String = text.chars().take(40).collect();
            if short.len() < text.len() {
                short.push('…');
            }
            lines.push((index, actor.clone(), short));
        }
        if lines.is_empty() {
            return;
        }
        ui.add_space(4.0);
        if let Some(failure) = failure {
            ui.colored_label(settings::error_color(ui.visuals()), failure);
        } else if strict {
            ui.weak("Ei tekoälyä -tila: jokainen repliikki tarvitsee oman WAV-äänitteen.");
        } else {
            for problem in problems {
                ui.colored_label(ui.visuals().warn_fg_color, problem);
            }
        }
        let can_pick = self.file_picker.is_some();
        let idle = self.editing_idle() && !self.setup_busy;
        let mut chosen = None;
        for (number, (event, actor, text)) in lines.iter().enumerate() {
            ui.label(format!("{actor}: {text}"));
            if can_pick
                && ui
                    .add_enabled(idle, egui::Button::new("Tuo WAV…"))
                    .named(format!("Tuo WAV repliikille {}: {actor}", number + 1))
                    .on_hover_text("Kopioi äänitteen projektiin ja liittää sen repliikkiin")
                    .clicked()
            {
                chosen = Some(*event);
            }
        }
        ui.weak("WAV: 24 kHz, mono, 16-bittinen (PCM16). Liittäminen yhtenäistää käsikirjoituksen muotoilun ja poistaa kommentit; Kumoa palauttaa ne.");
        if let Some(event) = chosen {
            self.import_line_audio(event);
        }
    }

    fn import_line_audio(&mut self, event: usize) {
        let Some(picker) = self.file_picker else {
            return;
        };
        let Some(source) = picker(file_dialog::Purpose::Audio, "") else {
            return;
        };
        let used: Vec<&str> = self
            .project_document
            .iter()
            .flat_map(|document| &document.assets)
            .map(|asset| asset.id.as_str())
            .collect();
        let base = format!("repliikki-{}-{}", self.scene_index + 1, event + 1);
        let mut asset_id = base.clone();
        let mut n = 2;
        while used.contains(&asset_id.as_str()) {
            asset_id = format!("{base}-{n}");
            n += 1;
        }
        let pending = PendingLine {
            scene: self.scene_index,
            event,
            asset_id: asset_id.clone(),
        };
        self.start_asset(asset_worker::Operation::ImportDialogue {
            source,
            id: asset_id,
        });
        if self.asset_pending.is_some() {
            self.line_audio_pending = Some(pending);
        }
    }

    /// Point the line at the imported file, as one undo step.
    pub(crate) fn attach_line_audio(
        &mut self,
        line: PendingLine,
        document: motion_project::ProjectDocument,
    ) -> Result<(), String> {
        let path = document
            .assets
            .iter()
            .find(|asset| asset.id == line.asset_id)
            .map(|asset| asset.path.clone())
            .ok_or("tuotua äänitettä ei löytynyt projektista")?;
        let mut event = self
            .script
            .as_ref()
            .and_then(|script| script.scenes.get(line.scene)?.events.get(line.event))
            .cloned()
            .ok_or("repliikkiä ei enää ole")?;
        let Event::Speak { audio, .. } = &mut event else {
            return Err("valittu tapahtuma ei ole repliikki".into());
        };
        *audio = Some(path);
        let source = motion_script::apply_event(&self.source, line.scene, line.event, event)
            .map_err(|e| e.to_string())?;
        let before = self.snapshot();
        self.project_document = Some(document);
        self.clear_event_alignment(line.scene, line.event);
        self.source = source;
        if let Some(document) = self.project_document.as_mut() {
            document.source = self.source.clone();
        }
        self.history.record(before, self.snapshot());
        self.document_changed();
        self.validate();
        self.asset_dirty = true;
        self.status =
            "Äänite liitettiin repliikkiin. Valmistele kohtauksen ääni ja tallenna projekti."
                .into();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{export_worker, shell, welcome::tests::Harness};
    use std::{cell::RefCell, path::PathBuf};

    thread_local! {
        static PICKED: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
    }

    fn picker(_: file_dialog::Purpose, _: &str) -> Option<PathBuf> {
        PICKED.with(|path| path.borrow().clone())
    }

    const SCRIPT: &str = "project: {title: Puhevienti, fps: 6, width: 960, height: 540}\ncharacters:\n  EMMA:\n    asset: characters/emma\n    voice: {provider: kokoro, preset: af_heart, language: en-us, speed: 1.0}\nscenes:\n  - id: s1\n    duration: 2\n    events:\n      - {type: speak, actor: EMMA, at: 0.25, text: Hello there}\n";
    const IMPORT: &str = "Tuo WAV repliikille 1: EMMA";

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "koeta-line-audio-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_wav(path: &std::path::Path, sample_rate: u32) {
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut writer = hound::WavWriter::create(path, spec).unwrap();
        for i in 0..sample_rate / 2 {
            let tone = (i as f32 * 440.0 * std::f32::consts::TAU / sample_rate as f32).sin();
            writer.write_sample((tone * 8000.0) as i16).unwrap();
        }
        writer.finalize().unwrap();
    }

    /// Export view of a one-line project with no speech model installed.
    fn export_view(projects: &std::path::Path, wav: PathBuf) -> Harness {
        PICKED.with(|path| *path.borrow_mut() = Some(wav));
        let mut harness = Harness::new();
        let studio = &mut harness.studio;
        studio.projects_dir = Some(projects.to_path_buf());
        studio.file_picker = Some(picker);
        studio.source = SCRIPT.into();
        studio.document_changed();
        studio.validate();
        studio.set_stage(shell::Stage::Export);
        studio.export_format = export_worker::Format::Png;
        harness.frames(3);
        harness
    }

    fn wait(harness: &mut Harness) {
        harness.wait_for_export();
    }

    #[test]
    fn missing_model_offers_wav_and_the_export_view_prepares_and_exports() {
        let dir = temp_dir("export");
        let wav = dir.join("line.wav");
        write_wav(&wav, 24_000);
        let mut harness = export_view(&dir.join("projects"), wav);
        assert!(harness.visible_text().contains("ei ole asennettu"));

        // Preparing without a model fails with a clear error in this view.
        harness.click("Valmistele kohtauksen ääni");
        wait(&mut harness);
        assert!(harness.studio.speech_failed.is_some());
        assert!(!harness.studio.prepared_for_export());

        harness.click(IMPORT);
        wait(&mut harness);
        assert!(
            harness.studio.source.contains("audio: resources/"),
            "{}",
            harness.studio.status
        );
        assert!(harness.find(IMPORT).is_none());

        harness.click("Valmistele kohtauksen ääni");
        wait(&mut harness);
        assert!(
            harness.studio.prepared_for_export(),
            "{}",
            harness.studio.status
        );
        harness.click("Vie kohtaus");
        wait(&mut harness);
        let output = harness.studio.last_export.clone().unwrap();
        let mut scene = hound::WavReader::open(output.join("scene.wav"))
            .unwrap_or_else(|e| panic!("{e}: {}", harness.studio.status));
        assert!(scene
            .samples::<i16>()
            .any(|sample| sample.unwrap().unsigned_abs() > 1000));
        assert!(output.join("manifest.json").is_file());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn an_unsupported_wav_is_refused_and_the_screenplay_is_unchanged() {
        let dir = temp_dir("bad-wav");
        let wav = dir.join("line.wav");
        write_wav(&wav, 44_100);
        let mut harness = export_view(&dir.join("projects"), wav);
        harness.click(IMPORT);
        wait(&mut harness);
        assert!(
            harness.studio.status.contains("24 kHz mono"),
            "{}",
            harness.studio.status
        );
        assert_eq!(harness.studio.source, SCRIPT);
        assert!(harness.studio.line_audio_pending.is_none());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
