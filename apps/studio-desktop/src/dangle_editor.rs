//! Editable secondary motion ("jouset") of one character's custom rig: which
//! joints dangle, their spring (a named profile or own mass, stiffness and
//! damping), the tip that lags and the largest swing. Edits stay in a draft
//! until "Käytä jouset", which writes the rig's `dangles` into the screenplay
//! (one undoable structure edit). Scene evaluation, preview and export all use
//! the same `dangles` (see `motion-scene/src/dangle.rs`).
use crate::a11y::Named;
use eframe::egui;
use motion_animation::spring::{SpringParams, SpringProfile};
use motion_rig::{DangleDefinition, RigDefinition};
use motion_script::Script;

/// Finnish label of a spring profile.
pub fn profile_label(profile: SpringProfile) -> &'static str {
    match profile {
        SpringProfile::Snappy => "Napakka",
        SpringProfile::Gentle => "Pehmeä",
        SpringProfile::Bouncy => "Pomppiva",
        SpringProfile::Stiff => "Jäykkä",
        SpringProfile::Wobbly => "Hyllyvä",
    }
}

/// The named profile whose coefficients equal the dangle's, if any.
pub fn matching_profile(dangle: &DangleDefinition) -> Option<SpringProfile> {
    SpringProfile::ALL
        .into_iter()
        .find(|p| p.coefficients() == (dangle.mass, dangle.stiffness, dangle.damping))
}

/// A new dangle on `joint` with the gentle profile, a tip 40 units below the
/// joint and a 0.4 rad limit.
pub fn new_dangle(joint: &str) -> DangleDefinition {
    let (mass, stiffness, damping) = SpringProfile::Gentle.coefficients();
    DangleDefinition {
        joint: joint.into(),
        mass,
        stiffness,
        damping,
        tip: [0.0, 40.0],
        limit: 0.4,
    }
}

/// Joints of `rig` that may dangle (not the root, not an IK, grip or ground
/// contact joint nor their ancestor), in rig order.
pub fn eligible_joints(rig: &RigDefinition) -> Vec<String> {
    let Ok(prepared) = rig.prepare() else {
        return Vec::new();
    };
    rig.joints
        .iter()
        .filter(|joint| motion_animation::dangle_joint(&prepared, &joint.id).is_ok())
        .map(|joint| joint.id.clone())
        .collect()
}

impl crate::Studio {
    /// The selected character's springs, edited as a draft kept in egui's
    /// temporary memory and applied as one structure edit.
    pub(crate) fn dangle_ui(&mut self, ui: &mut egui::Ui) {
        let Some(script) = &self.script else {
            return;
        };
        let Some(actor) = self
            .selected_actor
            .as_deref()
            .or_else(|| script.characters.keys().next().map(String::as_str))
        else {
            return;
        };
        let id = egui::Id::new("dangle_draft");
        let stored: Option<(String, Draft)> = ui.data(|d| d.get_temp(id));
        let mut draft = match stored {
            Some((source, draft)) if source == self.source && draft.actor == actor => draft,
            _ => match Draft::for_actor(script, actor) {
                Some(draft) => draft,
                None => {
                    ui.weak(format!(
                        "{actor}: jouset tarvitsevat oman rigin (hahmonrakentaja tai oma hahmo)."
                    ));
                    return;
                }
            },
        };
        ui.label(egui::RichText::new(format!("Jouset: {actor}")).strong());
        let idle = !self.busy && !self.diagnostics_busy && !self.export_busy && !self.setup_busy;
        let apply = ui.add_enabled_ui(idle, |ui| draft.ui(ui)).inner;
        let result = apply.then(|| draft.apply(&self.source));
        ui.data_mut(|d| d.insert_temp(id, (self.source.clone(), draft)));
        if let Some(result) = result {
            self.apply_structure(result.map_err(motion_script::Error::Validation));
        }
    }
}

#[derive(Clone)]
pub struct Draft {
    pub actor: String,
    original: Vec<DangleDefinition>,
    pub dangles: Vec<DangleDefinition>,
    joints: Vec<String>,
}

