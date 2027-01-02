//! Swap sets, trigger keys and "record triggers" (see `motion_script::swaps`).
//!
//! The panel edits one character's sets and triggers as a detached draft and
//! applies it as one undoable source edit. While recording is armed and the
//! stage plays, trigger key presses are collected on the playback clock; the
//! stage and the timeline show the take as a pending preview while it is
//! recorded, and when playback stops it is written to the scene as ordinary,
//! editable MotionScript events (one undo step). The take replaces earlier
//! recorded events of the same character and channel inside its time span.
//! A key bound on several characters records only for the selected one.
//! Nothing live reaches export: replay and export read the same events.
use crate::a11y::Named;
use crate::event_editor::{expression_label, gesture_label, pose_label};
use eframe::egui;
use motion_rig::HandSide;
use motion_script::swaps::{
    valid_trigger_key, SwapError, SwapSet, SwapSets, Trigger, TriggerAction, TriggerPress,
    MAX_SWAP_NAME, MAX_TAKE_PRESSES, TRIGGER_KEYS,
};
use motion_script::Script;
use std::collections::BTreeMap;

/// Timeline label of a `swap` event.
pub fn timeline_label(set: &str, variant: &str) -> String {
    format!("{set}: {variant}")
}

/// Recording state and the panel's draft; one per studio window.
#[derive(Default)]
pub struct State {
    /// "Tallenna laukaisimet" is on.
    pub armed: bool,
    take: Vec<TriggerPress>,
    /// Scene index and source the take was recorded against.
    take_context: Option<(usize, String)>,
    /// Bumped when the take changes, so the stage preview is rebuilt.
    pub revision: u64,
    /// Last trigger fired, for the stage legend.
    last: Option<String>,
    draft: Option<Draft>,
    new_set_name: String,
    new_set_kind: usize,
    new_variant: BTreeMap<String, String>,
    /// Why the last "Lisää sarja" / "Lisää vaihtoehto" did nothing.
    name_error: Option<String>,
}

struct Draft {
    actor: String,
    source: String,
    swaps: SwapSets,
}

const KINDS: [(&str, &str); 5] = [
    ("expression", "Ilme"),
    ("parts", "Osat (hattu, asu, esine)"),
    ("hand_shape", "Käden muoto"),
    ("prop", "Kädessä oleva esine"),
    ("pose", "Asento"),
];

fn kind_label(kind: &str) -> &'static str {
    KINDS
        .iter()
        .find(|(k, _)| *k == kind)
        .map(|(_, l)| *l)
        .unwrap_or("Sarja")
}

fn hand_label(hand: HandSide) -> &'static str {
    match hand {
        HandSide::Left => "vasen",
        HandSide::Right => "oikea",
    }
}

/// Finnish text for a swap error, for the panel and the status bar.
pub fn fi_error(error: &SwapError) -> String {
    use SwapError as E;
    match error {
        E::UnsupportedVersion { actor, found } => format!(
            "{actor}: vaihtosarjojen versiota {found} ei tueta (tuettu versio on {}).",
            motion_script::SWAPS_VERSION
        ),
        E::BadName { actor, name, .. } => format!(
            "{actor}: nimen \"{name}\" pitää olla 1–{MAX_SWAP_NAME} merkkiä ilman ohjausmerkkejä tai reunavälilyöntejä."
        ),
        E::Bound { actor, what, limit } => {
            format!("{actor}: raja ylittyi ({what}, enintään {limit}).")
        }
        E::EmptySet { actor, set } => {
            format!("{actor}: sarjassa {set} ei ole yhtään vaihtoehtoa.")
        }
        E::NeedsRig { actor, set, reason, .. } => format!(
            "{actor}: sarja {set} tarvitsee oman hahmorakenteen (rig). Syy: {reason}."
        ),
        E::BadVariant {
            actor,
            set,
            variant,
            reason,
        } => format!("{actor}: sarjan {set} vaihtoehto {variant} ei sovi hahmoon: {reason}."),
        E::Conflict {
            actor,
            first,
            second,
            channel,
        } => format!(
            "{actor}: ristiriita – sarjat {first} ja {second} ohjaavat molemmat kohdetta {}. Yksi kohde kuuluu yhdelle sarjalle.",
            channel_label(channel)
        ),
        E::BadKey { actor, key } => format!(
            "{actor}: näppäin \"{key}\" ei kelpaa; käytä yhtä pientä kirjainta a–z tai numeroa 0–9."
        ),
        E::DuplicateKey { actor, key } => {
            format!("{actor}: näppäin {key} on sidottu kahdesti.")
        }
        E::SharedKey { key, actors } => format!(
            "Näppäin {key} on sidottu usealle hahmolle ({}). Kun hahmo on valittu, vain se tallentaa näppäimen; muuten kaikki.",
            actors.join(", ")
        ),
        E::BadTrigger { actor, key } => format!(
            "{actor}: laukaisin {key} tarvitsee joko sarjan ja vaihtoehdon tai eleen."
        ),
        E::UnknownSet { actor, key, set } => {
            format!("{actor}: laukaisin {key} viittaa puuttuvaan sarjaan {set}.")
        }
        E::UnknownVariant {
            actor,
            key,
            set,
            variant,
        } => format!("{actor}: laukaisin {key}: sarjassa {set} ei ole vaihtoehtoa {variant}."),
        E::BadGesture { actor, key, reason } => {
            format!("{actor}: laukaisimen {key} ele ei kelpaa: {reason}.")
        }
        E::UnboundKey { actor, key } => {
            format!("{actor}: näppäimeen {key} ei ole sidottu laukaisinta.")
        }
        E::UnknownActor(actor) => format!("Hahmoa {actor} ei ole."),
        E::UnknownScene(index) => format!("Kohtausta {} ei ole.", index + 1),
        E::OutsideScene { at, duration } => format!(
            "Painallus kohdassa {} on kohtauksen ulkopuolella (0–{}).",
            crate::fmt_ui::sec(*at, 3),
            crate::fmt_ui::sec(*duration, 1)
        ),
        E::NoTimeLeft { at } => {
            format!(
                "Ele kohdassa {} ei mahdu ennen kohtauksen loppua.",
                crate::fmt_ui::sec(*at, 3)
            )
        }
        E::TakeTooLong => format!("Yhdessä otossa voi olla enintään {MAX_TAKE_PRESSES} painallusta."),
        E::EventUnknownSet { actor, set } => {
            format!("{actor}: vaihtotapahtuma viittaa puuttuvaan sarjaan {set}.")
        }
        E::EventWrongKind { actor, set, event, .. } => format!(
            "{actor}: sarja {set} tallennetaan {event}-tapahtumina, ei vaihtotapahtumina."
        ),
        E::EventUnknownVariant {
            actor,
            set,
            variant,
        } => format!("{actor}: sarjassa {set} ei ole vaihtoehtoa {variant}."),
    }
}

