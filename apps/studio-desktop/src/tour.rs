//! "Ensimmäinen animaationi": a guided first animation. The steps advance
//! from what the user really does in the application (selecting a character,
//! adding a block, playing, saving, exporting), never from timers, and the
//! tour never blocks the rest of the program.
use crate::{a11y::Named, settings, Studio};
use eframe::egui;
use std::cell::Cell;
use std::collections::BTreeSet;

/// What the user does in a step.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Event {
    CharacterPicked,
    BlockAdded,
    Played,
    LineAdded,
    Saved,
    ExportTabOpened,
    Exported,
}

/// A control the current step points at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Target {
    Character,
    Block,
    Play,
    AddEvent,
    Save,
    ExportTab,
    ExportButton,
}

pub(crate) const STEPS: [Step; 7] = [
    Step::PickCharacter,
    Step::AddBlock,
    Step::Play,
    Step::AddLine,
    Step::Save,
    Step::OpenExport,
    Step::Export,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    PickCharacter,
    AddBlock,
    Play,
    AddLine,
    Save,
    OpenExport,
    Export,
}

impl Step {
    pub(crate) fn title(self) -> &'static str {
        match self {
            Step::PickCharacter => "Valitse hahmo",
            Step::AddBlock => "Anna hahmolle liike",
            Step::Play => "Katso, mitä tapahtuu",
            Step::AddLine => "Lisää repliikki",
            Step::Save => "Tallenna työsi",
            Step::OpenExport => "Avaa videon vienti",
            Step::Export => "Vie video",
        }
    }

    pub(crate) fn text(self) -> &'static str {
        match self {
            Step::PickCharacter => {
                "Napsauta vasemmalta Hahmot-listasta hahmoa, esimerkiksi EMMA. Voit myös napsauttaa hahmoa näyttämöllä."
            }
            Step::AddBlock => {
                "Alhaalla aikajanan vasemmalla on palikoita. Napsauta palikkaa, esimerkiksi Vilkutus: se lisätään valitulle hahmolle."
            }
            Step::Play => "Paina Toista liike aikajanan yläreunasta. Hahmo tekee juuri lisäämäsi liikkeen.",
            Step::AddLine => {
                "Paina Esikatselussa oikealla Muokkaa-välilehdellä + Tapahtuma ja valitse Repliikki. Kirjoita hahmon sanat ja paina Käytä. Ääntä ei tarvita."
            }
            Step::Save => "Paina Tallenna ylhäältä. Sovellus luo työlle oman kansion.",
            Step::OpenExport => "Valitse ylhäältä vaihe 4 Vienti.",
            Step::Export => {
                "Paina Vie pelkkä liike (äänetön). Sovellus valitsee kansion puolestasi. Jos koneelta löytyi FFmpeg, tuloksena on MP4-video; muuten tulos on PNG-kuvasarja, ja MP4:n saat asentamalla tai valitsemalla FFmpegin Vienti-vaiheessa."
            }
        }
    }

    pub(crate) fn expects(self) -> Event {
        match self {
            Step::PickCharacter => Event::CharacterPicked,
            Step::AddBlock => Event::BlockAdded,
            Step::Play => Event::Played,
            Step::AddLine => Event::LineAdded,
            Step::Save => Event::Saved,
            Step::OpenExport => Event::ExportTabOpened,
            Step::Export => Event::Exported,
        }
    }

    pub(crate) fn target(self) -> Target {
        match self {
            Step::PickCharacter => Target::Character,
            Step::AddBlock => Target::Block,
            Step::Play => Target::Play,
            Step::AddLine => Target::AddEvent,
            Step::Save => Target::Save,
            Step::OpenExport => Target::ExportTab,
            Step::Export => Target::ExportButton,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Idle,
    Running(usize),
    Finished,
}

pub(crate) struct Tour {
    phase: Phase,
    /// Things the user has done since the tour began; a step whose action is
    /// already done does not wait for it again.
    done: BTreeSet<Event>,
    skipped: BTreeSet<usize>,
    /// Speech lines in the project when the tour began.
    lines_at_start: Option<usize>,
    /// The step whose entry actions have run.
    entered: Option<usize>,
    /// Scroll the highlighted control into view once per step.
    scroll_pending: Cell<bool>,
    /// Shown under the step text, e.g. why PNG was chosen.
    pub note: Option<String>,
}

impl Default for Tour {
    fn default() -> Self {
        Self {
            phase: Phase::Idle,
            done: BTreeSet::new(),
            skipped: BTreeSet::new(),
            lines_at_start: None,
            entered: None,
            scroll_pending: Cell::new(false),
            note: None,
        }
    }
}

impl Tour {
    pub(crate) fn start(&mut self) {
        *self = Self {
            phase: Phase::Running(0),
            scroll_pending: Cell::new(true),
            ..Self::default()
        };
    }

    /// "Keskeytä": leaves the tour without touching the project.
    pub(crate) fn stop(&mut self) {
        *self = Self::default();
    }

    pub(crate) fn is_running(&self) -> bool {
        matches!(self.phase, Phase::Running(_))
    }

    pub(crate) fn is_finished(&self) -> bool {
        self.phase == Phase::Finished
    }

    pub(crate) fn visible(&self) -> bool {
        self.phase != Phase::Idle
    }

    pub(crate) fn dismiss_finished(&mut self) {
        if self.is_finished() {
            self.phase = Phase::Idle;
        }
    }

    pub(crate) fn index(&self) -> Option<usize> {
        match self.phase {
            Phase::Running(index) => Some(index),
            _ => None,
        }
    }

    pub(crate) fn step(&self) -> Option<Step> {
        self.index().map(|index| STEPS[index])
    }

    /// The step the user skips ahead from. Skipped steps are remembered only
    /// to say so at the end.
    pub(crate) fn skip(&mut self) {
        if let Some(index) = self.index() {
            self.skipped.insert(index);
            self.advance_from(index);
        }
    }

    pub(crate) fn skipped_count(&self) -> usize {
        self.skipped.len()
    }

    fn advance_from(&mut self, index: usize) {
        let mut next = index + 1;
        // Steps whose action already happened are passed at once.
        while next < STEPS.len() && self.done.contains(&STEPS[next].expects()) {
            next += 1;
        }
        self.phase = if next >= STEPS.len() {
            Phase::Finished
        } else {
            self.scroll_pending.set(true);
            Phase::Running(next)
        };
    }

    /// Something happened in the application. Returns true when it moved the tour on.
    pub(crate) fn notify(&mut self, event: Event) -> bool {
        let Phase::Running(index) = self.phase else {
            return false;
        };
        self.done.insert(event);
        if STEPS[index].expects() == event {
            self.advance_from(index);
            true
        } else {
            false
        }
    }

    /// Number of speech lines now; the first call is the starting point.
    pub(crate) fn observe_lines(&mut self, lines: usize) {
        match self.lines_at_start {
            None => self.lines_at_start = Some(lines),
            Some(start) if lines > start => {
                self.notify(Event::LineAdded);
            }
            Some(_) => {}
        }
    }

    /// Paints the highlight around `response` when it is the current step's control.
    pub(crate) fn mark(&self, ui: &egui::Ui, target: Target, response: &egui::Response) {
        let Some(step) = self.step().filter(|step| step.target() == target) else {
            return;
        };
        if self.scroll_pending.replace(false) {
            response.scroll_to_me(None);
        }
        let visuals = ui.visuals();
        let rect = response.rect.expand(3.0);
        let painter = ui.painter();
        painter.rect_stroke(
            rect.expand(2.0),
            5.0,
            egui::Stroke::new(3.0_f32, visuals.text_color()),
            egui::StrokeKind::Outside,
        );
        painter.rect_stroke(
            rect,
            4.0,
            egui::Stroke::new(3.0_f32, settings::warning_color(visuals)),
            egui::StrokeKind::Outside,
        );
        let hint = format!("Opastuksen seuraava vaihe: {}", step.title());
        response
            .ctx
            .accesskit_node_builder(response.id, |node| node.set_description(hint));
    }
}

/// A new folder name inside `~/Movies/Koeta Studio` for the first export, so
/// the path field is not empty. The folder is created only by the export.
pub(crate) fn suggest_export_path(home: &std::path::Path, title: &str) -> std::path::PathBuf {
    let slug: String = title
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .trim_matches('-')
        .to_lowercase();
    let slug = if slug.is_empty() {
        "animaatio".into()
    } else {
        slug
    };
    let base = home.join("Movies").join("Koeta Studio");
    let mut candidate = base.join(format!("{slug}-vienti"));
    let mut number = 2;
    while candidate.exists() {
        candidate = base.join(format!("{slug}-vienti-{number}"));
        number += 1;
    }
    candidate
}

impl Studio {
    /// Every frame: notices what the user did, runs a step's entry actions
    /// and draws the progress bar below the toolbar.
    pub(crate) fn tour_ui(&mut self, ctx: &egui::Context) {
        if !self.tour.visible() {
            return;
        }
        self.tour_observe();
        self.tour_enter_step();
        let (fill, text) = {
            let visuals = ctx.style().visuals.clone();
            (visuals.faint_bg_color, visuals.text_color())
        };
        egui::TopBottomPanel::top("tour_bar")
            .frame(
                egui::Frame::new()
                    .fill(fill)
                    .inner_margin(egui::Margin::symmetric(10, 6)),
            )
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        egui::RichText::new("Ensimmäinen animaationi")
                            .strong()
                            .color(text),
                    );
                    if let (Some(index), Some(step)) = (self.tour.index(), self.tour.step()) {
                        ui.label(format!("· vaihe {} / {}", index + 1, STEPS.len()));
                        ui.separator();
                        ui.label(egui::RichText::new(step.title()).strong());
                        ui.label(step.text());
                        if let Some(note) = &self.tour.note {
                            ui.weak(note);
                        }
                    } else {
                        ui.label(if self.tour.skipped_count() == 0 {
                            "Valmis! Ensimmäinen animaatiosi on tehty ja viety."
                        } else {
                            "Valmis! Ohitit joitakin vaiheita; voit palata niihin Aloita alusta -painikkeella."
                        });
                    }
                });
                ui.horizontal(|ui| {
                    if self.tour.is_running() {
                        if ui
                            .button("Ohita vaihe")
                            .on_hover_text("Siirry seuraavaan vaiheeseen tekemättä tätä")
                            .clicked()
                        {
                            self.tour.skip();
                        }
                        if ui
                            .button("Keskeytä opastus")
                            .on_hover_text("Sulje opastus. Työsi säilyy. Ohjeet-ikkunasta voi aloittaa uudelleen.")
                            .clicked()
                        {
                            self.tour.stop();
                            self.status = "Opastus keskeytetty. Työsi säilyi. Ohjeet-ikkunasta voit aloittaa opastuksen uudelleen.".into();
                        }
                    } else if ui
                        .button("Sulje opastus")
                        .on_hover_text("Piilota tämä palkki")
                        .clicked()
                    {
                        self.tour.dismiss_finished();
                    }
                    if ui
                        .button("Aloita alusta")
                        .on_hover_text("Palaa opastuksen ensimmäiseen vaiheeseen. Työsi ei muutu.")
                        .clicked()
                    {
                        self.tour.start();
                    }
                    if let Some(index) = self.tour.index() {
                        ui.add(
                            egui::ProgressBar::new(index as f32 / STEPS.len() as f32)
                                .desired_width(120.0),
                        )
                        .named(format!("Opastuksen eteneminen, vaihe {} / {}", index + 1, STEPS.len()));
                    }
                });
            });
    }

    /// Speech lines in the whole project.
    fn speech_line_count(&self) -> usize {
        self.script.as_ref().map_or(0, |script| {
            script
                .scenes
                .iter()
                .flat_map(|scene| &scene.events)
                .filter(|event| matches!(event, motion_script::Event::Speak { .. }))
                .count()
        })
    }

    /// Turns the application's state into tour events.
    fn tour_observe(&mut self) {
        if !self.tour.is_running() {
            return;
        }
        // Steps may be done in another order; what happened is remembered.
        if self.selected_actor.is_some() {
            self.tour.notify(Event::CharacterPicked);
        }
        let lines = self.speech_line_count();
        self.tour.observe_lines(lines);
        if !self.script_path.trim().is_empty() && !self.has_unsaved_changes() {
            self.tour.notify(Event::Saved);
        }
        if self.stage == crate::shell::Stage::Export {
            self.tour.notify(Event::ExportTabOpened);
        }
    }

    /// Entry actions: show the place where the step's control lives.
    fn tour_enter_step(&mut self) {
        let Some(index) = self.tour.index() else {
            return;
        };
        if self.tour.entered == Some(index) {
            return;
        }
        self.tour.entered = Some(index);
        self.tour.note = None;
        // Show the stage and the panel the step works in.
        use crate::shell::Stage;
        match STEPS[index] {
            Step::PickCharacter | Step::AddBlock | Step::Play | Step::AddLine => {
                self.set_stage(Stage::Preview);
            }
            Step::Export => self.set_stage(Stage::Export),
            Step::Save | Step::OpenExport => {}
        }
        // Small windows show one region at a time.
        self.dock_view = match STEPS[index] {
            Step::PickCharacter => crate::dock::View::Project,
            Step::AddBlock | Step::Play => crate::dock::View::Timeline,
            Step::AddLine | Step::Export => crate::dock::View::Inspector,
            Step::Save | Step::OpenExport => self.dock_view,
        };
        match STEPS[index] {
            Step::PickCharacter => self.show_library = true,
            Step::AddLine => {
                self.show_properties = true;
                self.inspector_tab = crate::InspectorTab::Edit;
            }
            Step::Export => {
                if self.export_path.trim().is_empty() && self.projects_dir.is_none() {
                    if let Some(home) = std::env::var_os("HOME") {
                        let title = self
                            .script
                            .as_ref()
                            .map_or(String::new(), |script| script.project.title.clone());
                        self.export_path = suggest_export_path(std::path::Path::new(&home), &title)
                            .to_string_lossy()
                            .into_owned();
                    }
                }
                let mp4 = matches!(
                    self.export_format,
                    crate::export_worker::Format::Mp4 | crate::export_worker::Format::StreamingMp4
                );
                if mp4 && !std::path::Path::new(self.ffmpeg_path.trim()).is_absolute() {
                    self.export_format = crate::export_worker::Format::Png;
                    self.tour.note = Some(
                        "MP4-kooderia ei löytynyt tältä koneelta, joten vienti tehdään kuvasarjana (PNG)."
                            .into(),
                    );
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn running() -> Tour {
        let mut tour = Tour::default();
        tour.start();
        tour
    }

    #[test]
    fn each_step_advances_from_exactly_its_own_event() {
        let order = [
            Event::CharacterPicked,
            Event::BlockAdded,
            Event::Played,
            Event::LineAdded,
            Event::Saved,
            Event::ExportTabOpened,
            Event::Exported,
        ];
        for (index, step) in STEPS.iter().enumerate() {
            assert_eq!(step.expects(), order[index]);
        }
        let mut tour = running();
        for (index, event) in order.iter().enumerate() {
            assert_eq!(tour.index(), Some(index));
            assert!(
                tour.notify(*event),
                "{event:?} did not advance step {index}"
            );
        }
        assert!(tour.is_finished());
        assert_eq!(tour.skipped_count(), 0);
    }

    #[test]
    fn another_steps_event_does_not_advance_but_is_remembered() {
        let mut tour = running();
        assert!(!tour.notify(Event::Played));
        assert_eq!(tour.index(), Some(0));
        assert!(tour.notify(Event::CharacterPicked));
        assert_eq!(tour.index(), Some(1));
        assert!(tour.notify(Event::BlockAdded));
        // Playing already happened, so that step is passed at once.
        assert_eq!(tour.step(), Some(Step::AddLine));
    }

    #[test]
    fn skipping_moves_on_and_is_reported() {
        let mut tour = running();
        tour.skip();
        assert_eq!(tour.step(), Some(Step::AddBlock));
        for _ in 0..6 {
            tour.skip();
        }
        assert!(tour.is_finished());
        assert_eq!(tour.skipped_count(), 7);
    }

    #[test]
    fn stopping_leaves_nothing_behind_and_restart_begins_again() {
        let mut tour = running();
        tour.notify(Event::CharacterPicked);
        tour.stop();
        assert!(!tour.visible() && !tour.notify(Event::BlockAdded));
        tour.start();
        assert_eq!(tour.index(), Some(0));
        assert!(!tour.notify(Event::BlockAdded));
    }

    #[test]
    fn a_new_speech_line_is_noticed_only_after_the_starting_count() {
        let mut tour = running();
        tour.observe_lines(2);
        tour.notify(Event::CharacterPicked);
        tour.notify(Event::BlockAdded);
        tour.notify(Event::Played);
        assert_eq!(tour.step(), Some(Step::AddLine));
        tour.observe_lines(2);
        assert_eq!(tour.step(), Some(Step::AddLine));
        tour.observe_lines(3);
        assert_eq!(tour.step(), Some(Step::Save));
    }

    #[test]
    fn the_suggested_export_folder_is_new_and_has_a_safe_name() {
        let home = std::env::temp_dir().join(format!("koeta-tour-{}", std::process::id()));
        let path = suggest_export_path(&home, "Ensimmäinen animaationi!");
        assert!(path.starts_with(home.join("Movies").join("Koeta Studio")));
        assert_eq!(
            path.file_name().unwrap().to_string_lossy(),
            "ensimmäinen-animaationi-vienti"
        );
        assert!(!path.exists());
        assert!(suggest_export_path(&home, "///").ends_with("animaatio-vienti"));
    }
}
