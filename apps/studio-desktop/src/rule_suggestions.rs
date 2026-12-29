//! Where the additions made by animation rules come from, and how to turn them
//! off. Rules expand from the checked script every time, and authored work wins,
//! so nothing here stores generated output: disabling or removing a rule is one
//! ordinary screenplay edit (one Undo step) that every later check honours.
use crate::{a11y::Named, direct_manipulation, fmt_ui, settings, Studio};
use eframe::egui;
use motion_script::{
    FiringSource, Rule, RuleEffect, RuleFiring, RuleTrigger, Script, Status, Suppression,
};

/// Expansion of one source text, so a repaint does not expand again.
#[derive(Default)]
pub(crate) struct State {
    cache: Option<(String, Result<Vec<RuleFiring>, String>)>,
}

/// One suggestion as words.
#[derive(Debug, PartialEq)]
pub(crate) struct Suggestion {
    pub rule: String,
    /// Scene time at which the addition starts.
    pub start: f64,
    pub title: String,
    pub origin: String,
    pub status: String,
    pub applied: bool,
}

fn trigger_word(trigger: RuleTrigger) -> &'static str {
    match trigger {
        RuleTrigger::Emotion => "tunnetapahtuma",
        RuleTrigger::Speak => "repliikki",
        RuleTrigger::Gesture => "ele",
        RuleTrigger::Move => "liike",
        RuleTrigger::Time => "määrätty aika",
        RuleTrigger::Key => "näppäin",
    }
}

fn preset_word(preset: motion_script::RuleCameraPreset) -> &'static str {
    use motion_script::RuleCameraPreset::*;
    match preset {
        PushIn => "lähennys",
        PullOut => "loitonnus",
        PanLeft => "panorointi vasemmalle",
        PanRight => "panorointi oikealle",
    }
}

fn status_words(status: &Status) -> (String, bool) {
    let text = match status {
        Status::Applied => return ("Käytössä".into(), true),
        Status::Suppressed { by } => match by {
            Suppression::AuthoredCameraKey { at } => format!(
                "Ei käytössä: käsin tehty kamera-avain kohdassa {} voittaa",
                fmt_ui::sec(*at, 2)
            ),
            Suppression::CameraLocked => "Ei käytössä: kohtauksen kamera on lukittu".into(),
            Suppression::AuthoredClipId { id } => {
                format!("Ei käytössä: käsin tehty katkelma {id} voittaa")
            }
            Suppression::Rule { name } => format!("Ei käytössä: sääntö {name} voittaa"),
            _ => "Ei käytössä".into(),
        },
        _ => "Ei käytössä".into(),
    };
    (text, false)
}