fn channel_label(channel: &str) -> String {
    match channel.split_once(':') {
        Some(("part", part)) => format!("osa {part}"),
        Some(("hold", joint)) => format!("käden {joint} esine"),
        _ if channel == "expression" => "ilme".into(),
        _ if channel == "pose" => "asento".into(),
        _ => channel.into(),
    }
}

/// Finnish label of what a trigger does.
fn trigger_label(trigger: &Trigger) -> String {
    match trigger.action() {
        Some(TriggerAction::Variant { set, variant }) => timeline_label(set, variant),
        Some(TriggerAction::Gesture { value, duration }) => {
            format!(
                "ele: {} {}",
                gesture_label(value),
                crate::fmt_ui::sec(duration, 1)
            )
        }
        None => "(keskeneräinen)".into(),
    }
}

/// Every `(actor, trigger)` of the screenplay, in actor then key order.
fn all_triggers(script: &Script) -> Vec<(&str, &Trigger)> {
    let mut out: Vec<(&str, &Trigger)> = script
        .characters
        .iter()
        .filter_map(|(id, c)| Some((id.as_str(), c.swaps.as_ref()?)))
        .flat_map(|(id, s)| s.triggers.iter().map(move |t| (id, t)))
        .collect();
    out.sort_by(|a, b| a.0.cmp(b.0).then(a.1.key.cmp(&b.1.key)));
    out
}

/// Gap between the legend and the stage edge.
const LEGEND_MARGIN: f32 = 6.0;
/// Text padding inside the legend box.
const LEGEND_PAD: egui::Vec2 = egui::vec2(6.0, 4.0);
/// Widest the legend may grow; long trigger names are elided.
const LEGEND_MAX_WIDTH: f32 = 230.0;

/// A stage corner for a legend of `size`: top-left, top-right, bottom-left,
/// then bottom-right, the first that fits inside the stage and touches none of
/// `avoid` (character faces). `None` when no corner qualifies.
pub(crate) fn legend_rect(
    stage: egui::Rect,
    size: egui::Vec2,
    avoid: &[egui::Rect],
) -> Option<egui::Rect> {
    let inner = stage.shrink(LEGEND_MARGIN);
    if !size.x.is_finite()
        || !size.y.is_finite()
        || size.x > inner.width()
        || size.y > inner.height()
    {
        return None;
    }
    [
        egui::Align2::LEFT_TOP,
        egui::Align2::RIGHT_TOP,
        egui::Align2::LEFT_BOTTOM,
        egui::Align2::RIGHT_BOTTOM,
    ]
    .into_iter()
    .map(|corner| corner.align_size_within_rect(size, inner))
    .find(|rect| !avoid.iter().any(|face| face.intersects(*rect)))
}

impl State {
    /// Presses waiting to be written when playback stops.
    pub fn pending(&self) -> usize {
        self.take.len()
    }

