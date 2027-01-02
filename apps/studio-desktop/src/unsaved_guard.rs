//! Keeps unsaved work from disappearing silently, and decides when reviewed
//! mouth timing still belongs to the screenplay.

use super::Studio;
use eframe::egui;

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Action {
    /// Open the path in the path field.
    Open,
    /// Open a path chosen in the file panel.
    OpenPath(String),
    SoundCheck,
    /// Replace the project with the stick-figure studio example.
    StickStudio,
    /// Replace the project with the welcome example.
    Example,
    /// Replace the project with a new one for the guided first animation.
    GuidedStart,
    Close,
}

#[derive(Default)]
pub(crate) struct Guard {
    /// Fingerprint of the last opened or saved state. `None` until then.
    saved: Option<String>,
    pending: Option<Action>,
    closing: bool,
    /// Why "Tallenna ja jatka" did not continue; shown in the window.
    error: Option<String>,
}

/// The three answers of the unsaved-changes window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Choice {
    SaveAndContinue,
    Discard,
    Cancel,
}

impl Guard {
    pub(crate) fn has_pending(&self) -> bool {
        self.pending.is_some()
    }

    /// True once a close was approved (nothing to lose, or the user chose).
    pub(crate) fn is_closing(&self) -> bool {
        self.closing
    }
}

/// True when both screenplays have the same spoken lines, in the same order, with
/// the same voices, so index-keyed mouth timing still applies.
pub(crate) fn same_dialogue(before: &str, after: &str) -> bool {
    fn lines(source: &str) -> Option<Vec<serde_json::Value>> {
        let script = motion_script::parse(source).ok()?;
        let mut lines = Vec::new();
        for scene in &script.scenes {
            for event in &scene.events {
                if let motion_script::Event::Speak { .. } = event {
                    let voice = script
                        .characters
                        .get(event.actor_time().1)
                        .and_then(|character| character.voice.as_ref());
                    let spoken = match event {
                        motion_script::Event::Speak { text, .. } => {
                            motion_script::respell(&script.pronunciations, text)
                        }
                        _ => String::new(),
                    };
                    lines.push(serde_json::to_value((&scene.id, event, voice, spoken)).ok()?);
                }
            }
        }
        Some(lines)
    }
    matches!((lines(before), lines(after)), (Some(a), Some(b)) if a == b)
}

impl Studio {
    fn fingerprint(&self) -> String {
        // The document's own copies of live editor state are left out.
        let document = self.project_document.clone().map(|mut document| {
            document.source.clear();
            document.timing = Default::default();
            document.caption_mode = Default::default();
            document.model_policy = Default::default();
            document.event_log = None;
            document.production = Default::default();
            document
        });
        serde_json::to_string(&(
            &self.source,
            document,
            &self.alignment,
            &self.scene_alignment,
            self.caption_mode,
            self.model_policy,
            &self.production,
            self.drag_recorder.project_log(),
        ))
        .unwrap_or_default()
    }

    pub(crate) fn mark_saved(&mut self) {
        self.unsaved.saved = Some(self.fingerprint());
    }

    /// Treat the current state as differing from anything on disk.
    pub(crate) fn mark_unsaved(&mut self) {
        self.unsaved.saved = Some(String::new());
    }

    pub(crate) fn has_unsaved_changes(&self) -> bool {
        match &self.unsaved.saved {
            Some(saved) => *saved != self.fingerprint(),
            // Nothing opened or saved yet: only user edits count. Comments are
            // outside undo history, so they are counted separately.
            None => {
                self.history.can_undo()
                    || self.pending_text_edit.is_some()
                    || !self.production.comments.is_empty()
            }
        }
    }

    /// Run `action` now, or ask first when it would drop unsaved changes.
    pub(crate) fn request_discard(&mut self, action: Action) {
        if self.has_unsaved_changes() {
            self.unsaved.error = None;
            self.unsaved.pending = Some(action);
        } else {
            self.run_discard(action);
        }
    }

    fn run_discard(&mut self, action: Action) {
        match action {
            Action::Open => {
                self.open_script();
            }
            Action::OpenPath(path) => self.open_path(path),
            Action::SoundCheck => self.load_sound_check(),
            Action::StickStudio => self.load_stick_studio(),
            Action::Example => self.open_example(),
            Action::GuidedStart => self.start_guided_animation(),
            Action::Close => self.unsaved.closing = true,
        }
    }

