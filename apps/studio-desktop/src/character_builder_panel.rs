//! Character builder window: pick body, height, head, hair, eyes, clothes,
//! accessories and colours, see the result and add it to the project as a new
//! character, or give an existing character the built look. A basic
//! (built-in figure) character dressed this way moves onto the same rig,
//! joint editor, gestures and poses as every built character.
//!
//! The preview goes through the same scene evaluation and renderer as export,
//! on one background thread at a time; nothing renders on the event loop.
use crate::a11y::Named;
use eframe::egui;
use motion_export::{ArtContext, ScenePreview};
use motion_library::character_builder::{
    build_character, Body, Eyes, FacialHair, Glasses, Hair, Hat, Head, HeadSize, Height, Legs,
    Neckwear, Recipe, Rgb, Top,
};
use motion_lipsync::Viseme;
use motion_script::{Event, Layer, Script};
use motion_tts::CancellationToken;
use std::collections::BTreeMap;

/// Longest character id the builder accepts.
pub(crate) const MAX_ID_CHARS: usize = 48;

/// True when the id is longer than the builder accepts (counted in characters,
/// ignoring surrounding spaces). Long ids are reported, never cut silently.
pub(crate) fn id_too_long(id: &str) -> bool {
    id.trim().chars().count() > MAX_ID_CHARS
}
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
    rig_character(id, rig)
}

/// A screenplay character declaration around a ready rig.
pub fn rig_character(
    id: &str,
    rig: motion_rig::RigDefinition,
) -> Result<motion_script::Character, String> {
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
    add_character_to_source(source, id, character(id, recipe)?, scene_index)
}

/// Add any rig character declaration under `id`, visible only in scene
/// `scene_index`, in its own spot on stage. Shared by the builder and the SVG
/// import so both take the same validated, single-edit path.
pub fn add_character_to_source(
    source: &str,
    id: &str,
    character: motion_script::Character,
    scene_index: usize,
) -> Result<String, String> {
    let mut script = motion_script::parse(source).map_err(|e| e.to_string())?;
    if script.characters.contains_key(id) {
        return Err(format!(
            "Hahmo {id} on jo projektissa; valitse toinen tunnus."
        ));
    }
    script.characters.insert(id.into(), character);
    for (index, scene) in script.scenes.iter_mut().enumerate() {
        scene.composition.layers.insert(
            id.into(),
            Layer {
                z: 0,
                visible: index == scene_index,
            },
        );
    }
    let added = motion_script::to_source_preserving(&script, source).map_err(|e| e.to_string())?;
    place_apart(&added, id, scene_index)
}

/// Give the existing character `id` the built rig, keeping its voice, events,
/// keys and placement. A basic character becomes a rig character; a rig
/// character (built or not) gets the new look. Anything the rig system cannot
/// take over (bone keys of the built-in figure, its clip strengths or live
/// clips, joint keys on joints the built rig lacks) is reported, not dropped.
pub fn dress_in_source(source: &str, id: &str, recipe: &Recipe) -> Result<String, String> {
    let mut script = motion_script::parse(source).map_err(|e| e.to_string())?;
    let character = script
        .characters
        .get_mut(id)
        .ok_or_else(|| format!("Hahmoa {id} ei ole projektissa."))?;
    character.rig = Some(build_character(id, recipe).map_err(|e| e.to_string())?);
    let refused = |e: &dyn std::fmt::Display| {
        format!("{id} ei voi vielä siirtyä rakennetuksi hahmoksi: {e}. Poista tai muuta ensin nämä kohdat.")
    };
    let dressed = motion_script::to_source_preserving(&script, source).map_err(|e| refused(&e))?;
    motion_script::parse(&dressed).map_err(|e| refused(&e))?;
    Ok(dressed)
}

