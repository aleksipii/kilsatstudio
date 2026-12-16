//! IK posing: drag a hand or foot on the stage to key an IK target, and edit
//! those keys on the IK lanes of the timeline.
//!
//! Targets are stored in `composition.ik_tracks` in the actor's own
//! coordinates, so `motion-scene` evaluates them identically for preview and
//! export. Every committed change is one validated source edit: one undo step.
//! Pointer state here is ephemeral and never part of the document.
use crate::a11y::Named;
use crate::{direct_manipulation, timeline_view, Studio, ACCENT};
use eframe::egui;
use motion_scene::{ActorPose, EvaluatedScene, LimbEnds, Vec2};
use motion_script::{ActorEasing, IkKey, IkSupport, IkTrack, Script, IK_EFFECTORS};

/// Grab radius of a stage handle and a timeline key, in points.
const HANDLE_RADIUS: f32 = 12.0;
/// Local units one nudge button press moves the target.
const NUDGE: f64 = 5.0;
/// Target nudge buttons. The arrows come from egui's bundled icon font:
/// the text font has no U+2190 arrows and would draw empty boxes.
const NUDGE_BUTTONS: [(&str, &str, f64, f64); 4] = [
    ("⬅", "Siirrä IK-kohdetta vasemmalle", -NUDGE, 0.0),
    ("⬆", "Siirrä IK-kohdetta ylös", 0.0, -NUDGE),
    ("⬇", "Siirrä IK-kohdetta alas", 0.0, NUDGE),
    ("➡", "Siirrä IK-kohdetta oikealle", NUDGE, 0.0),
];
/// Height of one IK lane on the timeline.
const LANE: f32 = 18.0;
/// Label column of the timeline, shared with the event tracks.
const LABEL_WIDTH: f32 = 112.0;
/// Keys closer than this are the same key.
const SAME_TIME: f64 = 1e-6;

const LANES_NAME: &str = "IK-raidat. Vasen- ja oikeanuoli valitsee edellisen tai seuraavan avaimen, ylös- ja alasnuoli vaihtaa raitaa, Alt+vasen- tai oikeanuoli siirtää avainta ruudun (Alt+Shift: 10 ruutua), Enter lisää avaimen toistopäähän nykyisestä asennosta, Delete poistaa avaimen, Esc peruu vedon. Kumoa palauttaa jokaisen muutoksen yhdellä askeleella.";

/// Finnish name of a hand or foot.
pub fn effector_label(effector: &str) -> &'static str {
    match effector {
        "hand_l" => "vasen käsi",
        "hand_r" => "oikea käsi",
        "foot_l" => "vasen jalka",
        "foot_r" => "oikea jalka",
        _ => "tuntematon raaja",
    }
}

/// Why `rig` cannot take an IK track for `effector`, in Finnish.
fn support_problem(rig: Option<&motion_rig::RigDefinition>, effector: &str) -> Option<String> {
    let label = effector_label(effector);
    match motion_script::ik_support(rig, effector) {
        IkSupport::Supported => None,
        IkSupport::NoRig => Some(
            "Sisäänrakennetulla tikku-ukolla ei ole kaksiluisia raajoja, joten IK-veto ei toimi sille. Käytä hahmoa, jolla on nivelhahmo (esimerkiksi Hahmonrakentajan tai tikku-ukkostudion hahmo).".into(),
        ),
        IkSupport::MissingJoints(missing) => Some(format!(
            "IK ei ole käytettävissä ({label}): nivelhahmosta puuttuvat nivelet {}.",
            missing.join(", ")
        )),
        IkSupport::WrongParent { joint, parent } => Some(format!(
            "IK ei ole käytettävissä ({label}): nivelen {joint} pitää olla nivelen {parent} lapsi."
        )),
        IkSupport::UnknownEffector => Some(format!("Tuntematon raaja {effector}.")),
    }
}

/// The hands and feet of `actor` that IK can pose, or a Finnish explanation.
pub fn supported_effectors(script: &Script, actor: &str) -> Result<Vec<&'static str>, String> {
    let character = script
        .characters
        .get(actor)
        .ok_or_else(|| format!("Hahmoa {actor} ei enää ole."))?;
    let rig = character.rig.as_ref();
    let supported: Vec<_> = IK_EFFECTORS
        .into_iter()
        .filter(|effector| support_problem(rig, effector).is_none())
        .collect();
    if !supported.is_empty() {
        return Ok(supported);
    }
    if rig.is_none() {
        return Err(support_problem(None, IK_EFFECTORS[0]).unwrap_or_default());
    }
    Err(format!(
        "Hahmon {actor} nivelhahmossa ei ole yhtään kaksiluista raajaketjua (olkavarsi–kyynärvarsi–käsi tai reisi–sääri–jalka, nivelet kuten upper_arm_l, forearm_l, hand_l tai thigh_l, shin_l, foot_l), joten IK-veto ei toimi sille."
    ))
}

/// Actor-local point under the scene-space `world` point.
pub fn world_to_local(pose: &ActorPose, world: Vec2) -> Vec2 {
    motion_animation::Transform2 {
        translation: Vec2::new(pose.x, pose.y),
        rotation: pose.rotation,
        scale: pose.scale,
    }
    .affine()
    .inverse()
    .point(world)
}

fn clamp_target(point: Vec2) -> Option<Vec2> {
    let limit = motion_script::MAX_IK_COORDINATE;
    (point.x.is_finite() && point.y.is_finite())
        .then(|| Vec2::new(point.x.clamp(-limit, limit), point.y.clamp(-limit, limit)))
}

/// Add or replace the key at `at` with an explicit target.
pub fn record_key(
    source: &str,
    scene_index: usize,
    actor: &str,
    effector: &str,
    at: f64,
    target: Vec2,
) -> Result<String, String> {
    let target = clamp_target(target).ok_or("IK-kohde ei ole äärellinen piste.")?;
    motion_script::set_ik_key(
        source,
        scene_index,
        actor,
        effector,
        IkKey::new(at, target.x, target.y),
    )
    .map_err(|error| format!("IK-avainta ei voitu tallentaa: {error}"))
}

