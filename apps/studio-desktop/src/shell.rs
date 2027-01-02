//! The application shell: the four workflow stages, the toolbar, the stage
//! step bar and the region layout of each stage. The stage is desktop UI state
//! only; it never changes the screenplay, the project, evaluation or export.
use super::*;

/// One step of the workflow. Every tool lives in one (or more) of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) enum Stage {
    Script,
    Cast,
    /// The default: an opened project or the example is shown playing.
    #[default]
    Preview,
    Export,
}

/// Timeline height asked for while its audio section is open; the layout still
/// keeps the stage's own minimum.
const OPEN_AUDIO_TIMELINE: f32 = 270.0;
/// Extra width of the right panel in the stages whose work is the form in it.
const FORM_STAGE_EXTRA_WIDTH: f32 = 70.0;

impl Stage {
    pub(crate) const ALL: [Self; 4] = [Self::Script, Self::Cast, Self::Preview, Self::Export];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Script => "Käsikirjoitus",
            Self::Cast => "Hahmot ja paikat",
            Self::Preview => "Esikatselu",
            Self::Export => "Vienti",
        }
    }

    fn hint(self) -> &'static str {
        match self {
            Self::Script => "Vuorosanat ja uudet kohtaukset · Cmd+1",
            Self::Cast => "Hahmot, puheäänet ja taustat · Cmd+2",
            Self::Preview => "Näyttämö, aikajana ja hienosäätö · Cmd+3",
            Self::Export => "Video- ja kuvatiedostot · Cmd+4",
        }
    }

    /// The regions the stage uses.
    fn parts(self, library: bool, properties: bool) -> dock::Parts {
        match self {
            Self::Script => dock::Parts {
                left: true,
                right: false,
                timeline: false,
            },
            Self::Cast | Self::Export => dock::Parts {
                left: true,
                right: true,
                timeline: false,
            },
            Self::Preview => dock::Parts {
                left: library,
                right: properties,
                timeline: true,
            },
        }
    }

    /// Tab name of a region in the compact layout.
    fn view_label(self, view: dock::View) -> &'static str {
        match (self, view) {
            (Self::Script, dock::View::Stage) => "Kirjoitus",
            (Self::Script | Self::Cast | Self::Export, dock::View::Project) => "Projekti",
            (Self::Preview, dock::View::Project) => "Kirjasto",
            (_, dock::View::Stage) => "Näyttämö",
            (_, dock::View::Timeline) => "Aikajana",
            (Self::Export, dock::View::Inspector) => "Vienti",
            (_, dock::View::Inspector) => "Ominaisuudet",
        }
    }
}

/// Cmd+1 … Cmd+4 switch stage.
pub(crate) fn read_stage_shortcut(input: &mut egui::InputState) -> Option<Stage> {
    [
        egui::Key::Num1,
        egui::Key::Num2,
        egui::Key::Num3,
        egui::Key::Num4,
    ]
    .into_iter()
    .zip(Stage::ALL)
    .find_map(|(key, stage)| {
        input
            .consume_key(egui::Modifiers::COMMAND, key)
            .then_some(stage)
    })
}

pub(crate) const TOOLBAR_STATUS_WIDTH: f32 = 150.0;
/// Toolbar width (points, at 100 % text) that fits every command in one row.
const TOOLBAR_FULL_WIDTH: f32 = 1200.0;
/// The always visible offline chip of the toolbar.
pub(crate) const OFFLINE_CHIP: &str = "Offline · prosessori";

impl Studio {
    /// Switches the workflow stage. Unfinished canvas gestures are dropped and
    /// tools that the new stage does not show are stopped.
    pub(crate) fn set_stage(&mut self, stage: Stage) {
        if self.stage == stage {
            return;
        }
        self.flush_text_edit();
        self.cancel_timeline_drag();
        self.stage = stage;
        self.character_drag = None;
        self.art_editor.reset();
        if stage != Stage::Cast {
            self.character_mode = true;
        }
        if stage != Stage::Preview {
            self.webcam_pose.set_context("head controls hidden");
            self.head_draft = None;
            // No transport is shown elsewhere, so nothing keeps playing unseen.
            if self.scene_playing() {
                self.pause_scene();
            }
        }
        self.dock_view = dock::View::Stage;
    }