impl Draft {
    /// `None` when the actor has no custom rig (dangles need rig joints).
    pub fn for_actor(script: &Script, actor: &str) -> Option<Self> {
        let rig = script.characters.get(actor)?.rig.as_ref()?;
        Some(Self {
            actor: actor.into(),
            original: rig.dangles.clone(),
            dangles: rig.dangles.clone(),
            joints: eligible_joints(rig),
        })
    }
    pub fn changed(&self) -> bool {
        self.dangles != self.original
    }
    /// The screenplay with this draft's dangles on the actor's rig. Fails with
    /// a readable reason when a dangle is invalid; the screenplay is unchanged.
    pub fn apply(&self, source: &str) -> Result<String, String> {
        let mut script = motion_script::parse(source).map_err(|e| e.to_string())?;
        let rig = script
            .characters
            .get_mut(&self.actor)
            .and_then(|c| c.rig.as_mut())
            .ok_or("Hahmolla ei enää ole omaa rigiä.")?;
        rig.dangles = self.dangles.clone();
        for dangle in &rig.dangles {
            if !dangle.is_valid() {
                return Err(format!(
                    "Nivelen {} jousen arvot ovat sallittujen rajojen ulkopuolella.",
                    dangle.joint
                ));
            }
        }
        let prepared = rig
            .prepare()
            .map_err(|e| format!("Rig ei kelpaa jousten kanssa: {e}"))?;
        for dangle in &rig.dangles {
            motion_animation::dangle_joint(&prepared, &dangle.joint).map_err(|e| e.to_string())?;
        }
        motion_script::to_source_preserving(&script, source).map_err(|e| e.to_string())
    }