/// Where `effector` of `actor` is at `at` after every layer, actor-local.
pub fn current_end(
    script: &Script,
    scene_index: usize,
    actor: &str,
    effector: &str,
    at: f64,
) -> Result<Vec2, String> {
    let ends = motion_scene::limb_ends(script, scene_index, at)
        .map_err(|error| format!("Asentoa ei voitu laskea: {error}"))?;
    find_end(&ends, actor, effector).ok_or_else(|| {
        format!(
            "Hahmolla {actor} ei ole raajaa {} tässä kohtauksessa.",
            effector_label(effector)
        )
    })
}

fn find_end(ends: &LimbEnds, actor: &str, effector: &str) -> Option<Vec2> {
    ends.get(actor)?
        .iter()
        .find(|end| end.effector == effector)
        .map(|end| end.position)
}

/// A key on one actor's track for one hand or foot.
#[derive(Clone, Debug, PartialEq)]
pub struct KeyRef {
    pub actor: String,
    pub effector: String,
    pub at: f64,
}

/// One committed IK edit or navigation request.
#[derive(Clone, Debug, PartialEq)]
pub enum IkAction {
    Seek(f64),
    /// Key the current pose of the limb at `at`.
    Add {
        actor: String,
        effector: String,
        at: f64,
    },
    Move {
        key: KeyRef,
        to: f64,
    },
    Delete(KeyRef),
    Shape {
        key: KeyRef,
        easing: ActorEasing,
        weight: f64,
    },
    Flip {
        actor: String,
        effector: String,
        flip: bool,
    },
    RemoveTrack {
        actor: String,
        effector: String,
    },
    /// Move the target at the playhead by screen-space units.
    Nudge {
        actor: String,
        effector: String,
        dx: f64,
        dy: f64,
    },
}

/// A hand or foot being dragged on the stage.
struct StageDrag {
    source: String,
    scene_index: usize,
    playhead: f64,
    /// Key time: the playhead on the frame grid.
    at: f64,
    rect: egui::Rect,
    /// Camera and canvas size of the dragged frame, without actors.
    frame: EvaluatedScene,
    to_local: motion_rig::Affine2,
    actor: String,
    effector: &'static str,
}

impl StageDrag {
    fn target(&self, pointer: egui::Pos2) -> Option<Vec2> {
        let world = direct_manipulation::canvas_to_world(self.rect, &self.frame, pointer)?;
        clamp_target(self.to_local.point(Vec2::new(world[0], world[1])))
    }
}

struct KeyDrag {
    key: KeyRef,
    origin_x: f32,
    proposed: f64,
}

/// Stage and timeline IK state; view state only.
#[derive(Default)]
pub struct IkTool {
    pub enabled: bool,
    /// Index into `IK_EFFECTORS` for the panel buttons.
    pub effector: usize,
    pub selected: Option<KeyRef>,
    stage: Option<StageDrag>,
    key_drag: Option<KeyDrag>,
    /// Weight being dragged in the key inspector, committed on release.
    weight_draft: Option<f64>,
    /// Limb ends for (source, scene, time).
    ends: Option<(String, usize, f64, LimbEnds)>,
}

impl IkTool {
    /// Leave IK mode and forget pointer state.
    pub fn cancel(&mut self) {
        self.stage = None;
        self.key_drag = None;
        self.weight_draft = None;
    }
    fn ends(&mut self, script: &Script, source: &str, scene_index: usize, time: f64) -> &LimbEnds {
        let stale = self.ends.as_ref().is_none_or(|(s, i, t, _)| {
            s != source || *i != scene_index || t.to_bits() != time.to_bits()
        });
        if stale {
            let ends = motion_scene::limb_ends(script, scene_index, time).unwrap_or_default();
            self.ends = Some((source.to_owned(), scene_index, time, ends));
        }
        &self.ends.as_ref().expect("filled above").3
    }
}

fn key_of(scene: &motion_script::Scene, key: &KeyRef) -> Option<IkKey> {
    scene
        .composition
        .ik_tracks
        .get(&key.actor)?
        .get(&key.effector)?
        .keys
        .iter()
        .find(|k| (k.at - key.at).abs() < SAME_TIME)
        .copied()
}

/// A stage IK drag's uncommitted key, compared between frames so the
/// native canvas re-renders while the pointer moves.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LiveIkKey {
    scene_index: usize,
    actor: String,
    effector: &'static str,
    at: f64,
    x: f64,
    y: f64,
}

impl LiveIkKey {
    /// Write the key into `script`, replacing a key at the same time.
    pub(crate) fn stage(&self, script: &mut Script) {
        let Some(scene) = script.scenes.get_mut(self.scene_index) else {
            return;
        };
        let track = scene
            .composition
            .ik_tracks
            .entry(self.actor.clone())
            .or_default()
            .entry(self.effector.to_owned())
            .or_default();
        match track
            .keys
            .iter_mut()
            .find(|k| (k.at - self.at).abs() < SAME_TIME)
        {
            Some(existing) => {
                existing.x = self.x;
                existing.y = self.y;
                existing.weight = 1.0;
            }
            None => {
                let index = track.keys.partition_point(|k| k.at < self.at);
                track
                    .keys
                    .insert(index, IkKey::new(self.at, self.x, self.y));
            }
        }
    }
}

fn easing_label(easing: ActorEasing) -> &'static str {
    crate::bone_editor::easing_label(easing)
}

impl IkTool {
    /// Whether a hand or foot is being dragged on the stage.
    pub(crate) fn dragging(&self) -> bool {
        self.stage.is_some()
    }
}

impl Studio {
    /// The key the current stage drag would write, if a drag is in progress
    /// on the shown scene and playhead.
    pub(crate) fn live_ik_key(&self, ctx: &egui::Context) -> Option<LiveIkKey> {
        let drag = self.ik.stage.as_ref()?;
        if drag.source != self.source
            || drag.scene_index != self.scene_index
            || drag.playhead != self.playhead
        {
            return None;
        }
        let target = ctx
            .input(|i| i.pointer.interact_pos())
            .and_then(|p| drag.target(p))?;
        Some(LiveIkKey {
            scene_index: drag.scene_index,
            actor: drag.actor.clone(),
            effector: drag.effector,
            at: drag.at,
            x: target.x,
            y: target.y,
        })
    }

    /// Put the key being dragged into `script` so the stage shows the pose live.
    pub(crate) fn stage_ik_drag(&self, script: &mut Script, ctx: &egui::Context) {
        if let Some(key) = self.live_ik_key(ctx) {
            key.stage(script);
        }
    }

