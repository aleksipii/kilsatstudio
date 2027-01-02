//! Stage 1: the line editor. Dialogue is written as rows (speaker and words),
//! and "Tee jakso" turns them into an episode through the existing story
//! compiler. The words of an existing episode can be edited in place.
//!
//! Rows that are not yet an episode are kept in a small draft file in the
//! application data folder, so closing the app does not lose them.
use super::*;
use crate::a11y::Named;
use motion_script::dialogue::{self, Problem, Row, RowError};
use motion_script::story::{
    EMOTIONS, MAX_LINE_CHARS, MAX_SCENE_BEATS, MAX_SCENE_SECONDS, MAX_STORY_BEATS, MAX_STORY_CAST,
    MAX_STORY_SCENES, MAX_STORY_SECONDS,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// A draft file larger than this is not one the editor wrote.
const MAX_DRAFT_BYTES: u64 = 512 * 1024;
const SAVE_DELAY: Duration = Duration::from_millis(700);
/// Removed or replaced rows that can be brought back.
const MAX_RESTORE: usize = 32;
/// Errors listed at once; the rest are counted.
const SHOWN_ERRORS: usize = 8;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Draft {
    title: String,
    /// `fi` or `en`; chooses the voices.
    language: String,
    /// The set of rows written before any scene heading.
    set: String,
    rows: Vec<Row>,
}

impl Default for Draft {
    fn default() -> Self {
        Self {
            title: "Uusi jakso".into(),
            language: "fi".into(),
            set: "kahvila".into(),
            rows: Vec::new(),
        }
    }
}

/// What "Palauta" undoes in the draft.
enum Restore {
    Row(usize, Row),
    All(Vec<Row>),
}

struct Pending {
    generation: u64,
    revision: u64,
    source: String,
    draft: Draft,
}

#[derive(Default)]
pub(crate) struct State {
    draft: Draft,
    restore: Vec<Restore>,
    paste: String,
    paste_errors: Vec<RowError>,
    /// The replace question is open.
    confirm: bool,
    /// The question was just opened from outside; bring it into view.
    reveal_question: bool,
    /// The list the last episode was made from.
    built: Option<Draft>,
    worker: Option<story_worker::Worker>,
    generation: u64,
    pending: Option<Pending>,
    /// Compiler findings for the last attempt, already tied to rows.
    build_errors: Vec<String>,
    /// Unapplied words of an episode line by `(scene id, event index)`:
    /// the words they replace and the new ones.
    edits: BTreeMap<(String, usize), (String, String)>,
    store: Option<PathBuf>,
    saved: Draft,
    changed_at: Option<Instant>,
    note: Option<String>,
}

pub(crate) fn default_store() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|home| {
        PathBuf::from(home).join("Library/Application Support/Koeta Studio/line-draft.json")
    })
}

impl State {
    /// Load the kept draft and keep later changes in `store`.
    pub(crate) fn restore(&mut self, store: Option<PathBuf>) {
        let Some(path) = store else { return };
        match std::fs::metadata(&path) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            found => {
                let draft = found
                    .ok()
                    .filter(|m| m.len() <= MAX_DRAFT_BYTES)
                    .and_then(|_| std::fs::read(&path).ok())
                    .and_then(|bytes| serde_json::from_slice::<Draft>(&bytes).ok());
                match draft {
                    Some(draft) => self.draft = draft,
                    None => {
                        let aside = path.with_extension("json.bak");
                        if std::fs::rename(&path, &aside).is_err() {
                            // Leave the unreadable file alone.
                            self.note = Some("Vanhaa repliikkiluonnosta ei voitu lukea. Uutta luonnosta ei tallenneta, jotta vanha säilyy.".into());
                            return;
                        }
                        self.note = Some(format!(
                            "Vanhaa repliikkiluonnosta ei voitu lukea. Se on siirretty nimelle {}.",
                            projects::file_name(&aside)
                        ));
                    }
                }
            }
        }
        self.saved = self.draft.clone();
        self.store = Some(path);
    }

    fn save(&mut self) {
        self.changed_at = None;
        let Some(path) = &self.store else { return };
        if self.draft == self.saved {
            return;
        }
        let temporary = path.with_extension("json.tmp");
        let written = serde_json::to_vec(&self.draft)
            .map_err(std::io::Error::other)
            .and_then(|bytes| {
                if let Some(folder) = path.parent() {
                    std::fs::create_dir_all(folder)?;
                }
                std::fs::write(&temporary, bytes)?;
                std::fs::rename(&temporary, path)
            });
        match written {
            Ok(()) => self.saved = self.draft.clone(),
            Err(error) => {
                self.note = Some(format!(
                    "Repliikkiluonnoksen tallennus epäonnistui: {error}"
                ));
            }
        }
    }

    /// Write the draft once typing pauses. Runs every frame, so leaving the
    /// stage does not drop a pending write.
    pub(crate) fn save_later(&mut self, ctx: &egui::Context) {
        if self.draft == self.saved {
            self.changed_at = None;
            return;
        }
        let since = *self.changed_at.get_or_insert_with(Instant::now);
        if since.elapsed() >= SAVE_DELAY {
            self.save();
        } else {
            ctx.request_repaint_after(SAVE_DELAY);
        }
    }

    /// Unapplied line edits belong to the open project only.
    pub(crate) fn edits(&self) -> BTreeMap<(String, usize), (String, String)> {
        self.edits.clone()
    }

    pub(crate) fn set_edits(&mut self, edits: BTreeMap<(String, usize), (String, String)>) {
        self.edits = edits;
    }

    pub(crate) fn forget_edits(&mut self) {
        self.edits.clear();
    }

    /// Lines that are not yet an episode: making it is the next step.
    pub(crate) fn has_unbuilt_lines(&self) -> bool {
        !self.draft.rows.is_empty()
            && (self.built.as_ref() != Some(&self.draft) || !self.build_errors.is_empty())
    }

    pub(crate) fn ask_to_make(&mut self) {
        self.confirm = true;
        self.reveal_question = true;
    }

    fn keep_for_restore(&mut self, restore: Restore) {
        if self.restore.len() == MAX_RESTORE {
            self.restore.remove(0);
        }
        self.restore.push(restore);
    }

    fn remove(&mut self, index: usize) {
        if index < self.draft.rows.len() {
            let row = self.draft.rows.remove(index);
            self.keep_for_restore(Restore::Row(index, row));
        }
    }

    fn replace_rows(&mut self, rows: Vec<Row>) {
        let old = std::mem::replace(&mut self.draft.rows, rows);
        if !old.is_empty() {
            self.keep_for_restore(Restore::All(old));
        }
    }

    fn undo_removal(&mut self) {
        match self.restore.pop() {
            Some(Restore::Row(index, row)) => {
                let index = index.min(self.draft.rows.len());
                self.draft.rows.insert(index, row);
            }
            Some(Restore::All(rows)) => self.draft.rows = rows,
            None => {}
        }
    }

    /// A new line by the other speaker of the conversation.
    fn add_line(&mut self, characters: &[String]) {
        let speakers = dialogue::speakers(&self.draft.rows);
        let last: Vec<&str> = self
            .draft
            .rows
            .iter()
            .rev()
            .filter_map(|row| match row {
                Row::Line { speaker, .. } => Some(speaker.as_str()),
                _ => None,
            })
            .collect();
        let speaker = last
            .iter()
            .find(|s| Some(**s) != last.first().copied())
            .map(|s| s.to_string())
            .or_else(|| {
                characters
                    .iter()
                    .find(|c| !speakers.contains(&c.as_str()))
                    .cloned()
            })
            .unwrap_or_default();
        self.draft.rows.push(Row::Line {
            speaker,
            text: String::new(),
            emotion: None,
        });
    }
}

