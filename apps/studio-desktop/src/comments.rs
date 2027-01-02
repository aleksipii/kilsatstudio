//! Comments tied to a frame of a scene. They are stored with the project's
//! production data and are never drawn into the video.
use crate::{a11y::Named, direct_manipulation, fmt_ui, Studio};
use eframe::egui;
use motion_project::{production::MAX_COMMENT_CHARS, FrameComment};

#[derive(Default)]
pub(crate) struct State {
    /// The comment being typed.
    draft: String,
    /// The comment removed last, so that a slip can be taken back.
    removed: Option<(usize, FrameComment)>,
}

/// The playhead position (on the 24 kHz source clock) that shows the commented
/// frame: the first sample at or after the frame's start.
fn playhead_of(comment: &FrameComment) -> f64 {
    (comment.frame * 24000).div_ceil(u64::from(comment.fps)) as f64 / 24000.0
}

enum Action {
    Add,
    Show(usize),
    Remove(usize),
    Restore,
}

impl Studio {
    /// Move the view to the frame of comment `index`.
    pub(crate) fn show_comment(&mut self, index: usize) {
        let Some(comment) = self.production.comments.get(index).cloned() else {
            return;
        };
        let Some(script) = &self.script else {
            self.status = "Tarkista käsikirjoitus ennen kommenttiin siirtymistä.".into();
            return;
        };
        let fps = script.project.fps;
        let Some((scene_index, duration)) = script
            .scenes
            .iter()
            .enumerate()
            .find(|(_, scene)| scene.id == comment.scene)
            .map(|(i, scene)| (i, scene.duration))
        else {
            self.status = format!(
                "Kohtausta {} ei enää ole käsikirjoituksessa.",
                comment.scene
            );
            return;
        };
        if scene_index != self.scene_index {
            self.scene_index = scene_index;
            self.reset_scene();
            self.preview = None;
        } else {
            self.sequence_panel.stop_transport();
            self.pause_scene();
        }
        let at = playhead_of(&comment);
        self.seek_scene(at);
        self.timeline_view.reveal(self.playhead, duration);
        let shown = crate::display_frame(self.playhead, fps);
        self.status = if at > duration {
            format!(
                "Kohtaus {} on lyhentynyt kommentin jälkeen. Näytetään sen loppu.",
                comment.scene
            )
        } else {
            format!("Kommentin kohta: {}, ruutu {shown}.", comment.scene)
        };
    }

    pub(crate) fn comments_ui(&mut self, ui: &mut egui::Ui) {
        let enabled = self.editing_idle();
        let playhead = self.playhead;
        let Some(script) = &self.script else {
            return;
        };
        let fps = script.project.fps;
        let current = script
            .scenes
            .get(self.scene_index)
            .map(|scene| (scene.id.clone(), crate::display_frame(playhead, fps)));
        // Script order, then time. Comments of removed scenes come last.
        let order_of = |comment: &FrameComment| {
            script
                .scenes
                .iter()
                .position(|scene| scene.id == comment.scene)
        };
        let comments = &self.production.comments;
        let mut order: Vec<usize> = (0..comments.len()).collect();
        order.sort_by(|a, b| {
            let (a, b) = (&comments[*a], &comments[*b]);
            order_of(a)
                .unwrap_or(usize::MAX)
                .cmp(&order_of(b).unwrap_or(usize::MAX))
                .then_with(|| a.scene.cmp(&b.scene))
                .then_with(|| a.seconds().total_cmp(&b.seconds()))
        });
        let rows: Vec<(usize, String, String, bool)> = order
            .into_iter()
            .map(|index| {
                let comment = &comments[index];
                let exists = order_of(comment).is_some();
                let frame = crate::display_frame(playhead_of(comment), fps);
                let place = format!(
                    "{} · ruutu {frame}",
                    direct_manipulation::scene_label(&comment.scene)
                );
                (index, place, comment.text.clone(), exists)
            })
            .collect();
        let state = &mut self.shot_board.comments;
        let mut action = None;
        egui::CollapsingHeader::new("Kommentit").show(ui, |ui| {
            ui.weak("Kommentti kiinnittyy näytettävään ruutuun ja tallentuu .kilsat-projektiin. Se ei näy videossa eikä kuulu kumoa-historiaan.");
            if let Some((scene, frame)) = &current {
                ui.label(format!(
                    "Uusi kommentti: {} · ruutu {frame} ({})",
                    direct_manipulation::scene_label(scene),
                    fmt_ui::sec(playhead, 2)
                ));
            }
            ui.add_enabled_ui(enabled, |ui| {
                ui.add(
                    crate::a11y::line(&mut state.draft)
                        .hint_text("Kommentti")
                        .char_limit(MAX_COMMENT_CHARS),
                )
                .named("Uuden kommentin teksti");
                if ui
                    .add_enabled(
                        current.is_some() && !state.draft.trim().is_empty(),
                        egui::Button::new("Lisää kommentti"),
                    )
                    .on_hover_text("Liittää kommentin näytettävään ruutuun")
                    .clicked()
                {
                    action = Some(Action::Add);
                }
            });
            for (index, place, text, exists) in &rows {
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(enabled && *exists, egui::Button::new(place))
                        .on_hover_text("Siirtää näkymän kommentin ruutuun")
                        .clicked()
                    {
                        action = Some(Action::Show(*index));
                    }
                    if ui
                        .add_enabled(enabled, egui::Button::new("Poista"))
                        .on_hover_text("Poistaa kommentin; viimeisimmän poiston voi palauttaa")
                        .clicked()
                    {
                        action = Some(Action::Remove(*index));
                    }
                });
                ui.label(text);
                if !exists {
                    ui.colored_label(
                        ui.visuals().warn_fg_color,
                        "Kommentin kohtausta ei enää ole.",
                    );
                }
            }
            if state.removed.is_some()
                && ui
                    .add_enabled(enabled, egui::Button::new("Palauta poistettu kommentti"))
                    .on_hover_text("Palauttaa viimeksi poistetun kommentin")
                    .clicked()
            {
                action = Some(Action::Restore);
            }
        });
        match action {
            Some(Action::Add) => {
                let Some((scene, frame)) = current else {
                    return;
                };
                let comment = FrameComment {
                    scene,
                    frame,
                    fps,
                    text: self.shot_board.comments.draft.trim().to_owned(),
                };
                match self.production.add_comment(comment) {
                    Ok(()) => {
                        self.shot_board.comments.draft.clear();
                        self.status = format!(
                            "Kommentti lisätty ruutuun {frame}. Tallenna projekti (.kilsat) säilyttääksesi sen."
                        );
                    }
                    Err(error) => self.status = format!("Kommentin lisääminen: {error}"),
                }
            }
            Some(Action::Show(index)) => self.show_comment(index),
            Some(Action::Remove(index)) => {
                if index < self.production.comments.len() {
                    let comment = self.production.comments.remove(index);
                    self.shot_board.comments.removed = Some((index, comment));
                    self.status = "Kommentti poistettu.".into();
                }
            }
            Some(Action::Restore) => {
                if let Some((index, comment)) = self.shot_board.comments.removed.take() {
                    let index = index.min(self.production.comments.len());
                    self.production.comments.insert(index, comment);
                    self.status = "Kommentti palautettu.".into();
                }
            }
            None => {}
        }
    }
}

#[cfg(test)]
#[path = "comments_tests.rs"]
mod tests;
