//! Detached editors for a scene's audio cues and the screenplay's animation rules.
//! Apply returns a complete validated source transaction; drawing the controls never
//! sorts, clamps or otherwise rewrites values. Cues reference project-relative `.wav`
//! paths only: nothing here opens or decodes a file.
use crate::a11y::Named;
use eframe::egui;
use motion_script::{
    AudioCue, AudioMix, ClipBlendMode, Rule, RuleCameraPreset, RuleCondition, RuleEffect,
    RuleTrigger, Rules, Scene, MAX_AUDIO_CUES, MAX_RULES, MAX_RULE_NAME,
};

const ID_LIMIT: usize = 64;
const ASSET_LIMIT: usize = 512;

fn text(ui: &mut egui::Ui, name: &str, value: &mut String, limit: usize) {
    ui.add(crate::a11y::line(value).char_limit(limit))
        .named(name);
}

pub struct CueDraft {
    pub scene_index: usize,
    pub scene_id: String,
    pub cues: Vec<AudioCue>,
    original: Vec<AudioCue>,
    pub mix: AudioMix,
    original_mix: AudioMix,
}

impl CueDraft {
    pub fn new(scene: &Scene, scene_index: usize) -> Self {
        let cues = scene.composition.audio_cues.clone();
        Self {
            scene_index,
            scene_id: scene.id.clone(),
            original: cues.clone(),
            cues,
            mix: scene.composition.audio_mix.clone(),
            original_mix: scene.composition.audio_mix.clone(),
        }
    }

    pub fn apply(&self, source: &str) -> Result<String, motion_script::Error> {
        let source = motion_script::apply_audio_cues(source, self.scene_index, &self.cues)?;
        if self.mix == self.original_mix {
            return Ok(source);
        }
        motion_script::apply_audio_mix(&source, self.scene_index, &self.mix)
    }

    pub fn reset(&mut self) {
        self.cues.clone_from(&self.original);
        self.mix.clone_from(&self.original_mix);
    }

    fn add_cue(&mut self) {
        if self.cues.len() < MAX_AUDIO_CUES {
            let mut n = self.cues.len() + 1;
            while self.cues.iter().any(|c| c.id == format!("cue_{n}")) {
                n += 1;
            }
            self.cues.push(AudioCue {
                id: format!("cue_{n}"),
                asset: "audio/".into(),
                at: 0.0,
                gain: 1.0,
                trim_start: 0.0,
                duration: None,
                track: Default::default(),
                pan: 0.0,
                fade_in: 0.0,
                fade_out: 0.0,
            });
        }
    }

    /// Returns true only when Apply is requested.
    pub fn ui(&mut self, ui: &mut egui::Ui) -> bool {
        ui.small("Äänitehosteet käyttävät projektin suhteellisia 24 kHz mono PCM16 -WAV-tiedostoja ja kohtauksen näytekelloa. Tiedostot luetaan äänen valmistelussa.");
        let mut remove = None;
        for (index, cue) in self.cues.iter_mut().enumerate() {
            ui.push_id(index, |ui| {
                egui::CollapsingHeader::new(format!(
                    "Äänitehoste {} · {} · {:.3} s",
                    index + 1,
                    cue.id,
                    crate::fmt_ui::Num(cue.at)
                ))
                .default_open(true)
                .show(ui, |ui| {
                    egui::Grid::new("cue_fields").num_columns(2).show(ui, |ui| {
                        ui.label("Tunnus");
                        text(ui, "Tunnus", &mut cue.id, ID_LIMIT);
                        ui.end_row();
                        ui.label("Tiedosto (.wav)");
                        text(ui, "Tiedosto (.wav)", &mut cue.asset, ASSET_LIMIT);
                        ui.end_row();
                        for (label, value, speed) in [
                            ("Alku (kohtauksen sekuntia)", &mut cue.at, 0.05),
                            ("Voimakkuus (0–4)", &mut cue.gain, 0.01),
                            (
                                "Leikkaus alusta (lähteen sekuntia)",
                                &mut cue.trim_start,
                                0.05,
                            ),
                        ] {
                            ui.label(label);
                            ui.add(egui::DragValue::new(value).speed(speed))
                                .named(label);
                            ui.end_row();
                        }
                        ui.label("Kesto");
                        ui.horizontal(|ui| {
                            let mut limited = cue.duration.is_some();
                            if ui.checkbox(&mut limited, "Rajaa").changed() {
                                cue.duration = limited.then_some(1.0);
                            }
                            if let Some(duration) = &mut cue.duration {
                                ui.add(egui::DragValue::new(duration).speed(0.05))
                                    .named("Kesto");
                            }
                        });
                        ui.end_row();
                        crate::audio_mix_editor::cue_rows(ui, cue);
                    });
                    if ui.button("Poista äänitehoste").clicked() {
                        remove = Some(index);
                    }
                });
            });
        }
        if let Some(index) = remove {
            self.cues.remove(index);
        }
        let can_add = self.cues.len() < MAX_AUDIO_CUES;
        if ui
            .add_enabled(can_add, egui::Button::new("Lisää äänitehoste"))
            .clicked()
        {
            self.add_cue();
        }
        if self.cues.is_empty() {
            ui.small("Tyhjän luettelon käyttäminen poistaa kohtauksen äänitehosteet.");
        }
        ui.small("Käytä tarkistaa käsikirjoituksen ja tallentaa kumottavan muokkauksen. Puuttuva tai sopimaton äänitiedosto ilmoitetaan äänen valmistelussa.");
        let mut apply = false;
        crate::audio_mix_editor::mix_ui(ui, &mut self.mix);
        ui.horizontal(|ui| {
            apply = ui.button("Käytä äänitehosteita").clicked();
            if ui.button("Palauta äänitehosteluonnos").clicked() {
                self.reset();
            }
        });
        apply
    }
}

