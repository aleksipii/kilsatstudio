//! Detached character voice settings, committed only through an explicit Apply.
use crate::a11y::Named;
use eframe::egui;
use motion_script::{Script, VoiceConfig};

pub struct Draft {
    pub actor: String,
    pub voice: Option<VoiceConfig>,
}

impl Draft {
    pub fn new(script: &Script, actor: &str) -> Option<Self> {
        Some(Self {
            actor: actor.to_owned(),
            voice: script.characters.get(actor)?.voice.clone(),
        })
    }

    /// Request application; the caller validates and commits the document.
    pub fn ui(&mut self, ui: &mut egui::Ui, expert: bool) -> bool {
        ui.label(format!("Hahmon ääni: {}", self.actor));
        let mut enabled = self.voice.is_some();
        if ui
            .checkbox(&mut enabled, "Käytä paikallista puheääntä")
            .changed()
        {
            self.voice = enabled.then(default_voice);
        }
        if let Some(voice) = &mut self.voice {
            let before = voice.provider.clone();
            ui.label("Puhemoottori");
            egui::ComboBox::from_id_salt("Puhemoottori")
                .selected_text(match voice.provider.as_str() {
                    "kokoro" => "Kokoro · englanti",
                    "piper" => "Piper · suomi",
                    "system" => "macOS · yksityinen esikatselu",
                    other => other,
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut voice.provider, "kokoro".into(), "Kokoro · englanti");
                    ui.selectable_value(&mut voice.provider, "piper".into(), "Piper · suomi");
                    ui.selectable_value(
                        &mut voice.provider,
                        "system".into(),
                        "macOS · yksityinen esikatselu",
                    );
                })
                .response
                .named("Puhemoottori");
            if before != voice.provider {
                match voice.provider.as_str() {
                    "piper" => {
                        voice.language = "fi-fi".into();
                        voice.preset = "piper_harri".into();
                    }
                    "system" => {
                        voice.language = "fi-fi".into();
                        voice.preset.clear();
                    }
                    _ => {
                        voice.language = "en-us".into();
                        voice.preset = "af_heart".into();
                    }
                }
            }
            if expert {
                ui.label("Äänen tunnus (asennettava erikseen)");
                ui.add(crate::a11y::line(&mut voice.preset).char_limit(128))
                    .named("Äänen tunnus");
            }
            if voice.provider == "piper" {
                ui.label("Suomenkielinen ääni");
                egui::ComboBox::from_id_salt("Suomenkielinen ääni")
                    .selected_text(
                        motion_tts::finnish_voice(&voice.preset)
                            .map_or(voice.preset.as_str(), |v| v.label),
                    )
                    .show_ui(ui, |ui| {
                        for option in motion_tts::FINNISH_VOICES {
                            ui.selectable_value(
                                &mut voice.preset,
                                option.preset.into(),
                                option.label,
                            );
                        }
                    })
                    .response
                    .named("Suomenkielinen ääni");
                ui.small("Kaikki suomenkieliset äänet ovat saman Piper-puhujan (Harri) sävelkorkeusmuunnelmia, eivät eri puhujia.");
            }
            if voice.provider == "kokoro" {
                ui.horizontal_wrapped(|ui| {
                    for preset in ["af_heart", "am_michael"] {
                        if ui
                            .button(preset)
                            .on_hover_text(if preset == "af_heart" {
                                "Englanninkielinen naisääni (Kokoro)"
                            } else {
                                "Englanninkielinen miesääni (Kokoro)"
                            })
                            .clicked()
                        {
                            voice.preset = preset.into();
                        }
                    }
                });
                ui.label("Kieli");
                egui::ComboBox::from_id_salt("Kieli")
                    .selected_text(match voice.language.as_str() {
                        "en-us" => "Englanti (USA)",
                        "en-gb" => "Englanti (Britannia)",
                        other => other,
                    })
                    .show_ui(ui, |ui| {
                        for (language, label) in [
                            ("en-us", "Englanti (USA)"),
                            ("en-gb", "Englanti (Britannia)"),
                        ] {
                            ui.selectable_value(&mut voice.language, language.into(), label);
                        }
                    })
                    .response
                    .named("Kieli");
            } else {
                ui.label("Kieli: suomi (fi-fi)");
                if voice.provider == "system" {
                    ui.colored_label(crate::settings::warning_color(ui.visuals()),"Vain yksityinen esikatselu. Valitse asennettu ääni Puhe-välilehden hakutoiminnolla.");
                } else if expert {
                    ui.weak("Anna Piper-asetustiedoston polku Puhe-välilehdellä (asiantuntijatyökalut). Sovellus ei lataa mallia eikä myönnä julkaisuoikeuksia.");
                }
            }
            ui.horizontal_wrapped(|ui| {
                ui.label("Puheen nopeus");
                ui.add(
                    egui::DragValue::new(&mut voice.speed)
                        .range(0.5..=2.0)
                        .speed(0.05),
                )
                .named("Puheen nopeus");
            });
            ui.small("Valitun äänen tiedostojen pitää olla asennettuina paikallisesti. Tämä muokkain ei lataa malleja tai ääniä.");
            ui.small(crate::event_editor::VOICE_NOTE);
        } else {
            ui.small("Voit poistaa puheäänen käytöstä, kun kaikilla hahmon repliikeillä on tuotu äänite.");
        }
        ui.small("Käytä tarkistaa koko käsikirjoituksen. YAML-muotoilu yhtenäistetään ja kommentit poistuvat. Kumoa palauttaa aiemman käsikirjoituksen.");
        ui.button("Käytä ääniasetuksia")
            .on_hover_text(
                "Ottaa valitun puheäänen käyttöön tälle hahmolle. Kumoa peruu muutoksen.",
            )
            .clicked()
    }
}

fn default_voice() -> VoiceConfig {
    VoiceConfig {
        provider: "kokoro".into(),
        preset: "af_heart".into(),
        language: "en-us".into(),
        speed: 1.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn script() -> Script {
        motion_script::parse(
            "characters:\n  EMMA:\n    asset: characters/emma\n    voice:\n      provider: kokoro\n      preset: af_heart\n      language: en-us\n      speed: 1.0\nscenes: []\n",
        )
        .expect("valid voice fixture")
    }

    #[test]
    fn editing_or_disabling_draft_preserves_source_voice() {
        let script = script();
        let mut draft = Draft::new(&script, "EMMA").unwrap();
        draft.voice.as_mut().unwrap().preset = "am_michael".into();
        assert_eq!(
            script.characters["EMMA"].voice.as_ref().unwrap().preset,
            "af_heart"
        );
        draft.voice = None;
        assert!(script.characters["EMMA"].voice.is_some());
        assert!(Draft::new(&script, "MISSING").is_none());
    }

    #[test]
    fn character_without_voice_remains_disabled_in_draft() {
        let mut script = script();
        script.characters.get_mut("EMMA").unwrap().voice = None;
        assert!(Draft::new(&script, "EMMA").unwrap().voice.is_none());
    }
}
