//! The properties panel on the right. What it holds depends on the stage:
//! cast and set tools, the preview editor with speech, or the export panel.
use super::*;

impl Studio {
    /// The inspector: tab strip, scrolling body and, on the export tab, the
    /// export buttons pinned under the body so they never scroll out of sight.
    pub(crate) fn inspector_region_ui(&mut self, ui: &mut egui::Ui) {
        // On a short region the tab strip scrolls with the body, so the body
        // and the pinned buttons still get room.
        let short = ui.available_height() < 420.0 * dock::text_scale(ui.style());
        if !short {
            self.inspector_header_ui(ui);
        }
        let area = ui.available_rect_before_wrap();
        let actions_height = self.export_actions_height(ui);
        let pinned = self.stage == shell::Stage::Export && area.height() > actions_height + 40.0;
        self.export_pinned = pinned;
        let body = if pinned {
            egui::Rect::from_min_max(
                area.min,
                egui::pos2(area.right(), area.bottom() - actions_height),
            )
        } else {
            area
        };
        let mut body_ui = ui.new_child(
            egui::UiBuilder::new()
                .id_salt("inspector_body")
                .max_rect(body)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        body_ui.set_clip_rect(body.intersect(ui.clip_rect()));
        // egui's default field is 280 points wide: more than an indented section
        // of a narrow panel has, which would widen everything under it.
        let field = (body.width() - 56.0 * dock::text_scale(body_ui.style())).clamp(120.0, 280.0);
        body_ui.spacing_mut().text_edit_width = field;
        // Scrolling both ways keeps a wide editor (curve editor,
        // rule tables) inside the panel instead of widening it.
        egui::ScrollArea::both()
            .id_salt(("inspector_scroll", self.stage, self.inspector_tab))
            .auto_shrink([false, false])
            .show(&mut body_ui, |ui| {
                self.reveal_focus(ui, body);
                if short {
                    self.inspector_header_ui(ui);
                }
                self.inspector_ui(ui);
            });
        if pinned {
            let actions =
                egui::Rect::from_min_max(egui::pos2(area.left(), body.bottom()), area.max);
            let mut actions_ui = ui.new_child(
                egui::UiBuilder::new()
                    .id_salt("export_actions")
                    .max_rect(actions)
                    .layout(egui::Layout::top_down(egui::Align::Min)),
            );
            actions_ui.set_clip_rect(actions.intersect(ui.clip_rect()));
            actions_ui.separator();
            self.export_actions_ui(&mut actions_ui);
        }
    }

    /// Tool tabs and the caption choice; they stay put while the tab scrolls.
    pub(crate) fn inspector_header_ui(&mut self, ui: &mut egui::Ui) {
        if !self.expert && self.inspector_tab == InspectorTab::Advanced {
            self.inspector_tab = InspectorTab::Edit;
        }
        if self.stage != shell::Stage::Preview || self.inspector_tab != InspectorTab::Edit {
            self.webcam_pose.set_context("head controls hidden");
            self.head_draft = None;
        }
        match self.stage {
            shell::Stage::Cast => {
                ui.horizontal_wrapped(|ui| {
                    for (characters, label, help) in [
                        (true, "Hahmo ja ääni", "Valitun hahmon puheääni; näyttämöllä valitaan ja vedetään hahmoja"),
                        (false, "Tausta ja lavastus", "Taustat, esineet ja kuvitustasot; näyttämöllä piirretään ja sijoitellaan"),
                    ] {
                        let selected = self.character_mode == characters;
                        if ui
                            .add(components::ActionButton::secondary(label).selected(selected))
                            .on_hover_text(help)
                            .clicked()
                            && !selected
                        {
                            self.character_mode = characters;
                            self.character_drag = None;
                            self.art_editor.reset();
                        }
                    }
                });
            }
            shell::Stage::Preview => {
                ui.horizontal_wrapped(|ui| {
                    for (tab, label) in [
                        (InspectorTab::Edit, "Muokkaa"),
                        (InspectorTab::Speech, "Puhe"),
                        (InspectorTab::Advanced, "Lisäasetukset"),
                    ] {
                        if tab == InspectorTab::Advanced && !self.expert {
                            continue;
                        }
                        let r = ui.selectable_value(&mut self.inspector_tab, tab, label);
                        a11y::tab(r, self.inspector_tab == tab);
                    }
                });
            }
            shell::Stage::Script | shell::Stage::Export => {}
        }
        // The caption override is synchronized to sequence export.
        if matches!(self.stage, shell::Stage::Preview | shell::Stage::Export) {
            if self.stage == shell::Stage::Preview {
                ui.separator();
            }
            if caption_mode_ui(ui, &mut self.caption_mode) {
                self.status = format!(
                    "Tekstitys: {}. Valinta vaikuttaa esikatseluun ja vientiin; käsikirjoitus säilyy ennallaan.",
                    caption_mode_label(self.caption_mode)
                );
            }
        }
        self.sequence_panel.set_caption_mode(self.caption_mode);
        self.sequence_panel.set_production(&self.production);
        ui.separator();
    }

    /// Character voice or set tools of the cast stage.
    fn cast_inspector_ui(&mut self, ui: &mut egui::Ui) {
        if !self.character_mode {
            ui.weak("Piirrä tai muokkaa tasoja ja sijoita taustoja ja esineitä näyttämölle.");
            self.art_inspector_ui(ui);
            return;
        }
        match &self.selected_actor {
            Some(actor) => {
                ui.label(
                    egui::RichText::new(actor)
                        .strong()
                        .size(dock::scaled(ui, 18.0)),
                );
            }
            None => {
                ui.weak("Valitse hahmo luettelosta tai näyttämöltä. Ilman valintaa ääni koskee ensimmäistä hahmoa.");
            }
        }
        self.voice_inspector_ui(ui);
        ui.weak("Uusi hahmo: Hahmonrakentaja tai Tuo SVG nukeksi vasemmalla. Kuuntele ääni vaiheessa 3 Esikatselu (Puhe).");
    }

    pub(crate) fn inspector_ui(&mut self, ui: &mut egui::Ui) {
        match self.stage {
            shell::Stage::Script => return,
            shell::Stage::Cast => return self.cast_inspector_ui(ui),
            shell::Stage::Export => return self.export_stage_ui(ui),
            shell::Stage::Preview => {}
        }
        match self.inspector_tab {
            InspectorTab::Edit => {
                ui.weak("Valitse hahmo näyttämöltä tai tapahtuma aikajanalta. Muokkaus toimii, kun toisto on pysäytetty.");
                if let Some(actor) = &self.selected_actor {
                    ui.label(
                        egui::RichText::new(actor)
                            .strong()
                            .size(dock::scaled(ui, 18.0)),
                    );
                }
                // The event editor is the most used tool, so it comes first.
                self.event_inspector_ui(ui);
                self.comments_ui(ui);
                self.rule_suggestions_ui(ui);
                principle_hints::ui(ui, self.script.as_ref(), self.scene_index);
                self.hand_props_ui(ui);
                self.screen_cues_ui(ui);
                self.camera_framing_ui(ui);
                self.speaker_framing_ui(ui);
                self.framing_warnings_ui(ui);
                self.head_controls_ui(ui);
                self.keyframe_inspector_ui(ui);
                self.swap_triggers_ui(ui);
                self.viseme_check_ui(ui);
                self.xsheet_ui(ui);
                ui.separator();
                egui::CollapsingHeader::new("Fysiikkaprofiilit ja jouset").show(ui, |ui| {
                    ui_levels::spring_profiles_ui(ui, self.expert);
                    ui.separator();
                    self.dangle_ui(ui);
                });
                // Sound effects, music and the mixer are everyday tools.
                self.cue_inspector_ui(ui);
                if self.expert {
                    ui.separator();
                    self.rule_list_ui(ui);
                    egui::CollapsingHeader::new("Rig-nivelet, säännöt ja klipit").show(ui, |ui| {
                        self.custom_rig_ui(ui);
                        self.bone_inspector_ui(ui);
                        self.rule_inspector_ui(ui);
                        self.joint_inspector_ui(ui);
                        self.clip_inspector_ui(ui);
                        self.clip_library_ui(ui);
                        self.live_clip_ui(ui);
                    });
                    egui::CollapsingHeader::new("Model sheet ja hahmotyyli").show(ui, |ui| {
                        let character = self.script.as_ref().and_then(|script| {
                            let actor = self
                                .selected_actor
                                .as_deref()
                                .or_else(|| script.characters.keys().next().map(String::as_str))?;
                            let (actor, character) = script.characters.get_key_value(actor)?;
                            Some((actor.as_str(), character.rig.as_ref()?))
                        });
                        self.model_sheet.ui(ui, character);
                    });
                    ui.weak("Kädet ja jalat: kytke näyttämöltä IK-veto ja vedä raajaa. Avaimet näkyvät aikajanan IK-raidoilla.");
                }
                ui.separator();
                ui.label(format!(
                    "Tapahtumaloki: {} tapahtumaa (raahaukset ja vapautukset, 24 kHz)",
                    self.drag_recorder.log().events.len()
                ));
                if ui
                    .add_enabled(
                        !self.drag_recorder.log().events.is_empty()
                            && !self.drag_recorder.is_dragging(),
                        egui::Button::new("Tyhjennä tapahtumaloki"),
                    )
                    .clicked()
                {
                    self.drag_recorder.clear();
                    self.status =
                        "Tapahtumaloki tyhjennetty; tallenna .kilsat säilyttääksesi muutoksen."
                            .into();
                }
            }
            InspectorTab::Speech => {
                ui.heading("Puhe ja äänet");
                components::note(
                    ui,
                    egui::RichText::new("Valitse ääni, valmistele ja kuuntele.").weak(),
                    "1. Valitse Piper suomeksi, Kokoro englanniksi tai oma WAV-äänite. 2. Valmistele kohtauksen ääni. 3. Kuuntele aikajanan Toista ääni -painikkeella.",
                );
                if self.expert {
                    let mut piper_path = self.piper_config_path.clone();
                    field(
                        ui,
                        "Piper-asetustiedosto (JSON, koko polku)",
                        &mut piper_path,
                    );
                    self.set_piper_profile(piper_path);
                    components::note(
                        ui,
                        egui::RichText::new("Suomi: Piper / fi-fi. Suun liike on arvio.").weak(),
                        "Suomi: valitse hahmolle Piper / fi-fi. Malli ja ohjelma asennetaan erikseen; asetus ei lataa niitä. Suun automaattinen liike on nimetty arvio, ei mitattu huulisynkka.",
                    );
                    let profile_idle = self.editing_idle() && !self.setup_busy;
                    ui.add_enabled_ui(profile_idle, |ui| {
                        if let Some(path) = self.piper_profile_editor.ui(ui) {
                            self.set_piper_profile(path.to_string_lossy().into_owned());
                        }
                    });
                } else {
                    components::note(
                        ui,
                        egui::RichText::new("Suun liike on arvio.").weak(),
                        "Suun automaattinen liike on nimetty arvio, ei mitattu huulisynkka.",
                    );
                }
                if let Some(preset) = self.system_inventory.ui(ui) {
                    if let Some(draft) = &mut self.voice_draft {
                        draft.voice = Some(motion_script::VoiceConfig {
                            provider: "system".into(),
                            preset,
                            language: "fi-fi".into(),
                            speed: 1.0,
                        });
                    }
                }
                if !self.direction_report.is_empty() {
                    egui::CollapsingHeader::new("Puheohjauksen ääniraportti").show(ui, |ui| {
                        ui.label(&self.direction_report);
                        if ui.button("Kopioi ääniraportti").clicked() {
                            ui.ctx().copy_text(self.direction_report.clone());
                        }
                    });
                }
                self.voice_inspector_ui(ui);
                self.dialogue_ui(ui);
                ui.add_enabled_ui(self.editing_idle() && !self.setup_busy, |ui| {
                    if ui
                        .add_enabled(
                            self.script.is_some(),
                            egui::Button::new("Valmistele kohtauksen ääni"),
                        )
                        .on_hover_text("Tekee kohtauksen kaikkien repliikkien puheen tällä koneella. Ilman tätä voit viedä pelkän liikkeen.")
                        .clicked()
                    {
                        self.prepare_scene_audio();
                    }
                });
                self.missing_speech_ui(ui);
                if let Some(preview) = &self.scene_preview {
                    ui.colored_label(
                        settings::accent_color(ui.visuals()),
                        format!(
                            "Ääni valmis · {} repliikkiä · {:.2} s",
                            preview.clips.len(),
                            fmt_ui::Num(preview.audio.duration_seconds())
                        ),
                    );
                }
                if self.expert || self.bundled_speech.is_some() {
                    egui::CollapsingHeader::new("Kokoron asennus · englanninkielinen puhe")
                        .show(ui, |ui| self.kokoro_setup_ui(ui));
                } else {
                    components::note(
                        ui,
                        egui::RichText::new("Ääni: Hahmon puheääni.").weak(),
                        "Ääni valitaan kohdasta Hahmon puheääni. Puhemoottorien asennus on asiantuntijatyökaluissa.",
                    );
                    if ui
                        .add(components::ActionButton::secondary("Näytä puheen asennus"))
                        .on_hover_text("Ottaa asiantuntijatyökalut käyttöön")
                        .clicked()
                    {
                        self.set_expert(true);
                    }
                }
                self.pronunciation_ui(ui);
                egui::CollapsingHeader::new("Valitun repliikin ääni ja aaltomuoto").show(
                    ui,
                    |ui| {
                        ui.add_enabled_ui(self.editing_idle(), |ui| self.line_preview_ui(ui));
                    },
                );
            }
            InspectorTab::Advanced => {
                ui.weak("Tekniset tarkistukset ja puheen kohdistus. Ensimmäisen hahmoliikkeen tekeminen ei tarvitse näitä asetuksia.");
                self.native_alignment_ui(ui);
                egui::CollapsingHeader::new("Metal-laitteen tarkistus")
                    .show(ui, |ui| self.gpu_check.ui(ui));
                egui::CollapsingHeader::new("Suorituskyvyn havainnot")
                    .show(ui, |ui| self.ui_metrics.ui(ui));
                egui::CollapsingHeader::new("Puheen ajonaikaiset lisäasetukset")
                    .show(ui, |ui| self.runtime_ui(ui));
                if self.diagnostics_busy {
                    ui.spinner();
                    ui.label("Tarkistetaan paikallista asennusta…");
                }
                if let Some(report) = &self.diagnostics_report {
                    egui::CollapsingHeader::new("Paikallisen asennuksen raportti")
                        .default_open(true)
                        .show(ui, |ui| match report {
                            Ok(message) => {
                                ui.label(message);
                            }
                            Err(message) => {
                                ui.colored_label(settings::error_color(ui.visuals()), message);
                            }
                        });
                }
            }
        }
    }

    fn export_stage_ui(&mut self, ui: &mut egui::Ui) {
        ui.heading("Vie video");
        self.export_ui(ui);
        self.subtitle_export_ui(ui);
        ui.separator();
        self.stem_export_ui(ui);
        ui.separator();
        self.batch_export_ui(ui);
        ui.separator();
        let enabled = !self.busy && !self.export_busy && !self.diagnostics_busy;
        if let Some(message) = self.shot_board.ui(
            ui,
            &self.source,
            self.script.as_ref(),
            &mut self.production,
            enabled,
        ) {
            self.status = message;
        }
        ui.separator();
        self.sequence_ui(ui);
    }

    /// Sound effects, music cues and the mixer of the selected scene.
    pub(crate) fn cue_inspector_ui(&mut self, ui: &mut egui::Ui) {
        let Some(script) = &self.script else {
            return;
        };
        let editable = !self.busy && !self.diagnostics_busy && !self.export_busy;
        let mut apply_cues = false;
        if let Some(scene) = script.scenes.get(self.scene_index) {
            if !self.cue_draft.as_ref().is_some_and(|(source, draft)| {
                source == &self.source
                    && draft.scene_index == self.scene_index
                    && draft.scene_id == scene.id
            }) {
                self.cue_draft = Some((
                    self.source.clone(),
                    cue_rule_editor::CueDraft::new(scene, self.scene_index),
                ));
            }
            ui.add_enabled_ui(editable, |ui| {
                egui::CollapsingHeader::new("Äänivihjeet").show(ui, |ui| {
                    ui.small("Kohtauksen tai käsikirjoituksen vaihtaminen lataa tallennetut äänivihjeet ja hylkää käyttämättömät muutokset.");
                    if let Some((_, draft)) = &mut self.cue_draft {
                        apply_cues = draft.ui(ui);
                    }
                });
            });
        }
        if apply_cues {
            self.apply_cue_draft();
        }
    }

    /// Animation rules of the screenplay.
    pub(crate) fn rule_inspector_ui(&mut self, ui: &mut egui::Ui) {
        let Some(script) = &self.script else {
            return;
        };
        let editable = !self.busy && !self.diagnostics_busy && !self.export_busy;
        let mut apply_rules = false;
        if !self
            .rule_draft
            .as_ref()
            .is_some_and(|(source, _)| source == &self.source)
        {
            self.rule_draft = Some((
                self.source.clone(),
                cue_rule_editor::RuleDraft::new(&script.rules),
            ));
        }
        ui.add_enabled_ui(editable, |ui| {
            egui::CollapsingHeader::new("Animaatiosäännöt").show(ui, |ui| {
                ui.small("Käsikirjoituksen vaihtaminen lataa tallennetut säännöt ja hylkää käyttämättömät muutokset.");
                if let Some((_, draft)) = &mut self.rule_draft {
                    apply_rules = draft.ui(ui);
                }
            });
        });
        if apply_rules {
            self.apply_rule_draft();
        }
    }
}
