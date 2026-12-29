//! A detached event draft. Applying it is an explicit document transaction.
use crate::a11y::Named;
use eframe::egui;
use motion_script::{Event, Script};

pub struct Draft {
    pub scene_index: usize,
    pub event_index: usize,
    pub event: Event,
}
impl Draft {
    pub fn new(script: &Script, scene_index: usize, event_index: usize) -> Option<Self> {
        Some(Self {
            scene_index,
            event_index,
            event: script
                .scenes
                .get(scene_index)?
                .events
                .get(event_index)?
                .clone(),
        })
    }

    /// Finnish message when the event's duration cannot be applied: it must
    /// be finite, positive and fit inside the scene.
    pub fn duration_problem(&self, scene_duration: f64) -> Option<String> {
        let (Event::Move { duration, .. } | Event::Gesture { duration, .. }) = &self.event else {
            return None;
        };
        let fits = duration.is_finite()
            && *duration > 0.0
            && scene_duration.is_finite()
            && *duration <= scene_duration;
        (!fits).then(|| "Keston on oltava positiivinen ja mahduttava kohtaukseen.".to_owned())
    }

    /// Return true only when the user requests validation and application.
    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        actors: &[String],
        scene_duration: Option<f64>,
        audio_choices: Option<&[String]>,
    ) -> bool {
        let (at, actor) = match &mut self.event {
            Event::Move { at, actor, .. }
            | Event::Speak { at, actor, .. }
            | Event::Emotion { at, actor, .. }
            | Event::Gesture { at, actor, .. }
            | Event::Face { at, actor, .. }
            | Event::Hold { at, actor, .. }
            | Event::Pose { at, actor, .. }
            | Event::Swap { at, actor, .. } => (at, actor),
        };
        egui::ComboBox::from_id_salt("event_actor")
            .selected_text(actor.as_str())
            .show_ui(ui, |ui| {
                for name in actors {
                    ui.selectable_value(actor, name.clone(), name);
                }
            })
            .named("Hahmo");
        number(ui, "Alku (s)", at);
        let problem = scene_duration.and_then(|scene| self.duration_problem(scene));
        match &mut self.event {
            Event::Move {
                x,
                y,
                duration,
                gait,
                ease,
                ..
            } => {
                number(ui, "X", x);
                number(ui, "Y", y);
                number(ui, "Kesto (s)", duration);
                duration_hint(ui, problem.as_deref());
                let current = gait.as_deref().unwrap_or("walk").to_owned();
                egui::ComboBox::from_label("Askellaji")
                    .selected_text(gait_label(&current))
                    .show_ui(ui, |ui| {
                        for name in motion_scene::GAITS {
                            if ui
                                .selectable_label(current == name, gait_label(name))
                                .clicked()
                            {
                                // Walking is the default and stays implicit in the source.
                                *gait = (name != "walk").then(|| name.into());
                            }
                        }
                    });
                let current = ease.as_deref().unwrap_or("linear").to_owned();
                egui::ComboBox::from_label("Vauhti")
                    .selected_text(ease_label(&current))
                    .show_ui(ui, |ui| {
                        for name in motion_scene::MOVE_EASES {
                            if ui
                                .selectable_label(current == name, ease_label(name))
                                .clicked()
                            {
                                // Constant speed is the default and stays implicit.
                                *ease = (name != "linear").then(|| name.into());
                            }
                        }
                    });
            }
            Event::Face { value, .. } => {
                egui::ComboBox::from_label("Suunta")
                    .selected_text(facing_label(value))
                    .show_ui(ui, |ui| {
                        for name in motion_scene::FACINGS {
                            ui.selectable_value(value, name.into(), facing_label(name));
                        }
                    });
            }
            Event::Emotion {
                value, intensity, ..
            } => {
                emotion(ui, "Ilme", value);
                strength(ui, intensity);
            }
            Event::Pose { value, .. } => {
                egui::ComboBox::from_label("Asento")
                    .selected_text(pose_label(value))
                    .show_ui(ui, |ui| {
                        for name in motion_script::POSES {
                            ui.selectable_value(value, name.into(), pose_label(name));
                        }
                    });
            }
            Event::Hold { hand, item, .. } => {
                egui::ComboBox::from_label("Käsi")
                    .selected_text(match hand {
                        motion_rig::HandSide::Left => "Vasen",
                        motion_rig::HandSide::Right => "Oikea",
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(hand, motion_rig::HandSide::Left, "Vasen");
                        ui.selectable_value(hand, motion_rig::HandSide::Right, "Oikea");
                    });
                let items: Vec<String> = motion_rig::stick_studio_hand_props()
                    .map(|c| c.items.iter().map(|i| i.id.clone()).collect())
                    .unwrap_or_default();
                egui::ComboBox::from_label("Esine")
                    .selected_text(item.as_deref().unwrap_or("(laskee käsistä)"))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(item, None, "(laskee käsistä)");
                        for id in items {
                            ui.selectable_value(item, Some(id.clone()), id);
                        }
                    });
            }
            Event::Swap { set, variant, .. } => {
                // Names refer to the character's swap sets; Käytä validates them.
                for (label, value) in [("Vaihtosarja", set), ("Vaihtoehto", variant)] {
                    ui.horizontal(|ui| {
                        ui.label(label);
                        ui.add(
                            crate::a11y::line(value)
                                .char_limit(motion_script::swaps::MAX_SWAP_NAME * 4),
                        )
                        .named(label);
                    });
                }
            }
            Event::Gesture {
                value, duration, ..
            } => {
                egui::ComboBox::from_label("Ele")
                    .selected_text(gesture_label(value))
                    .show_ui(ui, |ui| {
                        for name in motion_scene::GESTURES {
                            ui.selectable_value(value, name.into(), gesture_label(name));
                        }
                    });
                number(ui, "Kesto (s)", duration);
                duration_hint(ui, problem.as_deref());
            }
            Event::Speak {
                text,
                emotion: style,
                audio,
                intensity,
                ..
            } => {
                ui.label("Vuorosana");
                ui.add(
                    egui::TextEdit::multiline(text)
                        .desired_rows(4)
                        .char_limit(100_000),
                )
                .named("Vuorosana");
                let mut enabled = style.is_some();
                if ui
                    .checkbox(&mut enabled, "Repliikin ilmemerkintä")
                    .changed()
                {
                    *style = enabled.then(|| "neutral".into());
                    if !enabled {
                        *intensity = None;
                    }
                }
                if let Some(style) = style {
                    emotion(ui, "Repliikin ilme", style);
                    strength(ui, intensity);
                }
                if style.is_none() {
                    ui.small(EMOTION_NOTE);
                }
                let mut imported = audio.is_some();
                if ui.checkbox(&mut imported, "Käytä omaa äänitettä").changed() {
                    *audio = imported.then(String::new);
                }
                if let Some(path) = audio {
                    if let Some(choices) = audio_choices {
                        egui::ComboBox::from_label("Projektin äänite")
                            .selected_text(if path.is_empty() {
                                "Valitse äänite".to_owned()
                            } else {
                                crate::projects::file_name(std::path::Path::new(path))
                            })
                            .show_ui(ui, |ui| {
                                for choice in choices {
                                    let name =
                                        crate::projects::file_name(std::path::Path::new(choice));
                                    ui.selectable_value(path, choice.clone(), name);
                                }
                            })
                            .named("Projektin äänite");
                        if choices.is_empty() {
                            ui.weak(
                                "Tuo ensin äänite: Projektin asetukset, Resurssit · kuvat ja äänet.",
                            );
                        }
                    } else {
                        ui.label("Äänitiedoston polku");
                        ui.add(crate::a11y::line(path).char_limit(4096))
                            .named("Äänitiedoston polku");
                    }
                }
            }
        }
        ui.small("Kun käytät muutoksia, koko käsikirjoitus tarkistetaan. YAML-muotoilu yhtenäistetään ja kommentit poistetaan. Kumoa palauttaa edellisen lähteen.");
        ui.add_enabled(problem.is_none(), egui::Button::new("Käytä"))
            .clicked()
    }
}
fn duration_hint(ui: &mut egui::Ui, problem: Option<&str>) {
    if let Some(problem) = problem {
        ui.colored_label(crate::settings::error_color(ui.visuals()), problem);
    }
}
fn number(ui: &mut egui::Ui, label: &str, value: &mut f64) {
    ui.horizontal(|ui| {
        ui.label(label);
        ui.add(egui::DragValue::new(value).speed(0.1)).named(label);
    });
}
/// What an emotion setting really changes, shown where one is chosen. The
/// speech engines take no emotion input, so it must not read as a voice control.
pub(crate) const EMOTION_NOTE: &str =
    "Tunne ja voimakkuus muuttavat kuvaa (ilmettä ja asentoa), eivät puheen ääntä.";
