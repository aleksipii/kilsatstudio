//! Correcting how a name is said, without editing YAML. Edits the project's
//! `pronunciations:` map as one undo step. Speech is cached by the text the
//! voice reads, so only lines whose spoken text changes are made again.
use super::*;
use crate::a11y::Named;
use motion_script::{respell, respelling, valid_spoken, valid_word, Event, Script, SAY_PREFIX};
use std::collections::BTreeMap;

#[derive(Default)]
pub(crate) struct State {
    word: String,
    spoken: String,
}

/// What a change of the map does to the spoken lines.
#[derive(Debug, Default, PartialEq)]
struct Effect {
    /// Lines the voice will read differently.
    changed: usize,
    /// Lines that would change but play their own audio file.
    recorded: usize,
    /// Some changed line uses a Finnish voice, which has no request cache.
    finnish: bool,
}

fn effect(script: &Script, after: &BTreeMap<String, String>) -> Effect {
    let mut effect = Effect::default();
    for scene in &script.scenes {
        for event in &scene.events {
            let Event::Speak {
                actor, text, audio, ..
            } = event
            else {
                continue;
            };
            if respell(&script.pronunciations, text) == respell(after, text) {
                continue;
            }
            if audio.is_some() {
                effect.recorded += 1;
            } else {
                effect.changed += 1;
                effect.finnish |= script
                    .characters
                    .get(actor)
                    .and_then(|c| c.voice.as_ref())
                    .is_some_and(|v| v.language.starts_with("fi"));
            }
        }
    }
    effect
}

fn effect_text(effect: &Effect) -> String {
    let mut parts = Vec::new();
    parts.push(match effect.changed {
        0 => "Yhdenkään syntetisoitavan repliikin puhe ei muutu.".to_string(),
        1 => "1 repliikin puhe muuttuu.".to_string(),
        n => format!("{n} repliikin puhe muuttuu."),
    });
    if effect.recorded > 0 {
        let lines = match effect.recorded {
            1 => "1 repliikki".to_string(),
            n => format!("{n} repliikkiä"),
        };
        parts.push(format!(
            "Ääntämistä ei voi muuttaa äänitiedostosta: {lines} käyttää omaa äänitiedostoaan ja kuulostaa samalta."
        ));
    }
    if effect.finnish {
        parts.push(
            "Suomenkieliset äänet tekevät puheen jokaisella valmistelulla uudelleen; muiden repliikkien teksti ei muutu."
                .into(),
        );
    }
    parts.join(" ")
}

/// The word as a map key, or why it cannot be one.
fn key(word: &str) -> Result<String, &'static str> {
    let key = word.trim().to_lowercase();
    if valid_word(&key) {
        Ok(key)
    } else {
        Err("Kirjoita yksi sana: kirjaimia, sisällä voi olla heittomerkki tai yhdysviiva.")
    }
}

impl Studio {
    pub(crate) fn pronunciation_ui(&mut self, ui: &mut egui::Ui) {
        egui::CollapsingHeader::new("Ääntäminen")
            .id_salt("pronunciations")
            .show(ui, |ui| self.pronunciation_body(ui));
    }