/// One named rule plus the text forms of its optional string fields.
#[derive(Clone, Debug, PartialEq)]
pub struct RuleRow {
    pub name: String,
    pub rule: Rule,
    scenes: String,
    value: String,
    when_actor: String,
    when_emotion: String,
    effect_actor: String,
}

fn opt(text: &str) -> Option<String> {
    let t = text.trim();
    (!t.is_empty()).then(|| t.to_string())
}

impl RuleRow {
    fn from_rule(name: &str, rule: &Rule) -> Self {
        let effect_actor = match &rule.effect {
            RuleEffect::Clip { actor, .. } => actor.clone().unwrap_or_default(),
            RuleEffect::Camera { .. } => String::new(),
        };
        Self {
            name: name.into(),
            rule: rule.clone(),
            scenes: rule.condition.scenes.join(", "),
            value: rule.value.clone().unwrap_or_default(),
            when_actor: rule.condition.actor.clone().unwrap_or_default(),
            when_emotion: rule.condition.emotion.clone().unwrap_or_default(),
            effect_actor,
        }
    }

    fn build(&self) -> Rule {
        let mut rule = self.rule.clone();
        rule.value = opt(&self.value);
        rule.condition.scenes = self.scenes.split(',').filter_map(opt).collect();
        rule.condition.actor = opt(&self.when_actor);
        rule.condition.emotion = opt(&self.when_emotion);
        if let RuleEffect::Clip { actor, .. } = &mut rule.effect {
            *actor = opt(&self.effect_actor);
        }
        rule
    }

    fn new(name: String) -> Self {
        Self::from_rule(
            &name,
            &Rule {
                on: RuleTrigger::Emotion,
                value: None,
                at: None,
                condition: RuleCondition::default(),
                effect: RuleEffect::Camera {
                    preset: RuleCameraPreset::PushIn,
                    offset: 0.0,
                    duration: 1.0,
                },
            },
        )
    }
}

pub struct RuleDraft {
    pub rows: Vec<RuleRow>,
    original: Vec<RuleRow>,
}

impl RuleDraft {
    pub fn new(rules: &Rules) -> Self {
        let rows: Vec<RuleRow> = rules
            .iter()
            .map(|(n, r)| RuleRow::from_rule(n, r))
            .collect();
        Self {
            original: rows.clone(),
            rows,
        }
    }

    /// Duplicate names are an error rather than silently merged.
    pub fn rules(&self) -> Result<Rules, motion_script::Error> {
        let mut rules = Rules::new();
        for row in &self.rows {
            if rules.insert(row.name.clone(), row.build()).is_some() {
                return Err(motion_script::Error::Validation(format!(
                    "säännön nimi {} esiintyy useasti",
                    row.name
                )));
            }
        }
        Ok(rules)
    }

    pub fn apply(&self, source: &str) -> Result<String, motion_script::Error> {
        motion_script::apply_rules(source, self.rules()?)
    }

    pub fn reset(&mut self) {
        self.rows.clone_from(&self.original);
    }

    pub(crate) fn add_rule(&mut self) {
        if self.rows.len() < MAX_RULES {
            let mut n = self.rows.len() + 1;
            while self.rows.iter().any(|r| r.name == format!("rule_{n}")) {
                n += 1;
            }
            self.rows.push(RuleRow::new(format!("rule_{n}")));
        }
    }