    /// Collect trigger keys pressed this frame at scene time `time`. Only
    /// called while recording is armed and the stage plays.
    pub fn read_keys(
        &mut self,
        ctx: &egui::Context,
        script: &Script,
        scene_index: usize,
        source: &str,
        time: f64,
        selected_actor: Option<&str>,
    ) {
        if ctx.wants_keyboard_input() {
            return;
        }
        let triggers = all_triggers(script);
        let mut keys: Vec<&str> = triggers.iter().map(|(_, t)| t.key.as_str()).collect();
        keys.sort_unstable();
        keys.dedup();
        for key in keys {
            let Some(egui_key) = egui::Key::from_name(key) else {
                continue;
            };
            if !ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui_key)) {
                continue;
            }
            if self.take.is_empty() {
                self.take_context = Some((scene_index, source.to_owned()));
            }
            let targets = motion_script::press_actors(script, key, selected_actor);
            for (actor, trigger) in triggers
                .iter()
                .filter(|(a, t)| t.key == key && targets.contains(a))
            {
                if self.take.len() >= MAX_TAKE_PRESSES {
                    break;
                }
                self.take.push(TriggerPress {
                    actor: (*actor).to_owned(),
                    key: key.to_owned(),
                    at: time,
                });
                self.last = Some(format!("{actor} · {key} › {}", trigger_label(trigger)));
            }
            self.revision = self.revision.wrapping_add(1);
        }
    }

    /// Take the recorded presses with the scene and source they belong to.
    pub fn finish_take(&mut self) -> Option<(usize, String, Vec<TriggerPress>)> {
        let (scene, source) = self.take_context.take()?;
        let presses = std::mem::take(&mut self.take);
        self.revision = self.revision.wrapping_add(1);
        (!presses.is_empty()).then_some((scene, source, presses))
    }

    /// The events the take so far would record in scene `scene_index`, frame
    /// snapped on the 24 kHz clock exactly as writing the take does. Invalid
    /// presses are skipped here; writing the take reports them.
    pub fn pending_events(&self, script: &Script, scene_index: usize) -> Vec<motion_script::Event> {
        if self
            .take_context
            .as_ref()
            .is_none_or(|(scene, _)| *scene != scene_index)
        {
            return Vec::new();
        }
        self.take
            .iter()
            .filter_map(|p| {
                motion_script::trigger_event(script, scene_index, &p.actor, &p.key, p.at).ok()
            })
            .collect()
    }

    /// Add the take so far to a preview copy, so the stage shows the swaps
    /// before they are written, including the replacement of earlier recorded
    /// events the take will make.
    pub fn preview_take(&self, script: &mut Script, scene_index: usize) {
        let events = self.pending_events(script, scene_index);
        if events.is_empty() {
            return;
        }
        let old = motion_script::superseded_events(script, scene_index, &events);
        if let Some(scene) = script.scenes.get_mut(scene_index) {
            let mut index = 0;
            scene.events.retain(|_| {
                index += 1;
                !old.contains(&(index - 1))
            });
            scene.events.extend(events);
        }
    }

    /// Legend lines, most detailed first: every trigger (up to `shown`), then
    /// keys only, then just the recording state.
    fn legend_variants(&self, script: &Script, playing: bool) -> Vec<Vec<String>> {
        let triggers = all_triggers(script);
        if triggers.is_empty() {
            return Vec::new();
        }
        let header = if self.armed && playing {
            format!("• TALLENNETAAN · {} painallusta", self.take.len())
        } else if self.armed {
            "Tallennus valmis: toista ja paina".into()
        } else {
            "Laukaisimet · Cmd+Shift+R tallentaa".into()
        };
        let single_actor = triggers.iter().all(|(actor, _)| *actor == triggers[0].0);
        let mut variants = Vec::new();
        for shown in [8usize, 4] {
            let mut lines = vec![header.clone()];
            for (actor, trigger) in triggers.iter().take(shown) {
                lines.push(if single_actor {
                    format!("{}  {}", trigger.key.to_uppercase(), trigger_label(trigger))
                } else {
                    format!(
                        "{}  {actor}: {}",
                        trigger.key.to_uppercase(),
                        trigger_label(trigger)
                    )
                });
            }
            if triggers.len() > shown {
                lines.push(format!("… ja {} muuta", triggers.len() - shown));
            }
            if let Some(last) = &self.last {
                lines.push(format!("Viimeksi: {last}"));
            }
            variants.push(lines);
        }
        let keys: Vec<String> = triggers.iter().map(|(_, t)| t.key.to_uppercase()).collect();
        variants.push(vec![
            header.clone(),
            format!("Näppäimet: {}", keys.join(" ")),
        ]);
        variants.push(vec![header]);
        variants
    }

    /// Compact key legend in a stage corner. It never leaves the stage
    /// (long lines are elided), never covers a rectangle in `faces`, and falls
    /// back to fewer lines, or to only a red recording frame, when no corner
    /// is free.
    pub fn legend(
        &self,
        ui: &egui::Ui,
        stage: egui::Rect,
        script: &Script,
        playing: bool,
        faces: &[egui::Rect],
    ) {
        let variants = self.legend_variants(script, playing);
        if variants.is_empty() {
            return;
        }
        let painter = ui.painter_at(stage);
        let recording = self.armed && playing;
        if recording {
            painter.rect_stroke(
                stage.shrink(1.0),
                0.0,
                egui::Stroke::new(2.0_f32, egui::Color32::from_rgb(220, 70, 70)),
                egui::StrokeKind::Inside,
            );
        }
        let font = egui::FontId::monospace(11.0);
        let max_width =
            (stage.width() - 2.0 * LEGEND_MARGIN - 2.0 * LEGEND_PAD.x).clamp(0.0, LEGEND_MAX_WIDTH);
        if max_width.is_nan() || max_width < 24.0 {
            return;
        }
        for lines in variants {
            let galleys: Vec<_> = lines
                .into_iter()
                .map(|line| {
                    let mut job = egui::text::LayoutJob::simple_singleline(
                        line,
                        font.clone(),
                        egui::Color32::from_gray(240),
                    );
                    job.wrap = egui::text::TextWrapping::truncate_at_width(max_width);
                    painter.layout_job(job)
                })
                .collect();
            let text = egui::vec2(
                galleys.iter().map(|g| g.size().x).fold(0.0, f32::max),
                galleys.iter().map(|g| g.size().y).sum(),
            );
            let Some(rect) = legend_rect(stage, text + 2.0 * LEGEND_PAD, faces) else {
                continue;
            };
            painter.rect_filled(rect, 4.0, egui::Color32::from_black_alpha(170));
            if recording {
                painter.rect_stroke(
                    rect,
                    4.0,
                    egui::Stroke::new(1.5_f32, egui::Color32::from_rgb(220, 70, 70)),
                    egui::StrokeKind::Inside,
                );
            }
            let mut at = rect.min + LEGEND_PAD;
            for galley in galleys {
                let height = galley.size().y;
                painter.galley(at, galley, egui::Color32::WHITE);
                at.y += height;
            }
            return;
        }
    }

    /// The sets and triggers panel. Returns a source edit to apply.
    pub fn panel(
        &mut self,
        ui: &mut egui::Ui,
        script: &Script,
        source: &str,
        selected_actor: Option<&str>,
    ) -> Option<Option<SwapSets>> {
        ui.checkbox(&mut self.armed, "Tallenna laukaisimet (Cmd+Shift+R)")
            .on_hover_text(
                "Kun näyttämö toistuu, laukaisinnäppäimet kirjoittavat tapahtumia ruudun tarkkuudella. Otto näkyy aikajanalla merkittynä esikatseluna heti ja kirjoitetaan tapahtumiksi, kun toisto pysähtyy; Kumoa poistaa koko oton ja palauttaa korvatut tapahtumat.",
            );
        if self.armed && !self.take.is_empty() {
            ui.label(format!("Otossa {} painallusta.", self.take.len()));
        }
        ui.small("Uusi otto korvaa saman hahmon ja kohteen aiemmat tallennetut tapahtumat otoksen aikaväliltä; käsin lisätyt tapahtumat säilyvät.");
        for warning in motion_script::shared_keys(script) {
            ui.colored_label(
                crate::settings::warning_color(ui.visuals()),
                fi_error(&warning),
            );
        }
        ui.small("Laukaisimet toimivat vain, kun mikään tekstikenttä ei ole aktiivinen.");
        let actors: Vec<&String> = script.characters.keys().collect();
        let Some(first) = actors.first() else {
            ui.weak("Lisää ensin hahmo.");
            return None;
        };
        let stale = self
            .draft
            .as_ref()
            .is_none_or(|d| d.source != source || !script.characters.contains_key(&d.actor));
        if stale {
            let actor = selected_actor
                .filter(|a| script.characters.contains_key(*a))
                .unwrap_or(first)
                .to_owned();
            self.reload(script, source, actor);
        }
        let mut switch_to = None;
        {
            let draft = self.draft.as_ref()?;
            egui::ComboBox::from_id_salt("swap_actor")
                .selected_text(draft.actor.as_str())
                .show_ui(ui, |ui| {
                    for actor in &actors {
                        if ui
                            .selectable_label(**actor == draft.actor, actor.as_str())
                            .clicked()
                        {
                            switch_to = Some((*actor).clone());
                        }
                    }
                })
                .response
                .named("Hahmo");
        }
        if let Some(actor) = switch_to {
            self.reload(script, source, actor);
        }
        let draft = self.draft.as_mut()?;
        let character = script.characters.get(&draft.actor)?;
        let rig = character.rig.as_ref();
        // Sets.
        ui.label(egui::RichText::new("Vaihtosarjat").strong());
        let mut remove_set = None;
        for (name, set) in draft.swaps.sets.iter_mut() {
            egui::CollapsingHeader::new(format!("{name} · {}", kind_label(set.kind())))
                .id_salt(("swap_set", name.as_str()))
                .show(ui, |ui| {
                    set_ui(ui, name, set, rig);
                    let entry = self.new_variant.entry(name.clone()).or_default();
                    ui.horizontal_wrapped(|ui| {
                        ui.add(
                            crate::a11y::line(entry)
                                .char_limit(MAX_SWAP_NAME)
                                .desired_width(120.0),
                        )
                        .named("Uuden vaihtoehdon nimi");
                        if ui.button("Lisää vaihtoehto").clicked() {
                            match add_variant_checked(set, entry, rig) {
                                Ok(()) => {
                                    entry.clear();
                                    self.name_error = None;
                                }
                                Err(error) => self.name_error = Some(error),
                            }
                        }
                    });
                    if ui.button(format!("Poista sarja {name}")).clicked() {
                        remove_set = Some(name.clone());
                    }
                });
        }
        if let Some(name) = remove_set {
            draft.swaps.sets.remove(&name);
        }
        ui.horizontal_wrapped(|ui| {
            ui.add(
                crate::a11y::line(&mut self.new_set_name)
                    .char_limit(MAX_SWAP_NAME)
                    .desired_width(110.0),
            )
            .named("Uuden sarjan nimi");
            egui::ComboBox::from_id_salt("swap_new_kind")
                .selected_text(KINDS[self.new_set_kind].1)
                .show_ui(ui, |ui| {
                    for (i, (_, label)) in KINDS.iter().enumerate() {
                        ui.selectable_value(&mut self.new_set_kind, i, *label);
                    }
                })
                .response
                .named("Uuden sarjan laji");
            if ui.button("Lisää sarja").clicked() {
                match add_set_checked(&mut draft.swaps, &self.new_set_name, self.new_set_kind) {
                    Ok(()) => {
                        self.new_set_name.clear();
                        self.name_error = None;
                    }
                    Err(error) => self.name_error = Some(error),
                }
            }
        });
        if let Some(error) = &self.name_error {
            ui.colored_label(crate::settings::error_color(ui.visuals()), error);
        }
        // Triggers.
        ui.label(egui::RichText::new("Laukaisimet").strong());
        let targets = trigger_targets(&draft.swaps);
        let mut remove_trigger = None;
        for (index, trigger) in draft.swaps.triggers.iter_mut().enumerate() {
            ui.horizontal_wrapped(|ui| {
                egui::ComboBox::from_id_salt(("swap_key", index))
                    .width(44.0)
                    .selected_text(trigger.key.to_uppercase())
                    .show_ui(ui, |ui| {
                        for key in TRIGGER_KEYS.chars() {
                            let key = key.to_string();
                            ui.selectable_value(&mut trigger.key, key.clone(), key.to_uppercase());
                        }
                    })
                    .response
                    .named(format!("Laukaisimen {} näppäin", index + 1));
                egui::ComboBox::from_id_salt(("swap_target", index))
                    .selected_text(trigger_label(trigger))
                    .show_ui(ui, |ui| {
                        for target in &targets {
                            if ui.selectable_label(false, target.label()).clicked() {
                                target.write(trigger);
                            }
                        }
                    })
                    .response
                    .named(format!("Laukaisimen {} kohde", index + 1));
                if trigger.gesture.is_some() {
                    let mut seconds = trigger.duration.unwrap_or(1.0);
                    if ui
                        .add(
                            egui::DragValue::new(&mut seconds)
                                .range(0.1..=30.0)
                                .speed(0.05)
                                .suffix(" s"),
                        )
                        .named(format!("Laukaisimen {} eleen kesto", index + 1))
                        .changed()
                    {
                        trigger.duration = Some(seconds);
                    }
                }
                if ui.button("Poista").clicked() {
                    remove_trigger = Some(index);
                }
            });
        }
        if let Some(index) = remove_trigger {
            draft.swaps.triggers.remove(index);
        }
        if ui.button("Lisää laukaisin").clicked() {
            let used: Vec<&str> = draft
                .swaps
                .triggers
                .iter()
                .map(|t| t.key.as_str())
                .collect();
            let key = TRIGGER_KEYS
                .chars()
                .map(String::from)
                .find(|k| !used.contains(&k.as_str()) && valid_trigger_key(k))
                .unwrap_or_else(|| "a".into());
            let mut trigger = Trigger {
                key,
                set: None,
                variant: None,
                gesture: Some("wave".into()),
                duration: Some(1.0),
            };
            if let Some(first) = targets.first() {
                first.write(&mut trigger);
            }
            draft.swaps.triggers.push(trigger);
        }
        // Validation and apply.
        let check = draft.swaps.validate_for(&draft.actor, character);
        if let Err(error) = &check {
            ui.colored_label(crate::settings::error_color(ui.visuals()), fi_error(error));
        }
        let mut result = None;
        let mut discard = false;
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(check.is_ok(), egui::Button::new("Käytä"))
                .clicked()
            {
                let empty = draft.swaps.sets.is_empty() && draft.swaps.triggers.is_empty();
                result = Some((!empty).then(|| draft.swaps.clone()));
            }
            discard = ui.button("Hylkää muutokset").clicked();
        });
        if discard {
            self.draft = None;
        }
        result
    }

    fn reload(&mut self, script: &Script, source: &str, actor: String) {
        let swaps = script
            .characters
            .get(&actor)
            .and_then(|c| c.swaps.clone())
            .unwrap_or_default();
        self.draft = Some(Draft {
            actor,
            source: source.to_owned(),
            swaps,
        });
    }

    /// The actor whose draft the panel edits.
    pub fn draft_actor(&self) -> Option<&str> {
        self.draft.as_ref().map(|d| d.actor.as_str())
    }
}

