//! Editing what captions and subtitle files say: line breaks, speaker names and
//! sound captions. Saving is one edit of the screenplay, so one undo step.
use crate::{a11y, a11y::Named, components, settings, Studio};
use eframe::egui;
use motion_script::{
    caption_lines, caption_words, Event, SceneSubtitles, Script, MAX_SPEAKER_NAME_CHARS,
    MAX_SUBTITLE_BYTES, MAX_SUBTITLE_LINES,
};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq)]
struct Line {
    speakers: Vec<String>,
    at: f64,
    /// The spoken words; the edit may only change where the lines break.
    words: String,
    text: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
struct Fields {
    names: BTreeMap<String, String>,
    lines: Vec<Line>,
    /// Cue id, start second and caption text.
    sounds: Vec<(String, f64, String)>,
}

impl Fields {
    fn load(script: &Script, scene_index: usize) -> Self {
        let names = script
            .characters
            .keys()
            .map(|id| {
                let name = script.project.speaker_names.get(id);
                (id.clone(), name.cloned().unwrap_or_default())
            })
            .collect();
        let Some(scene) = script.scenes.get(scene_index) else {
            return Self {
                names,
                ..Self::default()
            };
        };
        let edits = &scene.composition.subtitles;
        let mut lines: Vec<Line> = Vec::new();
        for event in &scene.events {
            let Event::Speak {
                at, actor, text, ..
            } = event
            else {
                continue;
            };
            let words = caption_words(text);
            if words.is_empty() {
                continue;
            }
            match lines.iter_mut().find(|line| line.words == words) {
                Some(line) => {
                    if !line.speakers.contains(actor) {
                        line.speakers.push(actor.clone());
                    }
                }
                None => lines.push(Line {
                    speakers: vec![actor.clone()],
                    at: *at,
                    text: caption_lines(&edits.caption_for(text)),
                    words,
                }),
            }
        }
        let sounds = scene
            .composition
            .audio_cues
            .iter()
            .map(|cue| {
                let text = edits.sounds.get(&cue.id).cloned().unwrap_or_default();
                (cue.id.clone(), cue.at, text)
            })
            .collect();
        Self {
            names,
            lines,
            sounds,
        }
    }

    fn subtitles(&self) -> SceneSubtitles {
        SceneSubtitles {
            lines: self.lines.iter().map(|line| line.text.clone()).collect(),
            sounds: self
                .sounds
                .iter()
                .map(|(id, _, text)| (id.clone(), text.clone()))
                .collect(),
        }
    }