    fn pronunciation_body(&mut self, ui: &mut egui::Ui) {
        let Some(script) = &self.script else {
            ui.weak("Tarkista käsikirjoitus ensin.");
            return;
        };
        let idle = self.editing_idle() && !self.setup_busy;
        ui.weak("Kirjoita nimi niin kuin ääni sen pitäisi lukea. Tekstitykset säilyvät ennallaan. Vain koko sana vaihtuu, joten taivutusmuodot (esim. Ainon) lisätään erikseen. Kuuntele tulos: ääni voi silti painottaa toisin.");
        let state = &mut self.pronunciation;
        ui.label("Sana tai nimi");
        ui.add(a11y::line(&mut state.word).char_limit(64))
            .named("Äännettävä sana tai nimi");
        ui.label("Lausutaan näin");
        ui.add(a11y::line(&mut state.spoken).char_limit(64))
            .named("Lausutaan näin");
        let spoken = state.spoken.trim().to_string();
        let word = key(&state.word);
        let value = format!("{SAY_PREFIX} {spoken}");
        let reason = match &word {
            _ if !idle => Some("Odota, että käynnissä oleva työ valmistuu."),
            Err(reason) => Some(*reason),
            Ok(_) if !valid_spoken(&spoken) => {
                Some("Kirjoita lausuasu pelkillä kirjaimilla, väleillä ja yhdysviivoilla.")
            }
            Ok(word) if script.pronunciations.get(word) == Some(&value) => {
                Some("Tämä ääntäminen on jo käytössä.")
            }
            Ok(_) => None,
        };
        if let (Ok(word), true) = (&word, valid_spoken(&spoken)) {
            let mut after = script.pronunciations.clone();
            after.insert(word.clone(), value.clone());
            ui.weak(effect_text(&effect(script, &after)));
        }
        let entries: Vec<(String, String)> = script
            .pronunciations
            .iter()
            .map(|(w, v)| (w.clone(), v.clone()))
            .collect();
        let mut change = None;
        if ui
            .add(components::ActionButton::secondary("Käytä ääntämistä").disabled(reason))
            .on_hover_text("Yksi Kumoa-askel")
            .clicked()
        {
            if let Ok(word) = word {
                change = Some((word, Some(value)));
            }
        }
        for (word, value) in entries {
            ui.horizontal_wrapped(|ui| {
                match respelling(&value) {
                    Some(spoken) => ui.label(format!("{word}: lausutaan {spoken}")),
                    None => ui.label(format!("{word}: {value}")),
                };
                if ui
                    .add_enabled(idle, egui::Button::new("Poista"))
                    .on_hover_text("Puhe palaa kirjoitusasuun. Yksi Kumoa-askel")
                    .named(format!("Poista ääntäminen: {word}"))
                    .clicked()
                {
                    change = Some((word.clone(), None));
                }
            });
            if respelling(&value).is_none() {
                ui.colored_label(
                    settings::warning_color(ui.visuals()),
                    "Äännemerkintä: puheäänet eivät osaa käyttää sitä, joten puhe ei muutu. Se vaikuttaa vain englanninkielisen suun muotojen arvioon. Muuta puhetta lisäämällä sanalle lausuasu.",
                );
            }
        }
        if let Some((word, value)) = change {
            self.apply_pronunciation(&word, value.as_deref());
        }
    }