    /// Screen positions of the selected actor's poseable hands and feet.
    fn ik_handles(
        &mut self,
        rect: egui::Rect,
        scene: &EvaluatedScene,
    ) -> Vec<(&'static str, egui::Pos2)> {
        let (Some(script), Some(actor)) = (&self.script, self.selected_actor.as_deref()) else {
            return Vec::new();
        };
        let Ok(supported) = supported_effectors(script, actor) else {
            return Vec::new();
        };
        let Some(pose) = scene.actors.iter().find(|pose| pose.id == actor) else {
            return Vec::new();
        };
        let ends = self
            .ik
            .ends(script, &self.source, self.scene_index, self.playhead);
        supported
            .into_iter()
            .filter_map(|effector| {
                let world = pose.local_to_world(find_end(ends, actor, effector)?);
                Some((
                    effector,
                    direct_manipulation::screen_point(rect, scene, world.x, world.y),
                ))
            })
            .collect()
    }

    /// The stage in IK mode: handles on the selected actor's hands and feet;
    /// dragging one keys its target at the playhead on release.
    pub(crate) fn ik_canvas_ui(
        &mut self,
        ui: &mut egui::Ui,
        rect: egui::Rect,
        scene: &EvaluatedScene,
        enabled: bool,
    ) {
        let stale = self.ik.stage.as_ref().is_some_and(|drag| {
            drag.source != self.source
                || drag.scene_index != self.scene_index
                || drag.playhead != self.playhead
                || drag.rect != rect
                || drag.frame.camera != scene.camera
        });
        let escape = self.ik.stage.is_some() && ui.input(|i| i.key_pressed(egui::Key::Escape));
        if !enabled || stale || escape {
            if escape {
                self.status = "IK-veto peruttiin.".into();
            }
            self.ik.stage = None;
        }
        let response = ui
            .add_enabled_ui(enabled, |ui| {
                ui.interact(
                    rect,
                    ui.id().with("ik-canvas"),
                    egui::Sense::click_and_drag(),
                )
                .named("Näyttämö: vedä hahmon kättä tai jalkaa (IK)")
            })
            .inner;
        let handles = self.ik_handles(rect, scene);
        let near = |pointer: egui::Pos2| {
            handles
                .iter()
                .filter(|(_, at)| at.distance(pointer) <= HANDLE_RADIUS)
                .min_by(|a, b| a.1.distance(pointer).total_cmp(&b.1.distance(pointer)))
                .map(|(effector, _)| *effector)
        };
        if response.clicked() {
            if let Some(pointer) = response.interact_pointer_pos() {
                match near(pointer) {
                    Some(effector) => self.select_ik_effector(effector),
                    None => {
                        self.selected_actor = direct_manipulation::pick(rect, scene, pointer);
                        self.explain_ik_support();
                    }
                }
            }
        }
        if response.drag_started() {
            if let Some(pointer) = ui.input(|i| i.pointer.press_origin()) {
                match near(pointer) {
                    Some(effector) => self.begin_ik_drag(rect, scene, effector),
                    None => {
                        self.selected_actor = direct_manipulation::pick(rect, scene, pointer);
                        self.explain_ik_support();
                    }
                }
            }
        }
        let painter = ui.painter().with_clip_rect(rect);
        if let Some(pose) = scene
            .actors
            .iter()
            .find(|pose| Some(&pose.id) == self.selected_actor.as_ref())
        {
            painter.rect_stroke(
                direct_manipulation::actor_bounds(rect, scene, pose),
                3.0,
                egui::Stroke::new(1.0_f32, ACCENT.gamma_multiply(0.6)),
                egui::StrokeKind::Inside,
            );
        }
        let chosen = IK_EFFECTORS.get(self.ik.effector).copied();
        for (effector, at) in &handles {
            let active = Some(*effector) == chosen;
            painter.circle(
                *at,
                if active { 8.0 } else { 6.0 },
                egui::Color32::from_rgba_unmultiplied(20, 24, 30, 170),
                egui::Stroke::new(if active { 2.5_f32 } else { 1.5_f32 }, ACCENT),
            );
        }
        if let Some(position) = response.hover_pos() {
            if let Some(effector) = near(position) {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                response.clone().on_hover_text(format!(
                    "Vedä: {}. Vapautus tallentaa IK-avaimen toistopään kohtaan.",
                    effector_label(effector)
                ));
            }
        }
        let pointer = ui.input(|i| i.pointer.interact_pos());
        if let (Some(drag), Some(pointer)) = (&self.ik.stage, pointer) {
            painter.circle_stroke(pointer, 9.0, egui::Stroke::new(2.0_f32, ACCENT));
            painter.text(
                pointer + egui::vec2(12.0, -12.0),
                egui::Align2::LEFT_BOTTOM,
                format!(
                    "{} · {:.2} s",
                    effector_label(drag.effector),
                    crate::fmt_ui::Num(drag.at)
                ),
                egui::FontId::proportional(12.0),
                ACCENT,
            );
            ui.ctx().request_repaint();
        }
        if response.drag_stopped() {
            if let (Some(drag), Some(pointer)) = (self.ik.stage.take(), pointer) {
                self.commit_ik_drag(drag, pointer);
            }
        } else if self.ik.stage.is_some() && !ui.input(|i| i.pointer.primary_down()) {
            self.ik.stage = None;
        }
    }

    fn select_ik_effector(&mut self, effector: &str) {
        if let Some(index) = IK_EFFECTORS.iter().position(|e| *e == effector) {
            self.ik.effector = index;
        }
    }

    /// Say why the selected actor has no handles, if it has none.
    fn explain_ik_support(&mut self) {
        if let (Some(script), Some(actor)) = (&self.script, &self.selected_actor) {
            if let Err(reason) = supported_effectors(script, actor) {
                self.status = reason;
            }
        }
    }