    /// Returns true only when Apply is requested.
    pub fn ui(&mut self, ui: &mut egui::Ui) -> bool {
        ui.small("Säännöt käynnistyvät käsikirjoituksen tapahtumista ja lisäävät liikekatkelman tai kameraliikkeen. Ne koskevat koko käsikirjoitusta. Tarkistus kattaa katkelma-, hahmo- ja kohtausviittaukset, päällekkäisyydet ja rajat.");
        let mut remove = None;
        for (index, row) in self.rows.iter_mut().enumerate() {
            ui.push_id(index, |ui| {
                egui::CollapsingHeader::new(format!("Sääntö {}", row.name))
                    .default_open(true)
                    .show(ui, |ui| {
                        egui::Grid::new("rule_fields")
                            .num_columns(2)
                            .show(ui, |ui| {
                                ui.label("Nimi");
                                text(ui, "Nimi", &mut row.name, MAX_RULE_NAME);
                                ui.end_row();
                                ui.label("Käynnistävä tapahtuma");
                                egui::ComboBox::from_id_salt("trigger")
                                    .selected_text(trigger_label(row.rule.on))
                                    .show_ui(ui, |ui| {
                                        for t in [
                                            RuleTrigger::Emotion,
                                            RuleTrigger::Speak,
                                            RuleTrigger::Gesture,
                                            RuleTrigger::Move,
                                            RuleTrigger::Time,
                                        ] {
                                            ui.selectable_value(
                                                &mut row.rule.on,
                                                t,
                                                trigger_label(t),
                                            );
                                        }
                                    })
                                    .named("Käynnistävä tapahtuma");
                                ui.end_row();
                                ui.label("Ehdon arvo");
                                text(ui, "Ehdon arvo", &mut row.value, ID_LIMIT);
                                ui.end_row();
                                if row.rule.on == RuleTrigger::Time {
                                    ui.label("Hetki (kohtauksen sekuntia)");
                                    opt_drag(
                                        ui,
                                        "Hetki (kohtauksen sekuntia)",
                                        &mut row.rule.at,
                                        0.0,
                                    );
                                    ui.end_row();
                                }
                                ui.label("Vain kohtaukset (pilkuilla erotettu)");
                                text(
                                    ui,
                                    "Vain kohtaukset (pilkuilla erotettu)",
                                    &mut row.scenes,
                                    ASSET_LIMIT,
                                );
                                ui.end_row();
                                ui.label("Ehdon hahmo");
                                text(ui, "Ehdon hahmo", &mut row.when_actor, ID_LIMIT);
                                ui.end_row();
                                ui.label("Ehdon tunne");
                                text(ui, "Ehdon tunne", &mut row.when_emotion, ID_LIMIT);
                                ui.end_row();
                                ui.label("Alkaen (sekuntia)");
                                opt_drag(
                                    ui,
                                    "Alkaen (sekuntia)",
                                    &mut row.rule.condition.from,
                                    0.0,
                                );
                                ui.end_row();
                                ui.label("Päättyen (sekuntia)");
                                opt_drag(
                                    ui,
                                    "Päättyen (sekuntia)",
                                    &mut row.rule.condition.until,
                                    1.0,
                                );
                                ui.end_row();
                                effect_ui(ui, row);
                            });
                        if ui.button("Poista sääntö").clicked() {
                            remove = Some(index);
                        }
                    });
            });
        }
        if let Some(index) = remove {
            self.rows.remove(index);
        }
        if ui
            .add_enabled(
                self.rows.len() < MAX_RULES,
                egui::Button::new("Lisää sääntö"),
            )
            .clicked()
        {
            self.add_rule();
        }
        if self.rows.is_empty() {
            ui.small("Tyhjän luettelon käyttäminen poistaa kaikki säännöt.");
        }
        ui.small("Käytä tarkistaa sääntöjen laajentaman käsikirjoituksen ja tallentaa kumottavan muokkauksen. YAML-muotoilu yhtenäistetään ja kommentit poistetaan.");
        let mut apply = false;
        ui.horizontal(|ui| {
            apply = ui.button("Käytä sääntöjä").clicked();
            if ui.button("Palauta sääntöluonnos").clicked() {
                self.reset();
            }
        });
        apply
    }
}

fn opt_drag(ui: &mut egui::Ui, name: &str, value: &mut Option<f64>, default: f64) {
    ui.horizontal(|ui| {
        let mut on = value.is_some();
        if ui.checkbox(&mut on, "Aseta").changed() {
            *value = on.then_some(default);
        }
        if let Some(v) = value {
            ui.add(egui::DragValue::new(v).speed(0.05)).named(name);
        }
    });
}

