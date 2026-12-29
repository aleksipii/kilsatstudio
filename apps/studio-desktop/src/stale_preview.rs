//! The last checked picture, shown while the screenplay text is unchecked.
//!
//! Typing drops [`Studio::script`], so export, playback, saving and every edit
//! stay gated exactly as before. The script kept here is only painted: nothing
//! else may read it.
use crate::{art_editor, components, draw_scene, fmt_ui, settings, Studio};
use eframe::egui;

pub(crate) const STALE_TITLE: &str = "Esikatselu on vanhentunut";
const STALE_DETAIL: &str = "Käsikirjoitusta on muutettu viimeisen onnistuneen tarkistuksen jälkeen. Kuva näyttää edellisen tarkistetun version. Vienti, toisto ja muokkaus ovat pois käytöstä, kunnes Tarkista onnistuu.";

pub(crate) struct StalePreview {
    script: motion_script::Script,
    scene_index: usize,
    playhead: f64,
    /// Last compositor frame, for scenes the direct painter cannot draw.
    texture: Option<egui::TextureHandle>,
    /// History epoch of the project it belongs to.
    epoch: u64,
}

impl Studio {
    /// Drop the checked scene but keep its picture. For changes to the text of
    /// the project that is already open (typing, undo).
    pub(crate) fn invalidate_keeping_preview(&mut self) {
        let texture = self
            .advanced_canvas_needed()
            .then(|| self.native_canvas.as_ref()?.texture.clone())
            .flatten();
        let captured = self.script.take().map(|script| StalePreview {
            script,
            scene_index: self.scene_index,
            playhead: self.playhead,
            texture,
            epoch: self.history.epoch(),
        });
        let kept = captured.or_else(|| self.stale_preview.take());
        self.invalidate_scene();
        self.stale_preview = kept;
    }

    /// A failed check: keep an earlier picture, but never take a new one, as
    /// the script still loaded may belong to the previous project.
    pub(crate) fn invalidate_after_failed_check(&mut self) {
        let kept = self.stale_preview.take();
        self.invalidate_scene();
        self.stale_preview = kept;
    }

    /// The kept picture, when it belongs to the open project and nothing
    /// checked has replaced it.
    pub(crate) fn stale_preview(&self) -> Option<&StalePreview> {
        self.stale_preview
            .as_ref()
            .filter(|stale| self.script.is_none() && stale.epoch == self.history.epoch())
    }

    /// Draws the marked old picture. False when there is nothing to show.
    pub(crate) fn stale_preview_ui(&mut self, ui: &mut egui::Ui) -> bool {
        let Some(stale) = self.stale_preview() else {
            return false;
        };
        let warning = settings::warning_color(ui.visuals());
        let mut check = false;
        ui.colored_label(warning, egui::RichText::new(STALE_TITLE).strong());
        ui.add(egui::Label::new(STALE_DETAIL).wrap());
        ui.horizontal_wrapped(|ui| {
            check = ui
                .add(components::ActionButton::secondary("Tarkista"))
                .on_hover_text("Tarkistaa käsikirjoituksen ja päivittää esikatselun")
                .clicked();
            ui.weak(format!(
                "Vanha kuva kohdasta {}.",
                fmt_ui::sec(stale.playhead, 2)
            ));
        });
        let rect = if let Some(texture) = &stale.texture {
            let size = texture.size_vec2();
            let scale = crate::fit_preview_scale(
                size,
                egui::vec2(
                    ui.available_width(),
                    (ui.available_height() - 8.0).max(crate::MIN_STAGE_HEIGHT),
                ),
            );
            Some(ui.image((texture.id(), size * scale)).rect)
        } else {
            motion_scene::evaluate(&stale.script, stale.scene_index, stale.playhead)
                .ok()
                .map(|scene| {
                    let id = &stale.script.scenes[stale.scene_index].id;
                    let document = self.project_document.as_ref();
                    draw_scene(ui, &scene, &[], |painter, rect, plane| {
                        if let Some(document) = document {
                            art_editor::paint(
                                painter,
                                rect,
                                &scene,
                                id,
                                &document.art,
                                (&self.art_resources.textures, plane),
                            );
                        }
                    })
                })
        };
        if let Some(rect) = rect {
            // Marked on the picture too, so a cropped view cannot pass as current.
            let painter = ui.painter_at(rect);
            painter.rect_filled(rect, 5.0, egui::Color32::from_black_alpha(90));
            painter.rect_stroke(
                rect,
                5.0,
                egui::Stroke::new(3.0_f32, warning),
                egui::StrokeKind::Inside,
            );
            let text = painter.layout_no_wrap(
                "VANHENTUNUT".into(),
                egui::FontId::proportional(18.0),
                egui::Color32::WHITE,
            );
            let badge = egui::Rect::from_min_size(
                rect.min + egui::vec2(10.0, 10.0),
                text.size() + egui::vec2(12.0, 8.0),
            );
            painter.rect_filled(badge, 4.0, egui::Color32::from_black_alpha(220));
            painter.galley(badge.min + egui::vec2(6.0, 4.0), text, egui::Color32::WHITE);
        }
        if check {
            self.validate();
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(studio: &mut Studio, text: &str) {
        studio.source = text.into();
        studio.stop_playback();
        studio.invalidate_keeping_preview();
    }

    fn checked() -> Studio {
        let mut studio = Studio::default();
        studio.validate();
        assert!(studio.script.is_some());
        studio
    }

    #[test]
    fn typing_keeps_the_picture_but_no_action_sees_the_old_script() {
        let mut studio = checked();
        studio.seek_scene(1.0);
        typed(&mut studio, "characters: {");
        assert!(studio.script.is_none());
        let stale = studio.stale_preview().expect("old picture kept");
        assert_eq!(stale.playhead, 1.0);
        // Another keystroke and a failed check keep the same picture.
        typed(&mut studio, "characters: {[");
        studio.validate();
        assert!(studio.script.is_none());
        assert!(studio.stale_preview().is_some());
        studio.start_export(true);
        assert!(!studio.export_busy, "stale state must not be exported");
    }

    #[test]
    fn a_successful_check_drops_the_old_picture() {
        let mut studio = checked();
        let good = studio.source.clone();
        typed(&mut studio, "characters: {");
        studio.source = good;
        studio.validate();
        assert!(studio.script.is_some());
        assert!(studio.stale_preview.is_none());
    }

    #[test]
    fn another_project_never_shows_the_previous_picture() {
        let mut studio = checked();
        typed(&mut studio, "characters: {");
        studio.history.reset("another project");
        assert!(studio.stale_preview().is_none());
        // A replaced project that fails its check does not capture either.
        let mut studio = checked();
        studio.source = "characters: {".into();
        studio.history.reset("another project");
        studio.validate();
        assert!(studio.stale_preview().is_none());
    }

    #[test]
    fn the_stage_says_the_picture_is_old() {
        let mut studio = checked();
        typed(&mut studio, "characters: {");
        let ctx = egui::Context::default();
        let mut shown = false;
        let output = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                shown = studio.stale_preview_ui(ui);
            });
        });
        assert!(shown);
        let text = format!("{:?}", output.shapes);
        assert!(text.contains(STALE_TITLE) && text.contains("VANHENTUNUT"));
    }
}