    fn begin_ik_drag(&mut self, rect: egui::Rect, scene: &EvaluatedScene, effector: &'static str) {
        let (Some(script), Some(actor)) = (&self.script, self.selected_actor.clone()) else {
            return;
        };
        let Some(pose) = scene.actors.iter().find(|pose| pose.id == actor) else {
            return;
        };
        let at = match direct_manipulation::snapped_time(script, self.scene_index, self.playhead) {
            Ok(at) => at,
            Err(error) => {
                self.status = error;
                return;
            }
        };
        self.flush_text_edit();
        self.select_ik_effector(effector);
        self.ik.stage = Some(StageDrag {
            source: self.source.clone(),
            scene_index: self.scene_index,
            playhead: self.playhead,
            at,
            rect,
            frame: EvaluatedScene {
                actors: Vec::new(),
                ..scene.clone()
            },
            to_local: motion_animation::Transform2 {
                translation: Vec2::new(pose.x, pose.y),
                rotation: pose.rotation,
                scale: pose.scale,
            }
            .affine()
            .inverse(),
            actor,
            effector,
        });
    }

    fn commit_ik_drag(&mut self, drag: StageDrag, pointer: egui::Pos2) {
        if !self.editing_idle() || self.scene_playing() || drag.source != self.source {
            return;
        }
        let Some(target) = drag.target(pointer) else {
            self.status = "Vapauta veto näyttämön sisällä tallentaaksesi IK-avaimen.".into();
            return;
        };
        let result = record_key(
            &self.source,
            drag.scene_index,
            &drag.actor,
            drag.effector,
            drag.at,
            target,
        );
        let ok = result.is_ok();
        self.apply_artist_source(
            result,
            &format!(
                "IK-avain tallennettu: {} {}, {:.2} s. Kumoa palauttaa edellisen asennon.",
                drag.actor,
                effector_label(drag.effector),
                crate::fmt_ui::Num(drag.at)
            ),
        );
        if ok {
            self.playhead = drag.playhead;
            self.ik.selected = Some(KeyRef {
                actor: drag.actor,
                effector: drag.effector.to_owned(),
                at: drag.at,
            });
        }
    }

    /// The IK switch and, when on, the limb chooser and keyboard-reachable
    /// key and nudge buttons for the selected actor.
    pub(crate) fn ik_panel_ui(&mut self, ui: &mut egui::Ui) {
        let before = self.ik.enabled;
        ui.checkbox(&mut self.ik.enabled, "IK-veto: kädet ja jalat")
            .on_hover_text("Vedä valitun hahmon kättä tai jalkaa näyttämöllä. Kyynärpää tai polvi taipuu itse, ja vapautus tallentaa IK-avaimen toistopään kohtaan. Avaimet näkyvät aikajanan IK-raidoilla.");
        if before != self.ik.enabled {
            self.ik.cancel();
            self.character_drag = None;
        }
        if !self.ik.enabled {
            return;
        }
        let Some(script) = &self.script else {
            ui.weak("Paina Tarkista, jotta hahmot voi poseerata.");
            return;
        };
        let Some(actor) = self.selected_actor.clone() else {
            ui.weak("Valitse hahmo näyttämöltä: sen kädet ja jalat saavat vetokahvat.");
            return;
        };
        let supported = match supported_effectors(script, &actor) {
            Ok(supported) => supported,
            Err(reason) => {
                ui.colored_label(egui::Color32::from_rgb(230, 180, 90), reason);
                return;
            }
        };
        let rig = script.characters.get(&actor).and_then(|c| c.rig.as_ref());
        let enabled = self.editing_idle() && !self.scene_playing();
        let mut action = None;
        ui.horizontal_wrapped(|ui| {
            for (index, effector) in IK_EFFECTORS.into_iter().enumerate() {
                let available = supported.contains(&effector);
                let response = ui.add_enabled(
                    available,
                    egui::SelectableLabel::new(self.ik.effector == index, effector_label(effector)),
                );
                let response = match support_problem(rig, effector) {
                    Some(reason) => response.on_disabled_hover_text(reason),
                    None => response,
                };
                if response.clicked() {
                    self.ik.effector = index;
                }
            }
        });
        let effector = IK_EFFECTORS[self.ik.effector.min(IK_EFFECTORS.len() - 1)];
        if !supported.contains(&effector) {
            ui.weak("Valitse raaja, jolla on kaksiluinen ketju.");
            return;
        }
        let track: Option<IkTrack> = script
            .scenes
            .get(self.scene_index)
            .and_then(|scene| scene.composition.ik_tracks.get(&actor))
            .and_then(|tracks| tracks.get(effector))
            .cloned();
        ui.add_enabled_ui(enabled, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui
                    .button("Lisää IK-avain nykyisestä asennosta")
                    .on_hover_text("Kiinnittää raajan nykyisen paikan toistopään kohtaan.")
                    .clicked()
                {
                    action = Some(IkAction::Add {
                        actor: actor.clone(),
                        effector: effector.into(),
                        at: self.playhead,
                    });
                }
                ui.label("Siirrä kohdetta:");
                for (label, name, dx, dy) in NUDGE_BUTTONS {
                    if ui.button(label).named(name).on_hover_text(name).clicked() {
                        action = Some(IkAction::Nudge {
                            actor: actor.clone(),
                            effector: effector.into(),
                            dx,
                            dy,
                        });
                    }
                }
            });
            if let Some(track) = &track {
                ui.horizontal_wrapped(|ui| {
                    let mut flip = track.flip_bend;
                    if ui
                        .checkbox(&mut flip, "Käännä taivutus")
                        .on_hover_text("Taivuttaa kyynärpään tai polven toiselle puolelle.")
                        .changed()
                    {
                        action = Some(IkAction::Flip {
                            actor: actor.clone(),
                            effector: effector.into(),
                            flip,
                        });
                    }
                    if ui.button("Poista IK-raita").clicked() {
                        action = Some(IkAction::RemoveTrack {
                            actor: actor.clone(),
                            effector: effector.into(),
                        });
                    }
                    ui.weak(format!("{} avainta", track.keys.len()));
                });
            }
        });
        if let Some(action) = action {
            self.apply_ik_action(action);
        }
    }

    /// Apply one IK edit as a single validated, undoable source change.
    pub(crate) fn apply_ik_action(&mut self, action: IkAction) {
        if let IkAction::Seek(time) = action {
            self.seek_scene(time);
            return;
        }
        if !self.editing_idle() || self.scene_playing() {
            return;
        }
        let Some(script) = self.script.clone() else {
            return;
        };
        let scene = self.scene_index;
        let fps = f64::from(script.project.fps.max(1));
        let snap = |time: f64| direct_manipulation::snapped_time(&script, scene, time);
        let mut select = None;
        let (result, message): (Result<String, String>, String) = match action {
            IkAction::Seek(_) => unreachable!("handled above"),
            IkAction::Add {
                actor,
                effector,
                at,
            } => {
                let result = snap(at).and_then(|at| {
                    let end = current_end(&script, scene, &actor, &effector, at)?;
                    select = Some(KeyRef {
                        actor: actor.clone(),
                        effector: effector.clone(),
                        at,
                    });
                    record_key(&self.source, scene, &actor, &effector, at, end)
                });
                (
                    result,
                    format!("IK-avain lisätty: {actor} {}.", effector_label(&effector)),
                )
            }
            IkAction::Nudge {
                actor,
                effector,
                dx,
                dy,
            } => {
                let result = snap(self.playhead).and_then(|at| {
                    let end = current_end(&script, scene, &actor, &effector, at)?;
                    let evaluated = motion_scene::evaluate(&script, scene, at)
                        .map_err(|error| format!("Asentoa ei voitu laskea: {error}"))?;
                    let pose = evaluated
                        .actors
                        .iter()
                        .find(|pose| pose.id == actor)
                        .ok_or("Hahmo ei näy tässä kohtauksessa.")?;
                    // Screen directions, whichever way the actor faces.
                    let world = pose.local_to_world(end);
                    let moved = Vec2::new(world.x + dx, world.y + dy);
                    let target = world_to_local(pose, moved);
                    select = Some(KeyRef {
                        actor: actor.clone(),
                        effector: effector.clone(),
                        at,
                    });
                    record_key(&self.source, scene, &actor, &effector, at, target)
                });
                (result, "IK-kohdetta siirretty.".into())
            }
            IkAction::Move { key, to } => {
                let to = ((to * fps).round() / fps)
                    .clamp(0.0, script.scenes.get(scene).map_or(0.0, |s| s.duration));
                let result = motion_script::move_ik_key(
                    &self.source,
                    scene,
                    &key.actor,
                    &key.effector,
                    key.at,
                    to,
                )
                .map_err(|error| format!("IK-avainta ei voitu siirtää: {error}"));
                select = Some(KeyRef { at: to, ..key });
                (
                    result,
                    format!(
                        "IK-avain siirretty kohtaan {:.3} s.",
                        crate::fmt_ui::Num(to)
                    ),
                )
            }
            IkAction::Delete(key) => (
                motion_script::remove_ik_key(
                    &self.source,
                    scene,
                    &key.actor,
                    &key.effector,
                    key.at,
                )
                .map_err(|error| format!("IK-avainta ei voitu poistaa: {error}")),
                "IK-avain poistettu. Kumoa palauttaa sen.".into(),
            ),
            IkAction::Shape {
                key,
                easing,
                weight,
            } => {
                let result = motion_script::set_ik_key_shape(
                    &self.source,
                    scene,
                    &key.actor,
                    &key.effector,
                    key.at,
                    easing,
                    weight,
                )
                .map_err(|error| format!("IK-avaimen muutos epäonnistui: {error}"));
                select = Some(key);
                (result, "IK-avaimen siirtymä päivitetty.".into())
            }
            IkAction::Flip {
                actor,
                effector,
                flip,
            } => (
                motion_script::set_ik_flip_bend(&self.source, scene, &actor, &effector, flip)
                    .map_err(|error| format!("Taivutusta ei voitu muuttaa: {error}")),
                "Taivutussuunta päivitetty.".into(),
            ),
            IkAction::RemoveTrack { actor, effector } => (
                motion_script::remove_ik_track(&self.source, scene, &actor, &effector)
                    .map_err(|error| format!("IK-raitaa ei voitu poistaa: {error}")),
                "IK-raita poistettu. Kumoa palauttaa sen.".into(),
            ),
        };
        let ok = result.is_ok();
        self.apply_artist_source(result, &message);
        if ok {
            self.ik.selected = select;
        }
    }
}

