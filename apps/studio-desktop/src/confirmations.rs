//! Esc cancels the inline confirmations ("Aloitetaanko uusi jakso?", delete
//! confirmations) the same way it closes the help and the unsaved-changes
//! window. One place decides, so a new confirmation only needs listing here.
use super::Studio;
use eframe::egui;

/// Consumes Esc when `active` and returns whether it was used.
pub(crate) fn escape_cancels(ctx: &egui::Context, active: bool) -> bool {
    active && ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
}

impl Studio {
    pub(crate) fn confirmation_open(&self) -> bool {
        self.confirm_new_episode
            || self.lifecycle_delete.is_some()
            || self.pending_event_delete.is_some()
            || self.pending_group_delete.is_some()
    }

    /// Cancels every open inline confirmation on Esc. Leaves Esc alone while
    /// the unsaved-changes window (which handles Esc itself) or a timeline
    /// drag owns it.
    pub(crate) fn cancel_confirmation_on_escape(&mut self, ctx: &egui::Context) -> bool {
        let owned_elsewhere =
            self.unsaved.has_pending() || self.timeline_drag.is_some() || self.timeline_seek_drag;
        if owned_elsewhere || !escape_cancels(ctx, self.confirmation_open()) {
            return false;
        }
        self.confirm_new_episode = false;
        self.lifecycle_delete = None;
        self.pending_event_delete = None;
        self.pending_group_delete = None;
        self.status = "Vahvistus peruttu.".into();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press_escape(ctx: &egui::Context, studio: &mut Studio) {
        let _ = ctx.run(
            egui::RawInput {
                events: vec![egui::Event::Key {
                    key: egui::Key::Escape,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                }],
                ..Default::default()
            },
            |ctx| {
                studio.cancel_confirmation_on_escape(ctx);
            },
        );
    }

    #[test]
    fn escape_cancels_each_inline_confirmation() {
        let ctx = egui::Context::default();
        let mut studio = Studio::default();
        studio.validate();
        type Open = fn(&mut Studio);
        let opens: [(&str, Open); 4] = [
            ("uusi jakso", |s| s.confirm_new_episode = true),
            ("kohtauksen poisto", |s| {
                s.lifecycle_delete = Some((true, "intro".into(), s.source.clone()))
            }),
            ("tapahtuman poisto", |s| {
                s.pending_event_delete = Some((0, 0, s.source.clone()))
            }),
            ("ryhmän poisto", |s| {
                s.pending_group_delete =
                    Some((0, [0usize, 1].into_iter().collect(), s.source.clone()))
            }),
        ];
        for (name, open) in opens {
            open(&mut studio);
            assert!(studio.confirmation_open(), "{name}");
            press_escape(&ctx, &mut studio);
            assert!(!studio.confirmation_open(), "Esc ei peruuttanut: {name}");
        }
    }

    #[test]
    fn escape_without_a_confirmation_is_left_to_others() {
        let ctx = egui::Context::default();
        let mut studio = Studio::default();
        let mut used = true;
        let _ = ctx.run(
            egui::RawInput {
                events: vec![egui::Event::Key {
                    key: egui::Key::Escape,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                }],
                ..Default::default()
            },
            |ctx| used = studio.cancel_confirmation_on_escape(ctx),
        );
        assert!(!used);
    }
}
