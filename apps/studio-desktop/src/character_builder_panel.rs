//! Character builder window: pick body, head, hair, clothes and colours, see the
//! result and add it to the project as a new character.
//!
//! The preview goes through the same scene evaluation and renderer as export,
//! on one background thread at a time; nothing renders on the event loop.
use crate::a11y::Named;
use eframe::egui;
use motion_export::{ArtContext, ScenePreview};
use motion_library::character_builder::{
    build_character, Body, Hair, Head, Legs, Recipe, Rgb, Top,
};
use motion_lipsync::Viseme;
use motion_script::{Event, Layer, Script};
use motion_tts::CancellationToken;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;

const SAMPLE_RATE: f64 = 24_000.0;
const SEED_ACTOR: &str = "HAHMO";
const EMOTIONS: [(&str, &str); 5] = [
    ("neutral", "Neutraali"),
    ("happy", "Iloinen"),
    ("sad", "Surullinen"),
    ("surprised", "Yllättynyt"),
    ("angry", "Vihainen"),
];
const VISEMES: [(Viseme, &str); 13] = [
    (Viseme::Rest, "ilmeen mukaan"),
    (Viseme::Closed, "kiinni (m, p)"),
    (Viseme::TeethLip, "f, v"),
    (Viseme::TongueTeeth, "th"),
    (Viseme::TongueUp, "l, t"),
    (Viseme::Sibilant, "s"),
    (Viseme::Sh, "sh"),
    (Viseme::R, "r"),
    (Viseme::A, "a"),
    (Viseme::E, "e"),
    (Viseme::I, "i"),
    (Viseme::O, "o"),
    (Viseme::U, "u"),
];

/// Everything that changes the preview picture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    pub recipe: Recipe,
    pub emotion: &'static str,
    pub viseme: Viseme,
    pub blink: bool,
}
impl Default for Look {
    fn default() -> Self {
        Self {
            recipe: Recipe::default(),
            emotion: "neutral",
            viseme: Viseme::Rest,
            blink: false,
        }
    }
}

/// The built character as a screenplay declaration.
fn character(id: &str, recipe: &Recipe) -> Result<motion_script::Character, String> {
    let rig = build_character(id, recipe).map_err(|e| e.to_string())?;
    let mut character: motion_script::Character = serde_yaml::from_str(&format!(
        "{{asset: characters/{}-built-original, default_pose: idle}}",
        id.to_ascii_lowercase()
    ))
    .map_err(|e| e.to_string())?;
    character.rig = Some(rig);
    Ok(character)
}

/// `(width, height, RGBA)`.
type Picture = (usize, usize, Vec<u8>);

/// Render one preview frame.
pub fn render_preview(look: Look) -> Result<Picture, String> {
    let mut script: Script = motion_script::parse(
        "project: {fps: 24, width: 400, height: 520}\ncharacters: {}\nscenes: [{id: s, duration: 12, events: []}]\n",
    )
    .map_err(|e| e.to_string())?;
    let character = character(SEED_ACTOR, &look.recipe)?;
    let prepared = character
        .rig
        .as_ref()
        .ok_or("rig puuttuu")?
        .prepare()
        .map_err(|e| format!("{e:?}"))?;
    script.characters.insert(SEED_ACTOR.into(), character);
    script.scenes[0].events.push(Event::Emotion {
        at: 0.0,
        actor: SEED_ACTOR.into(),
        value: look.emotion.into(),
        intensity: None,
    });
    // The first moment after one second where the blink is (or is not) closed.
    let time = (100..1200)
        .map(|step| f64::from(step) / 100.0)
        .find(|&t| prepared.blink_active(SEED_ACTOR, t) == look.blink)
        .ok_or("räpäytyshetkeä ei löytynyt")?;
    let preview = ScenePreview::new(Arc::new(script), 0, Arc::new(ArtContext::default()), None)
        .map_err(|e| e.to_string())?;
    let frame = preview
        .render_with_mouths(
            (time * SAMPLE_RATE).round() as u64,
            520,
            Some(&[(SEED_ACTOR.to_string(), look.viseme)]),
            &CancellationToken::new(),
        )
        .map_err(|e| e.to_string())?;
    Ok((frame.width as usize, frame.height as usize, frame.rgba))
}

