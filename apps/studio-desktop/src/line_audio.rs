//! Scene audio inside the export view, and the WAV fallback for lines whose
//! voice cannot speak on this Mac. Preparation and file copying run on the
//! existing workers; this module only draws and edits the screenplay.
use super::{a11y::Named, asset_worker, components, file_dialog, settings, Studio};
use eframe::egui;
use motion_script::Event;
use std::collections::BTreeMap;

/// The timing fit offered after preparing one scene's sound failed: computed
/// once from the measured speech and only valid for the screenplay it was
/// measured on.
#[derive(Debug, Clone)]
pub(crate) struct SpeechFit {
    scene: usize,
    source: String,
    /// The fitted screenplay, or why the timing cannot be moved automatically.
    fitted: Result<String, String>,
}

const WAIT: &str = "Odota, että käynnissä oleva työ valmistuu.";
const FIT_BUTTON: &str = "Sovita ajoitus puheeseen";
const FIT_MESSAGE: &str = "Puhe on pidempi kuin sille varattu aika. Sovita ajoitus puheeseen: myöhemmät repliikit, liikkeet ja kamerat siirtyvät ja kohtaus pitenee. Puhetta ei leikata, ja Kumoa palauttaa ajoituksen.";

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
        self.speech_fit_ui(ui);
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

    pub(crate) fn keep_speech_fit(&mut self, lengths: BTreeMap<usize, u64>) {
        let Some(script) = &self.script else { return };
        let fitted = match motion_scene::event_edit::fit_speech(script, self.scene_index, &lengths)
        {
            // Everything fits: preparation failed for another reason.
            Ok(None) => return,
            Ok(Some(edited)) => motion_script::to_source_preserving(&edited, &self.source)
                .map_err(|e| e.to_string()),
            Err(error) => Err(error.to_string()),
        };
        self.speech_fit = Some(SpeechFit {
            scene: self.scene_index,
            source: self.source.clone(),
            fitted,
        });
    }

    fn current_fit(&self) -> Option<&Result<String, String>> {
        self.speech_fit
            .as_ref()
            .filter(|fit| fit.scene == self.scene_index && fit.source == self.source)
            .map(|fit| &fit.fitted)
    }

    /// After a failed preparation: say that the fit is offered, if it is.
    pub(crate) fn explain_speech_fit(&mut self) {
        if matches!(self.current_fit(), Some(Ok(_))) {
            self.set_error(format!("{FIT_MESSAGE} Painike on Vienti-vaiheessa."));
            if let Some((_, message)) = &mut self.speech_failed {
                *message = FIT_MESSAGE.into();
            }
        }
    }

    fn speech_fit_ui(&mut self, ui: &mut egui::Ui) {
        let Some(fitted) = self.current_fit().cloned() else {
            return;
        };
        let source = match fitted {
            Ok(source) => source,
            Err(error) => {
                ui.colored_label(
                    settings::error_color(ui.visuals()),
                    format!("Ajoitusta ei voitu sovittaa automaattisesti, siirrä repliikkejä aikajanalla: {error}"),
                );
                return;
            }
        };
        ui.colored_label(ui.visuals().warn_fg_color, FIT_MESSAGE);
        let idle = self.editing_idle() && !self.setup_busy;
        if ui
            .add_enabled(idle, egui::Button::new(FIT_BUTTON))
            .on_hover_text("Pidentää ajoitusta mitattujen puheiden mukaan yhtenä muutoksena ja valmistelee äänen uudelleen")
            .clicked()
        {
            self.apply_structure(Ok(source.clone()));
            if self.source == source {
                self.prepare_scene_audio();
            }
        }
    }

    /// The preparation failure shown for the selected scene.
    fn speech_failure_of_scene(&self) -> Option<String> {
        let scene = self.script.as_ref()?.scenes.get(self.scene_index)?;
        self.speech_failed
            .as_ref()
            .filter(|(id, _)| *id == scene.id)
            .map(|(_, message)| message.clone())
    }

    /// Lines without a recording whose speech cannot be made here, as (event,
    /// speaker, shortened text), and the reasons the voices give.
    fn unspoken_lines(&self) -> (Vec<(usize, String, String)>, Vec<String>) {
        let mut problems = Vec::new();
        let mut lines = Vec::new();
        let Some(scene) = self
            .script
            .as_ref()
            .and_then(|script| script.scenes.get(self.scene_index))
        else {
            return (lines, problems);
        };
        let failed = self.speech_failure_of_scene().is_some();
        let strict = self.model_policy.is_strict();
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
            if !(strict || failed || problem.is_some()) {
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
        (lines, problems)
    }

    /// Shown beside the next-step button when the scene's speech cannot be
    /// made: export without sound, or bring a recording for the first line.
    pub(crate) fn speech_shortcuts_ui(&mut self, ui: &mut egui::Ui) {
        // A speech that is only too long for its slot is not unavailable.
        if matches!(self.current_fit(), Some(Ok(_))) {
            return;
        }
        let Some((event, actor, text)) = self.unspoken_lines().0.into_iter().next() else {
            return;
        };
        let idle = self.editing_idle() && !self.setup_busy;
        if self.file_picker.is_some() {
            let help = format!("Tuo WAV-äänite repliikille {actor}: {text} (24 kHz, mono, PCM16)");
            let response = ui.add(
                components::ActionButton::secondary("Tuo äänite").disabled((!idle).then_some(WAIT)),
            );
            if response.on_hover_text(help).clicked() {
                self.import_line_audio(event);
            }
        }
        let path_ok = !self.export_path.trim().is_empty() || self.projects_dir.is_some();
        let reason = if idle {
            self.export_blocked_reason(true, path_ok, self.export_tool_ready())
        } else {
            WAIT.into()
        };
        let response =
            ui.add(components::ActionButton::secondary("Vie ilman ääntä").disabled(Some(&reason)));
        if response
            .on_hover_text("Video, jossa liikkeet ovat mukana mutta ääntä ja suun liikettä ei ole")
            .clicked()
        {
            self.start_export(true);
        }
    }

    /// For each line without a recording whose speech cannot be made: the
    /// reason and a WAV import button. Draws nothing when speech works.
    pub(crate) fn missing_speech_ui(&mut self, ui: &mut egui::Ui) {
        let failure = self.speech_failure_of_scene();
        let strict = self.model_policy.is_strict();
        let (lines, problems) = self.unspoken_lines();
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
                let first = match problem.split_once(". ") {
                    Some((first, _)) => format!("{first}."),
                    None => problem.clone(),
                };
                let color = ui.visuals().warn_fg_color;
                components::note(ui, egui::RichText::new(first).color(color), &problem);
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
        components::note(
            ui,
            egui::RichText::new("WAV: 24 kHz, mono, PCM16.").weak(),
            "WAV: 24 kHz, mono, 16-bittinen (PCM16). Liittäminen yhtenäistää käsikirjoituksen muotoilun ja poistaa kommentit; Kumoa palauttaa ne.",
        );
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
        let asset_id =
            self.free_asset_id(format!("repliikki-{}-{}", self.scene_index + 1, event + 1));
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

    /// `base`, or `base-2`, `base-3`… when the project already uses it.
    pub(crate) fn free_asset_id(&self, base: String) -> String {
        let used: Vec<&str> = self
            .project_document
            .iter()
            .flat_map(|document| &document.assets)
            .map(|asset| asset.id.as_str())
            .collect();
        let mut asset_id = base.clone();
        let mut n = 2;
        while used.contains(&asset_id.as_str()) {
            asset_id = format!("{base}-{n}");
            n += 1;
        }
        asset_id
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
        self.take_attached(&line.asset_id);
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
        write_wav_seconds(path, sample_rate, 0.5);
    }

    fn write_wav_seconds(path: &std::path::Path, sample_rate: u32, seconds: f64) {
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut writer = hound::WavWriter::create(path, spec).unwrap();
        for i in 0..(f64::from(sample_rate) * seconds) as u32 {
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
    fn without_a_voice_the_next_step_offers_a_recording_or_silent_export() {
        let dir = temp_dir("shortcuts");
        let wav = dir.join("line.wav");
        write_wav(&wav, 24_000);
        let mut harness = export_view(&dir.join("projects"), wav.clone());
        assert_eq!(harness.count("Tuo äänite"), 1);
        harness.click("Vie ilman ääntä");
        wait(&mut harness);
        let output = harness.studio.last_export.clone().unwrap();
        assert!(
            output.join("scene.wav").is_file(),
            "{}",
            harness.studio.status
        );

        harness.click("Tuo äänite");
        wait(&mut harness);
        assert!(
            harness.studio.source.contains("audio: resources/"),
            "{}",
            harness.studio.status
        );
        // Nothing is missing any more, so only the next step remains.
        assert_eq!(harness.count("Tuo äänite"), 0);
        assert_eq!(harness.count("Vie ilman ääntä"), 0);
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

    #[test]
    fn a_wav_longer_than_its_slot_is_fitted_in_one_undo_step() {
        let dir = temp_dir("fit");
        let wav = dir.join("long.wav");
        // Three seconds of speech in a two second scene.
        write_wav_seconds(&wav, 24_000, 3.0);
        let mut harness = export_view(&dir.join("projects"), wav);
        harness.click(IMPORT);
        wait(&mut harness);
        let attached = harness.studio.source.clone();
        harness.click("Valmistele kohtauksen ääni");
        wait(&mut harness);
        assert!(!harness.studio.prepared_for_export());
        assert!(
            harness.studio.status.starts_with("Puhe on pidempi"),
            "{}",
            harness.studio.status
        );

        harness.click(FIT_BUTTON);
        wait(&mut harness);
        assert!(
            harness.studio.prepared_for_export(),
            "{}",
            harness.studio.status
        );
        let preview = harness.studio.scene_preview.as_ref().unwrap();
        let line = &preview.manifest.dialogue[0];
        assert_eq!(line.duration_frames, 72_000, "nothing was cut");
        assert!(line.start_frame + line.duration_frames <= preview.manifest.total_frames);

        harness.studio.undo_edit(false);
        assert_eq!(harness.studio.source, attached, "one undo step");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
