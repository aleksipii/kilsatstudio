//! First-run welcome window: three plain choices for someone who has never
//! seen the program. Opening the example or starting the guided animation
//! goes through the same unsaved-changes question as every other way of
//! replacing the project.
use crate::{a11y::Named, templates, unsaved_guard, Studio};
use eframe::egui;

/// The example project that opens at first launch ("Aloita esimerkistä").
pub(crate) const EXAMPLE: &str = include_str!("../../../examples/tervetuloa.yaml");
/// Title of the project the guided first animation starts from.
const GUIDED_TITLE: &str = "Ensimmäinen animaationi";

/// Window state and the template picked for "Uusi jakso".
#[derive(Default)]
pub(crate) struct State {
    pub open: bool,
    pub template: templates::Template,
    /// Set after the window opened, so the first choice takes the keyboard focus once.
    focus_pending: bool,
}

impl State {
    pub(crate) fn show_window(&mut self) {
        self.open = true;
        self.focus_pending = true;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Choice {
    Example,
    Guided,
    OpenProject,
    /// "Älä näytä enää": remembered in the settings.
    DontShowAgain,
}

/// What the help window asks for; read by [`Studio::welcome_ui`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum HelpRequest {
    #[default]
    Welcome,
    Guided,
}

fn request_id() -> egui::Id {
    egui::Id::new("help-request")
}

/// Called by the help window's buttons.
pub(crate) fn request_from_help(ctx: &egui::Context, request: HelpRequest) {
    ctx.data_mut(|data| data.insert_temp(request_id(), request));
}

fn take_help_request(ctx: &egui::Context) -> Option<HelpRequest> {
    ctx.data_mut(|data| data.remove_temp::<HelpRequest>(request_id()))
}

/// One large choice: a clear title and a plain sentence under it.
fn choice_button(ui: &mut egui::Ui, title: &str, text: &str) -> egui::Response {
    let width = ui.available_width();
    let response = ui
        .add_sized(
            [width, 44.0],
            egui::Button::new(egui::RichText::new(title).strong().size(17.0)),
        )
        .on_hover_text(text)
        .named(title);
    ui.label(text);
    ui.add_space(8.0);
    response
}

/// Draws the window; returns the choice made this frame.
fn show(ctx: &egui::Context, state: &mut State) -> Option<Choice> {
    let mut choice = None;
    let focus = std::mem::take(&mut state.focus_pending);
    crate::a11y::window(
        ctx,
        "Tervetuloa Koeta Studioon",
        &mut state.open,
        true,
        |window| {
            window
                .id(egui::Id::new("welcome-window"))
                .default_width(520.0)
                .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        },
        |ui| {
            ui.label(
                "Koeta Studiolla tehdään animaatioita hahmoista, jotka liikkuvat ja puhuvat. \
                 Kirjoitat repliikit, lisäät liikkeitä palikoilla ja viet valmiin videon. \
                 Kaikki toimii tällä koneella ilman verkkoyhteyttä.",
            );
            ui.add_space(10.0);
            ui.label(egui::RichText::new("Mistä haluat aloittaa?").strong());
            ui.add_space(4.0);
            let first = choice_button(
                ui,
                "Aloita esimerkistä",
                "Avaa valmiin, lyhyen animaation. Katso sitä ja kokeile muuttaa jotakin.",
            );
            if focus {
                first.request_focus();
            }
            if first.clicked() {
                choice = Some(Choice::Example);
            }
            if choice_button(
                ui,
                "Tee uusi animaatio",
                "Opastettu: teet ensimmäisen animaatiosi vaihe vaiheelta ja viet sen videoksi.",
            )
            .clicked()
            {
                choice = Some(Choice::Guided);
            }
            if choice_button(
                ui,
                "Avaa projekti",
                "Jatka aiemmin tallennettua työtä tiedostosta.",
            )
            .clicked()
            {
                choice = Some(Choice::OpenProject);
            }
            ui.separator();
            ui.horizontal(|ui| {
                if ui
                    .button("Älä näytä enää")
                    .on_hover_text(
                        "Tämä ikkuna ei avaudu enää käynnistyksessä. Löydät sen Ohjeet-ikkunasta.",
                    )
                    .clicked()
                {
                    choice = Some(Choice::DontShowAgain);
                }
            });
            ui.weak("Esc sulkee ikkunan. Ohjeet-painikkeesta löydät sivun Aloita tästä.");
        },
    );
    choice
}

impl Studio {
    /// Every frame: opens requests from the help window, draws the welcome
    /// window and carries out the choice.
    pub(crate) fn welcome_ui(&mut self, ctx: &egui::Context) {
        match take_help_request(ctx) {
            Some(HelpRequest::Welcome) => self.welcome.show_window(),
            Some(HelpRequest::Guided) => self.request_discard(unsaved_guard::Action::GuidedStart),
            None => {}
        }
        let Some(choice) = show(ctx, &mut self.welcome) else {
            return;
        };
        match choice {
            Choice::Example => {
                self.welcome.open = false;
                self.request_discard(unsaved_guard::Action::Example);
            }
            Choice::Guided => {
                self.welcome.open = false;
                self.request_discard(unsaved_guard::Action::GuidedStart);
            }
            Choice::OpenProject => {
                self.welcome.open = false;
                self.open_dialog();
            }
            Choice::DontShowAgain => {
                self.welcome.open = false;
                self.settings.settings.welcome_dismissed = true;
                self.settings.mark_dirty();
                self.status =
                    "Tervetuloikkuna ei avaudu enää käynnistyksessä. Ohjeet-ikkunasta sen saa takaisin."
                        .into();
            }
        }
    }