    /// Draw the editor; returns true when the user asked to apply the draft.
    pub fn ui(&mut self, ui: &mut egui::Ui) -> bool {
        ui.weak(
            "Jouset heiluttavat hiuksia, huivin päätä, solmiota tai helmaa hahmon liikkeen \
             jäljessä. Sama tulos esikatselussa, aikahypyssä ja viennissä.",
        );
        if self.joints.is_empty() {
            ui.weak(
                "Tällä rigillä ei ole jousiksi sopivia niveliä (juuri, raajat ja niiden \
                 yläpuoliset nivelet on varattu IK:lle, otteille ja jalkojen kosketukselle).",
            );
        }
        let mut remove = None;
        for (index, dangle) in self.dangles.iter_mut().enumerate() {
            ui.push_id(index, |ui| {
                ui.separator();
                ui.horizontal(|ui| {
                    egui::ComboBox::from_label("Nivel")
                        .selected_text(dangle.joint.as_str())
                        .show_ui(ui, |ui| {
                            for joint in &self.joints {
                                ui.selectable_value(&mut dangle.joint, joint.clone(), joint);
                            }
                        });
                    if ui.button("Poista").clicked() {
                        remove = Some(index);
                    }
                });
                let current = matching_profile(dangle);
                egui::ComboBox::from_label("Profiili")
                    .selected_text(current.map_or("Oma", profile_label))
                    .show_ui(ui, |ui| {
                        for profile in SpringProfile::ALL {
                            if ui
                                .selectable_label(current == Some(profile), profile_label(profile))
                                .clicked()
                            {
                                (dangle.mass, dangle.stiffness, dangle.damping) =
                                    profile.coefficients();
                            }
                        }
                    });
                ui.horizontal(|ui| {
                    ui.add(
                        egui::DragValue::new(&mut dangle.mass)
                            .range(motion_rig::MIN_DANGLE_COEFFICIENT..=motion_rig::MAX_DANGLE_MASS)
                            .speed(0.05)
                            .prefix("massa "),
                    )
                    .named("Massa");
                    ui.add(
                        egui::DragValue::new(&mut dangle.stiffness)
                            .range(
                                motion_rig::MIN_DANGLE_COEFFICIENT
                                    ..=motion_rig::MAX_DANGLE_STIFFNESS,
                            )
                            .speed(1.0)
                            .prefix("jäykkyys "),
                    )
                    .named("Jäykkyys");
                    ui.add(
                        egui::DragValue::new(&mut dangle.damping)
                            .range(
                                motion_rig::MIN_DANGLE_COEFFICIENT
                                    ..=motion_rig::MAX_DANGLE_STIFFNESS,
                            )
                            .speed(0.2)
                            .prefix("vaimennus "),
                    )
                    .named("Vaimennus");
                });
                if let Ok(params) = SpringParams::new(dangle.mass, dangle.stiffness, dangle.damping)
                {
                    ui.weak(format!(
                        "ζ {:.2} · {:.1} Hz · asettuu noin {:.2} s",
                        crate::fmt_ui::Num(params.damping_ratio()),
                        crate::fmt_ui::Num(params.natural_frequency() / std::f64::consts::TAU),
                        crate::fmt_ui::Num(params.follow_window())
                    ));
                }
                ui.horizontal(|ui| {
                    ui.label("Kärki (nivelen omissa koordinaateissa)");
                    ui.add(
                        egui::DragValue::new(&mut dangle.tip[0])
                            .speed(0.5)
                            .prefix("x "),
                    )
                    .named("Kärjen x");
                    ui.add(
                        egui::DragValue::new(&mut dangle.tip[1])
                            .speed(0.5)
                            .prefix("y "),
                    )
                    .named("Kärjen y");
                });
                let mut degrees = dangle.limit.to_degrees();
                if ui
                    .add(egui::Slider::new(&mut degrees, 1.0..=180.0).text("Suurin heilahdus (°)"))
                    .changed()
                {
                    dangle.limit = degrees.to_radians();
                }
                if !dangle.is_valid() {
                    ui.colored_label(
                        crate::settings::error_color(ui.visuals()),
                        "Kärjen etäisyys 1–10000 ja heilahdus 1–180°.",
                    );
                }
            });
        }
        if let Some(index) = remove {
            self.dangles.remove(index);
        }
        let free = self
            .joints
            .iter()
            .find(|joint| !self.dangles.iter().any(|d| &d.joint == *joint))
            .cloned();
        let mut apply = false;
        ui.horizontal(|ui| {
            if ui
                .add_enabled(free.is_some(), egui::Button::new("Lisää jousi"))
                .clicked()
            {
                if let Some(joint) = &free {
                    self.dangles.push(new_dangle(joint));
                }
            }
            apply = ui
                .add_enabled(self.changed(), egui::Button::new("Käytä jouset"))
                .clicked();
            if ui
                .add_enabled(self.changed(), egui::Button::new("Palauta"))
                .clicked()
            {
                self.dangles = self.original.clone();
            }
        });
        apply
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use motion_library::character_builder::{build_character, Hair, Recipe};

    fn script() -> (String, Script) {
        let mut script = motion_script::parse(
            "project: {fps: 24, width: 640, height: 480}\ncharacters: {}\nscenes: [{id: s, duration: 2, events: []}]\n",
        )
        .unwrap();
        let mut character: motion_script::Character =
            serde_yaml::from_str("{asset: characters/a}").unwrap();
        let recipe = Recipe {
            hair: Hair::Long,
            ..Recipe::default()
        };
        character.rig = Some(build_character("A", &recipe).unwrap());
        script.characters.insert("A".into(), character);
        let source = motion_script::to_source(&script).unwrap();
        (source.clone(), motion_script::parse(&source).unwrap())
    }

    #[test]
    fn every_dangle_control_has_an_accessible_name_and_a_large_target() {
        let (_, script) = script();
        assert!(!Draft::for_actor(&script, "A").unwrap().dangles.is_empty());
        let mut studio = crate::Studio::default();
        studio.source = motion_script::to_source(&script).unwrap();
        studio.script = Some(script);
        studio.selected_actor = Some("A".into());
        let ctx = egui::Context::default();
        crate::studio_theme(&ctx);
        ctx.enable_accesskit();
        let mut output = None;
        for _ in 0..2 {
            output = Some(ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| studio.dangle_ui(ui));
            }));
        }
        let (unnamed, small) = crate::a11y::audit(&output.unwrap());
        assert!(unnamed.is_empty(), "{unnamed:?}");
        assert!(small.is_empty(), "{small:?}");
    }

    #[test]
    fn built_characters_list_only_safe_joints_and_profiles_round_trip() {
        let (_, script) = script();
        let draft = Draft::for_actor(&script, "A").unwrap();
        assert!(draft.joints.contains(&"hair".to_string()));
        assert!(draft.joints.contains(&"head".to_string()));
        for reserved in ["root", "torso", "hand_r", "thigh_l"] {
            assert!(!draft.joints.contains(&reserved.to_string()), "{reserved}");
        }
        assert_eq!(
            matching_profile(&draft.dangles[0]),
            Some(SpringProfile::Gentle)
        );
    }

    #[test]
    fn applied_edits_change_only_the_dangles_and_invalid_ones_are_refused() {
        let (source, script) = script();
        let mut draft = Draft::for_actor(&script, "A").unwrap();
        (
            draft.dangles[0].mass,
            draft.dangles[0].stiffness,
            draft.dangles[0].damping,
        ) = SpringProfile::Wobbly.coefficients();
        draft.dangles.push(new_dangle("head"));
        let edited = motion_script::parse(&draft.apply(&source).unwrap()).unwrap();
        let rig = edited.characters["A"].rig.as_ref().unwrap();
        assert_eq!(rig.dangles, draft.dangles);
        let mut before = script.characters["A"].rig.clone().unwrap();
        before.dangles = rig.dangles.clone();
        assert_eq!(&before, rig, "nothing but the dangles changed");
        draft.dangles[0].joint = "hand_r".into();
        assert!(draft.apply(&source).is_err());
        draft.dangles[0].joint = "hair".into();
        draft.dangles[0].limit = 0.0;
        assert!(draft.apply(&source).is_err());
    }

    const TIMES: [f64; 8] = [0.0, 0.5, 1.9, 2.2, 2.5, 2.8, 3.5, 5.9];

    fn animated_source() -> String {
        let (_, mut script) = script();
        let rig = script
            .characters
            .get_mut("A")
            .unwrap()
            .rig
            .as_mut()
            .unwrap();
        rig.dangles.clear();
        script.scenes[0].duration = 6.0;
        script.scenes[0].events = serde_yaml::from_str(
            "[{type: move, at: 0.5, actor: A, x: 400, y: 300, duration: 1.5, gait: run}, \
              {type: gesture, at: 2.2, actor: A, value: wave, duration: 1.0}]",
        )
        .unwrap();
        motion_script::to_source(&script).unwrap()
    }

    fn frames(script: &Script, order: &[f64]) -> Vec<(f64, motion_scene::EvaluatedScene)> {
        order
            .iter()
            .map(|&t| (t, motion_scene::evaluate(script, 0, t).unwrap()))
            .collect()
    }

    /// "Käytä jouset" -> Kumoa -> Tee uudelleen restores exactly the evaluated
    /// scene of the applied springs, at every time and in any query order.
    #[test]
    fn apply_undo_redo_cycle_restores_the_evaluated_scene() {
        let source = animated_source();
        let mut studio = crate::Studio::default();
        studio.source = source.clone();
        studio.validate();
        studio.history.reset(&studio.source);
        let off = frames(studio.script.as_ref().unwrap(), &TIMES);

        let mut draft = Draft::for_actor(studio.script.as_ref().unwrap(), "A").unwrap();
        draft.dangles.push(new_dangle("head"));
        studio.apply_structure(Ok(draft.apply(&source).unwrap()));
        let applied_source = studio.source.clone();
        assert_ne!(applied_source, source);
        let on = frames(studio.script.as_ref().unwrap(), &TIMES);
        assert_ne!(on, off, "the spring must change the scene");

        studio.undo_edit(false);
        assert_eq!(studio.source, source);
        assert_eq!(frames(studio.script.as_ref().unwrap(), &TIMES), off);
        studio.undo_edit(true);
        assert_eq!(studio.source, applied_source);
        let mut reversed = TIMES;
        reversed.reverse();
        for (t, scene) in frames(studio.script.as_ref().unwrap(), &reversed) {
            let first = on.iter().find(|(u, _)| *u == t).unwrap();
            assert_eq!(scene, first.1, "t={t} after redo");
        }
        // Repeated cycles stay identical.
        for _ in 0..2 {
            studio.undo_edit(false);
            studio.undo_edit(true);
            assert_eq!(frames(studio.script.as_ref().unwrap(), &TIMES), on);
        }
    }
}