/// Add the built character to `source`, visible only in scene `scene_index`.
pub fn add_to_source(
    source: &str,
    id: &str,
    recipe: &Recipe,
    scene_index: usize,
) -> Result<String, String> {
    let mut script = motion_script::parse(source).map_err(|e| e.to_string())?;
    if script.characters.contains_key(id) {
        return Err(format!(
            "Hahmo {id} on jo projektissa; valitse toinen tunnus."
        ));
    }
    script.characters.insert(id.into(), character(id, recipe)?);
    for (index, scene) in script.scenes.iter_mut().enumerate() {
        scene.composition.layers.insert(
            id.into(),
            Layer {
                z: 0,
                visible: index == scene_index,
            },
        );
    }
    motion_script::to_source_preserving(&script, source).map_err(|e| e.to_string())
}

pub struct Panel {
    pub open: bool,
    id: String,
    look: Look,
    requested: Option<Look>,
    job: Option<Receiver<Result<Picture, String>>>,
    texture: Option<egui::TextureHandle>,
    error: String,
}
impl Default for Panel {
    fn default() -> Self {
        Self {
            open: false,
            id: "OMA_HAHMO".into(),
            look: Look::default(),
            requested: None,
            job: None,
            texture: None,
            error: String::new(),
        }
    }
}

fn pick<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    title: &str,
    value: &mut T,
    all: &[T],
    label: impl Fn(T) -> &'static str,
) {
    ui.label(title);
    egui::ComboBox::from_id_salt(("character_builder", title))
        .selected_text(label(*value))
        .show_ui(ui, |ui| {
            for &option in all {
                ui.selectable_value(value, option, label(option));
            }
        })
        .named(title);
    ui.end_row();
}
fn color(ui: &mut egui::Ui, title: &str, value: &mut Rgb) {
    ui.label(title);
    ui.color_edit_button_srgb(value).named(title);
    ui.end_row();
}

impl Panel {
    /// Collect a finished picture and start the next one when the look changed.
    fn refresh(&mut self, ctx: &egui::Context) {
        if let Some(job) = &self.job {
            match job.try_recv() {
                Ok(Ok((width, height, rgba))) => {
                    let image = egui::ColorImage::from_rgba_unmultiplied([width, height], &rgba);
                    self.texture = Some(ctx.load_texture(
                        "character_builder_preview",
                        image,
                        egui::TextureOptions::LINEAR,
                    ));
                    self.error.clear();
                    self.job = None;
                }
                Ok(Err(error)) => {
                    self.error = format!("Esikatselu epäonnistui: {error}");
                    self.job = None;
                }
                Err(TryRecvError::Empty) => ctx.request_repaint(),
                Err(TryRecvError::Disconnected) => {
                    self.error = "Esikatselutyö keskeytyi.".into();
                    self.job = None;
                }
            }
        }
        if self.job.is_none() && self.requested != Some(self.look) {
            let look = self.look;
            let (tx, rx) = mpsc::channel();
            std::thread::spawn(move || {
                let _ = tx.send(render_preview(look));
            });
            self.requested = Some(look);
            self.job = Some(rx);
            ctx.request_repaint();
        }
    }

    fn choices(&mut self, ui: &mut egui::Ui) {
        egui::Grid::new("character_builder_choices").show(ui, |ui| {
            let r = &mut self.look.recipe;
            pick(ui, "Vartalo", &mut r.body, Body::ALL, Body::label);
            pick(ui, "Pää", &mut r.head, Head::ALL, Head::label);
            pick(ui, "Hiukset", &mut r.hair, Hair::ALL, Hair::label);
            pick(ui, "Yläosa", &mut r.top, Top::ALL, Top::label);
            if r.top != Top::Dress {
                pick(ui, "Alaosa", &mut r.legs, Legs::ALL, Legs::label);
            }
            color(ui, "Ihon väri", &mut r.skin_color);
            color(ui, "Hiusten väri", &mut r.hair_color);
            color(ui, "Yläosan väri", &mut r.top_color);
            color(ui, "Alaosan väri", &mut r.legs_color);
            color(ui, "Kenkien väri", &mut r.shoe_color);
        });
        ui.separator();
        ui.label("Kokeile esikatselussa");
        egui::Grid::new("character_builder_acting").show(ui, |ui| {
            let emotions = EMOTIONS.map(|e| e.0);
            pick(ui, "Ilme", &mut self.look.emotion, &emotions, |value| {
                EMOTIONS.iter().find(|e| e.0 == value).map_or("?", |e| e.1)
            });
            let visemes = VISEMES.map(|v| v.0);
            pick(ui, "Suu", &mut self.look.viseme, &visemes, |value| {
                VISEMES.iter().find(|v| v.0 == value).map_or("?", |v| v.1)
            });
        });
        ui.checkbox(&mut self.look.blink, "Silmät kiinni (räpäytys)");
    }