    /// Why the fields cannot be saved, in Finnish.
    fn problem(&self) -> Option<String> {
        if let Some((id, _)) = self.names.iter().find(|(_, name)| {
            name.trim().chars().count() > MAX_SPEAKER_NAME_CHARS
                || name.chars().any(char::is_control)
        }) {
            return Some(format!(
                "{id}: puhujan nimi saa olla enintään {MAX_SPEAKER_NAME_CHARS} merkkiä yhdellä rivillä."
            ));
        }
        for (index, line) in self.lines.iter().enumerate() {
            if caption_words(&line.text) != line.words {
                return Some(format!(
                    "Repliikki {}: tässä voi muuttaa vain rivinvaihtoja. Sanat muokataan repliikkieditorissa.",
                    index + 1
                ));
            }
        }
        let texts = self.lines.iter().map(|line| &line.text);
        let too_long = texts
            .chain(self.sounds.iter().map(|sound| &sound.2))
            .any(|text| {
                text.len() > MAX_SUBTITLE_BYTES
                    || caption_lines(text).lines().count() > MAX_SUBTITLE_LINES
            });
        too_long.then(|| {
            format!("Tekstitys saa olla enintään {MAX_SUBTITLE_LINES} riviä ja {MAX_SUBTITLE_BYTES} tavua.")
        })
    }
}

/// Fields being edited, and the screenplay and scene they were read from.
pub(super) struct Draft {
    source: String,
    scene_index: usize,
    saved: Fields,
    fields: Fields,
}

fn fields_ui(ui: &mut egui::Ui, fields: &mut Fields) {
    ui.strong("Puhujien nimet tiedostoissa");
    ui.weak("Tyhjänä käytetään hahmon tunnusta. Videoon poltetut tekstitykset eivät näytä nimiä.");
    for (id, name) in &mut fields.names {
        ui.horizontal_wrapped(|ui| {
            ui.label(id.as_str());
            ui.add(a11y::line(name).hint_text(id.as_str()).desired_width(180.0))
                .named(format!("Puhujan {id} näyttönimi"));
        });
    }
    ui.strong("Rivinvaihdot");
    ui.weak("Enter vaihtaa rivin. Videossa liian leveä rivi jaetaan lisäksi automaattisesti.");
    if fields.lines.is_empty() {
        ui.weak("Kohtauksessa ei ole repliikkejä.");
    }
    for (index, line) in fields.lines.iter_mut().enumerate() {
        let number = index + 1;
        ui.label(format!(
            "{number}. {} ({:.1} s)",
            line.speakers.join(", "),
            line.at
        ));
        ui.add(
            egui::TextEdit::multiline(&mut line.text)
                .id_salt(("subtitle_line", index))
                .desired_rows(2)
                .desired_width(f32::INFINITY),
        )
        .named(format!("Repliikin {number} tekstitys"));
    }
    ui.strong("Äänikuvaukset");
    if fields.sounds.is_empty() {
        ui.weak("Lisää ensin ääni kohtaan Äänivihjeet.");
    }
    for (id, at, text) in &mut fields.sounds {
        ui.horizontal_wrapped(|ui| {
            ui.label(format!("{id} ({at:.1} s)"));
            ui.add(
                a11y::line(text)
                    .hint_text("[Ovi paukahtaa]")
                    .desired_width(240.0),
            )
            .named(format!("Äänen {id} kuvaus"));
        });
    }
}

impl Studio {
    pub(super) fn subtitle_editor_ui(&mut self, ui: &mut egui::Ui) {
        let Some(script) = &self.script else {
            return;
        };
        let current = self.subtitles.draft.as_ref().is_some_and(|draft| {
            draft.source == self.source && draft.scene_index == self.scene_index
        });
        if !current {
            let fields = Fields::load(script, self.scene_index);
            self.subtitles.draft = Some(Draft {
                source: self.source.clone(),
                scene_index: self.scene_index,
                saved: fields.clone(),
                fields,
            });
        }
        let editable = self.editing_idle() && !self.setup_busy && !self.scene_playing();
        let Some(draft) = &mut self.subtitles.draft else {
            return;
        };
        let (mut save, mut discard) = (false, false);
        let section = egui::CollapsingHeader::new("Muokkaa tekstityksiä").show(ui, |ui| {
            ui.weak("Valittu kohtaus. Muutokset näkyvät videon tekstityksissä ja tekstitystiedostoissa. Kohtauksen tai käsikirjoituksen vaihtaminen hylkää tallentamattomat muutokset.");
            ui.add_enabled_ui(editable, |ui| {
                fields_ui(ui, &mut draft.fields);
                let problem = draft.fields.problem();
                if let Some(problem) = &problem {
                    ui.colored_label(settings::error_color(ui.visuals()), problem);
                }
                let changed = draft.fields != draft.saved;
                ui.horizontal_wrapped(|ui| {
                    let reason = if !changed {
                        Some("Ei tallennettavia muutoksia.")
                    } else {
                        problem.as_ref().map(|_| "Korjaa ensin yllä oleva kohta.")
                    };
                    save = ui
                        .add(
                            components::ActionButton::secondary("Tallenna tekstitysmuutokset")
                                .disabled(reason),
                        )
                        .on_hover_text("Yksi Kumoa palauttaa edelliset")
                        .clicked();
                    discard = changed
                        && ui
                            .add(components::ActionButton::secondary("Hylkää"))
                            .on_hover_text("Palauttaa tallennetut tekstit kenttiin")
                            .clicked();
                });
            });
        });
        section
            .header_response
            .on_hover_text("Rivinvaihdot, puhujien nimet ja äänikuvaukset");
        if discard {
            draft.fields = draft.saved.clone();
        }
        if save {
            self.apply_subtitle_draft();
        }
    }