/// Rows of the IK lanes: actor, effector and track, in a stable order.
fn rows(scene: &motion_script::Scene) -> Vec<(&str, &str, &IkTrack)> {
    scene
        .composition
        .ik_tracks
        .iter()
        .flat_map(|(actor, tracks)| {
            IK_EFFECTORS.into_iter().filter_map(move |effector| {
                tracks
                    .get(effector)
                    .map(|track| (actor.as_str(), effector, track))
            })
        })
        .collect()
}

/// The key `step` keys away from the selection (or the playhead) in `row`.
fn neighbour(track: &IkTrack, from: f64, forward: bool) -> Option<f64> {
    if forward {
        track
            .keys
            .iter()
            .map(|k| k.at)
            .find(|at| *at > from + SAME_TIME)
    } else {
        track
            .keys
            .iter()
            .rev()
            .map(|k| k.at)
            .find(|at| *at < from - SAME_TIME)
    }
}

fn nearest(track: &IkTrack, time: f64) -> Option<f64> {
    track
        .keys
        .iter()
        .map(|k| k.at)
        .min_by(|a, b| (a - time).abs().total_cmp(&(b - time).abs()))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum LaneKey {
    Select { forward: bool },
    Row { down: bool },
    Nudge(i32),
    Delete,
    Add,
    Cancel,
}

pub(crate) fn read_lane_key(input: &mut egui::InputState) -> Option<LaneKey> {
    use egui::{Key, Modifiers};
    let mut take = |modifiers, key| input.consume_key(modifiers, key);
    for (modifiers, frames) in [(Modifiers::ALT | Modifiers::SHIFT, 10), (Modifiers::ALT, 1)] {
        if take(modifiers, Key::ArrowLeft) {
            return Some(LaneKey::Nudge(-frames));
        }
        if take(modifiers, Key::ArrowRight) {
            return Some(LaneKey::Nudge(frames));
        }
    }
    let none = Modifiers::NONE;
    [
        (Key::ArrowLeft, LaneKey::Select { forward: false }),
        (Key::ArrowRight, LaneKey::Select { forward: true }),
        (Key::ArrowUp, LaneKey::Row { down: false }),
        (Key::ArrowDown, LaneKey::Row { down: true }),
        (Key::Delete, LaneKey::Delete),
        (Key::Backspace, LaneKey::Delete),
        (Key::Enter, LaneKey::Add),
        (Key::Escape, LaneKey::Cancel),
    ]
    .into_iter()
    .find(|(key, _)| take(none, *key))
    .map(|(_, command)| command)
}

/// Turn a lane key into an action, updating the selection.
fn lane_command(
    command: LaneKey,
    tool: &mut IkTool,
    rows: &[(&str, &str, &IkTrack)],
    playhead: f64,
    fps: u32,
) -> Option<IkAction> {
    if rows.is_empty() {
        return None;
    }
    let row = tool
        .selected
        .as_ref()
        .and_then(|key| {
            rows.iter()
                .position(|(a, e, _)| *a == key.actor && *e == key.effector)
        })
        .unwrap_or(0);
    let select = |tool: &mut IkTool, row: usize, at: f64| {
        let (actor, effector, _) = rows[row];
        tool.selected = Some(KeyRef {
            actor: actor.into(),
            effector: effector.into(),
            at,
        });
        Some(IkAction::Seek(at))
    };
    match command {
        LaneKey::Select { forward } => {
            let from = tool.selected.as_ref().map_or(playhead, |key| key.at);
            let at = neighbour(rows[row].2, from, forward).or_else(|| {
                tool.selected
                    .is_none()
                    .then(|| nearest(rows[row].2, playhead))
                    .flatten()
            })?;
            select(tool, row, at)
        }
        LaneKey::Row { down } => {
            let next = if down {
                (row + 1).min(rows.len() - 1)
            } else {
                row.saturating_sub(1)
            };
            let at = nearest(rows[next].2, playhead)?;
            select(tool, next, at)
        }
        LaneKey::Nudge(frames) => {
            let key = tool.selected.clone()?;
            let to = key.at + f64::from(frames) / f64::from(fps.max(1));
            Some(IkAction::Move { key, to })
        }
        LaneKey::Delete => tool.selected.clone().map(IkAction::Delete),
        LaneKey::Add => {
            let (actor, effector, _) = rows[row];
            Some(IkAction::Add {
                actor: actor.into(),
                effector: effector.into(),
                at: playhead,
            })
        }
        LaneKey::Cancel => {
            tool.key_drag = None;
            None
        }
    }
}

/// IK lanes under the timeline ruler, for the open scene; returns the
/// requested edit or seek.
pub(crate) fn lanes_ui(
    ui: &mut egui::Ui,
    tool: &mut IkTool,
    scene: &motion_script::Scene,
    view: &timeline_view::View,
    fps: u32,
    playhead: f64,
    editable: bool,
) -> Option<IkAction> {
    let rows = rows(scene);
    // A selection the document no longer has (undo, deletion) is dropped.
    if tool
        .selected
        .as_ref()
        .is_some_and(|key| key_of(scene, key).is_none())
    {
        tool.selected = None;
        tool.weight_draft = None;
    }
    if rows.is_empty() {
        tool.key_drag = None;
        if tool.enabled {
            ui.weak("IK-raitoja ei vielä ole: vedä valitun hahmon kättä tai jalkaa näyttämöllä.");
        }
        return None;
    }
    let duration = scene.duration;
    let width = ui.available_width().max(180.0);
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(width, rows.len() as f32 * LANE + 4.0),
        egui::Sense::hover(),
    );
    let response = ui
        .interact(
            rect,
            egui::Id::new("ik_lanes"),
            egui::Sense::click_and_drag(),
        )
        .named(LANES_NAME);
    if response.clicked() || response.drag_started() {
        response.request_focus();
    }
    let track_left = rect.left() + LABEL_WIDTH;
    let track_width = (rect.width() - LABEL_WIDTH - 10.0).max(1.0);
    let x_at = |time: f64| view.x_at(time, duration, track_left, track_width);
    let row_top = |row: usize| rect.top() + 2.0 + row as f32 * LANE;
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 4.0, egui::Color32::from_rgb(25, 22, 32));
    let lanes = painter.with_clip_rect(egui::Rect::from_min_max(
        egui::pos2(track_left - 7.0, rect.top()),
        egui::pos2(track_left + track_width + 7.0, rect.bottom()),
    ));
    let mut action = None;
    let mut diamonds = Vec::new();
    for (row, (actor, effector, track)) in rows.iter().enumerate() {
        let top = row_top(row);
        let centre_y = top + LANE / 2.0;
        timeline_view::lane_label(
            &painter,
            egui::pos2(rect.left() + 8.0, centre_y),
            track_left,
            format!("IK {actor} · {}", effector_label(effector)),
            egui::FontId::proportional(11.0),
            egui::Color32::from_gray(205),
        );
        // Interpolated spans between keys; a hold key is drawn hollow.
        for pair in track.keys.windows(2) {
            let stroke = if pair[0].easing == ActorEasing::Hold {
                egui::Stroke::new(1.0_f32, egui::Color32::from_gray(90))
            } else {
                egui::Stroke::new(2.0_f32, ACCENT.gamma_multiply(0.45))
            };
            lanes.line_segment(
                [
                    egui::pos2(x_at(pair[0].at), centre_y),
                    egui::pos2(x_at(pair[1].at), centre_y),
                ],
                stroke,
            );
        }
        for key in &track.keys {
            let reference = KeyRef {
                actor: (*actor).into(),
                effector: (*effector).into(),
                at: key.at,
            };
            let dragged = tool
                .key_drag
                .as_ref()
                .filter(|drag| drag.key == reference)
                .map(|drag| drag.proposed);
            let x = x_at(dragged.unwrap_or(key.at));
            let selected = tool.selected.as_ref() == Some(&reference);
            let size = if selected { 6.0 } else { 4.5 };
            let colour = if key.weight <= 0.0 {
                egui::Color32::from_gray(120)
            } else {
                ACCENT
            };
            lanes.add(egui::Shape::convex_polygon(
                vec![
                    egui::pos2(x, centre_y - size),
                    egui::pos2(x + size, centre_y),
                    egui::pos2(x, centre_y + size),
                    egui::pos2(x - size, centre_y),
                ],
                colour.gamma_multiply(if selected { 1.0 } else { 0.8 }),
                if selected {
                    egui::Stroke::new(1.5_f32, egui::Color32::WHITE)
                } else {
                    egui::Stroke::NONE
                },
            ));
            diamonds.push((reference, egui::pos2(x_at(key.at), centre_y), row));
        }
        painter.line_segment(
            [
                egui::pos2(rect.left(), top + LANE),
                egui::pos2(rect.right(), top + LANE),
            ],
            egui::Stroke::new(1.0_f32, egui::Color32::from_gray(45)),
        );
    }
    let cursor = x_at(playhead);
    lanes.line_segment(
        [
            egui::pos2(cursor, rect.top()),
            egui::pos2(cursor, rect.bottom()),
        ],
        egui::Stroke::new(2.0_f32, ACCENT),
    );
    if response.has_focus() {
        painter.rect_stroke(
            rect,
            4.0,
            egui::Stroke::new(2.0_f32, ACCENT),
            egui::StrokeKind::Inside,
        );
        ui.memory_mut(|memory| {
            memory.set_focus_lock_filter(
                response.id,
                egui::EventFilter {
                    horizontal_arrows: true,
                    vertical_arrows: true,
                    tab: false,
                    escape: false,
                },
            )
        });
        if editable {
            if let Some(command) = ui.input_mut(read_lane_key) {
                action = lane_command(command, tool, &rows, playhead, fps);
            }
        }
    }
    let hit = |position: egui::Pos2| {
        diamonds
            .iter()
            .filter(|(_, at, _)| {
                (at.x - position.x).abs() <= HANDLE_RADIUS * 0.6
                    && (at.y - position.y).abs() <= LANE / 2.0
            })
            .min_by(|a, b| {
                (a.1.x - position.x)
                    .abs()
                    .total_cmp(&(b.1.x - position.x).abs())
            })
            .map(|(key, _, _)| key.clone())
    };
    if editable {
        if response.drag_started_by(egui::PointerButton::Primary) {
            if let Some(origin) = ui.input(|i| i.pointer.press_origin()) {
                if let Some(key) = hit(origin) {
                    tool.selected = Some(key.clone());
                    tool.key_drag = Some(KeyDrag {
                        proposed: key.at,
                        key,
                        origin_x: origin.x,
                    });
                }
            }
        }
        if let (Some(drag), Some(position)) =
            (&mut tool.key_drag, ui.input(|i| i.pointer.latest_pos()))
        {
            let seconds = f64::from(position.x - drag.origin_x)
                / f64::from(view.scaled_width(track_width))
                * duration;
            let fps = f64::from(fps.max(1));
            drag.proposed = (((drag.key.at + seconds) * fps).round() / fps).clamp(0.0, duration);
            lanes.text(
                egui::pos2(x_at(drag.proposed) + 8.0, rect.top() + 1.0),
                egui::Align2::LEFT_TOP,
                format!(
                    "{:.3} s · vapauta siirtääksesi",
                    crate::fmt_ui::Num(drag.proposed)
                ),
                egui::FontId::monospace(11.0),
                ACCENT,
            );
        }
        if response.drag_stopped_by(egui::PointerButton::Primary) {
            if let Some(drag) = tool.key_drag.take() {
                if (drag.proposed - drag.key.at).abs() > SAME_TIME {
                    action = Some(IkAction::Move {
                        key: drag.key,
                        to: drag.proposed,
                    });
                }
            }
        }
        if response.clicked_by(egui::PointerButton::Primary) {
            if let Some(position) = response.interact_pointer_pos() {
                match hit(position) {
                    Some(key) => {
                        let at = key.at;
                        tool.selected = Some(key);
                        tool.weight_draft = None;
                        action = Some(IkAction::Seek(at));
                    }
                    None if position.x >= track_left => {
                        let time = view.time_at(position.x, duration, track_left, track_width);
                        action = Some(IkAction::Seek(time));
                    }
                    None => {}
                }
            }
        }
    } else {
        tool.key_drag = None;
    }
    if let Some(position) = response.hover_pos() {
        if let Some(key) = hit(position) {
            if let Some(found) = key_of(scene, &key) {
                response.on_hover_text(format!(
                    "{} · {}\n{:.3} s · {} · vaikutus {:.0} %\nVedä siirtääksesi, Delete poistaa.",
                    key.actor,
                    effector_label(&key.effector),
                    crate::fmt_ui::Num(found.at),
                    easing_label(found.easing),
                    crate::fmt_ui::Num(found.weight * 100.0)
                ));
            }
        }
    }
    if let Some(inspector) = key_inspector(ui, tool, scene, editable) {
        action = Some(inspector);
    }
    action
}