fn new_set(kind: &str) -> SwapSet {
    match kind {
        "parts" => SwapSet::Parts {
            variants: BTreeMap::new(),
        },
        "hand_shape" => SwapSet::HandShape {
            hand: HandSide::Right,
            variants: BTreeMap::new(),
        },
        "prop" => SwapSet::Prop {
            hand: HandSide::Right,
            variants: BTreeMap::new(),
        },
        "pose" => SwapSet::Pose {
            variants: BTreeMap::new(),
        },
        _ => SwapSet::Expression {
            variants: BTreeMap::new(),
        },
    }
}

/// Adds a swap set. A missing or taken name is reported in Finnish instead
/// of being ignored.
fn add_set_checked(swaps: &mut SwapSets, name: &str, kind: usize) -> Result<(), String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Anna sarjalle nimi ennen lisäämistä.".into());
    }
    if swaps.sets.contains_key(name) {
        return Err(format!(
            "Sarja nimeltä \"{name}\" on jo olemassa. Valitse toinen nimi."
        ));
    }
    swaps
        .sets
        .insert(name.to_owned(), new_set(KINDS[kind.min(KINDS.len() - 1)].0));
    Ok(())
}

/// Adds a variant; an empty or already used name is a Finnish error.
fn add_variant_checked(
    set: &mut SwapSet,
    name: &str,
    rig: Option<&motion_rig::RigDefinition>,
) -> Result<(), String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Anna vaihtoehdolle nimi ennen lisäämistä.".into());
    }
    if set.variant_names().contains(&name) {
        return Err(format!(
            "Vaihtoehto nimeltä \"{name}\" on jo tässä sarjassa. Valitse toinen nimi."
        ));
    }
    add_variant(set, name, rig);
    Ok(())
}