    /// The example project of the first launch, without an undo step: it is
    /// the project the program starts with.
    pub(crate) fn start_with_example(&mut self) {
        self.adopt_new_document(EXAMPLE.to_owned());
        self.history.reset(&self.source);
        self.mark_saved();
    }

    /// "Aloita esimerkistä": opens the example; Kumoa returns to the previous project.
    pub(crate) fn open_example(&mut self) {
        if !self.editing_idle() {
            return;
        }
        self.adopt_new_document(EXAMPLE.to_owned());
        self.mark_saved();
        self.status = "Esimerkki avattu. Paina Toista liike nähdäksesi sen. Esimerkkiä ei ole tallennettu: Tallenna nimellä… tekee siitä oman kopion.".into();
    }

    /// "Tee uusi animaatio": a new empty project and the guided steps.
    pub(crate) fn start_guided_animation(&mut self) {
        if !self.editing_idle() {
            return;
        }
        match templates::build(templates::Template::Empty, GUIDED_TITLE) {
            Ok(source) => {
                self.adopt_new_document(source);
                self.tour.start();
                self.status =
                    "Opastettu animaatio alkoi. Seuraa ohjetta ruudun yläreunassa.".into();
            }
            Err(error) => self.set_error(format!("Uuden animaation luominen epäonnistui: {error}")),
        }
    }
}

/// Used by the help window to draw its two shortcut buttons.
pub(crate) fn help_buttons(ui: &mut egui::Ui) {
    ui.horizontal_wrapped(|ui| {
        if ui
            .button("Tervetuloikkuna")
            .on_hover_text("Avaa aloitusikkuna uudelleen")
            .clicked()
        {
            request_from_help(ui.ctx(), HelpRequest::Welcome);
        }
        if ui
            .button("Opastettu ensimmäinen animaatio")
            .on_hover_text("Tee ensimmäinen animaatiosi vaihe vaiheelta. Aloittaa uuden projektin.")
            .clicked()
        {
            request_from_help(ui.ctx(), HelpRequest::Guided);
        }
    });
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::tour;
    use std::time::{Duration, Instant};

    const WINDOW: egui::Vec2 = egui::vec2(1440.0, 960.0);

    fn input(events: Vec<egui::Event>, time: f64) -> egui::RawInput {
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, WINDOW)),
            // The clock moves, so scroll animations finish like on a real screen.
            time: Some(time),
            events,
            ..Default::default()
        }
    }

    /// A studio with its own egui context and a first frame already drawn.
    pub(crate) struct Harness {
        ctx: egui::Context,
        pub(crate) studio: Studio,
        actions: usize,
        time: f64,
    }

    impl Harness {
        pub(crate) fn new() -> Self {
            let ctx = egui::Context::default();
            ctx.enable_accesskit();
            crate::settings::apply(&ctx, &crate::settings::Settings::default());
            let _ = ctx.run(Default::default(), |_| {});
            let mut studio = Studio::default();
            studio.validate();
            studio.mark_saved();
            let mut harness = Self {
                ctx,
                studio,
                actions: 0,
                time: 0.0,
            };
            harness.frames(3);
            harness
        }

        fn frame(&mut self, events: Vec<egui::Event>) -> egui::FullOutput {
            let studio = &mut self.studio;
            self.time += 0.05;
            self.ctx
                .run(input(events, self.time), |ctx| studio.workspace_ui(ctx))
        }

        pub(crate) fn frames(&mut self, count: usize) -> egui::FullOutput {
            let mut output = self.frame(vec![]);
            for _ in 1..count {
                output = self.frame(vec![]);
            }
            output
        }

        /// Centre of the enabled control with this accessible name.
        pub(crate) fn find(&mut self, label: &str) -> Option<egui::Pos2> {
            // Long enough for scroll animations to settle.
            let output = self.frames(12);
            let update = output.platform_output.accesskit_update?;
            update
                .nodes
                .iter()
                .filter(|(_, node)| node.label() == Some(label) && !node.is_disabled())
                .filter_map(|(_, node)| node.bounds())
                .map(|b| egui::pos2(((b.x0 + b.x1) / 2.0) as f32, ((b.y0 + b.y1) / 2.0) as f32))
                .next()
        }

        pub(crate) fn visible_text(&mut self) -> String {
            let output = self.frames(2);
            output
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    egui::epaint::Shape::Text(text) => Some(text.galley.text().to_owned()),
                    _ => None,
                })
                .collect::<Vec<_>>()
                .join("\n")
        }

        /// One real pointer click on the control; counted as one user action.
        pub(crate) fn click(&mut self, label: &str) {
            let at = self
                .find(label)
                .unwrap_or_else(|| panic!("no enabled control named {label:?}"));
            let button = |pressed| egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            };
            self.frame(vec![egui::Event::PointerMoved(at)]);
            // Hover is resolved from the previous frame, so let it settle before pressing.
            self.frame(vec![]);
            self.frame(vec![button(true)]);
            self.frame(vec![button(false)]);
            self.frames(2);
            self.actions += 1;
        }

        fn key(&mut self, key: egui::Key) {
            let event = |pressed| egui::Event::Key {
                key,
                physical_key: Some(key),
                pressed,
                repeat: false,
                modifiers: Default::default(),
            };
            self.frame(vec![event(true)]);
            self.frame(vec![event(false)]);
            self.frames(2);
        }

        pub(crate) fn wait_for_export(&mut self) {
            let deadline = Instant::now() + Duration::from_secs(120);
            while self.studio.busy && Instant::now() < deadline {
                self.studio.poll();
                std::thread::sleep(Duration::from_millis(5));
            }
            assert!(!self.studio.busy, "{}", self.studio.status);
            self.frames(2);
        }
    }

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "koeta-onboarding-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    // ------------------------------------------------------------ example

    #[test]
    fn the_example_is_a_light_finnish_project_without_audio_files() {
        let script = motion_script::parse(EXAMPLE).unwrap();
        assert_eq!(script.project.title, "Tervetuloa");
        assert_eq!(script.scenes.len(), 2);
        assert!(!script.characters.is_empty());
        assert!(EXAMPLE.len() < 4_000, "the example stays small");
        assert!(!EXAMPLE.contains(".wav") && !EXAMPLE.contains("audio:"));
        let mut lines = 0;
        for (index, scene) in script.scenes.iter().enumerate() {
            let kinds =
                |f: fn(&motion_script::Event) -> bool| scene.events.iter().filter(|e| f(e)).count();
            assert!(kinds(|e| matches!(e, motion_script::Event::Move { .. })) > 0);
            lines += kinds(|e| matches!(e, motion_script::Event::Speak { .. }));
            for time in [0.0, scene.duration / 2.0, scene.duration - 0.05] {
                motion_scene::evaluate(&script, index, time).unwrap();
            }
        }
        assert!(lines >= 4);
        for event in script.scenes.iter().flat_map(|s| &s.events) {
            if let motion_script::Event::Speak { text, audio, .. } = event {
                assert!(audio.is_none());
                assert!(
                    text.chars().any(|c| "äöÄÖ".contains(c))
                        || text.contains("Hei")
                        || text.contains("Valitse")
                        || text.contains("Kun "),
                    "{text}"
                );
            }
        }
    }

    #[test]
    fn opening_the_example_is_one_undo_step_and_leaves_nothing_unsaved() {
        let mut harness = Harness::new();
        let before = harness.studio.source.clone();
        harness.studio.open_example();
        assert_ne!(harness.studio.source, before);
        assert_eq!(harness.studio.script.as_ref().unwrap().scenes.len(), 2);
        assert!(!harness.studio.has_unsaved_changes());
        assert!(harness.studio.script_path.is_empty());
        harness.studio.undo_edit(false);
        assert_eq!(harness.studio.source, before);
    }

    #[test]
    fn both_example_scenes_export_as_motion_only_frames() {
        let mut harness = Harness::new();
        harness.studio.open_example();
        for scene in 0..2 {
            harness.studio.scene_index = scene;
            harness.studio.reset_scene();
            {
                let script = harness.studio.script.as_mut().unwrap();
                script.project.width = 960;
                script.project.height = 540;
                script.project.fps = 2;
            }
            let root = temp_dir("example-export").join("out");
            harness.studio.export_format = crate::export_worker::Format::Png;
            harness.studio.export_path = root.to_string_lossy().into_owned();
            let before = harness.studio.source.clone();
            harness.studio.start_export(true);
            assert!(harness.studio.export_busy, "{}", harness.studio.status);
            harness.wait_for_export();
            assert!(
                harness.studio.status.starts_with("Viety pelkkä liike PNG"),
                "{}",
                harness.studio.status
            );
            assert!(root.join("frame_000000.png").is_file());
            assert_eq!(harness.studio.source, before);
            std::fs::remove_dir_all(root.parent().unwrap()).unwrap();
        }
    }

    // ------------------------------------------------------------ welcome window

    #[test]
    fn the_welcome_window_offers_three_large_choices_and_is_accessible() {
        let mut harness = Harness::new();
        harness.studio.welcome.show_window();
        let text = harness.visible_text();
        for label in [
            "Tervetuloa Koeta Studioon",
            "Aloita esimerkistä",
            "Tee uusi animaatio",
            "Avaa projekti",
            "Älä näytä enää",
        ] {
            assert!(text.contains(label), "missing {label:?} in {text}");
        }
        let output = harness.frames(2);
        let (unnamed, small) = crate::a11y::audit(&output);
        assert!(unnamed.is_empty(), "{unnamed:?}");
        assert!(small.is_empty(), "{small:?}");
        for label in ["Aloita esimerkistä", "Tee uusi animaatio", "Avaa projekti"] {
            assert!(harness.find(label).is_some(), "{label}");
        }
    }

    #[test]
    fn escape_closes_the_welcome_window_without_dismissing_it_for_good() {
        let mut harness = Harness::new();
        harness.studio.welcome.show_window();
        harness.frames(2);
        assert!(harness.studio.welcome.open);
        harness.key(egui::Key::Escape);
        assert!(!harness.studio.welcome.open);
        assert!(!harness.studio.settings.settings.welcome_dismissed);
    }

    #[test]
    fn dont_show_again_is_remembered_and_the_help_window_can_reopen_it() {
        let mut harness = Harness::new();
        harness.studio.welcome.show_window();
        harness.click("Älä näytä enää");
        assert!(!harness.studio.welcome.open);
        assert!(harness.studio.settings.settings.welcome_dismissed);
        assert!(harness.studio.settings.is_dirty());
        harness.studio.help_open = true;
        harness.click("Tervetuloikkuna");
        assert!(harness.studio.welcome.open);
    }

    #[test]
    fn the_example_choice_opens_the_example() {
        let mut harness = Harness::new();
        harness.studio.welcome.show_window();
        harness.click("Aloita esimerkistä");
        assert!(!harness.studio.welcome.open);
        assert_eq!(
            harness.studio.script.as_ref().unwrap().project.title,
            "Tervetuloa"
        );
    }

    #[test]
    fn the_guided_choice_starts_a_new_project_and_the_tour() {
        let mut harness = Harness::new();
        harness.studio.welcome.show_window();
        harness.click("Tee uusi animaatio");
        assert!(!harness.studio.welcome.open);
        assert_eq!(
            harness.studio.script.as_ref().unwrap().project.title,
            "Ensimmäinen animaationi"
        );
        assert_eq!(harness.studio.tour.step(), Some(tour::Step::PickCharacter));
        // A Finnish line typed here must not be read by an English voice, and
        // the only scene must not be called "Kohtaus 2".
        let script = harness.studio.script.as_ref().unwrap();
        for character in script.characters.values() {
            assert_eq!(character.voice.as_ref().unwrap().language, "fi-fi");
        }
        assert_eq!(script.scenes[0].id, "scene_1");
    }

    #[test]
    fn choices_that_would_drop_unsaved_work_ask_first() {
        let mut harness = Harness::new();
        harness.studio.mark_unsaved();
        harness.studio.welcome.show_window();
        harness.click("Aloita esimerkistä");
        assert!(harness.studio.unsaved.has_pending());
        assert_ne!(
            harness.studio.script.as_ref().unwrap().project.title,
            "Tervetuloa"
        );
    }

    // ------------------------------------------------------------ guided animation

    #[test]
    fn the_guided_animation_runs_from_real_actions_to_an_export() {
        let dir = temp_dir("tour");
        let mut harness = Harness::new();
        harness.studio.start_guided_animation();
        harness.frames(3);
        harness.actions = 0;
        let step = |h: &Harness| h.studio.tour.step();
        assert_eq!(step(&harness), Some(tour::Step::PickCharacter));

        // 1. Pick a character from the list.
        harness.click("EMMA");
        assert_eq!(step(&harness), Some(tour::Step::AddBlock));

        // Pressing the wrong control does not advance.
        harness.click("Toista liike");
        assert_eq!(step(&harness), Some(tour::Step::AddBlock));

        // 2. Click a block in the palette.
        harness.click("Vilkutus");
        // Playing already happened, so the tour moves straight to the line.
        assert_eq!(step(&harness), Some(tour::Step::AddLine));

        // 4. Add a speech line through the event menu.
        harness.click("+ Tapahtuma");
        harness.click("Repliikki");
        assert!(harness.studio.inserting_event, "{}", harness.studio.status);
        assert_eq!(step(&harness), Some(tour::Step::AddLine));
        harness.click("Käytä");
        assert_eq!(
            step(&harness),
            Some(tour::Step::Save),
            "{}",
            harness.studio.status
        );

        // 5. Save under a name (the file panel itself is a native dialog).
        harness.studio.script_path = dir.join("animaationi.yaml").to_string_lossy().into_owned();
        harness.click("Tallenna");
        assert!(
            dir.join("animaationi.yaml").is_file(),
            "{}",
            harness.studio.status
        );
        assert_eq!(step(&harness), Some(tour::Step::OpenExport));

        // 6. Open the export tab.
        harness.click("4 Vienti, tulossa");
        assert!(harness.studio.stage == crate::shell::Stage::Export);
        assert_eq!(step(&harness), Some(tour::Step::Export));
        // The folder is suggested and, without FFmpeg, PNG frames are chosen.
        harness.frames(2);
        assert!(harness.studio.export_format == crate::export_worker::Format::Png);

        // 7. Export (a small, short render keeps the test quick).
        {
            let script = harness.studio.script.as_mut().unwrap();
            script.project.width = 960;
            script.project.height = 540;
            script.project.fps = 2;
        }
        let out = dir.join("video");
        harness.studio.export_path = out.to_string_lossy().into_owned();
        harness.click("Vie pelkkä liike (äänetön)");
        harness.wait_for_export();
        assert!(
            harness.studio.tour.is_finished(),
            "{}",
            harness.studio.status
        );
        assert!(out.join("frame_000000.png").is_file());
        assert!(harness
            .visible_text()
            .contains("Valmis! Ensimmäinen animaatiosi"));
        eprintln!("opastettu animaatio: {} napsautusta", harness.actions);
        assert!(harness.actions <= 12, "{}", harness.actions);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_tour_can_be_skipped_stopped_and_restarted_while_other_work_continues() {
        let mut harness = Harness::new();
        harness.studio.start_guided_animation();
        harness.frames(3);
        harness.click("Ohita vaihe");
        assert_eq!(harness.studio.tour.step(), Some(tour::Step::AddBlock));
        // Work outside the tour is not blocked: add a scene meanwhile.
        harness.click("+ Uusi kohtaus");
        assert_eq!(harness.studio.script.as_ref().unwrap().scenes.len(), 2);
        assert_eq!(harness.studio.tour.step(), Some(tour::Step::AddBlock));
        harness.click("Aloita alusta");
        assert_eq!(harness.studio.tour.step(), Some(tour::Step::PickCharacter));
        let source = harness.studio.source.clone();
        harness.click("Keskeytä opastus");
        assert!(!harness.studio.tour.visible());
        assert_eq!(
            harness.studio.source, source,
            "stopping leaves the project alone"
        );
        assert!(harness.find("Ohita vaihe").is_none());
    }

    #[test]
    fn the_highlighted_control_is_described_for_screen_readers() {
        let mut harness = Harness::new();
        harness.studio.start_guided_animation();
        let output = harness.frames(3);
        let update = output.platform_output.accesskit_update.unwrap();
        let described: Vec<_> = update
            .nodes
            .iter()
            .filter(|(_, node)| {
                node.description()
                    .is_some_and(|d| d.starts_with("Opastuksen seuraava vaihe"))
            })
            .filter_map(|(_, node)| node.label().map(str::to_owned))
            .collect();
        assert!(
            described.contains(&"EMMA".to_owned()) || described.contains(&"ALEX".to_owned()),
            "{described:?}"
        );
    }
}
