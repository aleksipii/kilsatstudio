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
    Close,
}

#[derive(Default)]
pub(crate) struct Guard {
    /// Fingerprint of the last opened or saved state. `None` until then.
    saved: Option<String>,
    pending: Option<Action>,
    closing: bool,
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
                    lines.push(serde_json::to_value((&scene.id, event, voice)).ok()?);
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
            // Nothing opened or saved yet: only user edits count.
            None => self.history.can_undo() || self.pending_text_edit.is_some(),
        }
    }

    /// Run `action` now, or ask first when it would drop unsaved changes.
    pub(crate) fn request_discard(&mut self, action: Action) {
        if self.has_unsaved_changes() {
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
        let Some(action) = self.unsaved.pending.clone() else {
            return;
        };
        let mut choice = None;
        let modal = egui::Modal::new(egui::Id::new("unsaved_changes")).show(ctx, |ui| {
            ui.heading("Tallentamattomia muutoksia");
            ui.label("Muutokset katoavat, jos jatkat tallentamatta.");
            ui.horizontal(|ui| {
                if ui.button("Peruuta").clicked() {
                    choice = Some(false);
                }
                if ui.button("Hylkää muutokset ja jatka").clicked() {
                    choice = Some(true);
                }
            });
        });
        if modal.should_close() {
            choice = Some(false);
        }
        if let Some(discard) = choice {
            self.unsaved.pending = None;
            if discard {
                self.discard_recovery();
                self.run_discard(action);
                if self.unsaved.closing {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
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
}