impl Drop for State {
    fn drop(&mut self) {
        self.save();
    }
}

fn problem_text(problem: &Problem) -> String {
    match problem {
        Problem::NoLines => "Kirjoita vähintään yksi repliikki.".into(),
        Problem::Title => "Anna jaksolle nimi, enintään 120 merkkiä.".into(),
        Problem::EmptyText => {
            "Repliikin teksti puuttuu. Kirjoita se nimen perään tai heti seuraavalle riville."
                .into()
        }
        Problem::TextTooLong(length) => format!(
            "Repliikissä on {length} merkkiä, enintään {MAX_LINE_CHARS}. Jaa se useaksi repliikiksi."
        ),
        Problem::UnknownCharacter(name) if name.is_empty() => "Valitse puhuja.".into(),
        Problem::UnknownCharacter(name) => format!("Tuntematon hahmo {name}."),
        Problem::UnknownSet(name) if name.is_empty() => {
            "Kohtauksen paikka puuttuu. Kirjoita se otsikkoon, esim. == kahvila ==.".into()
        }
        Problem::UnknownSet(name) => format!("Tuntematon paikka {name}."),
        Problem::UnknownEmotion(name) => format!(
            "Tuntematon tunne {name}. Käytä: {}.",
            EMOTIONS.map(dialogue::emotion_word).join(", ")
        ),
        Problem::BadPause => {
            "Tauon on oltava 0,1–10 sekuntia. Kirjoita pituus numerona, esim. (tauko 1,5).".into()
        }
        Problem::EmptyScene => "Kohtauksessa ei ole yhtään repliikkiä.".into(),
        Problem::SceneWithoutSpeaker => "Kohtauksessa on vain taukoja; lisää repliikki.".into(),
        Problem::TooManyLinesInScene(max) => {
            format!("Kohtauksessa voi olla enintään {max} repliikkiä ja taukoa. Lisää uusi kohtaus.")
        }
        Problem::TooManyLines(count) => format!(
            "Jaksossa on {count} repliikkiä ja taukoa, enintään {MAX_STORY_BEATS}."
        ),
        Problem::TooManyScenes(count) => {
            format!("Jaksossa on {count} kohtausta, enintään {MAX_STORY_SCENES}.")
        }
        Problem::TooManyCharacters(max) => format!("Jaksossa voi puhua enintään {max} hahmoa."),
        Problem::TooManySpeakersInScene(max) => {
            format!("Kohtauksessa voi puhua enintään {max} hahmoa.")
        }
        Problem::Unreadable => {
            "Riviä ei tunnistettu. Käytä muotoa HAHMO: repliikki, == paikka == tai (tauko 1,5). Liikkeitä ja kerrontaa ei voi liittää: poista sellainen rivi."
                .into()
        }
        Problem::NoSpeaker => {
            "Puhuja puuttuu. Kirjoita rivin alkuun hahmon nimi: HAHMO: repliikki.".into()
        }
        Problem::UnclearSpeaker => {
            "Puhuja on epäselvä. Kirjoita rivin alkuun HAHMO: tai yhdistä rivi edelliseen.".into()
        }
        Problem::TooLarge => "Teksti ylittää 64 KiB:n rajan.".into(),
    }
}