/// Give a newly added character its own spot on stage: a resting offset at the
/// start of the scene, chosen where it stands furthest from everyone else at
/// the start, middle and end of the scene. Without it every new character
/// appears on top of the others in the middle of the stage.
fn place_apart(source: &str, id: &str, scene_index: usize) -> Result<String, String> {
    let script = motion_script::parse(source).map_err(|e| e.to_string())?;
    let Some(scene) = script.scenes.get(scene_index) else {
        return Ok(source.into());
    };
    if scene.composition.actor_tracks.contains_key(id) {
        return Ok(source.into());
    }
    let width = f64::from(script.project.width);
    let mut others = Vec::new();
    let mut base = None;
    for time in [0.0, scene.duration / 2.0, scene.duration] {
        let evaluated =
            motion_scene::evaluate(&script, scene_index, time).map_err(|e| e.to_string())?;
        for actor in &evaluated.actors {
            let visible = scene
                .composition
                .layers
                .get(&actor.id)
                .is_none_or(|l| l.visible);
            if actor.id == id {
                base.get_or_insert(actor.x);
            } else if visible {
                others.push(actor.x);
            }
        }
    }
    let Some(base) = base else {
        return Ok(source.into());
    };
    let target = [0.5, 0.25, 0.75, 0.12, 0.88, 0.375, 0.625]
        .map(|fraction| fraction * width)
        .into_iter()
        .max_by(|a, b| {
            let gap = |x: f64| {
                others
                    .iter()
                    .map(|o| (o - x).abs())
                    .fold(f64::MAX, f64::min)
            };
            // Earlier candidates win ties, so an empty stage keeps the centre.
            gap(*a)
                .total_cmp(&gap(*b))
                .then(std::cmp::Ordering::Greater)
        })
        .unwrap_or(base);
    let offset = (target - base).round();
    if offset.abs() < 1.0 {
        return Ok(source.into());
    }
    let key = motion_script::ActorKey {
        x: offset,
        ..Default::default()
    };
    motion_script::apply_actor_track(source, scene_index, id, &[key]).map_err(|e| e.to_string())
}

/// What the window asks the editor to do.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// Add a new character with this id.
    Add(String, Recipe),
    /// Give the existing character this built look.
    Dress(String, Recipe),
}

pub struct Panel {
    pub open: bool,
    id: String,
    /// Recipes used this session, so reopening a character starts from its look.
    remembered: BTreeMap<String, Recipe>,
    /// Recipes that were replaced, so that undoing the replacement keeps the
    /// recipe of the look it brings back.
    earlier: Vec<(String, Recipe)>,
    /// Rigs that arrived without a recipe and must not inherit an older one.
    disowned: Vec<(String, motion_rig::RigDefinition)>,
    look: Look,
    requested: Option<Look>,
    job: Option<Receiver<Result<Picture, String>>>,
    texture: Option<egui::TextureHandle>,
    error: String,
    /// Result of the last "Lisää projektiin": `(ok, message)`.
    pub feedback: Option<(bool, String)>,
}
impl Default for Panel {
    fn default() -> Self {
        Self {
            open: false,
            id: "OMA_HAHMO".into(),
            remembered: BTreeMap::new(),
            earlier: Vec::new(),
            disowned: Vec::new(),
            look: Look::default(),
            requested: None,
            job: None,
            texture: None,
            error: String::new(),
            feedback: None,
        }
    }
}

/// Aspect of the preview frame (width / height).
const PREVIEW_ASPECT: f32 = 300.0 / 390.0;

/// Default window height: 660 px, but always inside a small screen.
fn default_window_height(screen_height: f32) -> f32 {
    (screen_height - 90.0).clamp(360.0, 660.0)
}