/// The voice settings that reach the speech engine.
pub(crate) const VOICE_NOTE: &str = "Ääneen vaikuttavat puhemoottori, ääni, kieli ja puheen nopeus. Tunne, voimakkuus ja näyttelyprofiili eivät muuta ääntä.";

/// Emotion intensity: unset is the full expression (1).
fn strength(ui: &mut egui::Ui, intensity: &mut Option<f64>) {
    let mut value = intensity.unwrap_or(motion_script::DEFAULT_INTENSITY);
    ui.horizontal(|ui| {
        ui.label("Voimakkuus");
        if ui
            .add(egui::Slider::new(&mut value, 0.0..=1.0).step_by(0.05))
            .named("Voimakkuus")
            .changed()
        {
            *intensity = (value != motion_script::DEFAULT_INTENSITY).then_some(value);
        }
    });
    ui.small("Alle 0,3: tunne näkyy vain asennossa, kasvot pysyvät neutraaleina.");
    ui.small(EMOTION_NOTE);
}
fn emotion(ui: &mut egui::Ui, label: &str, value: &mut String) {
    egui::ComboBox::from_label(label)
        .selected_text(expression_label(value))
        .show_ui(ui, |ui| {
            for expression in ["neutral", "happy", "sad", "surprised", "angry"] {
                ui.selectable_value(value, expression.into(), expression_label(expression));
            }
        });
}