/// Easing, weight, bend and delete controls for the selected key.
fn key_inspector(
    ui: &mut egui::Ui,
    tool: &mut IkTool,
    scene: &motion_script::Scene,
    editable: bool,
) -> Option<IkAction> {
    let selected = tool.selected.clone()?;
    let key = key_of(scene, &selected)?;
    let flip = scene
        .composition
        .ik_tracks
        .get(&selected.actor)
        .and_then(|tracks| tracks.get(&selected.effector))
        .is_some_and(|track| track.flip_bend);
    let mut action = None;
    ui.add_enabled_ui(editable, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(format!(
                "IK-avain {} · {} · {:.3} s",
                selected.actor,
                effector_label(&selected.effector),
                crate::fmt_ui::Num(key.at)
            ));
            let mut easing = key.easing;
            egui::ComboBox::from_id_salt("ik_key_easing")
                .selected_text(easing_label(easing))
                .show_ui(ui, |ui| {
                    for name in motion_script::EASINGS {
                        if let Ok(option) = name.parse::<ActorEasing>() {
                            ui.selectable_value(&mut easing, option, easing_label(option));
                        }
                    }
                })
                .response
                .named("IK-avaimen siirtymä seuraavaan avaimeen");
            if easing != key.easing {
                action = Some(IkAction::Shape {
                    key: selected.clone(),
                    easing,
                    weight: key.weight,
                });
            }
            ui.label("Vaikutus");
            let mut weight = tool.weight_draft.unwrap_or(key.weight);
            let response = ui
                .add(
                    egui::DragValue::new(&mut weight)
                        .range(0.0..=1.0)
                        .speed(0.01)
                        .fixed_decimals(2),
                )
                .named("IK-avaimen vaikutus 0–1")
                .on_hover_text("1 vie raajan kohteeseen, 0 jättää muiden kerrosten asennon.");
            if response.changed() {
                tool.weight_draft = Some(weight);
            }
            if (response.drag_stopped() || response.lost_focus())
                && tool
                    .weight_draft
                    .is_some_and(|w| (w - key.weight).abs() > 1e-9)
            {
                action = Some(IkAction::Shape {
                    key: selected.clone(),
                    easing: key.easing,
                    weight: tool.weight_draft.take().unwrap_or(key.weight),
                });
            }
            let mut flipped = flip;
            if ui.checkbox(&mut flipped, "Käännä taivutus").changed() {
                action = Some(IkAction::Flip {
                    actor: selected.actor.clone(),
                    effector: selected.effector.clone(),
                    flip: flipped,
                });
            }
            if ui.button("Poista avain").clicked() {
                action = Some(IkAction::Delete(selected.clone()));
            }
        });
    });
    action
}