fn effect_ui(ui: &mut egui::Ui, row: &mut RuleRow) {
    let is_clip = matches!(row.rule.effect, RuleEffect::Clip { .. });
    ui.label("Vaikutus");
    let mut choose = None;
    egui::ComboBox::from_id_salt("effect")
        .selected_text(if is_clip {
            "Liikekatkelman esiintymä"
        } else {
            "Kameraliike"
        })
        .show_ui(ui, |ui| {
            if ui
                .selectable_label(is_clip, "Liikekatkelman esiintymä")
                .clicked()
                && !is_clip
            {
                choose = Some(true);
            }
            if ui.selectable_label(!is_clip, "Kameraliike").clicked() && is_clip {
                choose = Some(false);
            }
        })
        .named("Vaikutus");
    ui.end_row();
    match choose {
        Some(true) => {
            row.rule.effect = RuleEffect::Clip {
                clip: String::new(),
                actor: None,
                offset: 0.0,
                duration: 1.0,
                weight: 1.0,
                blend_mode: ClipBlendMode::Override,
                fade_in: 0.0,
                fade_out: 0.0,
            }
        }
        Some(false) => {
            row.rule.effect = RuleEffect::Camera {
                preset: RuleCameraPreset::PushIn,
                offset: 0.0,
                duration: 1.0,
            };
            row.effect_actor.clear();
        }
        None => {}
    }
    match &mut row.rule.effect {
        RuleEffect::Clip {
            clip,
            offset,
            duration,
            weight,
            blend_mode,
            fade_in,
            fade_out,
            ..
        } => {
            ui.label("Liikekatkelma");
            text(ui, "Liikekatkelma", clip, ID_LIMIT);
            ui.end_row();
            ui.label("Kohdehahmo");
            text(ui, "Kohdehahmo", &mut row.effect_actor, ID_LIMIT);
            ui.end_row();
            for (label, value) in [
                ("Aikasiirto (sekuntia)", offset),
                ("Kesto", duration),
                ("Paino (0–1)", weight),
                ("Häivytys sisään", fade_in),
                ("Häivytys ulos", fade_out),
            ] {
                ui.label(label);
                ui.add(egui::DragValue::new(value).speed(0.05)).named(label);
                ui.end_row();
            }
            ui.label("Yhdistämistapa");
            egui::ComboBox::from_id_salt("blend")
                .selected_text(clip_blend_label(*blend_mode))
                .show_ui(ui, |ui| {
                    for b in [ClipBlendMode::Override, ClipBlendMode::Additive] {
                        ui.selectable_value(blend_mode, b, clip_blend_label(b));
                    }
                })
                .named("Yhdistämistapa");
            ui.end_row();
        }
        RuleEffect::Camera {
            preset,
            offset,
            duration,
        } => {
            ui.label("Esiasetus");
            egui::ComboBox::from_id_salt("preset")
                .selected_text(camera_label(*preset))
                .show_ui(ui, |ui| {
                    for p in [
                        RuleCameraPreset::PushIn,
                        RuleCameraPreset::PullOut,
                        RuleCameraPreset::PanLeft,
                        RuleCameraPreset::PanRight,
                    ] {
                        ui.selectable_value(preset, p, camera_label(p));
                    }
                })
                .named("Esiasetus");
            ui.end_row();
            for (label, value) in [("Aikasiirto (sekuntia)", offset), ("Kesto", duration)] {
                ui.label(label);
                ui.add(egui::DragValue::new(value).speed(0.05)).named(label);
                ui.end_row();
            }
        }
    }
}

fn clip_blend_label(mode: ClipBlendMode) -> &'static str {
    match mode {
        ClipBlendMode::Override => "Korvaava",
        ClipBlendMode::Additive => "Lisäävä",
    }
}

fn camera_label(preset: RuleCameraPreset) -> &'static str {
    match preset {
        RuleCameraPreset::PushIn => "Lähennä",
        RuleCameraPreset::PullOut => "Loitonna",
        RuleCameraPreset::PanLeft => "Siirrä vasemmalle",
        RuleCameraPreset::PanRight => "Siirrä oikealle",
    }
}