pub(crate) fn expression_label(value: &str) -> &str {
    match value {
        "neutral" => "Neutraali",
        "happy" => "Iloinen",
        "sad" => "Surullinen",
        "surprised" => "Yllättynyt",
        "angry" => "Vihainen",
        _ => value,
    }
}

pub(crate) fn gesture_label(value: &str) -> &str {
    match value {
        "wave" => "Vilkutus",
        "point" => "Osoitus",
        "nod" => "Nyökkäys",
        "shrug" => "Olankohautus",
        "shake_head" => "Päänpudistus",
        "facepalm" => "Kämmen otsalle",
        "arms_crossed" => "Kädet puuskassa",
        "thumbs_up" => "Peukku ylös",
        "bow" => "Kumarrus",
        "jump" => "Hyppy",
        "clap" => "Taputus",
        "think" => "Mietintä",
        "stumble" => "Kompastuminen",
        "laugh" => "Naurahdus",
        _ => value,
    }
}

pub(crate) fn pose_label(value: &str) -> &str {
    match value {
        "sit" => "Istuu",
        "stand" => "Seisoo",
        "crouch" => "Kyykky",
        "kneel" => "Polvillaan",
        "lie" => "Makaa",
        "fall" => "Kaatuu",
        _ => value,
    }
}

pub(crate) fn gait_label(value: &str) -> &str {
    match value {
        "walk" => "Kävely",
        "jog" => "Hölkkä",
        "run" => "Juoksu",
        "stroll" => "Löntystely",
        "sneak" => "Hiipiminen",
        "tiptoe" => "Varpaillaan",
        "limp" => "Ontuminen",
        "sprint" => "Pyrähdys",
        "backwards" => "Takaperin",
        "leap" => "Loikka",
        "carry" => "Kantaa",
        _ => value,
    }
}

pub(crate) fn ease_label(value: &str) -> &str {
    match value {
        "linear" => "Tasainen",
        "in" => "Kiihdyttää",
        "out" => "Jarruttaa",
        "in_out" => "Kiihdyttää ja jarruttaa",
        _ => value,
    }
}

pub(crate) fn facing_label(value: &str) -> &str {
    match value {
        "front" => "Edestä",
        "three_quarter_left" => "3/4 vasemmalle",
        "three_quarter_right" => "3/4 oikealle",
        "left" => "Profiili vasemmalle",
        "right" => "Profiili oikealle",
        "back" => "Selkä katsojaan",
        _ => value,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_gesture_is_labelled_in_finnish_not_with_an_english_name() {
        for key in [
            "wave",
            "point",
            "nod",
            "shrug",
            "shake_head",
            "facepalm",
            "arms_crossed",
            "thumbs_up",
            "bow",
            "jump",
            "clap",
            "think",
            "stumble",
            "laugh",
        ] {
            let label = gesture_label(key);
            assert_ne!(label.to_lowercase().replace(' ', "_"), key, "{key}");
            assert!(!label.eq_ignore_ascii_case("facepalm"), "{key}");
        }
        assert_eq!(gesture_label("facepalm"), "Kämmen otsalle");
    }

    fn move_draft(duration: f64) -> Draft {
        let script =
            motion_script::parse(include_str!("../../../examples/hello-emma.yaml")).unwrap();
        let mut draft = Draft::new(&script, 0, 0).unwrap();
        let Event::Move { duration: d, .. } = &mut draft.event else {
            panic!("first event is a move");
        };
        *d = duration;
        draft
    }

    #[test]
    fn duration_must_be_positive_finite_and_fit_the_scene() {
        for bad in [0.0, -1.0, f64::NAN, f64::INFINITY, 12.5] {
            let message = move_draft(bad).duration_problem(12.0).expect("rejected");
            assert_eq!(
                message,
                "Keston on oltava positiivinen ja mahduttava kohtaukseen."
            );
        }
        assert_eq!(move_draft(2.0).duration_problem(12.0), None);
        assert_eq!(move_draft(12.0).duration_problem(12.0), None);
    }

    #[test]
    fn events_without_a_duration_have_no_duration_problem() {
        let script =
            motion_script::parse(include_str!("../../../examples/hello-emma.yaml")).unwrap();
        let speak = script.scenes[0]
            .events
            .iter()
            .position(|event| matches!(event, Event::Speak { .. }))
            .unwrap();
        let draft = Draft::new(&script, 0, speak).unwrap();
        assert_eq!(draft.duration_problem(12.0), None);
    }

    #[test]
    fn the_apply_button_is_disabled_while_the_duration_is_invalid() {
        let ctx = egui::Context::default();
        let mut draft = move_draft(0.0);
        let mut applied = true;
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                applied = draft.ui(ui, &["EMMA".to_owned()], Some(12.0), None);
            });
        });
        assert!(!applied);
        let output = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                draft.ui(ui, &["EMMA".to_owned()], Some(12.0), None);
            });
        });
        let shown: String = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::epaint::Shape::Text(text) => Some(text.galley.text().to_owned()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("|");
        assert!(shown.contains("Keston on oltava positiivinen"), "{shown}");
    }
}