#[cfg(test)]
mod tests {
    #[test]
    fn nudge_button_arrows_have_glyphs_in_the_default_fonts() {
        let ctx = egui::Context::default();
        let _ = ctx.run(egui::RawInput::default(), |_| {});
        let font = egui::FontId::proportional(14.0);
        for (label, name, _, _) in NUDGE_BUTTONS {
            assert!(
                ctx.fonts(|fonts| fonts.has_glyphs(&font, label)),
                "{name}: {label:?} has no glyph"
            );
        }
        // The arrows the buttons used before render as missing-glyph boxes.
        assert!(!ctx.fonts(|fonts| fonts.has_glyphs(&font, "←")));
    }
    use super::*;

    const RIGGED: &str = "characters:
  P:
    asset: custom
    rig:
      version: 1
      id: p
      joints:
        - {id: root, parent: null}
        - {id: torso, parent: root, y: -40}
        - {id: upper_arm_r, parent: torso, x: 10}
        - {id: forearm_r, parent: upper_arm_r, y: 20}
        - {id: hand_r, parent: forearm_r, y: 20}
      parts:
        - {id: body, joint: root, points: [[0, 0], [4, 0], [0, 4]], color: [1, 2, 3, 255]}
        - {id: hand, joint: hand_r, points: [[0, 0], [2, 0], [0, 2]], color: [1, 2, 3, 255]}
  B:
    asset: builtin
scenes:
  - {id: s, duration: 2, events: []}
";