    pub(crate) fn unsaved_ui(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().close_requested())
            && !self.unsaved.closing
            && self.has_unsaved_changes()
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.unsaved.pending = Some(Action::Close);
        }
        if self.unsaved.pending.is_none() {
            return;
        }
        let mut choice = None;
        let error = self.unsaved.error.clone();
        let modal = egui::Modal::new(egui::Id::new("unsaved_changes")).show(ctx, |ui| {
            ui.heading("Tallentamattomia muutoksia");
            ui.label("Muutokset katoavat, jos jatkat tallentamatta.");
            if let Some(error) = &error {
                ui.colored_label(crate::settings::error_color(ui.visuals()), error);
            }
            ui.horizontal_wrapped(|ui| {
                if ui
                    .button("Tallenna ja jatka")
                    .on_hover_text("Tallentaa projektin nykyiseen polkuun ja jatkaa vasta, kun tallennus onnistui")
                    .clicked()
                {
                    choice = Some(Choice::SaveAndContinue);
                }
                if ui.button("Hylkää muutokset ja jatka").clicked() {
                    choice = Some(Choice::Discard);
                }
                if ui.button("Peruuta").clicked() {
                    choice = Some(Choice::Cancel);
                }
            });
        });
        // Esc and a click outside the window both answer "Peruuta".
        if modal.should_close() {
            choice = Some(Choice::Cancel);
        }
        if let Some(choice) = choice {
            if self.answer_guard(choice) && self.unsaved.closing {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    /// Save to the current path without opening any panel. A missing path
    /// is an error here: the destructive action must not run without a file.
    fn save_for_guard(&mut self) -> Result<(), String> {
        if self.script_path.trim().is_empty() {
            if self.projects_dir.is_some() {
                return if self.save_automatically() {
                    Ok(())
                } else {
                    Err(format!(
                        "Tallennus epäonnistui, joten muutoksia ei hylätty. {}",
                        self.status
                    ))
                };
            }
            return Err(
                "Projektilla ei ole vielä tallennuspolkua. Käytä ensin Tallenna nimellä (Cmd+Shift+S) tai kirjoita polku käsikirjoitustekstin polkukenttään (asiantuntijatyökalut)."
                    .into(),
            );
        }
        if self.save_script() {
            Ok(())
        } else {
            Err(format!(
                "Tallennus epäonnistui, joten muutoksia ei hylätty. {}",
                self.status
            ))
        }
    }

    /// Applies an answer. Returns true when the pending action ran.
    pub(crate) fn answer_guard(&mut self, choice: Choice) -> bool {
        let Some(action) = self.unsaved.pending.clone() else {
            return false;
        };
        match choice {
            Choice::Cancel => {
                self.unsaved.pending = None;
                self.unsaved.error = None;
                false
            }
            Choice::SaveAndContinue => match self.save_for_guard() {
                Ok(()) => {
                    self.unsaved.pending = None;
                    self.unsaved.error = None;
                    self.discard_recovery();
                    self.run_discard(action);
                    true
                }
                Err(error) => {
                    // The window stays open and nothing is lost.
                    self.unsaved.error = Some(error);
                    false
                }
            },
            Choice::Discard => {
                self.unsaved.pending = None;
                self.unsaved.error = None;
                if action == Action::Close {
                    self.suppress_recovery();
                } else {
                    self.discard_recovery();
                }
                self.run_discard(action);
                true
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edits_ask_before_discarding_and_unchanged_dialogue_keeps_timing() {
        let mut studio = Studio::default();
        studio.validate();
        studio.mark_saved();
        assert!(!studio.has_unsaved_changes());
        studio.scene_alignment = r#"{"0":{"fixture":"keep"}}"#.into();
        assert!(studio.has_unsaved_changes());
        studio.request_discard(Action::SoundCheck);
        assert_eq!(studio.unsaved.pending, Some(Action::SoundCheck));
        let source = studio.source.clone();
        studio.apply_structure(Ok(format!("# comment\n{source}")));
        assert!(studio.scene_alignment.contains("keep"));
        studio.undo_edit(false);
        assert!(studio.scene_alignment.contains("keep"));
    }

    #[test]
    fn stick_studio_asks_before_replacing_unsaved_work() {
        let mut studio = Studio::default();
        studio.validate();
        studio.mark_saved();
        let source = format!("# unsaved note\n{}", studio.source);
        studio.apply_structure(Ok(source.clone()));
        assert!(studio.has_unsaved_changes());
        studio.request_discard(Action::StickStudio);
        assert_eq!(studio.unsaved.pending, Some(Action::StickStudio));
        assert_eq!(studio.source, source, "nothing replaced before the answer");
        // "Hylkää muutokset ja jatka" runs the pending action.
        studio.unsaved.pending = None;
        studio.run_discard(Action::StickStudio);
        assert_ne!(studio.source, source);
        assert_eq!(studio.selected_actor.as_deref(), Some("NOUTAJA"));
    }

    #[test]
    fn stick_studio_opens_directly_without_unsaved_work() {
        let mut studio = Studio::default();
        studio.validate();
        studio.mark_saved();
        studio.request_discard(Action::StickStudio);
        assert_eq!(studio.unsaved.pending, None);
        assert_eq!(studio.selected_actor.as_deref(), Some("NOUTAJA"));
    }

    #[test]
    fn a_new_episode_drops_the_previous_event_log() {
        let mut studio = Studio::default();
        studio.validate();
        let scene = studio.script.as_ref().unwrap().scenes[0].id.clone();
        studio
            .drag_recorder
            .begin(&scene, 0.0, "EMMA", "hip", [1.0, 1.0])
            .unwrap();
        studio.drag_recorder.release(None);
        studio.episode_title = "Testi".into();
        studio.create_new_episode();
        assert!(studio.drag_recorder.project_log().is_none());
    }

    fn dirty_studio() -> Studio {
        let mut studio = Studio::default();
        studio.validate();
        studio.mark_saved();
        let source = format!("# unsaved note\n{}", studio.source);
        studio.apply_structure(Ok(source));
        assert!(studio.has_unsaved_changes());
        studio
    }

    fn temp_path(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("kilsat-guard-{name}-{}.yaml", std::process::id()))
    }

    #[test]
    fn save_and_continue_saves_first_and_then_runs_the_action() {
        let mut studio = dirty_studio();
        let path = temp_path("ok");
        studio.script_path = path.to_string_lossy().into_owned();
        let source = studio.source.clone();
        studio.request_discard(Action::StickStudio);
        assert!(studio.answer_guard(Choice::SaveAndContinue));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), source);
        assert_eq!(studio.unsaved.pending, None);
        assert_ne!(studio.source, source, "action ran after the save");
        assert_eq!(studio.selected_actor.as_deref(), Some("NOUTAJA"));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn failed_save_keeps_the_window_open_and_runs_nothing() {
        for path in [
            String::new(),
            temp_path("missing-folder")
                .join("no/such/dir/x.yaml")
                .to_string_lossy()
                .into_owned(),
        ] {
            let mut studio = dirty_studio();
            studio.script_path = path;
            let source = studio.source.clone();
            studio.request_discard(Action::StickStudio);
            assert!(!studio.answer_guard(Choice::SaveAndContinue));
            assert_eq!(studio.unsaved.pending, Some(Action::StickStudio));
            assert_eq!(studio.source, source, "nothing replaced");
            assert!(studio.has_unsaved_changes());
            let error = studio.unsaved.error.clone().expect("Finnish error shown");
            assert!(
                error.contains("Tallenn") || error.contains("tallenn"),
                "{error}"
            );
        }
    }

    #[test]
    fn discard_and_cancel_answers() {
        let mut studio = dirty_studio();
        let source = studio.source.clone();
        studio.request_discard(Action::StickStudio);
        assert!(!studio.answer_guard(Choice::Cancel));
        assert_eq!(studio.unsaved.pending, None);
        assert_eq!(studio.source, source);
        studio.request_discard(Action::StickStudio);
        assert!(studio.answer_guard(Choice::Discard));
        assert_ne!(studio.source, source);
    }

    fn run_ui(ctx: &egui::Context, studio: &mut Studio, events: Vec<egui::Event>) {
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1000.0, 700.0),
                )),
                events,
                ..Default::default()
            },
            |ctx| studio.unsaved_ui(ctx),
        );
    }

    fn escape() -> egui::Event {
        egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }
    }

    #[test]
    fn a_quit_request_takes_over_an_open_question() {
        let ctx = egui::Context::default();
        let mut studio = dirty_studio();
        let source = studio.source.clone();
        studio.request_discard(Action::StickStudio);
        // Dock > Quit while the question about another action is open.
        studio.request_quit(&ctx);
        assert_eq!(studio.unsaved.pending, Some(Action::Close));
        assert!(!studio.unsaved.is_closing());
        assert_eq!(studio.source, source);
        // A failed save keeps the app open with the edits.
        studio.script_path = temp_path("quit")
            .join("no/such/dir/x.yaml")
            .to_string_lossy()
            .into_owned();
        assert!(!studio.answer_guard(Choice::SaveAndContinue));
        assert!(!studio.unsaved.is_closing());
        assert!(studio.has_unsaved_changes());
    }

    #[test]
    fn the_window_offers_three_named_choices_and_escape_cancels() {
        let ctx = egui::Context::default();
        let mut studio = dirty_studio();
        let source = studio.source.clone();
        studio.request_discard(Action::StickStudio);
        run_ui(&ctx, &mut studio, vec![]);
        let output = ctx.run(Default::default(), |ctx| studio.unsaved_ui(ctx));
        let text: String = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::epaint::Shape::Text(text) => Some(text.galley.text().to_owned()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("|");
        for label in ["Tallenna ja jatka", "Hylkää muutokset ja jatka", "Peruuta"] {
            assert!(text.contains(label), "{label} missing from {text}");
        }
        assert!(studio.unsaved.has_pending());
        run_ui(&ctx, &mut studio, vec![escape()]);
        assert!(!studio.unsaved.has_pending(), "Esc = Peruuta");
        assert_eq!(studio.source, source, "nothing discarded by Esc");
    }
}