    /// One undo step: the screenplay and the timings of the lines that changed.
    fn apply_pronunciation(&mut self, word: &str, value: Option<&str>) {
        if !self.editing_idle() {
            return;
        }
        self.flush_text_edit();
        let source = match motion_script::apply_pronunciation(&self.source, word, value) {
            Ok(source) if source.len() <= MAX_SOURCE_BYTES => source,
            Ok(_) => {
                self.set_error("Muutos ylittää käsikirjoituksen 256 KiB:n kokorajan.");
                return;
            }
            Err(error) => {
                self.set_error(format!("Ääntämistä ei voitu tallentaa: {error}"));
                return;
            }
        };
        let (Ok(old), Ok(new)) = (
            motion_script::parse(&self.source),
            motion_script::parse(&source),
        ) else {
            return;
        };
        let jobs = |script| dialogue_jobs(script, Path::new(&self.project_root));
        let (old_jobs, new_jobs) = match (jobs(&old), jobs(&new)) {
            (Ok(old), Ok(new)) => (old, new),
            (Err(error), _) | (_, Err(error)) => {
                self.set_error(format!("Ääntämistä ei voitu tallentaa: {error}"));
                return;
            }
        };
        let affected: Vec<u64> = old_jobs
            .iter()
            .zip(&new_jobs)
            .filter(|(a, b)| a.imported_audio.is_none() && a.request.text != b.request.text)
            .map(|(a, _)| a.id)
            .collect();
        let change = effect(&old, &new.pronunciations);
        self.stop_playback();
        let before = self.snapshot();
        if affected
            .iter()
            .any(|id| self.jobs.get(self.selected).is_none_or(|job| job.id == *id))
        {
            self.alignment.clear();
        }
        if !affected.is_empty() && !self.scene_alignment.trim().is_empty() {
            match serde_json::from_str::<BTreeMap<u64, serde_json::Value>>(&self.scene_alignment) {
                Ok(mut alignments) => {
                    for id in &affected {
                        alignments.remove(id);
                    }
                    self.scene_alignment = serde_json::to_string(&alignments).unwrap_or_default();
                }
                Err(_) => self.scene_alignment.clear(),
            }
        }
        self.source = source;
        self.history.record(before, self.snapshot());
        self.document_changed();
        self.preview = None;
        self.validate();
        self.pronunciation = State::default();
        self.set_status(
            format!(
                "Ääntäminen päivitetty. {} Valmistele ääni uudelleen. Kumoa palauttaa edellisen.",
                effect_text(&change)
            ),
            status::Severity::Success,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCE: &str = "characters:\n  EMMA:\n    asset: characters/emma\n    voice:\n      provider: kokoro\n      preset: af_heart\n      language: en-us\n      speed: 1.0\nscenes:\n  - id: one\n    duration: 20\n    events:\n      - {type: speak, actor: EMMA, at: 1, text: \"Hello Aino.\"}\n      - {type: speak, actor: EMMA, at: 6, text: \"Nothing here.\"}\n      - {type: speak, actor: EMMA, at: 11, text: \"Aino, listen.\", audio: take.wav}\n";

    fn studio() -> Studio {
        let mut studio = Studio::default();
        studio.source = SOURCE.into();
        studio.project_document =
            Some(motion_project::ProjectDocument::new(SOURCE.to_string()).unwrap());
        studio.validate();
        assert!(studio.script.is_some(), "{}", studio.status);
        studio
    }

    #[test]
    fn a_change_is_one_undo_step_and_drops_only_affected_timings() {
        let mut studio = studio();
        studio.scene_alignment = r#"{"0":{"a":1},"1":{"b":2}}"#.into();
        studio.apply_pronunciation("aino", Some("say: Eye no"));
        assert_eq!(studio.jobs[0].request.text, "Hello Eye no.");
        assert_eq!(studio.jobs[1].request.text, "Nothing here.");
        assert_eq!(studio.scene_alignment, r#"{"1":{"b":2}}"#);
        assert!(studio.status.contains("1 repliikin puhe muuttuu"));
        assert!(
            studio.status.contains("omaa äänitiedostoaan"),
            "{}",
            studio.status
        );
        let changed = studio.source.clone();
        studio.undo_edit(false);
        assert_eq!(studio.source, SOURCE);
        assert_eq!(studio.scene_alignment, r#"{"0":{"a":1},"1":{"b":2}}"#);
        assert!(!studio.history.can_undo(), "one step only");
        studio.undo_edit(true);
        assert_eq!(studio.source, changed);
        studio.apply_pronunciation("aino", None);
        assert_eq!(studio.jobs[0].request.text, "Hello Aino.");
    }

    #[test]
    fn the_effect_counts_lines_and_names_what_cannot_change() {
        let studio = studio();
        let script = studio.script.as_ref().unwrap();
        let after = BTreeMap::from([("aino".to_string(), "say: Eye no".to_string())]);
        assert_eq!(
            effect(script, &after),
            Effect {
                changed: 1,
                recorded: 1,
                finnish: false
            }
        );
        // An ARPAbet entry changes no speech.
        let phones = BTreeMap::from([("aino".to_string(), "AY N OW".to_string())]);
        assert_eq!(effect(script, &phones), Effect::default());
        assert!(key("Väinö").is_ok() && key("two words").is_err());
    }

    #[test]
    fn a_remade_episode_keeps_the_pronunciations() {
        let project = story_import::ProjectContent::new(
            &format!("pronunciations:\n  aino: \"say: Eye no\"\n{SOURCE}"),
            None,
        );
        let story = "kilsat_story: 1\ntitle: T\nlanguage: en\ncast:\n  VEIKKO: {}\nscenes:\n  - id: one\n    set: toimisto\n    positions: {VEIKKO: left}\n    beats:\n      - say: VEIKKO\n        line: Hello Aino.\n";
        let built = story_import::build_with(story, None, &project)
            .unwrap_or_else(|issues| panic!("{issues:?}"));
        assert_eq!(
            built.compilation.script.pronunciations["aino"],
            "say: Eye no"
        );
        assert!(built.document.source.contains("say: Eye no"));
    }

    #[test]
    fn the_panel_lays_out_and_flags_phoneme_entries() {
        let mut studio = studio();
        studio.apply_pronunciation("aino", Some("AY N OW"));
        studio.pronunciation.word = "Aino".into();
        studio.pronunciation.spoken = "Eye no".into();
        let ctx = egui::Context::default();
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| studio.pronunciation_body(ui));
        });
    }
}