    #[test]
    fn unsupported_characters_get_a_finnish_reason() {
        let script = motion_script::parse(RIGGED).unwrap();
        assert_eq!(supported_effectors(&script, "P").unwrap(), ["hand_r"]);
        let builtin = supported_effectors(&script, "B").unwrap_err();
        assert!(builtin.contains("tikku-ukolla"), "{builtin}");
        let rig = script.characters["P"].rig.as_ref();
        assert!(support_problem(rig, "foot_l").unwrap().contains("thigh_l"));
        assert!(supported_effectors(&script, "X").is_err());
    }

    #[test]
    fn current_pose_is_pinned_and_world_points_map_back_to_local() {
        let script = motion_script::parse(RIGGED).unwrap();
        let end = current_end(&script, 0, "P", "hand_r", 0.0).unwrap();
        let source = record_key(RIGGED, 0, "P", "hand_r", 0.5, end).unwrap();
        let keyed = motion_script::parse(&source).unwrap();
        let after = current_end(&keyed, 0, "P", "hand_r", 0.5).unwrap();
        assert!((after.x - end.x).abs() < 1e-6 && (after.y - end.y).abs() < 1e-6);
        let scene = motion_scene::evaluate(&keyed, 0, 0.5).unwrap();
        let pose = scene.actors.iter().find(|a| a.id == "P").unwrap();
        let world = pose.local_to_world(after);
        let back = world_to_local(pose, world);
        assert!((back.x - after.x).abs() < 1e-9 && (back.y - after.y).abs() < 1e-9);
        assert!(record_key(RIGGED, 0, "B", "hand_r", 0.0, end).is_err());
        assert!(record_key(RIGGED, 0, "P", "hand_r", 0.0, Vec2::new(f64::NAN, 0.0)).is_err());
    }

    #[test]
    fn lane_keys_navigate_move_delete_and_add() {
        let mut source = RIGGED.to_owned();
        for at in [0.25, 1.0, 1.5] {
            source = record_key(&source, 0, "P", "hand_r", at, Vec2::new(5.0, -10.0)).unwrap();
        }
        let script = motion_script::parse(&source).unwrap();
        let rows = rows(&script.scenes[0]);
        assert_eq!(rows.len(), 1);
        let mut tool = IkTool::default();
        // Without a selection, the nearest key to the playhead is picked.
        assert_eq!(
            lane_command(LaneKey::Select { forward: true }, &mut tool, &rows, 0.9, 24),
            Some(IkAction::Seek(1.0))
        );
        assert_eq!(
            lane_command(LaneKey::Select { forward: true }, &mut tool, &rows, 1.0, 24),
            Some(IkAction::Seek(1.5))
        );
        assert_eq!(
            lane_command(LaneKey::Select { forward: true }, &mut tool, &rows, 1.5, 24),
            None
        );
        let key = tool.selected.clone().unwrap();
        assert_eq!(key.at, 1.5);
        assert_eq!(
            lane_command(LaneKey::Nudge(-10), &mut tool, &rows, 1.5, 24),
            Some(IkAction::Move {
                key: key.clone(),
                to: 1.5 - 10.0 / 24.0
            })
        );
        assert_eq!(
            lane_command(LaneKey::Delete, &mut tool, &rows, 1.5, 24),
            Some(IkAction::Delete(key))
        );
        assert_eq!(
            lane_command(LaneKey::Add, &mut tool, &rows, 0.5, 24),
            Some(IkAction::Add {
                actor: "P".into(),
                effector: "hand_r".into(),
                at: 0.5
            })
        );
        // Each lane edit is one source transaction: moving and deleting.
        let moved = motion_script::move_ik_key(&source, 0, "P", "hand_r", 1.5, 1.75).unwrap();
        let deleted = motion_script::remove_ik_key(&moved, 0, "P", "hand_r", 1.75).unwrap();
        let keys = &motion_script::parse(&deleted).unwrap().scenes[0]
            .composition
            .ik_tracks["P"]["hand_r"]
            .keys;
        assert_eq!(keys.iter().map(|k| k.at).collect::<Vec<_>>(), [0.25, 1.0]);
    }
}