/// Pinned preview size for `available_height` of window content. Side by side
/// it may use the full height; stacked it takes at most two fifths of it so
/// the choices keep room.
fn preview_size(available_height: f32, wide: bool) -> egui::Vec2 {
    let share = if wide { 1.0 } else { 0.4 };
    let height = (available_height * share).clamp(120.0, 390.0);
    egui::vec2(height * PREVIEW_ASPECT, height)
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
            pick(ui, "Pituus", &mut r.height, Height::ALL, Height::label);
            pick(ui, "Pää", &mut r.head, Head::ALL, Head::label);
            pick(
                ui,
                "Pään koko",
                &mut r.head_size,
                HeadSize::ALL,
                HeadSize::label,
            );
            pick(ui, "Silmät", &mut r.eyes, Eyes::ALL, Eyes::label);
            pick(ui, "Hiukset", &mut r.hair, Hair::ALL, Hair::label);
            pick(ui, "Yläosa", &mut r.top, Top::ALL, Top::label);
            if r.top != Top::Dress {
                pick(ui, "Alaosa", &mut r.legs, Legs::ALL, Legs::label);
            }
            color(ui, "Ihon väri", &mut r.skin_color);
            // The brows take their shade from the hair colour.
            let hair = if r.hair == Hair::Bald {
                "Kulmakarvojen väri"
            } else {
                "Hiusten väri"
            };
            color(ui, hair, &mut r.hair_color);
            color(
                ui,
                if r.top == Top::Dress {
                    "Mekon väri"
                } else {
                    "Yläosan väri"
                },
                &mut r.top_color,
            );
            // A dress covers the legs choice; its colour would change nothing.
            if r.top != Top::Dress {
                color(ui, "Alaosan väri", &mut r.legs_color);
            }
            color(ui, "Kenkien väri", &mut r.shoe_color);
            pick(ui, "Lasit", &mut r.glasses, Glasses::ALL, Glasses::label);
            pick(ui, "Päähine", &mut r.hat, Hat::ALL, Hat::label);
            pick(ui, "Kaula", &mut r.neckwear, Neckwear::ALL, Neckwear::label);
            pick(
                ui,
                "Parta",
                &mut r.facial_hair,
                FacialHair::ALL,
                FacialHair::label,
            );
            // One colour for the hat, scarf and tie; hidden when none is worn.
            if r.hat != Hat::None || r.neckwear != Neckwear::None {
                color(ui, "Asusteiden väri", &mut r.accessory_color);
            }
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

    /// The scrolling column of choices, at most `height` tall.
    fn controls(
        &mut self,
        ui: &mut egui::Ui,
        editable: bool,
        selected: Option<(&str, bool)>,
        height: f32,
    ) -> Option<Action> {
        let mut add = None;
        egui::ScrollArea::vertical()
            .id_salt("character_builder_scroll")
            .max_height(height.max(120.0))
            .auto_shrink([false, false])
            .show(ui, |ui| {
        // Separators otherwise take the whole screen width.
        ui.set_max_width(300.0);
            self.choices(ui);
            ui.separator();
            ui.label("Hahmon tunnus (A–Z, 0–9, _ tai -)");
            let field = ui
                .add(crate::a11y::line(&mut self.id))
                .named("Hahmon tunnus");
            if field.changed() {
                self.feedback = None;
            }
            // No silent truncation: the count and the problem are visible.
            let length = self.id.trim().chars().count();
            let too_long = id_too_long(&self.id);
            if too_long {
                ui.colored_label(
                    crate::settings::error_color(ui.visuals()),
                    format!("Virhe: tunnus on liian pitkä ({length}/{MAX_ID_CHARS} merkkiä). Lyhennä sitä."),
                );
            } else if length * 4 >= MAX_ID_CHARS * 3 {
                ui.weak(format!("{length}/{MAX_ID_CHARS} merkkiä"));
            }
            let enter = field.lost_focus()
                && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let clicked = ui
                .add_enabled(editable && !too_long, egui::Button::new("Lisää projektiin"))
                .on_hover_text(
                    "Lisää uuden hahmon näkyviin valittuun kohtaukseen omalle paikalleen näyttämöllä. Kumoa poistaa sen.",
                )
                .on_disabled_hover_text(
                    "Avaa tai tarkista projekti ensin; lisääminen ei toimi toiston tai valmistelun aikana.",
                )
                .clicked();
            if editable && !too_long && (clicked || enter) {
                add = Some(Action::Add(self.id.trim().to_string(), self.look.recipe));
            }
            if let Some((selected, basic)) = selected {
                ui.separator();
                if let Some(recipe) = self.remembered.get(selected) {
                    if ui
                        .button(format!("Lataa hahmon {selected} valinnat"))
                        .on_hover_text("Palauttaa valinnat, joilla hahmo rakennettiin; ne tallentuvat projektin mukana.")
                        .clicked()
                    {
                        self.look.recipe = *recipe;
                    }
                }
                let (title, hint) = if basic {
                    (
                        format!("Muuta {selected} rakennetuksi hahmoksi"),
                        "Perushahmo saa tämän ulkoasun ja siirtyy samaan nivelmuokkaimeen, eleisiin ja asentoihin kuin rakennetut hahmot. Repliikit, liikkeet ja ääni säilyvät. Kumoa palauttaa perushahmon.",
                    )
                } else {
                    (
                        format!("Vaihda hahmon {selected} ulkoasu"),
                        "Korvaa valitun hahmon rakenteen tällä ulkoasulla. Repliikit, liikkeet, ääni ja vakionivelten avainruudut säilyvät. Kumoa palauttaa entisen.",
                    )
                };
                let clicked = ui
                    .add_enabled(editable, egui::Button::new(title))
                    .on_hover_text(hint)
                    .clicked();
                if editable && clicked {
                    add = Some(Action::Dress(selected.to_string(), self.look.recipe));
                }
            }
            if let Some((ok, message)) = &self.feedback {
                let color = if *ok {
                    crate::settings::accent_color(ui.visuals())
                } else {
                    egui::Color32::LIGHT_RED
                };
                ui.colored_label(color, message);
            }
            });
        add
    }

    /// The preview in a fixed frame, so the layout stays still while it renders.
    fn preview(&mut self, ui: &mut egui::Ui, size: egui::Vec2) {
        let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
        ui.painter()
            .rect_filled(rect, 6.0, egui::Color32::from_rgb(24, 30, 40));
        if let Some(texture) = &self.texture {
            egui::Image::new((texture.id(), size)).paint_at(ui, rect);
        }
        if self.job.is_some() {
            ui.weak("Piirretään…");
        }
        if !self.error.is_empty() {
            ui.colored_label(crate::settings::error_color(ui.visuals()), &self.error);
        }
    }

    /// Recipes of the characters in `script` that still wear a built rig; these
    /// are what the project keeps.
    pub fn recipes_for(&self, script: &motion_script::Script) -> BTreeMap<String, Recipe> {
        self.remembered
            .iter()
            .filter_map(|(id, latest)| {
                let rig = script.characters.get(id)?.rig.as_ref()?;
                let builds =
                    |recipe: &Recipe| build_character(id, recipe).is_ok_and(|built| built == *rig);
                let earlier = self.earlier.iter().rev().filter(|(of, _)| of == id);
                let recipe = std::iter::once(latest)
                    .chain(earlier.map(|(_, recipe)| recipe))
                    .find(|recipe| builds(recipe));
                let disowned = self.disowned.iter().any(|(of, own)| of == id && own == rig);
                // A hand-edited rig still keeps the latest choices.
                recipe
                    .or_else(|| (!disowned).then_some(latest))
                    .map(|recipe| (id.clone(), *recipe))
            })
            .collect()
    }

    /// Replace the remembered recipes, e.g. with those of a loaded project.
    /// Every remembered recipe, for undoing a project replacement.
    pub fn recipes(&self) -> BTreeMap<String, Recipe> {
        self.remembered.clone()
    }

    pub fn set_recipes(&mut self, recipes: BTreeMap<String, Recipe>) {
        self.remembered = recipes;
        self.earlier.clear();
        self.disowned.clear();
    }

    /// Remember the look given to `id` (after a successful add or dress).
    pub fn remember(&mut self, id: &str, recipe: Recipe) {
        if let Some(old) = self.remembered.insert(id.to_string(), recipe) {
            self.earlier.push((id.to_string(), old));
        }
    }

    /// `id` got `rig` from elsewhere without a recipe (see `cast`).
    pub fn disown(&mut self, id: &str, rig: motion_rig::RigDefinition) {
        self.disowned.push((id.to_string(), rig));
    }

    /// Show the window when open. `selected` is the character selected in the
    /// editor, if any, and whether it is a basic (built-in figure) character.
    pub fn ui(
        &mut self,
        ctx: &egui::Context,
        editable: bool,
        selected: Option<(&str, bool)>,
    ) -> Option<Action> {
        if !self.open {
            return None;
        }
        self.refresh(ctx);
        let mut open = true;
        let mut add = None;
        let height = default_window_height(ctx.screen_rect().height());
        crate::a11y::window(
            ctx,
            "Hahmonrakentaja",
            &mut open,
            true,
            move |window| {
                window
                    .default_width(660.0)
                    .default_height(height)
                    .min_width(360.0)
            },
            |ui| {
                // The preview stays pinned; only the choices scroll. Choices and
                // preview sit side by side when there is room, else stacked.
                let wide = ui.available_width() >= 600.0;
                let size = preview_size(ui.available_height(), wide);
                if wide {
                    ui.horizontal_top(|ui| {
                        let height = ui.available_height();
                        // `horizontal_top` hands its row layout to the scroll
                        // area; without `vertical` every choice would be laid
                        // out left to right and the window would grow sideways.
                        // The column gets the width the preview leaves over; a
                        // scroll area that fills the row would push the preview
                        // out of the window and make the window grow.
                        let width = (ui.available_width() - size.x - ui.spacing().item_spacing.x)
                            .clamp(240.0, 420.0);
                        add = ui
                            .vertical(|ui| {
                                ui.set_width(width);
                                self.controls(ui, editable, selected, height)
                            })
                            .inner;
                        ui.vertical(|ui| self.preview(ui, size));
                    });
                } else {
                    self.preview(ui, size);
                    ui.separator();
                    let height = ui.available_height();
                    add = self.controls(ui, editable, selected, height);
                }
            },
        );
        self.open = open;
        add
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_300_character_id_is_reported_not_cut_to_48() {
        assert!(!id_too_long(&"A".repeat(48)));
        assert!(!id_too_long(&format!("  {}  ", "A".repeat(48))));
        assert!(id_too_long(&"A".repeat(49)));
        let mut panel = Panel {
            id: "A".repeat(300),
            ..Panel::default()
        };
        let ctx = egui::Context::default();
        let mut action = None;
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                action = panel.controls(ui, true, None, 600.0);
            });
        });
        assert!(action.is_none());
        assert_eq!(panel.id.chars().count(), 300, "the text is kept as typed");
    }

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
    fn new_characters_get_their_own_spot_on_stage() {
        let one = add_to_source(SOURCE, "MINTTU", &Recipe::default(), 0).unwrap();
        let two = add_to_source(&one, "NOOA", &Recipe::default(), 0).unwrap();
        let script = motion_script::parse(&two).unwrap();
        let mut xs = Vec::new();
        for time in [0.0, 6.0, 12.0] {
            let scene = motion_scene::evaluate(&script, 0, time).unwrap();
            let x = |id: &str| scene.actors.iter().find(|a| a.id == id).unwrap().x;
            xs.push([x("MINTTU"), x("NOOA"), x("EMMA"), x("ALEX")]);
        }
        for [minttu, nooa, emma, alex] in xs {
            for other in [nooa, emma, alex] {
                assert!((minttu - other).abs() > 150.0, "{minttu} vs {other}");
            }
            for other in [emma, alex] {
                assert!((nooa - other).abs() > 150.0, "{nooa} vs {other}");
            }
        }
        // Deterministic: the same additions give the same source.
        let again = add_to_source(
            &add_to_source(SOURCE, "MINTTU", &Recipe::default(), 0).unwrap(),
            "NOOA",
            &Recipe::default(),
            0,
        )
        .unwrap();
        assert_eq!(two, again);
    }

    #[test]
    fn a_basic_character_can_take_the_built_look_and_keep_its_story() {
        let before = motion_script::parse(SOURCE).unwrap();
        assert!(before.characters["EMMA"].rig.is_none());
        let recipe = Recipe {
            height: Height::Tall,
            glasses: Glasses::Round,
            hat: Hat::Beanie,
            ..Recipe::default()
        };
        let dressed = dress_in_source(SOURCE, "EMMA", &recipe).unwrap();
        let after = motion_script::parse(&dressed).unwrap();
        let emma = &after.characters["EMMA"];
        assert_eq!(
            emma.rig.as_ref(),
            Some(&build_character("EMMA", &recipe).unwrap())
        );
        // Voice, events and the other character are untouched.
        assert_eq!(
            format!("{:?}", emma.voice),
            format!("{:?}", before.characters["EMMA"].voice)
        );
        assert_eq!(emma.asset, before.characters["EMMA"].asset);
        assert_eq!(after.scenes[0].events, before.scenes[0].events);
        assert_eq!(
            format!("{:?}", after.characters["ALEX"]),
            format!("{:?}", before.characters["ALEX"])
        );
        motion_scene::evaluate(&after, 0, 1.0).unwrap();
        // Dressing again replaces the look; unknown ids are refused.
        let again = dress_in_source(&dressed, "EMMA", &Recipe::default()).unwrap();
        let emma = &motion_script::parse(&again).unwrap().characters["EMMA"];
        assert_eq!(
            emma.rig.as_ref(),
            Some(&build_character("EMMA", &Recipe::default()).unwrap())
        );
        assert!(dress_in_source(SOURCE, "NOBODY", &recipe).is_err());
    }

    #[test]
    fn dressing_reports_what_the_rig_cannot_take_over() {
        // Bone keys of the built-in figure have no rig joint to land on.
        let script = motion_script::parse(SOURCE).unwrap();
        let mut keyed = script.clone();
        keyed.scenes[0].composition.bone_tracks.insert(
            "EMMA".into(),
            [(
                "chest".to_string(),
                vec![motion_script::ActorKey {
                    x: 3.0,
                    ..Default::default()
                }],
            )]
            .into(),
        );
        let source = motion_script::to_source(&keyed).unwrap();
        motion_script::parse(&source).unwrap();
        let error = dress_in_source(&source, "EMMA", &Recipe::default()).unwrap_err();
        assert!(error.contains("EMMA") && error.contains("bone"), "{error}");
        assert!(error.contains("ei voi vielä siirtyä"), "{error}");
    }

    #[test]
    fn every_new_choice_changes_the_preview() {
        let base = render_preview(Look::default()).unwrap();
        let mut looks = [Look::default(); 6];
        looks[0].recipe.height = Height::Short;
        looks[1].recipe.head_size = HeadSize::Large;
        looks[2].recipe.eyes = Eyes::Dots;
        looks[3].recipe.glasses = Glasses::Square;
        looks[4].recipe.hat = Hat::Cap;
        looks[5].recipe.facial_hair = FacialHair::Beard;
        for look in looks {
            assert_ne!(base.2, render_preview(look).unwrap().2, "{look:?}");
        }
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

    #[test]
    fn the_preview_stays_inside_the_window_at_small_screens() {
        // Window frame and title bar around the content.
        const CHROME: f32 = 70.0;
        for (screen_width, screen_height) in [(1408.0, 773.0), (1280.0, 720.0)] {
            let height = default_window_height(screen_height);
            assert!(
                height + 40.0 <= screen_height,
                "{height} on {screen_height}"
            );
            let content = height - CHROME;
            for wide in [true, false] {
                let size = preview_size(content, wide);
                assert!(size.y <= content, "{size:?} in {content}");
                if !wide {
                    // Stacked: the choices keep most of the height.
                    assert!(content - size.y >= content * 0.5);
                }
            }
            assert!(660.0 <= screen_width);
        }
        assert_eq!(default_window_height(2000.0), 660.0);
    }

    #[test]
    fn recipes_follow_built_characters_in_the_script() {
        let mut script = motion_script::parse(SOURCE).unwrap();
        let mut panel = Panel::default();
        panel.remember("EMMA", Recipe::default());
        // A basic character has no built rig, so nothing is kept for it.
        assert!(panel.recipes_for(&script).is_empty());
        let rig = build_character("EMMA", &Recipe::default()).unwrap();
        script.characters.get_mut("EMMA").unwrap().rig = Some(rig);
        let kept = panel.recipes_for(&script);
        assert_eq!(kept.len(), 1);
        let mut reopened = Panel::default();
        reopened.set_recipes(kept);
        assert_eq!(reopened.remembered.get("EMMA"), Some(&Recipe::default()));
    }

    /// Positions of the first text shape drawn with each of `texts`.
    fn text_positions(output: &egui::FullOutput, texts: &[&str]) -> Vec<Option<egui::Pos2>> {
        fn walk(shape: &egui::Shape, texts: &[&str], found: &mut Vec<Option<egui::Pos2>>) {
            match shape {
                egui::Shape::Text(text) => {
                    for (i, wanted) in texts.iter().enumerate() {
                        if found[i].is_none() && text.galley.text().starts_with(wanted) {
                            found[i] = Some(text.pos);
                        }
                    }
                }
                egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| walk(s, texts, found)),
                _ => {}
            }
        }
        let mut found = vec![None; texts.len()];
        for clipped in &output.shapes {
            walk(&clipped.shape, texts, &mut found);
        }
        found
    }

    #[test]
    fn side_by_side_layout_stacks_the_choices_and_keeps_the_window_on_screen() {
        for (width, height) in [(1408.0, 773.0), (1280.0, 720.0)] {
            let ctx = egui::Context::default();
            let mut panel = Panel {
                open: true,
                ..Panel::default()
            };
            let mut output = None;
            for _ in 0..4 {
                output = Some(ctx.run(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(width, height),
                        )),
                        ..Default::default()
                    },
                    |ctx| {
                        panel.ui(ctx, true, None);
                    },
                ));
            }
            assert!(
                ctx.used_rect().right() <= width,
                "window grew to {:?} on a {width}x{height} screen",
                ctx.used_rect()
            );
            let found = text_positions(
                &output.unwrap(),
                &["Kokeile esikatselussa", "Hahmon tunnus (A"],
            );
            let acting = found[0].expect("acting heading drawn");
            // The id field sits below the acting block, not beside it.
            if let Some(id) = found[1] {
                assert!(id.y > acting.y, "{id:?} vs {acting:?} at {width}x{height}");
            }
            // The choices column stays narrow, so the window fits the screen.
            assert!(acting.x < 400.0, "{acting:?} at {width}x{height}");
        }
    }
}