fn add_variant(set: &mut SwapSet, name: &str, rig: Option<&motion_rig::RigDefinition>) {
    let name = name.to_owned();
    match set {
        SwapSet::Expression { variants } => {
            variants.entry(name).or_insert_with(|| "neutral".into());
        }
        SwapSet::Pose { variants } => {
            variants.entry(name).or_insert_with(|| "stand".into());
        }
        SwapSet::HandShape { variants, .. } => {
            variants.entry(name).or_insert_with(|| "fist".into());
        }
        SwapSet::Prop { variants, .. } => {
            variants.entry(name).or_insert(None);
        }
        SwapSet::Parts { variants } => {
            let part = rig
                .and_then(|r| r.parts.first())
                .map(|p| p.id.clone())
                .unwrap_or_default();
            variants
                .entry(name)
                .or_insert_with(|| BTreeMap::from([(part, None)]));
        }
    }
}

fn combo(
    ui: &mut egui::Ui,
    salt: impl std::hash::Hash,
    name: &str,
    value: &mut String,
    options: &[&str],
    label: fn(&str) -> &str,
) {
    egui::ComboBox::from_id_salt(salt)
        .selected_text(label(value))
        .show_ui(ui, |ui| {
            for option in options {
                ui.selectable_value(value, (*option).to_owned(), label(option));
            }
        })
        .response
        .named(name);
}

fn hand_combo(ui: &mut egui::Ui, salt: &str, hand: &mut HandSide) {
    egui::ComboBox::from_id_salt(("swap_hand", salt))
        .selected_text(format!("Käsi: {}", hand_label(*hand)))
        .show_ui(ui, |ui| {
            ui.selectable_value(hand, HandSide::Left, "vasen");
            ui.selectable_value(hand, HandSide::Right, "oikea");
        })
        .response
        .named("Käsi");
}

fn set_ui(
    ui: &mut egui::Ui,
    set_name: &str,
    set: &mut SwapSet,
    rig: Option<&motion_rig::RigDefinition>,
) {
    const EMOTIONS: [&str; 5] = ["neutral", "happy", "sad", "surprised", "angry"];
    let mut remove = None;
    match set {
        SwapSet::Expression { variants } => {
            for (name, value) in variants.iter_mut() {
                ui.horizontal_wrapped(|ui| {
                    ui.label(name.as_str());
                    combo(
                        ui,
                        ("swap_v", set_name, name.as_str()),
                        name,
                        value,
                        &EMOTIONS,
                        expression_label,
                    );
                    if ui.small_button("Poista").clicked() {
                        remove = Some(name.clone());
                    }
                });
            }
            if let Some(name) = remove {
                variants.remove(&name);
            }
        }
        SwapSet::Pose { variants } => {
            for (name, value) in variants.iter_mut() {
                ui.horizontal_wrapped(|ui| {
                    ui.label(name.as_str());
                    combo(
                        ui,
                        ("swap_v", set_name, name.as_str()),
                        name,
                        value,
                        &motion_script::POSES,
                        pose_label,
                    );
                    if ui.small_button("Poista").clicked() {
                        remove = Some(name.clone());
                    }
                });
            }
            if let Some(name) = remove {
                variants.remove(&name);
            }
        }
        SwapSet::HandShape { hand, variants } => {
            hand_combo(ui, set_name, hand);
            for (name, value) in variants.iter_mut() {
                ui.horizontal_wrapped(|ui| {
                    ui.label(name.as_str());
                    combo(
                        ui,
                        ("swap_v", set_name, name.as_str()),
                        name,
                        value,
                        &motion_rig::HAND_SHAPE_NAMES,
                        |s| s,
                    );
                    if ui.small_button("Poista").clicked() {
                        remove = Some(name.clone());
                    }
                });
            }
            if let Some(name) = remove {
                variants.remove(&name);
            }
        }
        SwapSet::Prop { hand, variants } => {
            hand_combo(ui, set_name, hand);
            let items: Vec<String> = motion_rig::stick_studio_hand_props()
                .map(|c| c.items.iter().map(|i| i.id.clone()).collect())
                .unwrap_or_default();
            for (name, item) in variants.iter_mut() {
                ui.horizontal_wrapped(|ui| {
                    ui.label(name.as_str());
                    egui::ComboBox::from_id_salt(("swap_v", set_name, name.as_str()))
                        .selected_text(item.as_deref().unwrap_or("(tyhjä käsi)"))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(item, None, "(tyhjä käsi)");
                            for id in &items {
                                ui.selectable_value(item, Some(id.clone()), id);
                            }
                        })
                        .response
                        .named(name.as_str());
                    if ui.small_button("Poista").clicked() {
                        remove = Some(name.clone());
                    }
                });
            }
            if let Some(name) = remove {
                variants.remove(&name);
            }
        }
        SwapSet::Parts { variants } => {
            let Some(rig) = rig else {
                ui.colored_label(
                    crate::settings::error_color(ui.visuals()),
                    "Osien vaihto tarvitsee hahmolle oman rakenteen (rig).",
                );
                return;
            };
            let part_ids: Vec<&str> = rig.parts.iter().map(|p| p.id.as_str()).collect();
            for (name, picks) in variants.iter_mut() {
                ui.label(egui::RichText::new(name.as_str()).strong());
                let mut drop_part = None;
                let mut renames = Vec::new();
                for (part, drawn) in picks.iter_mut() {
                    ui.horizontal_wrapped(|ui| {
                        let mut chosen = part.clone();
                        egui::ComboBox::from_id_salt((
                            "swap_part",
                            set_name,
                            name.as_str(),
                            part.as_str(),
                        ))
                        .selected_text(format!("Osa: {chosen}"))
                        .show_ui(ui, |ui| {
                            for id in &part_ids {
                                ui.selectable_value(&mut chosen, (*id).to_owned(), *id);
                            }
                        })
                        .response
                        .named("Osa");
                        if chosen != *part {
                            renames.push((part.clone(), chosen));
                        }
                        let variants_of: Vec<String> = rig
                            .parts
                            .iter()
                            .find(|p| p.id == *part)
                            .map(|p| p.variants.keys().cloned().collect())
                            .unwrap_or_default();
                        egui::ComboBox::from_id_salt((
                            "swap_draw",
                            set_name,
                            name.as_str(),
                            part.as_str(),
                        ))
                        .selected_text(drawn.as_deref().unwrap_or("(perusmuoto)"))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(drawn, None, "(perusmuoto)");
                            for v in &variants_of {
                                ui.selectable_value(drawn, Some(v.clone()), v);
                            }
                        })
                        .response
                        .named("Osan piirros");
                        if ui.small_button("Poista osa").clicked() {
                            drop_part = Some(part.clone());
                        }
                    });
                }
                for (old, new) in renames {
                    picks.remove(&old);
                    picks.insert(new, None);
                }
                if let Some(part) = drop_part {
                    picks.remove(&part);
                }
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .small_button(format!("Lisää osa vaihtoehtoon {name}"))
                        .clicked()
                    {
                        if let Some(free) = part_ids.iter().find(|p| !picks.contains_key(**p)) {
                            picks.insert((*free).to_owned(), None);
                        }
                    }
                    if ui
                        .small_button(format!("Poista vaihtoehto {name}"))
                        .clicked()
                    {
                        remove = Some(name.clone());
                    }
                });
            }
            if let Some(name) = remove {
                variants.remove(&name);
            }
        }
    }
}