fn error_line(prefix: &str, error: &RowError) -> String {
    match error.row {
        Some(row) => format!("{prefix} {}: {}", row + 1, problem_text(&error.problem)),
        None => problem_text(&error.problem),
    }
}

fn error_list(ui: &mut egui::Ui, errors: &[String]) {
    let color = settings::error_color(ui.visuals());
    for error in errors.iter().take(SHOWN_ERRORS) {
        ui.colored_label(color, error);
    }
    if errors.len() > SHOWN_ERRORS {
        ui.colored_label(
            color,
            format!("…ja {} muuta virhettä.", errors.len() - SHOWN_ERRORS),
        );
    }
}

fn small_button(ui: &mut egui::Ui, enabled: bool, label: &str, name: String) -> bool {
    ui.add_enabled(
        enabled,
        egui::Button::new(label).min_size(egui::vec2(a11y::MIN_TARGET, a11y::MIN_TARGET)),
    )
    .on_hover_text(&name)
    .named(name)
    .clicked()
}

fn pick(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash,
    name: String,
    value: &mut String,
    options: &[String],
) {
    egui::ComboBox::from_id_salt(id)
        .selected_text(if value.is_empty() {
            "Valitse"
        } else {
            value.as_str()
        })
        .show_ui(ui, |ui| {
            for option in options {
                ui.selectable_value(value, option.clone(), option);
            }
        })
        .response
        .named(name);
}