fn trigger_label(t: RuleTrigger) -> &'static str {
    match t {
        RuleTrigger::Emotion => "Tunnetapahtuma",
        RuleTrigger::Speak => "Puhetapahtuma",
        RuleTrigger::Gesture => "Eletapahtuma",
        RuleTrigger::Move => "Liiketapahtuma",
        RuleTrigger::Time => "Määrätty aika",
        RuleTrigger::Key => "Näppäintapahtuma (tapahtumaloki)",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    pub(crate) const SOURCE: &str = "animation_clips:\n  wave: {duration: 2, bone_tracks: {head: [{at: 0, x: 2}, {at: 2, x: 4}]}}\ncharacters: {EMMA: {asset: a}}\nscenes:\n  - {id: shot, duration: 4, events: [{type: emotion, at: 1, actor: EMMA, value: happy}]}\n";
    fn scene() -> Scene {
        motion_script::parse(SOURCE).unwrap().scenes.remove(0)
    }
    fn run(mut draw: impl FnMut(&mut egui::Ui) -> bool) {
        let ctx = egui::Context::default();
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| assert!(!draw(ui)));
        });
    }
    #[test]
    fn cue_draft_applies_removes_and_rejects_invalid() {
        let mut draft = CueDraft::new(&scene(), 0);
        draft.add_cue();
        draft.cues[0].asset = "audio/door.wav".into();
        draft.cues[0].at = 1.5;
        let updated = draft.apply(SOURCE).unwrap();
        assert_eq!(
            motion_script::parse(&updated).unwrap().scenes[0]
                .composition
                .audio_cues,
            draft.cues
        );
        draft.mix.music.mute = true;
        let mixed = draft.apply(SOURCE).unwrap();
        assert_eq!(
            motion_script::parse(&mixed).unwrap().scenes[0]
                .composition
                .audio_mix,
            draft.mix
        );
        draft.cues[0].at = 9.0;
        assert!(draft.apply(SOURCE).is_err());
        draft.reset();
        assert!(draft.cues.is_empty());
        for _ in 0..80 {
            draft.add_cue();
        }
        assert_eq!(draft.cues.len(), MAX_AUDIO_CUES);
    }
    #[test]
    fn cue_controls_render_without_rewriting() {
        let mut draft = CueDraft::new(&scene(), 0);
        draft.cues.push(AudioCue {
            id: "x".into(),
            asset: "audio/x.wav".into(),
            at: 0.123456789,
            gain: 0.987654321,
            trim_start: 0.0,
            duration: Some(0.5),
            track: motion_script::AudioTrack::Music,
            pan: -0.123456789,
            fade_in: 0.1,
            fade_out: 0.2,
        });
        draft.mix.ducking = Some(Default::default());
        let expected = (draft.cues.clone(), draft.mix.clone());
        run(|ui| draft.ui(ui));
        assert_eq!((draft.cues.clone(), draft.mix.clone()), expected);
    }
    #[test]
    fn rule_draft_round_trips_applies_and_rejects_invalid() {
        let mut draft = RuleDraft::new(&Rules::new());
        draft.add_rule();
        draft.rows[0].name = "wave_happy".into();
        draft.rows[0].value = "happy".into();
        draft.rows[0].scenes = "shot, other".into();
        draft.rows[0].rule.effect = RuleEffect::Clip {
            clip: "wave".into(),
            actor: None,
            offset: 0.5,
            duration: 1.0,
            weight: 0.5,
            blend_mode: ClipBlendMode::Override,
            fade_in: 0.0,
            fade_out: 0.0,
        };
        draft.rows[0].effect_actor = "EMMA".into();
        // Unknown scene "other" is a real validation error.
        assert!(draft.apply(SOURCE).is_err());
        draft.rows[0].scenes = "shot".into();
        let updated = draft.apply(SOURCE).unwrap();
        let script = motion_script::parse(&updated).unwrap();
        let reopened = RuleDraft::new(&script.rules);
        assert_eq!(reopened.rules().unwrap(), draft.rules().unwrap());
        assert_eq!(reopened.rows[0].scenes, "shot");
        let mut dup = RuleDraft::new(&script.rules);
        dup.rows.push(dup.rows[0].clone());
        assert!(dup.apply(&updated).is_err());
        draft.rows.clear();
        let cleared = motion_script::parse(&draft.apply(&updated).unwrap()).unwrap();
        assert!(cleared.rules.is_empty());
    }
    #[test]
    fn rule_controls_render_without_rewriting() {
        let mut draft = RuleDraft::new(&Rules::new());
        draft.add_rule();
        draft.rows[0].rule.condition.from = Some(0.123456789);
        let expected = draft.rows.clone();
        run(|ui| draft.ui(ui));
        assert_eq!(draft.rows, expected);
    }
}