/// A choice in a trigger's target combo.
enum Target {
    Variant(String, String),
    Gesture(&'static str),
}
impl Target {
    fn label(&self) -> String {
        match self {
            Self::Variant(set, variant) => timeline_label(set, variant),
            Self::Gesture(value) => format!("ele: {}", gesture_label(value)),
        }
    }
    fn write(&self, trigger: &mut Trigger) {
        match self {
            Self::Variant(set, variant) => {
                trigger.set = Some(set.clone());
                trigger.variant = Some(variant.clone());
                trigger.gesture = None;
                trigger.duration = None;
            }
            Self::Gesture(value) => {
                trigger.set = None;
                trigger.variant = None;
                trigger.gesture = Some((*value).to_owned());
                trigger.duration.get_or_insert(1.0);
            }
        }
    }
}

/// Set variants first, then the gestures: the named library's first.
fn trigger_targets(swaps: &SwapSets) -> Vec<Target> {
    let mut out: Vec<Target> = swaps
        .sets
        .iter()
        .flat_map(|(set, s)| {
            s.variant_names()
                .into_iter()
                .map(move |v| Target::Variant(set.clone(), v.to_owned()))
        })
        .collect();
    let library = motion_script::NAMED_MOTIONS
        .iter()
        .filter_map(|m| match m.kind {
            motion_script::MotionKind::Gesture(g) => Some(g),
            _ => None,
        });
    let mut gestures: Vec<&'static str> = library.collect();
    for g in motion_scene::GESTURES {
        if !gestures.contains(&g) {
            gestures.push(g);
        }
    }
    out.extend(gestures.into_iter().map(Target::Gesture));
    out
}

/// Studio wiring, kept here so `main.rs` only calls in.
impl crate::Studio {
    pub(crate) fn stage_playing(&self) -> bool {
        self.scene_transport
            .as_ref()
            .is_some_and(|p| p.is_playing())
            || self.playback.as_ref().is_some_and(|p| p.snapshot().playing)
    }

    /// Per frame: toggle shortcut, collect presses while recording, and write
    /// the take once playback stops.
    pub(crate) fn swap_triggers_frame(&mut self, ctx: &egui::Context) {
        let toggle = egui::KeyboardShortcut::new(
            egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
            egui::Key::R,
        );
        if ctx.input_mut(|i| i.consume_shortcut(&toggle)) {
            self.swap_triggers.armed = !self.swap_triggers.armed;
            self.status = if self.swap_triggers.armed {
                "Laukaisimien tallennus päällä: toista näyttämö ja paina laukaisinnäppäimiä.".into()
            } else {
                "Laukaisimien tallennus pois.".into()
            };
        }
        let playing = self.stage_playing();
        if self.swap_triggers.armed && playing && !self.busy && !self.export_busy {
            if let Some(script) = &self.script {
                self.swap_triggers.read_keys(
                    ctx,
                    script,
                    self.scene_index,
                    &self.source,
                    self.playhead,
                    self.selected_actor.as_deref(),
                );
            }
        }
        if (!playing || !self.swap_triggers.armed) && self.swap_triggers.pending() > 0 {
            self.write_trigger_take();
        }
    }

    fn write_trigger_take(&mut self) {
        let Some((scene, source, presses)) = self.swap_triggers.finish_take() else {
            return;
        };
        if source != self.source {
            self.set_error("Käsikirjoitus muuttui oton aikana; laukaisinotto hylättiin.");
            return;
        }
        let result = motion_script::record_take_report(&source, scene, &presses);
        match result {
            Ok((edited, report)) => {
                self.apply_structure(Ok(edited));
                let replaced = if report.replaced > 0 {
                    format!(
                        " ja korvasi {} aiempaa tallennettua tapahtumaa",
                        report.replaced
                    )
                } else {
                    String::new()
                };
                self.status = format!(
                    "Laukaisinotto lisäsi {} tapahtumaa aikajanalle{replaced}. Kumoa poistaa koko oton.",
                    report.added
                );
            }
            Err(error) => self.set_error(format!("Laukaisinotto hylättiin: {error}")),
        }
    }

    /// Inspector section for swap sets and triggers.
    pub(crate) fn swap_triggers_ui(&mut self, ui: &mut egui::Ui) {
        let Some(script) = self.script.clone() else {
            return;
        };
        let editable = !self.busy && !self.diagnostics_busy && !self.export_busy;
        let mut apply = None;
        ui.add_enabled_ui(editable, |ui| {
            egui::CollapsingHeader::new("Vaihtosarjat ja laukaisimet")
                .id_salt("swap_triggers_section")
                .show(ui, |ui| {
                    apply = self.swap_triggers.panel(
                        ui,
                        &script,
                        &self.source,
                        self.selected_actor.as_deref(),
                    );
                })
                .header_response
                .on_hover_text(
                    "Vaihda suuta, käsiä, esineitä tai asentoa näppäimellä toiston aikana. \
                     Cmd+Shift+R kytkee tallennuksen; otto tulee aikajanalle yhtenä Kumoa-askeleena.",
                );
        });
        if let Some(swaps) = apply {
            let Some(actor) = self.swap_triggers.draft_actor().map(str::to_owned) else {
                return;
            };
            let result = motion_script::apply_swaps(&self.source, &actor, swaps);
            self.apply_structure(result);
        }
    }
}

#[cfg(test)]
mod name_error_tests {
    use super::*;

    #[test]
    fn a_taken_set_name_is_reported_in_finnish_and_changes_nothing() {
        let mut swaps = SwapSets::default();
        assert_eq!(add_set_checked(&mut swaps, " hattu ", 1), Ok(()));
        assert!(swaps.sets.contains_key("hattu"));
        let error = add_set_checked(&mut swaps, "hattu", 0).unwrap_err();
        assert!(
            error.contains("jo olemassa") && error.contains("hattu"),
            "{error}"
        );
        assert_eq!(swaps.sets.len(), 1);
        assert_eq!(
            swaps.sets["hattu"].kind(),
            "parts",
            "the existing set is untouched"
        );
        assert!(add_set_checked(&mut swaps, "  ", 0)
            .unwrap_err()
            .contains("nimi"));
    }

    #[test]
    fn a_taken_variant_name_is_reported() {
        let mut set = new_set("expression");
        assert_eq!(add_variant_checked(&mut set, "iloinen", None), Ok(()));
        let error = add_variant_checked(&mut set, "iloinen", None).unwrap_err();
        assert!(error.contains("jo tässä sarjassa"), "{error}");
        assert_eq!(set.variant_names().len(), 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Studio;

    fn demo_studio() -> Studio {
        let mut studio = Studio::default();
        studio.source = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../examples/swap-triggers/swap-demo.yaml"
        ))
        .unwrap();
        // Start from an empty take so the recorded events are easy to find.
        let mut script = motion_script::parse(&studio.source).unwrap();
        script.scenes[0].events.clear();
        studio.source = motion_script::to_source(&script).unwrap();
        studio.validate();
        assert!(studio.script.is_some(), "{}", studio.status);
        studio
    }