    /// Turns the expert tools on or off and remembers the choice.
    pub(crate) fn set_expert(&mut self, expert: bool) {
        if self.expert == expert {
            return;
        }
        self.flush_text_edit();
        self.expert = expert;
        self.remember_expert();
        if !expert && self.inspector_tab == InspectorTab::Advanced {
            self.inspector_tab = InspectorTab::Edit;
        }
        self.status = if expert {
            "Asiantuntijatyökalut näkyvissä: rig, säännöt, tekniset tarkistukset, puheen ajonaikaiset asetukset ja käsikirjoitusteksti.".into()
        } else {
            "Asiantuntijatyökalut piilotettu. Mitään ei poisteta projektista.".into()
        };
    }

    /// The screenplay text is an expert view of the script stage.
    pub(crate) fn shows_screenplay_text(&self) -> bool {
        self.expert && self.editor_tab
    }

    /// Opens the screenplay text, turning the expert tools on if needed.
    pub(crate) fn open_screenplay_text(&mut self) {
        self.set_expert(true);
        self.set_stage(Stage::Script);
        self.editor_tab = true;
        self.dock_view = dock::View::Stage;
    }

    /// Where each stage stands, for the step bar.
    fn stage_states(&self) -> [components::StageState<'static>; 4] {
        use components::StageState;
        let script = self.script.as_ref();
        let done = [
            script.is_some_and(|script| script.scenes.iter().any(|scene| !scene.events.is_empty())),
            script.is_some_and(|script| !script.characters.is_empty()),
            false,
            false,
        ];
        let mut states = [StageState::Upcoming; 4];
        for (index, stage) in Stage::ALL.into_iter().enumerate() {
            states[index] = if stage == self.stage {
                StageState::Current
            } else if done[index] {
                StageState::Done
            } else {
                StageState::Upcoming
            };
        }
        states
    }

    /// The first toolbar row: the four stages and the view switches.
    fn stage_row_ui(&mut self, ui: &mut egui::Ui) {
        let states = self.stage_states();
        ui.horizontal_wrapped(|ui| {
            let steps: Vec<_> = Stage::ALL
                .into_iter()
                .zip(states)
                .map(|(stage, state)| components::Stage {
                    label: stage.label(),
                    hint: stage.hint(),
                    state,
                })
                .collect();
            let responses = components::stage_bar(ui, &steps);
            for (stage, response) in Stage::ALL.into_iter().zip(&responses) {
                if stage == Stage::Export {
                    self.tour.mark(ui, tour::Target::ExportTab, response);
                }
                if response.clicked() {
                    self.set_stage(stage);
                }
            }
            ui.separator();
            let mut expert = self.expert;
            if ui
                .checkbox(&mut expert, "Asiantuntijatyökalut")
                .on_hover_text("Näyttää rig- ja sääntötyökalut, painot, Metal-tarkistuksen, suorituskyvyn, puheen ajonaikaiset asetukset ja käsikirjoitustekstin")
                .changed()
            {
                self.set_expert(expert);
            }
            if ui
                .add(
                    components::ActionButton::secondary("Projektin asetukset")
                        .selected(self.project_settings_open),
                )
                .on_hover_text("Ei tekoälyä -tila, kuvan koko ja ruutunopeus, resurssit sekä kohtausten ja hahmojen hallinta")
                .clicked()
            {
                self.project_settings_open = !self.project_settings_open;
            }
        });
    }

    /// The view switches of the stage heading: the stage tools and, in the
    /// preview, the collapsible side panels.
    pub(crate) fn stage_view_switches(&mut self, ui: &mut egui::Ui) {
        let mut switches = vec![(
            if self.character_mode {
                "Haamuruudut ja IK-ohjaimet"
            } else {
                "Kuvituksen ohje"
            },
            "Näytä tai piilota näyttämön apuvälineet",
            &mut self.show_stage_controls,
        )];
        if self.stage == Stage::Preview {
            switches.push((
                "Kirjasto",
                "Näytä tai piilota kohtaus- ja hahmoluettelo",
                &mut self.show_library,
            ));
            switches.push((
                "Ominaisuudet",
                "Näytä tai piilota muokkaus- ja puhetyökalut",
                &mut self.show_properties,
            ));
        }
        for (label, help, shown) in switches {
            if ui
                .add(components::ActionButton::secondary(label).selected(*shown))
                .on_hover_text(help)
                .clicked()
            {
                *shown = !*shown;
            }
        }
    }