pub(crate) fn describe(script: &Script, firing: &RuleFiring) -> Option<Suggestion> {
    let rule = script.rules.get(&firing.rule)?;
    let anchor = &firing.provenance.anchor;
    let (title, offset) = match &rule.effect {
        RuleEffect::Clip {
            clip,
            actor,
            offset,
            ..
        } => {
            let actor = actor
                .as_ref()
                .or(anchor.actor.as_ref())
                .or(rule.condition.actor.as_ref())
                .map_or("", String::as_str);
            (format!("Liikekatkelma {clip}, {actor}"), *offset)
        }
        RuleEffect::Camera { preset, offset, .. } => {
            (format!("Kamera: {}", preset_word(*preset)), *offset)
        }
    };
    let start = firing.time + offset;
    let cause = match firing.source {
        FiringSource::Time => format!("määrätty aika {}", fmt_ui::sec(firing.time, 2)),
        _ => format!(
            "{} {}{}",
            trigger_word(anchor.trigger),
            fmt_ui::sec(firing.time, 2),
            anchor
                .actor
                .as_ref()
                .map(|a| format!(" ({a})"))
                .unwrap_or_default()
        ),
    };
    let (status, applied) = status_words(&firing.provenance.status);
    Some(Suggestion {
        rule: firing.rule.clone(),
        start,
        title: format!("{title}, {}", fmt_ui::sec(start, 2)),
        origin: format!("Lähde: sääntö {} · {cause}", firing.rule),
        status,
        applied,
    })
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Change {
    Enable(String, bool),
    Remove(String),
}

/// The screenplay with one rule switched or removed; everything else is kept.
pub(crate) fn changed_source(
    source: &str,
    change: &Change,
) -> Result<String, motion_script::Error> {
    let mut rules = motion_script::parse(source)?.rules;
    let missing = |name: &str| motion_script::Error::Validation(format!("sääntöä {name} ei ole"));
    match change {
        Change::Enable(name, enabled) => rules
            .get_mut(name)
            .ok_or_else(|| missing(name))?
            .set_enabled(*enabled),
        Change::Remove(name) => {
            rules.remove(name).ok_or_else(|| missing(name))?;
        }
    }
    motion_script::apply_rules(source, rules)
}

impl Studio {
    pub(crate) fn apply_rule_change(&mut self, change: &Change) {
        if self.busy || self.diagnostics_busy || self.export_busy {
            return;
        }
        let result = changed_source(&self.source, change);
        let expected = result.as_ref().ok().cloned();
        let actor = self.selected_actor.clone();
        let playhead = self.playhead;
        self.apply_structure(result);
        if expected.is_some_and(|source| source == self.source) {
            self.selected_actor = actor;
            self.prune_stale_selection();
            self.seek_scene(playhead);
            let done = match change {
                Change::Enable(name, false) => format!("Sääntö {name} poistettu käytöstä"),
                Change::Enable(name, true) => format!("Sääntö {name} otettu käyttöön"),
                Change::Remove(name) => format!("Sääntö {name} poistettu"),
            };
            self.set_status(
                format!("{done}. Kumoa palauttaa edellisen."),
                crate::status::Severity::Success,
            );
        }
    }

    fn suggestions(&mut self) -> Result<Vec<RuleFiring>, String> {
        if let Some((source, result)) = &self.rule_suggestions.cache {
            if *source == self.source {
                return result.clone();
            }
        }
        let result = match &self.script {
            Some(script) => script
                .expand_rules_with_provenance()
                .map(|expansion| expansion.firings)
                .map_err(|e| e.to_string()),
            None => Ok(Vec::new()),
        };
        self.rule_suggestions.cache = Some((self.source.clone(), result.clone()));
        result
    }

    /// Additions the rules make to the selected scene, with their origin.
    pub(crate) fn rule_suggestions_ui(&mut self, ui: &mut egui::Ui) {
        let Some(scene) = self
            .script
            .as_ref()
            .filter(|script| !script.rules.is_empty())
            .and_then(|script| script.scenes.get(self.scene_index))
            .map(|scene| scene.id.clone())
        else {
            return;
        };
        let firings = self.suggestions();
        let Some(script) = &self.script else { return };
        let selected = self.selected_event;
        let rows: Vec<(Suggestion, bool)> = firings
            .iter()
            .flatten()
            .filter(|firing| firing.scene == scene)
            .filter_map(|firing| {
                let from_selected = matches!(firing.source, FiringSource::Authored(index) if Some(index) == selected);
                describe(script, firing).map(|s| (s, from_selected))
            })
            .collect();
        let disabled: Vec<String> = script
            .rules
            .iter()
            .filter(|(_, rule): &(_, &Rule)| !rule.enabled())
            .map(|(name, _)| name.clone())
            .collect();
        let editable = !self.busy && !self.diagnostics_busy && !self.export_busy;
        let mut change = None;
        let mut seek = None;
        egui::CollapsingHeader::new(format!("Sääntöjen ehdotukset ({})", rows.len()))
            .id_salt("rule_suggestions")
            .default_open(true)
            .show(ui, |ui| {
                ui.weak(format!(
                    "{}: nämä lisäykset tulevat säännöistä. Aikajanan tapahtumat ovat käsikirjoituksen omia, ja käsin tehty voittaa säännön.",
                    direct_manipulation::scene_heading(&scene)
                ));
                if let Err(error) = &firings {
                    ui.colored_label(settings::error_color(ui.visuals()), format!("Virhe: {error}"));
                }
                if rows.is_empty() && firings.is_ok() {
                    ui.weak("Säännöt eivät lisää tähän kohtaukseen mitään.");
                }
                for (index, (row, from_selected)) in rows.iter().enumerate() {
                    ui.push_id(index, |ui| {
                        ui.separator();
                        ui.add(egui::Label::new(egui::RichText::new(&row.title).strong()).wrap());
                        ui.add(egui::Label::new(&row.origin).wrap());
                        if *from_selected {
                            ui.weak("Syntyy valitusta tapahtumasta.");
                        }
                        if row.applied {
                            ui.weak(&row.status);
                        } else {
                            ui.colored_label(settings::warning_color(ui.visuals()), &row.status);
                        }
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .button("Näytä")
                                .named(format!("Näytä: {}", row.title))
                                .on_hover_text("Siirtää toistopään lisäyksen alkuun")
                                .clicked()
                            {
                                seek = Some(row.start);
                            }
                            ui.add_enabled_ui(editable, |ui| {
                                if ui
                                    .button("Poista käytöstä")
                                    .named(format!("Poista sääntö {} käytöstä", row.rule))
                                    .on_hover_text("Koskee kaikkia tämän säännön lisäyksiä koko käsikirjoituksessa. Säännön voi ottaa takaisin käyttöön.")
                                    .clicked()
                                {
                                    change = Some(Change::Enable(row.rule.clone(), false));
                                }
                                if ui
                                    .button("Poista sääntö")
                                    .named(format!("Poista sääntö {}", row.rule))
                                    .on_hover_text("Poistaa säännön ja kaikki sen lisäykset. Kumoa palauttaa.")
                                    .clicked()
                                {
                                    change = Some(Change::Remove(row.rule.clone()));
                                }
                            });
                        });
                    });
                }
                for name in &disabled {
                    ui.push_id(name, |ui| {
                        ui.separator();
                        ui.label(format!("Sääntö {name}: poistettu käytöstä"));
                        ui.add_enabled_ui(editable, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                if ui
                                    .button("Ota käyttöön")
                                    .named(format!("Ota sääntö {name} käyttöön"))
                                    .clicked()
                                {
                                    change = Some(Change::Enable(name.clone(), true));
                                }
                                if ui
                                    .button("Poista sääntö")
                                    .named(format!("Poista sääntö {name}"))
                                    .clicked()
                                {
                                    change = Some(Change::Remove(name.clone()));
                                }
                            });
                        });
                    });
                }
            });
        if let Some(at) = seek {
            self.stop_playback();
            self.seek_scene(at);
        }
        if let Some(change) = change {
            self.apply_rule_change(&change);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCE: &str = "animation_clips:\n  nod: {duration: 1, bone_tracks: {head: [{at: 0, x: 2}, {at: 1, x: 4}]}}\ncharacters:\n  EMMA: {asset: a, voice: {provider: kokoro, preset: af_heart, language: en-us, speed: 1}}\nrules:\n  nod_happy: {on: emotion, value: happy, then: {type: clip, clip: nod, duration: 1}}\n  zoom: {on: time, at: 2, when: {scenes: [shot]}, then: {type: camera, preset: push_in, duration: 1}}\nscenes:\n  - id: shot\n    duration: 4\n    composition: {camera: [{at: 2.5, x: 0, y: 0, zoom: 1}]}\n    events: [{type: emotion, at: 1, actor: EMMA, value: happy}]\n";

    fn studio() -> Studio {
        let mut studio = Studio::default();
        studio.source = SOURCE.into();
        studio.history.reset(SOURCE);
        studio.project_document = None;
        studio.validate();
        assert!(studio.script.is_some(), "{}", studio.status);
        studio
    }

    fn suggestions(studio: &mut Studio) -> Vec<Suggestion> {
        let firings = studio.suggestions().unwrap();
        firings
            .iter()
            .filter_map(|f| describe(studio.script.as_ref().unwrap(), f))
            .collect()
    }

    #[test]
    fn a_suggestion_names_its_rule_trigger_and_what_won_over_it() {
        let rows = suggestions(&mut studio());
        let nod = rows.iter().find(|r| r.rule == "nod_happy").unwrap();
        assert!(nod.applied);
        assert!(nod.title.starts_with("Liikekatkelma nod, EMMA"));
        assert!(nod.origin.contains("sääntö nod_happy") && nod.origin.contains("tunnetapahtuma"));
        let zoom = rows.iter().find(|r| r.rule == "zoom").unwrap();
        assert!(!zoom.applied && zoom.status.contains("kamera-avain"));
    }

    #[test]
    fn disabling_is_one_undo_step_and_survives_manual_edits() {
        let mut studio = studio();
        let before = studio.source.clone();
        studio.apply_rule_change(&Change::Enable("nod_happy".into(), false));
        assert!(suggestions(&mut studio).iter().all(|r| r.rule == "zoom"));
        let disabled = studio.source.clone();
        // A later manual edit keeps the rule off.
        let edited = motion_script::apply_event(
            &studio.source,
            0,
            0,
            motion_script::parse(&studio.source).unwrap().scenes[0].events[0].clone(),
        )
        .unwrap();
        assert!(!motion_script::parse(&edited).unwrap().rules["nod_happy"].enabled());
        studio.undo_edit(false);
        assert_eq!(studio.source, before, "one step");
        studio.undo_edit(true);
        assert_eq!(studio.source, disabled);
    }

    #[test]
    fn removing_keeps_authored_work_and_is_one_undo_step() {
        let mut studio = studio();
        let before = studio.source.clone();
        let authored = motion_script::parse(&before).unwrap();
        studio.apply_rule_change(&Change::Remove("zoom".into()));
        let after = motion_script::parse(&studio.source).unwrap();
        assert!(!after.rules.contains_key("zoom"));
        assert_eq!(after.scenes, authored.scenes);
        studio.undo_edit(false);
        assert_eq!(studio.source, before);
    }

    #[test]
    fn regenerating_direction_keeps_manual_work_and_the_removal() {
        let source = changed_source(SOURCE, &Change::Enable("nod_happy".into(), false)).unwrap();
        let directed =
            motion_script::auto_direction::direct(&source, "EMMA: Hello there.", None).unwrap();
        let old = motion_script::parse(&source).unwrap();
        let new = motion_script::parse(&directed.source).unwrap();
        assert!(!new.rules["nod_happy"].enabled());
        assert_eq!(new.scenes[0], old.scenes[0]);
    }

    #[test]
    fn the_panel_shows_origin_and_actions() {
        let mut studio = studio();
        let ctx = egui::Context::default();
        let output = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| studio.rule_suggestions_ui(ui));
        });
        let text = format!("{:?}", output.shapes);
        for expected in [
            "Lähde: sääntö nod_happy",
            "Poista käytöstä",
            "Poista sääntö",
        ] {
            assert!(text.contains(expected), "{expected}");
        }
    }
}