    /// Show the window when open. Returns the id and recipe to add.
    pub fn ui(&mut self, ctx: &egui::Context, editable: bool) -> Option<(String, Recipe)> {
        if !self.open {
            return None;
        }
        self.refresh(ctx);
        let mut open = true;
        let mut add = None;
        egui::Window::new("Hahmonrakentaja")
            .open(&mut open)
            .default_width(620.0)
            .show(ctx, |ui| {
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        // Separators otherwise take the whole screen width.
                        ui.set_max_width(300.0);
                        self.choices(ui);
                        ui.separator();
                        ui.label("Hahmon tunnus (A–Z, 0–9, _ tai -)");
                        ui.add(crate::a11y::line(&mut self.id)).named("Hahmon tunnus");
                        if ui
                            .add_enabled(editable, egui::Button::new("Lisää projektiin"))
                            .on_hover_text(
                                "Lisää uuden hahmon näkyviin valittuun kohtaukseen. Kumoa poistaa sen.",
                            )
                            .clicked()
                        {
                            add = Some((self.id.trim().to_string(), self.look.recipe));
                        }
                    });
                    ui.vertical(|ui| {
                        if let Some(texture) = &self.texture {
                            ui.image((texture.id(), egui::vec2(300.0, 390.0)));
                        }
                        if self.job.is_some() {
                            ui.weak("Piirretään…");
                        }
                        if !self.error.is_empty() {
                            ui.colored_label(egui::Color32::LIGHT_RED, &self.error);
                        }
                    });
                });
            });
        self.open = open;
        add
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const SOURCE: &str = include_str!("../../../examples/hello-emma.yaml");

    #[test]
    fn preview_follows_choices_expression_mouth_and_blink() {
        let base = render_preview(Look::default()).unwrap();
        assert_eq!((base.0, base.1), (400, 520));
        assert_eq!(base, render_preview(Look::default()).unwrap());
        let mut looks = [Look::default(); 4];
        looks[0].emotion = "angry";
        looks[1].viseme = Viseme::A;
        looks[2].blink = true;
        looks[3].recipe.hair = Hair::Long;
        for look in looks {
            assert_ne!(base.2, render_preview(look).unwrap().2, "{look:?}");
        }
    }

    #[test]
    fn a_silent_character_keeps_the_emotion_mouth() {
        let mouth = |emotion: &str| {
            let added = add_to_source(SOURCE, "MINTTU", &Recipe::default(), 0).unwrap();
            let mut script = motion_script::parse(&added).unwrap();
            script.scenes[0].events = vec![Event::Emotion {
                at: 0.0,
                actor: "MINTTU".into(),
                value: emotion.into(),
                intensity: None,
            }];
            let mut scene = motion_scene::evaluate(&script, 0, 2.0).unwrap();
            motion_scene::apply_speech(&mut scene, &[]);
            let actor = scene.actors.iter().find(|a| a.id == "MINTTU").unwrap();
            let part = actor.mouth.as_ref().unwrap().part;
            actor.rigid_parts[part].points.len()
        };
        // The smile is a rounded polygon; the neutral mouth is an ellipse.
        assert_ne!(mouth("happy"), mouth("neutral"));
    }

    #[test]
    fn adds_a_new_character_to_the_selected_scene_only() {
        let (two, _) =
            crate::quick_start::append_scene(SOURCE, &crate::quick_start::Draft::default())
                .unwrap();
        let added = add_to_source(&two, "MINTTU", &Recipe::default(), 1).unwrap();
        let script = motion_script::parse(&added).unwrap();
        assert!(script.characters["MINTTU"].rig.is_some());
        assert!(!script.scenes[0].composition.layers["MINTTU"].visible);
        assert!(script.scenes[1].composition.layers["MINTTU"].visible);
        assert_eq!(
            script.characters.len(),
            motion_script::parse(&two).unwrap().characters.len() + 1
        );
        motion_scene::evaluate(&script, 1, 1.0).unwrap();
        assert!(add_to_source(&added, "MINTTU", &Recipe::default(), 0).is_err());
        assert!(add_to_source(&added, "EMMA", &Recipe::default(), 0).is_err());
        assert!(add_to_source(&added, "kaksi sanaa", &Recipe::default(), 0).is_err());
    }
}