    /// Project-wide settings; none of them is needed to make a first animation.
    pub(crate) fn project_settings_ui(&mut self, ctx: &egui::Context) {
        if !self.project_settings_open {
            return;
        }
        let mut open = true;
        let screen = ctx.screen_rect().size();
        a11y::window(
            ctx,
            "Projektin asetukset",
            &mut open,
            true,
            |window| {
                window
                    .default_width(360.0)
                    .max_width((screen.x - 24.0).max(200.0))
                    .max_height((screen.y * 0.85).max(160.0))
            },
            |ui| {
                self.model_policy_ui(ui);
                ui.separator();
                self.settings_ui(ui);
                self.structure_ui(ui);
                self.assets_ui(ui);
                if self.script.is_none() {
                    ui.weak("Paina Tarkista, jotta kuvan koko ja kohtausten hallinta näkyvät.");
                }
            },
        );
        self.project_settings_open = open;
    }
    pub(crate) fn workspace_ui(&mut self, ctx: &egui::Context) {
        close_menus_on_escape(ctx);
        self.window_shortcuts(ctx);
        if !self.unsaved.has_pending() {
            if let Some(stage) = ctx.input_mut(read_stage_shortcut) {
                self.set_stage(stage);
            }
        }
        self.cancel_confirmation_on_escape(ctx);
        // Only the stages that show the scene play it from the keyboard.
        if matches!(self.stage, Stage::Preview | Stage::Cast) {
            self.space_toggles_playback(ctx);
        }
        if !self.busy && !self.diagnostics_busy && document_shortcuts_enabled(ctx) {
            let redo = ctx.input_mut(|input| {
                input.consume_shortcut(&egui::KeyboardShortcut::new(
                    egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
                    egui::Key::Z,
                ))
            });
            let undo = ctx.input_mut(|input| {
                input.consume_shortcut(&egui::KeyboardShortcut::new(
                    egui::Modifiers::COMMAND,
                    egui::Key::Z,
                ))
            });
            if redo || undo {
                self.undo_edit(redo);
            }
        }
        // Cmd+S / Cmd+Shift+S / Cmd+O work in text fields too, like other Mac apps.
        if let Some(shortcut) = ctx.input_mut(file_dialog::read_shortcut) {
            self.run_shortcut(shortcut);
        }
        egui::TopBottomPanel::top("studio_toolbar")
            .min_height(48.0)
            .frame(
                egui::Frame::new()
                    .fill(toolbar_fill(&ctx.style().visuals))
                    .inner_margin(6.0),
            )
            .show(ctx, |ui| {
                // Below this width the less used commands move into "Lisää", so
                // the bar keeps to one or two rows at large zoom and text sizes.
                let scale = dock::text_scale(ui.style());
                let narrow = ui.available_width() < TOOLBAR_FULL_WIDTH * scale;
                // A tall wrapped bar scrolls instead of pushing the stage away.
                egui::ScrollArea::vertical()
                    .id_salt("toolbar_scroll")
                    .max_height((ctx.screen_rect().height() * 0.4).max(48.0))
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                self.stage_row_ui(ui);
                ui.horizontal_wrapped(|ui| {
                    if let Some(logo) = brand::logo_texture(ctx) {
                        ui.add(egui::Image::new((logo.id(), egui::vec2(28.0, 28.0))))
                            .on_hover_text(brand::APP_NAME);
                    }
                    ui.label(egui::RichText::new("KOETA STUDIO").strong().size(dock::scaled(ui, 14.0)));
                    ui.separator();
                    ui.add_enabled_ui(!self.busy && !self.diagnostics_busy, |ui| {
                        let (open_label, open_help) = if self.file_picker.is_some() {
                            ("Avaa…", "Valitse avattava .kilsat- tai YAML-tiedosto · Cmd+O")
                        } else {
                            ("Avaa", "Avaa projekti käsikirjoitustekstin tiedostopolusta (asiantuntijatyökalut) · Cmd+O")
                        };
                        if ui.button(open_label).on_hover_text(open_help).clicked() {
                            self.open_dialog();
                        }
                        let save = ui
                            .button("Tallenna")
                            .on_hover_text("Tallenna projekti annettuun polkuun; korvaa samannimisen tiedoston · Cmd+S");
                        self.tour.mark(ui, tour::Target::Save, &save);
                        if save.clicked() {
                            self.save_now();
                        }
                        if self.file_picker.is_some()
                            && !narrow
                            && ui
                                .button("Tallenna nimellä…")
                                .on_hover_text("Valitse uusi tiedostonimi ja kansio · Cmd+Shift+S")
                                .clicked()
                        {
                            self.save_as_dialog();
                        }
                        if ui
                            .button("Tarkista")
                            .on_hover_text("Tarkistaa käsikirjoituksen ja päivittää kohtaukset, hahmot ja mahdolliset virheet")
                            .clicked()
                        {
                            self.validate();
                        }
                        let pending_change = self
                            .pending_text_edit
                            .as_ref()
                            .is_some_and(|before| before != &self.source);
                        if ui
                            .add_enabled(
                                pending_change || self.history.can_undo(),
                                egui::Button::new("Kumoa"),
                            )
                            .on_hover_text("Kumoa projektin muokkaus · Cmd/Ctrl+Z")
                            .clicked()
                        {
                            self.undo_edit(false);
                        }
                        if ui
                            .add_enabled(
                                !pending_change && self.history.can_redo(),
                                egui::Button::new("Tee uudelleen"),
                            )
                            .on_hover_text("Palauta kumottu muokkaus · Cmd/Ctrl+Shift+Z")
                            .clicked()
                        {
                            self.undo_edit(true);
                        }
                        if !narrow
                            && ui
                                .button("Ääniesimerkki")
                                .on_hover_text(
                                    "Testiääniä ilman puhemallin lataamista. Ei oikeaa puhetta.",
                                )
                                .clicked()
                        {
                            self.request_discard(unsaved_guard::Action::SoundCheck);
                        }
                    });
                    if narrow {
                        let more = ui.menu_button("Lisää", |ui| {
                            let idle = !self.busy && !self.diagnostics_busy;
                            if self.file_picker.is_some()
                                && ui
                                    .add_enabled(idle, egui::Button::new("Tallenna nimellä…"))
                                    .on_hover_text("Valitse uusi tiedostonimi ja kansio · Cmd+Shift+S")
                                    .clicked()
                            {
                                self.save_as_dialog();
                                ui.close_menu();
                            }
                            if ui
                                .add_enabled(idle, egui::Button::new("Ääniesimerkki"))
                                .on_hover_text("Testiääniä ilman puhemallin lataamista. Ei oikeaa puhetta.")
                                .clicked()
                            {
                                self.request_discard(unsaved_guard::Action::SoundCheck);
                                ui.close_menu();
                            }
                            if ui.button("Ohjeet").on_hover_text("Suomenkielinen käyttöopas: mistä tehdään mitäkin").clicked() {
                                self.help_open = true;
                                ui.close_menu();
                            }
                            if ui.button("Tervetuloikkuna").on_hover_text("Aloitusikkuna: esimerkki, opastettu animaatio ja projektin avaus").clicked() {
                                self.welcome.show_window();
                                ui.close_menu();
                            }
                            if ui.button("Tietoja").on_hover_text("Versio, lisenssit ja virheraportin tallennus tiedostoon").clicked() {
                                self.about_open = true;
                                ui.close_menu();
                            }
                        });
                        more.response.on_hover_text("Harvemmin tarvittavat toiminnot: Tallenna nimellä, Ääniesimerkki, Ohjeet, Tervetuloikkuna ja Tietoja");
                    }
                    if !narrow && ui.button("Ohjeet").on_hover_text("Suomenkielinen käyttöopas: mistä tehdään mitäkin").clicked() { self.help_open = true; }
                    if !narrow && ui.button("Tietoja").on_hover_text("Versio, lisenssit ja virheraportin tallennus tiedostoon").clicked() { self.about_open = true; }
                    if ui.button("Asetukset").on_hover_text("Teema, tekstikoko, zoomaus, korkea kontrasti ja vähennetty liike · Cmd+,").clicked() { self.settings.window_open = true; }
                    // On narrow windows the right-aligned label would draw over the
                    // level picker; move it to its own row instead.
                    // `available_width` spans the whole row in a wrapping layout.
                    let remaining = ui.max_rect().right() - ui.cursor().left();
                    if remaining < TOOLBAR_STATUS_WIDTH {
                        ui.end_row();
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        // Never wraps: a one-line chip even when the row is short.
                        ui.add(
                            egui::Label::new(egui::RichText::new(OFFLINE_CHIP).weak())
                                .wrap_mode(egui::TextWrapMode::Extend),
                        )
                        .on_hover_text("Sovellus toimii ilman verkkoa ja laskee tämän koneen prosessorilla");
                    });
                });
                    });
            });
        self.refresh_status();
        self.tour_ui(ctx);
        self.docked_workspace_ui(ctx);
        studio_help::show(ctx, &mut self.help_open, &mut self.help_topic);
        self.welcome_ui(ctx);
        about::show(
            ctx,
            &mut self.about_open,
            &self.status,
            &status::scene_summary(self.script.as_ref(), self.scene_index),
            &mut self.about_saved,
        );
        self.app_settings_ui(ctx);
        self.project_settings_ui(ctx);
        // Not tied to the editor being drawn: a pending draft write survives a stage change.
        self.line_editor.save_later(ctx);
    }

    /// Status bar: severity dot, message, and progress with cancel while a job runs.
    pub(crate) fn status_bar_ui(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            // Painted, not a text glyph: the bundled fonts have no U+25CF.
            let (dot, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
            ui.painter().circle_filled(
                dot.center(),
                4.0,
                if let Some(color) = self
                    .status_tracker
                    .severity(&self.status)
                    .color(ui.visuals())
                {
                    color
                } else if self.script.is_some() {
                    theme::tokens_of(ui.visuals()).rule
                } else {
                    settings::warning_color(ui.visuals())
                },
            );
            // Long jobs report and cancel here, so the toolbar never reflows.
            let busy = self.busy || self.diagnostics_busy;
            let reserve = if busy { 260.0 } else { 0.0 };
            let text_width = (ui.available_width() - reserve).max(40.0);
            ui.allocate_ui(egui::vec2(text_width, ui.available_height()), |ui| {
                let severity = self.status_tracker.severity(&self.status);
                let shown = status::display_text(&self.status, severity);
                let mut text = egui::RichText::new(&shown);
                if let Some(color) = severity.color(ui.visuals()) {
                    text = text.color(color);
                }
                // Colour is not the only cue: the hover text and the
                // screen-reader name start with the severity.
                let spoken = format!("{}: {}", severity.label(), shown);
                ui.add(egui::Label::new(text).truncate())
                    .named(spoken.clone())
                    .on_hover_text(spoken);
            });
            if busy {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if let Some(cancel) = &self.active_cancel {
                        if cancel.is_cancelled() {
                            ui.label("Pysäytetään…");
                        } else if ui
                            .small_button(if self.export_busy {
                                "Peru vienti"
                            } else {
                                "Peru valmistelu"
                            })
                            .clicked()
                        {
                            cancel.cancel();
                            self.status = "Peruutusta pyydetty…".into();
                        }
                    }
                    if let Some(progress) = self.export_progress.filter(|_| self.export_busy) {
                        ui.monospace(format!(
                            "{} / {}",
                            progress.completed_frames, progress.total_frames
                        ));
                    }
                    ui.spinner();
                });
            }
        });
    }

    /// Places the regions with `dock::layout` and adds them in reading order,
    /// which is also the Tab order: project list, stage, inspector, timeline.
    pub(crate) fn docked_workspace_ui(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                let scale = dock::text_scale(ui.style());
                let parts = self.stage.parts(self.show_library, self.show_properties);
                let mut dock = self.dock;
                if matches!(self.stage, Stage::Cast | Stage::Export) {
                    dock.right += FORM_STAGE_EXTRA_WIDTH;
                }
                if self.audio_section_open {
                    dock.timeline = dock.timeline.max(OPEN_AUDIO_TIMELINE);
                }
                let rects = dock::layout(ui.max_rect(), &dock, self.dock_view, scale, parts);
                self.last_rects = Some(rects);
                let visuals = ui.visuals().clone();
                let side = visuals.panel_fill;
                if let Some(tabs) = rects.tabs {
                    self.dock_tabs_ui(ui, tabs, parts);
                }
                if let Some(rect) = rects.left {
                    self.project_region = rect;
                    region(ui, rect, "dock_project", side, 8.0, |ui| {
                        self.project_ui(ui)
                    });
                }
                if let Some(rect) = rects.stage {
                    let fill = if self.stage == Stage::Script {
                        side
                    } else {
                        canvas_fill(&visuals)
                    };
                    region(ui, rect, "dock_stage", fill, 6.0, |ui| {
                        egui::ScrollArea::vertical()
                            .id_salt(("viewport_scroll", self.stage == Stage::Script))
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                self.reveal_focus(ui, rect);
                                if self.stage == Stage::Script {
                                    self.script_stage_ui(ui);
                                } else {
                                    self.scene_ui(ui);
                                }
                            });
                    });
                }
                if let Some(rect) = rects.right {
                    region(ui, rect, "dock_inspector", side, 8.0, |ui| {
                        self.inspector_region_ui(ui)
                    });
                }
                if let Some(rect) = rects.timeline {
                    region(ui, rect, "dock_timeline", side, 6.0, |ui| {
                        self.timeline_ui(ui)
                    });
                }
                region(ui, rects.status, "dock_status", side, 3.0, |ui| {
                    self.status_bar_ui(ui)
                });
                self.previous_focus = ui
                    .ctx()
                    .memory(|m| m.focused())
                    .and_then(|id| ui.ctx().read_response(id).map(|r| (id, r.rect)));
                // Draggable gaps between the regions of the full layout.
                let Some(stage) = rects.stage.filter(|_| rects.tabs.is_none()) else {
                    return;
                };
                let gap = |x0: f32, x1: f32, y0: f32, y1: f32| {
                    egui::Rect::from_min_max(egui::pos2(x0, y0), egui::pos2(x1, y1))
                };
                if let Some(left) = rects.left {
                    let area = gap(left.right(), stage.left(), left.top(), left.bottom());
                    self.dock.drag_left(splitter(ui, "left", area, false));
                }
                if let Some(right) = rects.right {
                    let area = gap(stage.right(), right.left(), right.top(), right.bottom());
                    self.dock.drag_right(splitter(ui, "right", area, false));
                }
                if let Some(timeline) = rects.timeline {
                    let area = gap(
                        timeline.left(),
                        timeline.right(),
                        stage.bottom(),
                        timeline.top(),
                    );
                    self.dock
                        .drag_timeline(splitter(ui, "timeline", area, true));
                }
            });
    }

    /// Cmd+Q and Cmd+W. macOS handles Cmd+Q in its menu before the window sees
    /// the key; that and every other system quit goes through `quit_hook`. All
    /// routes end in the same unsaved-changes window as the close button.
    pub(crate) fn window_shortcuts(&mut self, ctx: &egui::Context) {
        let (quit, close) = ctx.input_mut(|input| {
            (
                input.consume_key(egui::Modifiers::COMMAND, egui::Key::Q),
                input.consume_key(egui::Modifiers::COMMAND, egui::Key::W),
            )
        });
        if quit || (close && !self.close_top_dialog()) {
            self.request_quit(ctx);
        }
    }

    /// Closes the topmost open dialog window. False when none is open.
    pub(crate) fn close_top_dialog(&mut self) -> bool {
        if self.unsaved.has_pending() {
            // The unsaved-changes window is modal: Cmd+W answers "Peruuta".
            self.answer_guard(unsaved_guard::Choice::Cancel);
            return true;
        }
        for open in [
            &mut self.welcome.open,
            &mut self.help_open,
            &mut self.about_open,
            &mut self.settings.window_open,
            &mut self.project_settings_open,
            &mut self.character_builder.open,
            &mut self.svg_import.open,
        ] {
            if *open {
                *open = false;
                return true;
            }
        }
        false
    }

    /// Quit the app, asking first when there are unsaved changes. A question
    /// already open (for example before opening another file) becomes this one.
    pub(crate) fn request_quit(&mut self, ctx: &egui::Context) {
        self.request_discard(unsaved_guard::Action::Close);
        if self.unsaved.is_closing() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    /// The tab row of the compact layout.
    pub(crate) fn dock_tabs_ui(&mut self, ui: &mut egui::Ui, rect: egui::Rect, parts: dock::Parts) {
        ui.painter().rect_filled(rect, 0.0, ui.visuals().panel_fill);
        let mut row = ui.new_child(
            egui::UiBuilder::new()
                .id_salt("dock_tabs")
                .max_rect(rect.shrink2(egui::vec2(6.0, 2.0)))
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        row.set_clip_rect(rect.intersect(ui.clip_rect()));
        row.label("Näytä:");
        let shown = parts.shown(self.dock_view);
        for view in dock::View::ALL {
            if !parts.has(view) {
                continue;
            }
            let response = row.selectable_label(shown == view, self.stage.view_label(view));
            if response.clicked() {
                self.dock_view = view;
            }
            a11y::tab(response, shown == view);
        }
    }

    /// Scenes, characters and the ways to create them. Shown at the left of
    /// every stage (the library of the preview stage).
    pub(crate) fn project_ui(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().id_salt("project_scroll").show(ui, |ui| {
            let region = self.project_region;
            self.reveal_focus(ui, region);
            self.creation_ui(ui);
            if let Some(script) = &self.script { ui.label(egui::RichText::new(&script.project.title).strong().size(dock::scaled(ui, 16.0))); }
            ui.add_space(12.0);
            ui.weak("Valitse kohtaus, vedä hahmoa ja toista alhaalta.");
            section_label(ui, "KOHTAUKSET");
            let scenes: Vec<_> = self.script.as_ref().map(|s| s.scenes.iter().enumerate()
                .map(|(i, scene)| (i, scene.id.clone(), scene.duration)).collect()).unwrap_or_default();
            if scenes.is_empty() {
                ui.label("Projektissa ei ole vielä kohtauksia.");
                if ui.button("+ Uusi kohtaus").on_hover_text("Lisää tyhjä 10 sekunnin kohtaus").clicked() {
                    self.create_empty_scene();
                }
            }
            ui.add_enabled_ui(!self.busy && !self.diagnostics_busy, |ui| {
                for (index, id, duration) in scenes {
                    if ui.selectable_label(self.scene_index == index, format!("{}     {}", direct_manipulation::scene_label(&id), fmt_ui::sec(duration, 2))).on_hover_text("Valitse kohtaus näyttämölle ja aikajanalle").clicked()
                        && self.scene_index != index
                    {
                        self.scene_index = index; self.reset_scene(); self.preview = None;
                    }
                }
            });
            ui.add_space(16.0);
            section_label(ui, "HAHMOT");
            let characters: Vec<_> = self.script.as_ref().map(|s| s.characters.iter()
                .map(|(id, c)| (id.clone(), c.asset.clone())).collect()).unwrap_or_default();
            if characters.is_empty() {
                ui.label("Projektissa ei ole vielä hahmoja. Lisää ensimmäinen hahmo.");
                if ui.button("Avaa Hahmonrakentaja").on_hover_text("Rakenna oma hahmo ja lisää se kohtaukseen").clicked() {
                    self.character_builder.open = true;
                }
            }
            for (id, asset) in characters {
                // The asset path is an internal reference; it stays as a tooltip.
                let item = ui.selectable_label(self.selected_actor.as_deref() == Some(id.as_str()), &id)
                    .on_hover_text(format!("Hahmon aineisto: {asset}"));
                self.tour.mark(ui, tour::Target::Character, &item);
                if item.clicked() {
                    self.selected_actor = Some(id); self.selected_event = None;
                }
                ui.add_space(5.0);
            }
            ui.add_space(8.0);
            section_label(ui, "UUSI HAHMO JA NÄYTTELIJÄT");
            self.character_tools_ui(ui);
            if self.script.is_none() {
                ui.label("Paina Tarkista, jotta projekti ja kohtaukset latautuvat.");
            }
            ui.add_space(16.0);
            ui.weak("Valitse hahmo listasta tai näyttämöltä. Ohjeet-painike neuvoo animoinnin.");
            if self.demo_assets.as_ref().is_some_and(|assets| {
                self.jobs.iter().any(|job| {
                    job.imported_audio.as_ref().is_some_and(|path| path.starts_with(&assets.root))
                })
            }) {
                ui.add_space(8.0);
                ui.colored_label(settings::warning_color(ui.visuals()), "SYNTEETTINEN ÄÄNIESIMERKKI");
                ui.weak("Esimerkki käyttää testiääniä ja havainnollista suun ajoitusta. Kopioi väliaikaiset resurssit ennen pysyvän projektin tallentamista.");
            }
        });
    }
}

/// Toolbar background.
pub(crate) fn toolbar_fill(visuals: &egui::Visuals) -> egui::Color32 {
    theme::tokens_of(visuals).toolbar
}

/// Draws `fill` over `rect` and runs `add` in a child ui inset by `margin`.
pub(crate) fn region(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    name: &str,
    fill: egui::Color32,
    margin: f32,
    add: impl FnOnce(&mut egui::Ui),
) {
    if rect.width() < 1.0 || rect.height() < 1.0 {
        return;
    }
    ui.painter().rect_filled(rect, 0.0, fill);
    let inner = rect.shrink(margin);
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(name)
            .max_rect(inner)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    child.set_clip_rect(inner.intersect(ui.clip_rect()));
    add(&mut child);
}

/// A draggable gap. Returns the drag distance along the dragged axis this
/// frame. It has no keyboard focus; the panels also fit without resizing.
pub(crate) fn splitter(ui: &mut egui::Ui, name: &str, rect: egui::Rect, horizontal: bool) -> f32 {
    let response = ui.interact(rect, egui::Id::new(("dock_gap", name)), egui::Sense::DRAG);
    let active = response.hovered() || response.dragged();
    if active {
        ui.ctx().set_cursor_icon(if horizontal {
            egui::CursorIcon::ResizeVertical
        } else {
            egui::CursorIcon::ResizeHorizontal
        });
    }
    let stroke = if active {
        ui.visuals().widgets.hovered.bg_stroke
    } else {
        ui.visuals().widgets.noninteractive.bg_stroke
    };
    let line = if horizontal {
        [
            egui::pos2(rect.left(), rect.center().y),
            egui::pos2(rect.right(), rect.center().y),
        ]
    } else {
        [
            egui::pos2(rect.center().x, rect.top()),
            egui::pos2(rect.center().x, rect.bottom()),
        ]
    };
    ui.painter().line_segment(line, stroke);
    if !response.dragged() {
        return 0.0;
    }
    let delta = response.drag_delta();
    if horizontal {
        delta.y
    } else {
        delta.x
    }
}

/// Every distinct screen of the shell, for the whole-window UI tests.
#[cfg(test)]
pub(crate) mod test_views {
    use super::*;

    #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
    pub(crate) struct View {
        pub stage: Stage,
        pub expert: bool,
        pub tab: InspectorTab,
        pub editor_tab: bool,
        pub characters: bool,
        pub settings: bool,
    }

    impl View {
        pub(crate) fn new(stage: Stage) -> Self {
            Self {
                stage,
                expert: false,
                tab: InspectorTab::Edit,
                editor_tab: false,
                characters: true,
                settings: false,
            }
        }

        pub(crate) fn apply(self, studio: &mut Studio) {
            studio.stage = self.stage;
            studio.expert = self.expert;
            studio.inspector_tab = self.tab;
            studio.editor_tab = self.editor_tab;
            studio.character_mode = self.characters;
            studio.project_settings_open = self.settings;
        }
    }

    pub(crate) fn all() -> Vec<View> {
        let mut views = Vec::new();
        for expert in [false, true] {
            for stage in Stage::ALL {
                let base = View {
                    expert,
                    ..View::new(stage)
                };
                views.push(base);
                match stage {
                    Stage::Script if expert => views.push(View {
                        editor_tab: true,
                        ..base
                    }),
                    Stage::Cast => views.push(View {
                        characters: false,
                        ..base
                    }),
                    Stage::Preview => {
                        views.push(View {
                            tab: InspectorTab::Speech,
                            ..base
                        });
                        if expert {
                            views.push(View {
                                tab: InspectorTab::Advanced,
                                ..base
                            });
                        }
                        views.push(View {
                            settings: true,
                            ..base
                        });
                    }
                    _ => {}
                }
            }
        }
        views
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(ctx: &egui::Context, studio: &mut Studio, events: Vec<egui::Event>) {
        let modifiers = events
            .iter()
            .find_map(|event| match event {
                egui::Event::Key { modifiers, .. } => Some(*modifiers),
                _ => None,
            })
            .unwrap_or_default();
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280.0, 720.0),
                )),
                modifiers,
                events,
                ..Default::default()
            },
            |ctx| studio.workspace_ui(ctx),
        );
    }

    fn command(key: egui::Key) -> Vec<egui::Event> {
        vec![egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::COMMAND,
        }]
    }

    #[test]
    fn command_numbers_switch_stage_without_touching_the_document() {
        let ctx = egui::Context::default();
        settings::apply(&ctx, &settings::Settings::default());
        let mut studio = Studio::default();
        studio.validate();
        let before = studio.snapshot();
        assert_eq!(studio.stage, Stage::Preview);
        frame(&ctx, &mut studio, vec![]);
        for (key, stage) in [
            (egui::Key::Num1, Stage::Script),
            (egui::Key::Num2, Stage::Cast),
            (egui::Key::Num4, Stage::Export),
            (egui::Key::Num3, Stage::Preview),
        ] {
            frame(&ctx, &mut studio, command(key));
            assert_eq!(studio.stage, stage);
            frame(&ctx, &mut studio, vec![]);
        }
        assert_eq!(studio.snapshot(), before);
        assert!(!studio.history.can_undo());
    }

    #[test]
    fn leaving_the_preview_stops_playback_and_restores_the_character_canvas() {
        let mut studio = Studio::default();
        studio.validate();
        studio.play_scene_motion();
        assert!(studio.scene_playing());
        studio.set_stage(Stage::Cast);
        assert!(!studio.scene_playing());
        studio.character_mode = false;
        studio.set_stage(Stage::Preview);
        assert!(studio.character_mode);
    }

    #[test]
    fn turning_the_expert_tools_off_leaves_no_hidden_tool_selected() {
        let mut studio = Studio::default();
        studio.validate();
        studio.open_screenplay_text();
        assert!(studio.expert && studio.shows_screenplay_text());
        studio.inspector_tab = InspectorTab::Advanced;
        studio.set_expert(false);
        assert!(!studio.shows_screenplay_text());
        assert!(studio.inspector_tab == InspectorTab::Edit);
    }
}