    fn apply_subtitle_draft(&mut self) {
        let Some(draft) = &self.subtitles.draft else {
            return;
        };
        if draft.source != self.source
            || draft.scene_index != self.scene_index
            || draft.fields.problem().is_some()
        {
            return;
        }
        let result = motion_script::apply_subtitle_edits(
            &self.source,
            draft.scene_index,
            &draft.fields.names,
            &draft.fields.subtitles(),
        )
        .map_err(|error| crate::fi_errors::localize(&error.to_string()));
        self.apply_artist_source(
            result,
            "Tekstitysmuutokset tallennettu. Kumoa palauttaa edelliset.",
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCRIPT: &str = "project: {title: Testi, fps: 24, width: 320, height: 180}\ncharacters:\n  EMMA: {asset: characters/emma}\nscenes:\n  - id: intro\n    duration: 8\n    composition:\n      audio_cues:\n        - {id: door, asset: audio/door.wav, at: 4, duration: 1}\n    events:\n      - {type: speak, actor: EMMA, at: 0, text: 'Hei, mitä kuuluu?', audio: a.wav}\n";

    fn studio() -> Studio {
        let mut studio = Studio::default();
        studio.source = SCRIPT.into();
        studio.validate();
        assert!(studio.script.is_some(), "{}", studio.status);
        studio
    }

    fn draw(studio: &mut Studio) -> String {
        let ctx = egui::Context::default();
        let output = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| studio.subtitle_export_ui(ui));
        });
        format!("{:?}", output.shapes)
    }

    #[test]
    fn saving_is_one_undo_step_and_the_screenplay_keeps_the_edits() {
        let mut studio = studio();
        assert!(draw(&mut studio).contains("Muokkaa tekstityksiä"));
        let before = studio.snapshot();
        let draft = studio.subtitles.draft.as_mut().unwrap();
        draft.fields.names.insert("EMMA".into(), "Emma Ä.".into());
        draft.fields.lines[0].text = "Hei,\nmitä kuuluu?".into();
        draft.fields.sounds[0].2 = "[Ovi paukahtaa]".into();
        studio.apply_subtitle_draft();
        let script = studio.script.clone().unwrap();
        assert_eq!(script.project.speaker_names["EMMA"], "Emma Ä.");
        let edits = &script.scenes[0].composition.subtitles;
        assert_eq!(edits.lines, ["Hei,\nmitä kuuluu?"]);
        assert_eq!(edits.sounds["door"], "[Ovi paukahtaa]");
        // The next frame reads the same fields back.
        draw(&mut studio);
        let draft = studio.subtitles.draft.as_ref().unwrap();
        assert_eq!(draft.fields.lines[0].text, "Hei,\nmitä kuuluu?");
        assert_eq!(draft.fields, draft.saved);
        studio.undo_edit(false);
        assert_eq!(studio.snapshot(), before);
        assert!(!studio.history.can_undo());
        studio.undo_edit(true);
        assert_eq!(studio.script.as_ref().unwrap(), &script);
    }

    #[test]
    fn changed_words_are_refused_in_finnish() {
        let mut studio = studio();
        draw(&mut studio);
        let draft = studio.subtitles.draft.as_mut().unwrap();
        draft.fields.lines[0].text = "Moi,\nmitä kuuluu?".into();
        let problem = draft.fields.problem().unwrap();
        assert!(problem.contains("vain rivinvaihtoja"), "{problem}");
        studio.apply_subtitle_draft();
        assert_eq!(studio.source, SCRIPT);
    }
}