    fn frame(
        ctx: &egui::Context,
        studio: &mut Studio,
        keys: &[egui::Key],
        modifiers: egui::Modifiers,
    ) {
        let _ = ctx.run(
            egui::RawInput {
                modifiers,
                events: keys
                    .iter()
                    .map(|key| egui::Event::Key {
                        key: *key,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers,
                    })
                    .collect(),
                ..Default::default()
            },
            |ctx| {
                studio.swap_triggers_frame(ctx);
                egui::CentralPanel::default().show(ctx, |ui| studio.swap_triggers_ui(ui));
            },
        );
    }

    #[test]
    fn recorded_take_lands_on_the_timeline_as_one_undo_step() {
        let ctx = egui::Context::default();
        let mut studio = demo_studio();
        let before = studio.source.clone();
        // Cmd+Shift+R arms recording.
        frame(
            &ctx,
            &mut studio,
            &[egui::Key::R],
            egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
        );
        assert!(studio.swap_triggers.armed);
        // Keys while paused are ignored.
        frame(&ctx, &mut studio, &[egui::Key::H], egui::Modifiers::NONE);
        assert_eq!(studio.swap_triggers.pending(), 0);
        studio.scene_transport.as_mut().unwrap().play();
        studio.playhead = 0.51;
        frame(&ctx, &mut studio, &[egui::Key::H], egui::Modifiers::NONE);
        studio.playhead = 1.26;
        frame(
            &ctx,
            &mut studio,
            &[egui::Key::Num2, egui::Key::W],
            egui::Modifiers::NONE,
        );
        // An unbound key is not consumed or recorded.
        frame(&ctx, &mut studio, &[egui::Key::X], egui::Modifiers::NONE);
        assert_eq!(studio.swap_triggers.pending(), 3);
        assert_eq!(studio.source, before, "nothing is written while playing");
        // The preview copy already shows the take.
        let mut preview = studio.script.clone().unwrap();
        studio.swap_triggers.preview_take(&mut preview, 0);
        assert_eq!(preview.scenes[0].events.len(), 3);
        // Stopping writes the take.
        studio.scene_transport.as_mut().unwrap().pause();
        frame(&ctx, &mut studio, &[], egui::Modifiers::NONE);
        assert_eq!(studio.swap_triggers.pending(), 0);
        let events = &studio.script.as_ref().unwrap().scenes[0].events;
        assert_eq!(events.len(), 3, "{}", studio.status);
        assert!(
            matches!(&events[0], motion_script::Event::Swap { at, set, .. } if *at == 0.5 && set == "hattu")
        );
        assert!(matches!(&events[1], motion_script::Event::Emotion { at, .. } if *at == 1.25));
        assert!(matches!(&events[2], motion_script::Event::Gesture { at, .. } if *at == 1.25));
        studio.undo_edit(false);
        assert_eq!(studio.source, before);
    }

    /// Arm recording, play, press `keys` at `time`, stop: writes one take.
    fn record(ctx: &egui::Context, studio: &mut Studio, takes: &[(f64, &[egui::Key])]) {
        let shortcut = egui::Modifiers::COMMAND | egui::Modifiers::SHIFT;
        if !studio.swap_triggers.armed {
            frame(ctx, studio, &[egui::Key::R], shortcut);
        }
        studio.scene_transport.as_mut().unwrap().play();
        for (time, keys) in takes {
            studio.playhead = *time;
            frame(ctx, studio, keys, egui::Modifiers::NONE);
        }
        studio.scene_transport.as_mut().unwrap().pause();
        frame(ctx, studio, &[], egui::Modifiers::NONE);
    }