impl Studio {
    pub(crate) fn line_editor_ui(&mut self, ui: &mut egui::Ui) {
        let (characters, sets, pack) = story_import::choices(
            self.script.as_ref(),
            self.project_document.as_ref().map(|d| &d.art),
        );
        let idle = self.editing_idle() && !self.setup_busy && self.line_editor.pending.is_none();
        let shortcut = ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Enter));
        ui.strong("Repliikit");
        ui.weak("Kirjoita puhuja ja repliikki. Tee jakso lisää paikat, kuvakulmat ja ajoituksen.");
        if let Some(note) = &self.line_editor.note {
            ui.colored_label(settings::warning_color(ui.visuals()), note);
        }
        let before = self.line_editor.draft.clone();
        ui.add_enabled_ui(idle, |ui| {
            self.draft_header_ui(ui, &sets);
            self.draft_rows_ui(ui, &characters, &sets);
            self.paste_ui(ui, &characters, &sets);
        });
        if self.line_editor.draft != before {
            // Old findings and an open question no longer describe the rows.
            self.line_editor.build_errors.clear();
            self.line_editor.confirm = false;
        }
        self.make_episode_ui(ui, &characters, &sets, idle, shortcut);
        self.episode_lines_ui(ui, &pack, idle);
    }

    fn draft_header_ui(&mut self, ui: &mut egui::Ui, sets: &[String]) {
        let draft = &mut self.line_editor.draft;
        ui.horizontal_wrapped(|ui| {
            ui.label("Jakson nimi");
            ui.add(a11y::line(&mut draft.title).desired_width(180.0))
                .named("Repliikkijakson nimi");
            ui.label("Paikka");
            pick(ui, "line_set", "Jakson paikka".into(), &mut draft.set, sets);
            ui.label("Kieli");
            for (id, label) in [("fi", "suomi"), ("en", "englanti")] {
                let choice = ui
                    .selectable_value(&mut draft.language, id.to_string(), label)
                    .on_hover_text("Valitsee hahmojen äänet");
                a11y::radio(choice, draft.language == id);
            }
        });
    }

    fn draft_rows_ui(&mut self, ui: &mut egui::Ui, characters: &[String], sets: &[String]) {
        ui.small(crate::event_editor::EMOTION_NOTE);
        let count = self.line_editor.draft.rows.len();
        let (mut remove, mut swap) = (None, None);
        for (index, row) in self.line_editor.draft.rows.iter_mut().enumerate() {
            let number = index + 1;
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("{number}."));
                match row {
                    Row::Scene { set } => {
                        ui.strong("Uusi kohtaus, paikka");
                        pick(
                            ui,
                            ("row_set", index),
                            format!("Rivin {number} paikka"),
                            set,
                            sets,
                        );
                    }
                    Row::Pause { seconds } => {
                        ui.label("Tauko, sekuntia");
                        ui.add(egui::DragValue::new(seconds).range(0.1..=10.0).speed(0.1))
                            .named(format!("Rivin {number} tauko sekunteina"));
                    }
                    Row::Line {
                        speaker, emotion, ..
                    } => {
                        pick(
                            ui,
                            ("row_speaker", index),
                            format!("Rivin {number} puhuja"),
                            speaker,
                            characters,
                        );
                        egui::ComboBox::from_id_salt(("row_emotion", index))
                            .selected_text(
                                emotion
                                    .as_deref()
                                    .map_or("ei tunnetta", dialogue::emotion_word),
                            )
                            .show_ui(ui, |ui| {
                                ui.selectable_value(emotion, None, "ei tunnetta");
                                for id in EMOTIONS {
                                    ui.selectable_value(
                                        emotion,
                                        Some(id.to_string()),
                                        dialogue::emotion_word(id),
                                    );
                                }
                            })
                            .response
                            .named(format!("Rivin {number} tunne"));
                    }
                }
                if small_button(ui, index > 0, "Ylös", format!("Siirrä rivi {number} ylös")) {
                    swap = Some((index - 1, index));
                }
                if small_button(
                    ui,
                    number < count,
                    "Alas",
                    format!("Siirrä rivi {number} alas"),
                ) {
                    swap = Some((index, index + 1));
                }
                if small_button(ui, true, "Poista", format!("Poista rivi {number}")) {
                    remove = Some(index);
                }
            });
            if let Row::Line { text, .. } = row {
                ui.add(
                    a11y::line(text)
                        .id_salt(("row_text", index))
                        .hint_text("Mitä hahmo sanoo?")
                        .desired_width(f32::INFINITY),
                )
                .named(format!("Rivin {number} repliikki"));
            }
        }
        let editor = &mut self.line_editor;
        if let Some((a, b)) = swap {
            editor.draft.rows.swap(a, b);
        }
        if let Some(index) = remove {
            editor.remove(index);
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .add(components::ActionButton::secondary("+ Repliikki"))
                .on_hover_text("Lisää uuden repliikin loppuun")
                .clicked()
            {
                editor.add_line(characters);
            }
            if ui
                .add(components::ActionButton::secondary("+ Tauko"))
                .on_hover_text("Lisää hiljaisen hetken")
                .clicked()
            {
                editor.draft.rows.push(Row::Pause { seconds: 1.0 });
            }
            if ui
                .add(components::ActionButton::secondary("+ Kohtaus"))
                .on_hover_text("Seuraavat repliikit tapahtuvat uudessa paikassa")
                .clicked()
            {
                let set = editor.draft.set.clone();
                editor.draft.rows.push(Row::Scene { set });
            }
            if !editor.restore.is_empty()
                && ui
                    .add(components::ActionButton::secondary("Palauta poistettu"))
                    .on_hover_text("Palauttaa viimeksi poistetut rivit")
                    .clicked()
            {
                editor.undo_removal();
            }
        });
    }

    fn paste_ui(&mut self, ui: &mut egui::Ui, characters: &[String], sets: &[String]) {
        let editor = &mut self.line_editor;
        egui::CollapsingHeader::new("Liitä valmis vuoropuhelu").show(ui, |ui| {
            ui.weak(format!(
                "Kirjoita HAHMO: repliikki tai HAHMO (vihainen): repliikki. Nimi voi olla myös omalla rivillään repliikin yläpuolella. Myös == paikka == ja (tauko 1,5) käyvät. Hahmot: {}.",
                characters.join(", ")
            ));
            if ui
                .add(
                    egui::TextEdit::multiline(&mut editor.paste)
                        .desired_rows(4)
                        .desired_width(f32::INFINITY),
                )
                .named("Liitettävä vuoropuhelu")
                .changed()
            {
                editor.paste_errors.clear();
            }
            if ui
                .add(components::ActionButton::secondary("Lisää liitetyt rivit"))
                .on_hover_text("Lisää kaikki rivit luettelon loppuun, tai ei yhtään, jos jokin on virheellinen")
                .clicked()
            {
                match dialogue::parse_rows(&editor.paste, characters, sets) {
                    Ok(rows) => {
                        editor.draft.rows.extend(rows);
                        editor.paste.clear();
                        editor.paste_errors.clear();
                    }
                    Err(errors) => editor.paste_errors = errors,
                }
            }
            let errors: Vec<String> = editor
                .paste_errors
                .iter()
                .map(|e| error_line("Liitetty rivi", e))
                .collect();
            if !errors.is_empty() {
                ui.label("Mitään ei lisätty. Korjaa nämä:");
                error_list(ui, &errors);
            }
        });
    }

    /// The compiler input for the current rows, or what is wrong with them.
    fn planned_episode(
        &self,
        characters: &[String],
        sets: &[String],
    ) -> Result<(dialogue::Planned, String), Vec<RowError>> {
        let draft = &self.line_editor.draft;
        let planned = dialogue::plan(
            &draft.rows,
            &draft.title,
            &draft.language,
            &draft.set,
            characters,
            sets,
        )?;
        let text = dialogue::story_text(&planned.story).map_err(|e| vec![e])?;
        Ok((planned, text))
    }

    fn make_episode_ui(
        &mut self,
        ui: &mut egui::Ui,
        characters: &[String],
        sets: &[String],
        idle: bool,
        shortcut: bool,
    ) {
        let rows = &self.line_editor.draft.rows;
        let lines = rows
            .iter()
            .filter(|r| matches!(r, Row::Line { .. }))
            .count();
        let speakers = dialogue::speakers(rows).len();
        // An empty list sums to -0.0, which would read as "-0 s".
        let seconds = dialogue::estimated_seconds(rows) + 0.0;
        ui.label(format!(
            "{lines} repliikkiä, {speakers}/{MAX_STORY_CAST} hahmoa, puhetta ja taukoja arviolta {seconds:.0} s."
        ));
        egui::CollapsingHeader::new("Jakson rajat").show(ui, |ui| {
            ui.weak(format!(
                "Rajat: {MAX_STORY_BEATS} repliikkiä ja taukoa ({MAX_SCENE_BEATS} kohtauksessa), {MAX_STORY_SCENES} kohtausta, {MAX_STORY_CAST} hahmoa ({} kohtauksessa), {MAX_LINE_CHARS} merkkiä repliikissä, kohtaus {:.0} min, jakso {:.0} min. Koko jakson vienti: enintään 10 min, suoratoisto-MP4 5 min.",
                dialogue::STAGE_ORDER.len(),
                MAX_SCENE_SECONDS / 60.0,
                MAX_STORY_SECONDS / 60.0,
            ));
        });
        if seconds > 300.0 {
            ui.colored_label(
                settings::warning_color(ui.visuals()),
                "Jakso on arviolta yli 5 minuuttia: suoratoisto-MP4:n raja ylittyy.",
            );
        }
        let planned = self.planned_episode(characters, sets);
        let reason = self.episode_reason(idle, planned.is_ok());
        if let Err(errors) = &planned {
            if !self.line_editor.draft.rows.is_empty() {
                let errors: Vec<String> = errors.iter().map(|e| error_line("Rivi", e)).collect();
                error_list(ui, &errors);
            }
        }
        error_list(ui, &self.line_editor.build_errors);
        if shortcut && reason.is_none() {
            self.line_editor.ask_to_make();
        }
        if self.line_editor.pending.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Tehdään jaksoa…");
            });
        }
        if !self.line_editor.confirm || reason.is_some() {
            return;
        }
        let Ok((_, text)) = planned else { return };
        let current = self
            .script
            .as_ref()
            .map(|s| format!(" \"{}\"", s.project.title))
            .unwrap_or_default();
        let question = ui.colored_label(
            settings::warning_color(ui.visuals()),
            format!("Uusi jakso korvaa avoimen projektin{current} kokonaan, myös käsin tehdyt muutokset. Levyllä olevaa tiedostoa ei muuteta. Kumoa palauttaa nykyisen projektin yhdellä askeleella."),
        );
        if std::mem::take(&mut self.line_editor.reveal_question) {
            question.scroll_to_me(Some(egui::Align::Center));
        }
        let speech_reason = self
            .model_policy
            .is_strict()
            .then_some("Projekti on \"Ei tekoälyä\" -tilassa.");
        ui.horizontal_wrapped(|ui| {
            if ui
                .add(components::ActionButton::secondary(
                    "Korvaa: arvioidut kestot",
                ))
                .on_hover_text("Nopea: repliikkien kestot arvioidaan tekstistä, puhetta ei tehdä")
                .clicked()
            {
                self.line_editor.confirm = false;
                self.line_editor.built = Some(self.line_editor.draft.clone());
                self.start_episode_build(text.clone());
            }
            if ui
                .add(
                    components::ActionButton::secondary("Korvaa: oikea puhe")
                        .disabled(speech_reason),
                )
                .on_hover_text(
                    "Tekee puheen tällä koneella hahmojen äänillä ja ajoittaa jakson sen mukaan",
                )
                .clicked()
            {
                self.line_editor.confirm = false;
                self.line_editor.built = Some(self.line_editor.draft.clone());
                self.line_editor.build_errors.clear();
                self.flush_text_edit();
                self.stop_playback();
                self.submit_speech_for(text.clone());
            }
            if ui
                .add(components::ActionButton::secondary("Peruuta"))
                .on_hover_text("Projektia ei muuteta")
                .clicked()
            {
                self.line_editor.confirm = false;
            }
        });
    }

    fn episode_reason(&self, idle: bool, planned: bool) -> Option<&'static str> {
        match planned {
            _ if !idle => Some("Odota, että käynnissä oleva työ valmistuu."),
            false => Some("Korjaa ensin alla luetellut kohdat."),
            true => None,
        }
    }

    /// Why "Tee jakso" cannot be pressed now.
    pub(crate) fn episode_blocked(&mut self) -> Option<&'static str> {
        let (characters, sets, _) = story_import::choices(
            self.script.as_ref(),
            self.project_document.as_ref().map(|d| &d.art),
        );
        let idle = self.editing_idle() && !self.setup_busy && self.line_editor.pending.is_none();
        let planned = self.planned_episode(&characters, &sets).is_ok();
        self.episode_reason(idle, planned)
    }

    fn start_episode_build(&mut self, text: String) {
        self.flush_text_edit();
        self.stop_playback();
        self.line_editor.build_errors.clear();
        self.line_editor.generation = self.line_editor.generation.wrapping_add(1);
        let generation = self.line_editor.generation;
        let job = story_worker::Job::Story {
            text,
            project: Box::new(self.story_project()),
            purpose: story_worker::StoryPurpose::Draft,
        };
        let submitted = self
            .line_editor
            .worker
            .get_or_insert_with(story_worker::Worker::new)
            .submit(story_worker::Request { generation, job });
        match submitted {
            Ok(()) => {
                self.line_editor.pending = Some(Pending {
                    generation,
                    revision: self.document_revision,
                    source: self.source.clone(),
                    draft: self.line_editor.draft.clone(),
                });
                self.status = "Tehdään jaksoa repliikeistä…".into();
            }
            Err(error) => self.set_error(format!("Jakson teko ei käynnistynyt: {error}")),
        }
    }

    pub(crate) fn poll_line_editor(&mut self) {
        let Some(worker) = &self.line_editor.worker else {
            return;
        };
        let Some(update) = worker.poll() else { return };
        let Some(pending) = self
            .line_editor
            .pending
            .take_if(|p| p.generation == update.generation)
        else {
            return;
        };
        if pending.revision != self.document_revision
            || pending.source != self.source
            || pending.draft != self.line_editor.draft
            || !self.editing_idle()
        {
            self.status = "Projekti tai repliikit vaihtuivat kesken; tulos hylättiin.".into();
            return;
        }
        match update.output {
            story_worker::Output::Story {
                result: Ok(built), ..
            } => {
                self.apply_story(*built);
                self.set_stage(shell::Stage::Preview);
            }
            story_worker::Output::Story {
                result: Err(issues),
                ..
            } => {
                let (characters, sets, _) = story_import::choices(
                    self.script.as_ref(),
                    self.project_document.as_ref().map(|d| &d.art),
                );
                let planned = self.planned_episode(&characters, &sets).ok();
                self.line_editor.build_errors = issues
                    .iter()
                    .map(
                        |issue| match planned.as_ref().and_then(|(p, _)| p.row_of(issue)) {
                            Some(row) => format!("Rivi {}: {}", row + 1, issue.message),
                            None => issue.to_string(),
                        },
                    )
                    .collect();
                self.set_error("Jaksoa ei voitu tehdä; projektia ei muutettu");
            }
            story_worker::Output::Direct(_) | story_worker::Output::Crashed => {
                self.set_error("Taustatyö keskeytyi; projektia ei muutettu");
            }
        }
    }

    /// The spoken lines of the open project, editable in place.
    fn episode_lines_ui(&mut self, ui: &mut egui::Ui, pack: &[String], idle: bool) {
        let Some(script) = &self.script else { return };
        let lines: Vec<(String, usize, usize, String, String)> = script
            .scenes
            .iter()
            .enumerate()
            .flat_map(|(scene_index, scene)| {
                scene.events.iter().enumerate().filter_map(
                    move |(event_index, event)| match event {
                        motion_script::Event::Speak { actor, text, .. } => Some((
                            scene.id.clone(),
                            scene_index,
                            event_index,
                            actor.clone(),
                            text.clone(),
                        )),
                        _ => None,
                    },
                )
            })
            .collect();
        if lines.is_empty() {
            return;
        }
        let mut apply = None;
        let mut copy = false;
        let edits = &mut self.line_editor.edits;
        egui::CollapsingHeader::new("Avoimen jakson repliikit")
            .id_salt("episode_lines")
            .show(ui, |ui| {
                ui.weak("Muuta sanoja tästä: myöhemmät tapahtumat siirtyvät mukana ja muu käsin tehty työ säilyy. Muutetun repliikin ääni irrotetaan, joten valmistele puhe uudelleen.");
                for (scene_id, scene_index, event_index, actor, text) in &lines {
                    let key = (scene_id.clone(), *event_index);
                    let (original, mut words) = edits
                        .get(&key)
                        .cloned()
                        .unwrap_or_else(|| (text.clone(), text.clone()));
                    ui.label(format!("{scene_id} · {actor}"));
                    let changed = ui
                        .add_enabled(
                            idle,
                            a11y::line(&mut words)
                                .id_salt(("episode_line", scene_id, event_index))
                                .desired_width(f32::INFINITY),
                        )
                        .named(format!("{actor}, kohtaus {scene_id}: repliikin teksti"))
                        .changed();
                    if changed {
                        edits.insert(key.clone(), (original.clone(), words.clone()));
                    }
                    if words == *text {
                        edits.remove(&key);
                        continue;
                    }
                    if original != *text {
                        ui.colored_label(
                            settings::warning_color(ui.visuals()),
                            format!("Repliikki muuttui muualla. Nyt: {text}"),
                        );
                    }
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(idle, egui::Button::new("Päivitä repliikki"))
                            .on_hover_text("Yksi Kumoa-askel")
                            .clicked()
                        {
                            apply = Some((*scene_index, *event_index, words.clone(), key.clone()));
                        }
                        if ui
                            .button("Hylkää muutos")
                            .on_hover_text("Palauttaa nykyisen tekstin")
                            .clicked()
                        {
                            edits.remove(&key);
                        }
                    });
                }
                copy = ui
                    .add_enabled(
                        idle,
                        egui::Button::new("Kopioi repliikit yllä olevaan luetteloon"),
                    )
                    .on_hover_text("Järjestystä tai puhujia voi muuttaa luettelossa ja tehdä jakson uudelleen. Tauot ja käsin tehdyt muutokset eivät siirry.")
                    .clicked();
            });
        if copy {
            if let Some(script) = &self.script {
                let rows = dialogue::rows_from_script(script, pack);
                self.line_editor.draft.title = script.project.title.clone();
                let english = script
                    .characters
                    .values()
                    .filter_map(|c| c.voice.as_ref())
                    .any(|voice| voice.language.starts_with("en"));
                self.line_editor.draft.language = if english { "en" } else { "fi" }.into();
                self.line_editor.replace_rows(rows);
            }
        }
        if let Some((scene_index, event_index, words, key)) = apply {
            if self.apply_line_text(scene_index, event_index, &words) {
                self.line_editor.edits.remove(&key);
            }
        }
    }

    /// Change one line's words and ripple the later events, as one undo step.
    fn apply_line_text(&mut self, scene_index: usize, event_index: usize, words: &str) -> bool {
        self.flush_text_edit();
        let words = words.trim();
        if words.is_empty() || words.chars().count() > MAX_LINE_CHARS {
            self.set_error(format!(
                "Repliikissä on oltava 1–{MAX_LINE_CHARS} merkkiä; projektia ei muutettu"
            ));
            return false;
        }
        let edited = motion_script::parse(&self.source)
            .map_err(|e| e.to_string())
            .and_then(|script| {
                motion_scene::event_edit::retext_line(&script, scene_index, event_index, words)
                    .map_err(|e| e.to_string())
            })
            .and_then(|script| {
                motion_script::to_source_preserving(&script, &self.source)
                    .map_err(|e| e.to_string())
            });
        match edited {
            Ok(source) => {
                self.apply_structure(Ok(source.clone()));
                self.source == source
            }
            Err(error) => {
                self.set_error(format!("Repliikkiä ei voitu päivittää: {error}"));
                false
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(speaker: &str, text: &str) -> Row {
        Row::Line {
            speaker: speaker.into(),
            text: text.into(),
            emotion: None,
        }
    }

    fn three_lines(studio: &mut Studio) {
        studio.line_editor.draft.rows = vec![
            line("VEIKKO", "Kuka söi viimeisen palan?"),
            line("SISU", "En minä!"),
            line("PASMA", "Se oli hyvä pala."),
        ];
    }

    fn build(studio: &mut Studio) {
        let (characters, sets, _) = story_import::choices(studio.script.as_ref(), None);
        let (_, text) = studio.planned_episode(&characters, &sets).unwrap();
        studio.start_episode_build(text);
        let deadline = Instant::now() + Duration::from_secs(60);
        while studio.line_editor.pending.is_some() {
            studio.poll_line_editor();
            assert!(Instant::now() < deadline, "{}", studio.status);
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn spoken(studio: &Studio) -> Vec<String> {
        motion_script::parse(&studio.source)
            .unwrap()
            .scenes
            .iter()
            .flat_map(|s| &s.events)
            .filter_map(|e| match e {
                motion_script::Event::Speak { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn three_lines_become_a_playing_scene_with_one_undo() {
        let mut studio = Studio::default();
        studio.validate();
        let original = studio.source.clone();
        three_lines(&mut studio);
        build(&mut studio);
        assert_eq!(
            spoken(&studio),
            ["Kuka söi viimeisen palan?", "En minä!", "Se oli hyvä pala."],
            "{}",
            studio.status
        );
        let script = studio.script.clone().expect("checked");
        assert_eq!(script.scenes[0].id, "kahvila_1");
        motion_scene::evaluate(&script, 0, 1.0).unwrap();
        assert_eq!(studio.stage, shell::Stage::Preview);
        assert_eq!(studio.line_editor.draft.rows.len(), 3);
        studio.undo_edit(false);
        assert_eq!(studio.source, original);
        assert!(!studio.history.can_undo());
    }

    #[test]
    fn a_project_changed_during_the_build_is_not_replaced() {
        let mut studio = Studio::default();
        studio.validate();
        three_lines(&mut studio);
        let (characters, sets, _) = story_import::choices(studio.script.as_ref(), None);
        let (_, text) = studio.planned_episode(&characters, &sets).unwrap();
        studio.start_episode_build(text);
        studio.source.push('\n');
        let changed = studio.source.clone();
        let deadline = Instant::now() + Duration::from_secs(60);
        while studio.line_editor.pending.is_some() {
            studio.poll_line_editor();
            assert!(Instant::now() < deadline, "{}", studio.status);
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(studio.source, changed);
    }

    #[test]
    fn editing_a_built_line_is_one_undo_and_keeps_the_rest() {
        let mut studio = Studio::default();
        studio.validate();
        three_lines(&mut studio);
        build(&mut studio);
        let built = studio.source.clone();
        let script = studio.script.clone().unwrap();
        let event = script.scenes[0]
            .events
            .iter()
            .position(|e| matches!(e, motion_script::Event::Speak { .. }))
            .unwrap();
        let longer = "Kuka ihme söi sen aivan viimeisen ja parhaan kakkupalan pöydältä?";
        assert!(
            studio.apply_line_text(0, event, longer),
            "{}",
            studio.status
        );
        assert_eq!(spoken(&studio)[0], longer);
        assert!(studio.script.as_ref().unwrap().scenes[0].duration > script.scenes[0].duration);
        studio.undo_edit(false);
        assert_eq!(studio.source, built);
        assert!(!studio.apply_line_text(0, event, "  "));
        assert_eq!(studio.source, built);
    }

    #[test]
    fn built_lines_copy_back_to_rows() {
        let mut studio = Studio::default();
        studio.validate();
        three_lines(&mut studio);
        build(&mut studio);
        let (_, _, pack) = story_import::choices(studio.script.as_ref(), None);
        let rows = dialogue::rows_from_script(studio.script.as_ref().unwrap(), &pack);
        assert_eq!(
            rows[0],
            Row::Scene {
                set: "kahvila".into()
            }
        );
        assert_eq!(rows[1..], studio.line_editor.draft.rows);
    }

    #[test]
    fn removed_rows_come_back_and_new_lines_alternate() {
        let characters = vec!["A".to_string(), "B".to_string()];
        let mut state = State::default();
        state.add_line(&characters);
        state.add_line(&characters);
        state.add_line(&characters);
        assert_eq!(dialogue::speakers(&state.draft.rows), ["A", "B"]);
        assert!(matches!(&state.draft.rows[2], Row::Line { speaker, .. } if speaker == "A"));
        let before = state.draft.rows.clone();
        state.remove(1);
        state.replace_rows(vec![line("B", "x")]);
        state.undo_removal();
        state.undo_removal();
        assert_eq!(state.draft.rows, before);
    }

    #[test]
    fn the_draft_survives_a_restart_and_a_broken_file_is_kept() {
        let folder = std::env::temp_dir().join(format!("koeta-line-draft-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("line-draft.json");
        {
            let mut state = State::default();
            state.restore(Some(path.clone()));
            state.draft.rows.push(line("VEIKKO", "Hei"));
        }
        let mut state = State::default();
        state.restore(Some(path.clone()));
        assert_eq!(state.draft.rows, [line("VEIKKO", "Hei")]);
        drop(state);
        std::fs::write(&path, "not json").unwrap();
        let mut state = State::default();
        state.restore(Some(path.clone()));
        assert!(state.note.is_some());
        assert_eq!(
            std::fs::read_to_string(path.with_extension("json.bak")).unwrap(),
            "not json"
        );
        drop(state);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn the_editor_draws_headlessly() {
        let mut studio = Studio::default();
        studio.validate();
        three_lines(&mut studio);
        studio.line_editor.draft.rows.push(line("", ""));
        studio.line_editor.confirm = true;
        let ctx = egui::Context::default();
        for _ in 0..2 {
            let _ = ctx.run(Default::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| studio.line_editor_ui(ui));
            });
        }
        assert_eq!(studio.line_editor.draft.rows.len(), 4);
    }

    #[test]
    fn undo_after_a_replacement_restores_the_whole_project_and_redo_returns() {
        use motion_project::production::ShotStatus;
        let folder = std::env::temp_dir().join(format!("koeta-replace-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("vanha.kilsat").to_string_lossy().into_owned();
        type Replace = fn(&mut Studio);
        let replacements: [(&str, Replace); 4] = [
            ("Tee jakso", |s| {
                three_lines(s);
                build(s);
            }),
            ("new episode", |s| {
                s.episode_title = "Toinen".into();
                s.create_new_episode();
            }),
            ("example", |s| s.open_example()),
            ("stick studio", |s| s.load_stick_studio()),
        ];
        for (name, replace) in replacements {
            let mut studio = Studio::default();
            studio.validate();
            studio.project_root = folder.to_string_lossy().into_owned();
            studio.script_path = path.clone();
            let shot = motion_script::shot_list(studio.script.as_ref().unwrap())
                .unwrap()
                .into_iter()
                .next()
                .unwrap();
            studio
                .production
                .set(&shot, ShotStatus::Done, "kunnossa")
                .unwrap();
            studio.caption_mode = motion_script::CaptionMode::Hide;
            studio.set_model_policy(motion_project::ModelPolicy::Strict);
            assert!(studio.save_script(), "{}", studio.status);
            let (source, production) = (studio.source.clone(), studio.production.clone());

            replace(&mut studio);
            assert_ne!(studio.source, source, "{name}: {}", studio.status);
            assert!(studio.model_policy.is_strict(), "{name}");
            let replaced = (
                studio.source.clone(),
                studio.script_path.clone(),
                studio.caption_mode,
                studio.production.clone(),
            );

            studio.undo_edit(false);
            assert_eq!(studio.source, source, "{name}");
            assert_eq!(studio.production, production, "{name}");
            assert_eq!(studio.caption_mode, motion_script::CaptionMode::Hide);
            assert!(studio.model_policy.is_strict(), "{name}");
            assert_eq!(studio.script_path, path, "{name}");
            assert!(!studio.has_unsaved_changes() || name == "example", "{name}");

            studio.undo_edit(true);
            assert_eq!(
                (
                    studio.source.clone(),
                    studio.script_path.clone(),
                    studio.caption_mode,
                    studio.production.clone(),
                ),
                replaced,
                "{name}"
            );
            assert!(studio.model_policy.is_strict(), "{name}");
        }
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn an_unapplied_line_edit_stays_with_its_project() {
        let mut studio = Studio::default();
        studio.validate();
        let key = ("intro".to_string(), 0);
        let edit = ("vanha".to_string(), "kesken".to_string());
        studio.line_editor.edits.insert(key.clone(), edit.clone());
        studio.open_example();
        assert!(studio.line_editor.edits.is_empty());
        studio.undo_edit(false);
        assert_eq!(studio.line_editor.edits.get(&key), Some(&edit));
        studio.open_path(
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../examples/hello-emma.yaml"
            )
            .into(),
        );
        assert!(studio.line_editor.edits.is_empty(), "{}", studio.status);
    }

    #[test]
    fn the_draft_is_written_after_leaving_the_editor() {
        let folder = std::env::temp_dir().join(format!("koeta-draft-stage-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("line-draft.json");
        let ctx = egui::Context::default();
        let mut studio = Studio::default();
        studio.validate();
        studio.line_editor.restore(Some(path.clone()));
        three_lines(&mut studio);
        studio.set_stage(shell::Stage::Preview);
        let frame = |studio: &mut Studio| {
            let _ = ctx.run(Default::default(), |ctx| studio.workspace_ui(ctx));
        };
        frame(&mut studio);
        std::thread::sleep(SAVE_DELAY);
        frame(&mut studio);
        assert!(std::fs::read_to_string(&path).unwrap().contains("En minä!"));
        drop(studio);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
