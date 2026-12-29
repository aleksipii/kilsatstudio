//! Stage 1: writing the dialogue, building from a story and, for experts, the
//! MotionScript text.
use super::*;

impl Studio {
    /// The centre of the script stage.
    pub(crate) fn script_stage_ui(&mut self, ui: &mut egui::Ui) {
        ui.heading("Käsikirjoitus");
        if self.expert {
            let previous = self.editor_tab;
            ui.horizontal(|ui| {
                for (text, label) in [(false, "Vuorosanat"), (true, "MotionScript")] {
                    let r = ui.selectable_value(&mut self.editor_tab, text, label);
                    a11y::tab(r, self.editor_tab == text);
                }
            });
            if previous != self.editor_tab {
                self.flush_text_edit();
            }
            ui.separator();
        }
        self.save_history_ui(ui);
        if self.shows_screenplay_text() {
            self.screenplay_text_ui(ui);
            return;
        }
        if self.script.is_none() {
            components::card(ui, false, |ui| {
                ui.label("Käsikirjoitusta ei ole tarkistettu, joten kohtaukset eivät näy.");
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add(components::ActionButton::secondary("Tarkista käsikirjoitus"))
                        .on_hover_text("Sama kuin yläpalkin Tarkista")
                        .clicked()
                    {
                        self.validate();
                    }
                    if !self.expert
                        && ui
                            .add(components::ActionButton::secondary("Näytä käsikirjoitusteksti"))
                            .on_hover_text("Ottaa asiantuntijatyökalut käyttöön ja avaa tekstin virhekohdan korjaamista varten")
                            .clicked()
                    {
                        self.open_screenplay_text();
                    }
                });
            });
            ui.add_space(theme::SPACE_3);
        }
        components::card(ui, false, |ui| {
            ui.set_width(ui.available_width());
            self.line_editor_ui(ui);
        });
        ui.add_space(theme::SPACE_3);
        components::card(ui, false, |ui| {
            ui.set_width(ui.available_width());
            self.quick_start_ui(ui);
            self.controlled_actions_ui(ui);
        });
        ui.add_space(theme::SPACE_3);
        components::card(ui, false, |ui| {
            ui.set_width(ui.available_width());
            self.story_ui(ui);
        });
        ui.add_space(theme::SPACE_3);
        ui.horizontal_wrapped(|ui| {
            ui.weak("Seuraavaksi:");
            if ui
                .add(components::ActionButton::secondary(
                    "Valitse hahmot ja paikat",
                ))
                .on_hover_text("Siirry vaiheeseen 2 · Cmd+2")
                .clicked()
            {
                self.set_stage(shell::Stage::Cast);
            }
            if ui
                .add(components::ActionButton::secondary("Katso esikatselussa"))
                .on_hover_text("Siirry vaiheeseen 3 · Cmd+3")
                .clicked()
            {
                self.set_stage(shell::Stage::Preview);
            }
        });
    }

    pub(crate) fn quick_start_ui(&mut self, ui: &mut egui::Ui) {
        egui::CollapsingHeader::new("Luo animaatio vuorosanoista")
            .default_open(false)
            .show(ui, |ui| {
                ui.label("1. Kirjoita yksi vuorosana riville");
                let actors = self.script.as_ref().map(|script| {
                    script.characters.keys().cloned().collect::<Vec<_>>().join(", ")
                }).unwrap_or_default();
                ui.weak(format!("HAHMO: vuorosana · {actors}"));
                let idle = !self.busy && !self.diagnostics_busy && !self.export_busy && !self.setup_busy && self.story_pending.is_none();
                self.story_cancel_ui(ui);
                ui.add_enabled_ui(idle, |ui| {
                    ui.add(egui::TextEdit::multiline(&mut self.quick_start.dialogue)
                        .desired_rows(6).desired_width(f32::INFINITY).char_limit(16_000)).named("Vuorosanat");
                    ui.horizontal(|ui| {
                        ui.label("Sekuntia per vuorosana");
                        ui.add(egui::DragValue::new(&mut self.quick_start.seconds_per_line)
                            .range(1.0..=30.0).speed(0.5)).named("Sekuntia per vuorosana");
                    });
                    ui.weak("Ajoitus on luonnos. Pitkä repliikki tarvitsee lisää aikaa. Nykyiset kohtaukset säilyvät; Kumoa poistaa uuden kohtauksen.");
                    if ui.button("Luo kohtaus vuorosanoista").on_hover_text("Lisää vuorosanoista uuden kohtauksen. Kumoa poistaa sen.").clicked() {
                        self.create_dialogue_scene();
                    }
                    ui.weak(format!(
                        "Automaattiohjaus: enintään 2 puhujaa, {} vuorosanaa ja {} sekuntia. Tunne voidaan merkitä: EMMA[happy]: Hei! Tarkista arvioitu ajoitus puheesta.",
                        motion_script::auto_direction::MAX_LINES,
                        motion_script::auto_direction::MAX_DURATION_SAMPLES / motion_script::auto_direction::SAMPLE_RATE,
                    ));
                    if ui.button("Automaattiohjaa luonnos (arvioitu puhe)").on_hover_text("Tekee otokset ja ajoituksen arvioidulla puheen kestolla").clicked() {self.auto_direct_dialogue();}
                    ui.weak("Puheohjaus käyttää oikeita WAV-kestoja, lisää reaktio-otoksia ja säilyttää muokattavan lähteen. Valitse hahmojen äänet vaiheessa 2 Hahmot ja paikat.");
                    if self.direction_imports_for!=self.quick_start.dialogue {self.direction_imports.clear();self.direction_imports_for=self.quick_start.dialogue.clone();}
                    egui::CollapsingHeader::new("Omat WAV-äänet repliikeille (valinnainen)").show(ui,|ui|{
                        let picker=self.file_picker.filter(|_|self.automatic_paths());
                        if let Some(script)=&self.script {match motion_script::auto_direction::parse_dialogue(&self.quick_start.dialogue,script){
                            Ok(lines)=>{for line in lines{
                                ui.label(format!("Rivi {} · {}: {}",line.source_line,line.actor,line.text));
                                let path=self.direction_imports.entry(line.source_line).or_default();
                                if let Some(picker)=picker {
                                    ui.horizontal_wrapped(|ui|{
                                        if ui.button("Valitse äänite…").named(format!("Valitse äänite riville {}",line.source_line)).clicked(){
                                            if let Some(chosen)=picker(file_dialog::Purpose::Audio,path){*path=chosen.to_string_lossy().into_owned();}
                                        }
                                        if !path.is_empty(){
                                            ui.label(projects::file_name(Path::new(path.as_str())));
                                            if ui.button("Poista äänite").clicked(){path.clear();}
                                        }
                                    });
                                } else {
                                    ui.add(crate::a11y::line(path).hint_text("WAV-polku tai tyhjä: käytä hahmon puheääntä")).named(format!("Rivin {} WAV-polku", line.source_line));
                                }
                            }},
                            Err(error)=>{ui.weak(error);}
                        }}
                        ui.weak("Tuodun WAVin on oltava 24 kHz mono PCM16. Vuorosanojen muuttaminen tyhjentää nämä sidonnat.");
                    });
                    if ui.button("Ohjaa oikean puheen mukaan").on_hover_text("Tekee puheen tällä koneella ja ajoittaa otokset sen mukaan").clicked(){self.start_measured_direction();}
                });
                ui.separator();
                ui.label("2. Valmistele puhe");
            ui.weak("Valitse vaiheessa 2 Hahmot ja paikat hahmon ääni: Piper suomeksi, Kokoro englanniksi tai oma WAV-äänite.");
                ui.add_enabled_ui(idle && self.script.is_some(), |ui| {
                    if ui.button("Valmistele kohtauksen ääni").on_hover_text("Tekee kohtauksen kaikkien repliikkien puheen tällä koneella").clicked() {
                        self.prepare_scene_audio();
                    }
                });
                if self.scene_preview.is_some() {
                    ui.label("Ääni valmis. Kuuntele Esikatselussa Toista ääni -painikkeella.");
                }
                ui.label("3. Tallenna projekti");
                if !self.automatic_paths() {
                    field(ui, "Projektikansio (koko polku)", &mut self.project_root);
                    field(ui, "Projektitiedosto (.kilsat, projektikansion sisällä). Tallennus korvaa tiedoston.", &mut self.script_path);
                } else if self.script_path.trim().is_empty() {
                    ui.weak("Projekti saa oman kansion Dokumentit-kansion Koeta Studio -kansioon. Mitään ei korvata.");
                } else {
                    ui.weak(format!("Tiedosto: {}", projects::file_name(Path::new(&self.script_path))));
                }
                ui.add_enabled_ui(idle, |ui| {
                    if ui.button("Tallenna projekti").on_hover_text("Tallentaa projektin · Cmd+S").clicked() {
                        self.save_now();
                    }
                });
                if ui.button("Avaa videon vienti").on_hover_text("Siirry vaiheeseen 4 Vienti").clicked() {
                    self.set_stage(shell::Stage::Export);
                    self.export_format = if Path::new(self.ffmpeg_path.trim()).is_absolute() {
                        export_worker::Format::Mp4
                    } else {
                        export_worker::Format::Png
                    };
                }
            });
    }
    /// The MotionScript text with its own error jump and formatting.
    fn screenplay_text_ui(&mut self, ui: &mut egui::Ui) {
        ui.weak("MotionScript: englanninkielinen YAML. Paina Tarkista muokkauksen jälkeen.");
        ui.add_enabled_ui(!self.busy && !self.diagnostics_busy, |ui| {
            field(ui, "YAML- tai .kilsat-tiedoston koko polku. Tallennus korvaa tiedoston.", &mut self.script_path);
            ui.add_space(6.0);
            let editor_id = egui::Id::new("screenplay_editor");
            ui.horizontal(|ui| {
                if ui.button("Muotoile").on_hover_text(
                    "Kirjoittaa YAMLin yhtenäiseen muotoon: osiot omille riveilleen ja lyhyet avainkehykset yhdelle riville. Data ei muutu; tiedoston alun ja osioiden yläpuolen kommentit säilyvät.",
                ).clicked() {
                    self.format_source();
                }
                if let Some((line, column)) = self.source_error {
                    if ui.button(format!("Siirry virheeseen: rivi {line}, sarake {column}")).clicked() {
                        let index = script_editor::char_index(&self.source, line, column);
                        script_editor::place_cursor(ui.ctx(), editor_id, index);
                    }
                }
                ui.weak(format!("{} riviä", self.source.lines().count()));
            });
            let before = self.source.clone();
            let mut layouter = script_editor::layouter;
            let response = ui.add(egui::TextEdit::multiline(&mut self.source)
                .id(editor_id)
                .desired_rows(32).desired_width(f32::INFINITY).char_limit(MAX_SOURCE_BYTES)
                .font(egui::TextStyle::Monospace).code_editor().lock_focus(false).layouter(&mut layouter)).named("MotionScript-käsikirjoitus");
            if response.changed()
            {
                self.source_error = None;
                if self.pending_text_edit.is_none() { self.pending_text_edit = Some(before); }
                self.alignment.clear(); self.scene_alignment.clear();
                self.stop_playback(); self.invalidate_keeping_preview(); self.jobs.clear(); self.preview = None;
                self.status = "Käsikirjoitus muuttui ja esikatselu on vanhentunut; paina Tarkista ennen äänen valmistelua tai vientiä.".into();
            }
            if response.lost_focus() { self.flush_text_edit(); }
        });
    }
}