    #[test]
    fn pending_take_is_visible_for_the_timeline_before_it_is_written() {
        let ctx = egui::Context::default();
        let mut studio = demo_studio();
        let before = studio.source.clone();
        frame(
            &ctx,
            &mut studio,
            &[egui::Key::R],
            egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
        );
        studio.scene_transport.as_mut().unwrap().play();
        studio.playhead = 0.51;
        frame(&ctx, &mut studio, &[egui::Key::H], egui::Modifiers::NONE);
        let script = studio.script.clone().unwrap();
        // While playing: pending events on the 24 kHz frame grid, nothing in the source.
        let pending = studio.swap_triggers.pending_events(&script, 0);
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].actor_time().0, 0.5);
        assert_eq!(studio.source, before);
        assert!(script.scenes[0].events.is_empty());
        // Other scenes show nothing, and after landing nothing is pending.
        assert!(studio.swap_triggers.pending_events(&script, 1).is_empty());
        studio.scene_transport.as_mut().unwrap().pause();
        frame(&ctx, &mut studio, &[], egui::Modifiers::NONE);
        let script = studio.script.clone().unwrap();
        assert!(studio.swap_triggers.pending_events(&script, 0).is_empty());
        assert_eq!(script.scenes[0].events.len(), 1);
    }

    #[test]
    fn re_recording_replaces_the_earlier_take_as_one_undo_step() {
        use egui::Key::{Num2, H, K};
        let ctx = egui::Context::default();
        let mut studio = demo_studio();
        record(&ctx, &mut studio, &[(1.0, &[H, Num2]), (2.0, &[K])]);
        assert_eq!(studio.script.as_ref().unwrap().scenes[0].events.len(), 3);
        let after_first = studio.source.clone();
        // The stage preview of a second take already hides the replaced events.
        studio.swap_triggers.armed = true;
        studio.scene_transport.as_mut().unwrap().play();
        studio.playhead = 0.5;
        frame(&ctx, &mut studio, &[H], egui::Modifiers::NONE);
        studio.playhead = 2.5;
        frame(&ctx, &mut studio, &[K], egui::Modifiers::NONE);
        let mut preview = studio.script.clone().unwrap();
        studio.swap_triggers.preview_take(&mut preview, 0);
        let hat = |script: &Script| {
            script.scenes[0]
                .events
                .iter()
                .filter(|e| matches!(e, motion_script::Event::Swap { .. }))
                .count()
        };
        assert_eq!(
            hat(&preview),
            2,
            "1 s and 2 s swaps replaced by 0.5 s and 2.5 s"
        );
        assert_eq!(hat(studio.script.as_ref().unwrap()), 2);
        studio.scene_transport.as_mut().unwrap().pause();
        frame(&ctx, &mut studio, &[], egui::Modifiers::NONE);
        let events = &studio.script.as_ref().unwrap().scenes[0].events;
        let times: Vec<f64> = events
            .iter()
            .filter(|e| matches!(e, motion_script::Event::Swap { .. }))
            .map(|e| e.actor_time().0)
            .collect();
        assert_eq!(times.len(), 2, "{times:?}");
        assert!(times.contains(&0.5) && times.contains(&2.5));
        assert!(
            events
                .iter()
                .any(|e| matches!(e, motion_script::Event::Emotion { .. })),
            "the expression channel was not part of the second take"
        );
        assert!(studio.status.contains("korvasi 2"), "{}", studio.status);
        studio.undo_edit(false);
        assert_eq!(
            studio.source, after_first,
            "one undo restores replaced events"
        );
    }

    fn with_second_character(studio: &mut Studio) {
        let mut script = motion_script::parse(&studio.source).unwrap();
        let mut other = script.characters["SANNA"].clone();
        other
            .swaps
            .as_mut()
            .unwrap()
            .triggers
            .retain(|t| t.key == "h");
        script.characters.insert("EMMA".into(), other);
        studio.source = motion_script::to_source(&script).unwrap();
        studio.validate();
        assert!(studio.script.is_some(), "{}", studio.status);
    }

    #[test]
    fn a_shared_key_records_for_the_selected_character_only() {
        let ctx = egui::Context::default();
        for (selected, expected) in [
            (None, vec!["EMMA", "SANNA"]),
            (Some("SANNA"), vec!["SANNA"]),
            (Some("EMMA"), vec!["EMMA"]),
        ] {
            let mut studio = demo_studio();
            with_second_character(&mut studio);
            studio.selected_actor = selected.map(str::to_owned);
            record(&ctx, &mut studio, &[(1.0, &[egui::Key::H])]);
            let mut actors: Vec<String> = studio.script.as_ref().unwrap().scenes[0]
                .events
                .iter()
                .map(|e| e.actor_time().1.to_owned())
                .collect();
            actors.sort();
            assert_eq!(actors, expected, "selection {selected:?}");
        }
        // The panel warns in Finnish and stays valid.
        let mut studio = demo_studio();
        with_second_character(&mut studio);
        let warnings = motion_script::shared_keys(studio.script.as_ref().unwrap());
        assert_eq!(warnings.len(), 1);
        let text = fi_error(&warnings[0]);
        assert!(
            text.contains("usealle hahmolle") && text.contains("EMMA, SANNA"),
            "{text}"
        );
    }

    #[test]
    fn legend_takes_a_free_corner_inside_the_stage_and_never_a_face() {
        // A portrait stage like the real-window finding (768 × 1024 scaled).
        let stage = egui::Rect::from_min_size(egui::pos2(100.0, 50.0), egui::vec2(180.0, 240.0));
        let size = egui::vec2(120.0, 60.0);
        let first = legend_rect(stage, size, &[]).unwrap();
        assert!(stage.contains_rect(first));
        assert_eq!(first.left_top(), stage.left_top() + egui::vec2(6.0, 6.0));
        // A face in the top-left corner moves the legend to the top right.
        let face = egui::Rect::from_min_size(egui::pos2(110.0, 60.0), egui::vec2(40.0, 40.0));
        let second = legend_rect(stage, size, &[face]).unwrap();
        assert!(stage.contains_rect(second) && !second.intersects(face));
        assert_eq!(second.right(), stage.right() - 6.0);
        // A face across the whole top half leaves only the bottom corners.
        let wide = egui::Rect::from_min_size(stage.min, egui::vec2(180.0, 120.0));
        let third = legend_rect(stage, size, &[wide]).unwrap();
        assert!(third.top() >= wide.bottom());
        // Too wide for the stage, or every corner covered: no legend box.
        assert!(legend_rect(stage, egui::vec2(400.0, 20.0), &[]).is_none());
        assert!(legend_rect(stage, size, &[stage]).is_none());
    }

    #[test]
    fn legend_paints_inside_a_narrow_portrait_stage_and_clear_of_the_face() {
        let ctx = egui::Context::default();
        let studio = demo_studio();
        let script = studio.script.clone().unwrap();
        let stage = egui::Rect::from_min_size(egui::pos2(40.0, 40.0), egui::vec2(160.0, 213.0));
        let face = egui::Rect::from_center_size(
            stage.center_top() + egui::vec2(0.0, 45.0),
            egui::vec2(60.0, 60.0),
        );
        let output = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                studio
                    .swap_triggers
                    .legend(ui, stage, &script, false, &[face]);
            });
        });
        let mut boxes = 0;
        for clipped in &output.shapes {
            if let egui::Shape::Rect(rect) = &clipped.shape {
                if rect.fill == egui::Color32::from_black_alpha(170) {
                    boxes += 1;
                    assert!(
                        stage.contains_rect(rect.rect),
                        "{:?} leaves the stage",
                        rect.rect
                    );
                    assert!(
                        !rect.rect.intersects(face),
                        "{:?} covers the face",
                        rect.rect
                    );
                }
            }
        }
        assert_eq!(boxes, 1, "one compact legend box");
    }

    #[test]
    fn panel_applies_sets_and_reports_conflicts_in_finnish() {
        let ctx = egui::Context::default();
        let mut studio = demo_studio();
        let script = studio.script.clone().unwrap();
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let applied = studio
                    .swap_triggers
                    .panel(ui, &script, &studio.source, None);
                assert!(applied.is_none());
                // The legend draws over any stage rectangle.
                studio
                    .swap_triggers
                    .legend(ui, ui.max_rect(), &script, false, &[]);
            });
        });
        let draft = studio.swap_triggers.draft.as_mut().unwrap();
        assert_eq!(draft.actor, "SANNA");
        let hattu = draft.swaps.sets["hattu"].clone();
        draft.swaps.sets.insert("hattu2".into(), hattu);
        let check = draft.swaps.validate_for(
            "SANNA",
            &studio.script.as_ref().unwrap().characters["SANNA"],
        );
        let message = fi_error(&check.unwrap_err());
        assert!(
            message.contains("ristiriita") && message.contains("osa hat"),
            "{message}"
        );
        // Removing the duplicate and applying records one edit.
        let draft = studio.swap_triggers.draft.as_mut().unwrap();
        draft.swaps.sets.remove("hattu2");
        draft.swaps.triggers.retain(|t| t.key != "w");
        let swaps = draft.swaps.clone();
        let result = motion_script::apply_swaps(&studio.source, "SANNA", Some(swaps));
        studio.apply_structure(result);
        let triggers = &studio.script.as_ref().unwrap().characters["SANNA"]
            .swaps
            .as_ref()
            .unwrap()
            .triggers;
        assert!(triggers.iter().all(|t| t.key != "w"));
    }

    #[test]
    fn every_error_has_finnish_text() {
        let error = SwapError::BadKey {
            actor: "A".into(),
            key: "Ä".into(),
        };
        assert!(fi_error(&error).contains("näppäin"));
        assert_eq!(timeline_label("hattu", "lippis"), "hattu: lippis");
    }
}
