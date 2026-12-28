//! Actions typed as controlled English (K13): interpret, preview, then apply as
//! one undo step. Uses `motion_script::controlled_language` and the existing
//! story pipeline, so there is no second parser or compiler. A sentence that is
//! not understood is listed for correction and blocks applying.
use super::*;
use motion_script::controlled_language::{interpret_en, Interpretation};
use motion_script::story::{POSITIONS, TIMES_OF_DAY};
use std::sync::mpsc;

/// Pack characters and sets offered in the pickers (ids from `story_import`).
const CHARACTERS: [&str; 6] = ["NOUTAJA", "VEIKKO", "PASMA", "KIPINA", "KIIRE", "SISU"];
const SETS: [&str; 13] = [
    "toimisto",
    "kahvila",
    "pysakki",
    "hautausmaa",
    "keskusta",
    "asuinalue",
    "tori",
    "lahikauppa",
    "huoltoasema",
    "puisto",
    "katto",
    "kuja",
    "metroasema",
];
const MAX_ACTION_CHARS: usize = 8_000;

type Compiled = Result<story_import::Built, Vec<motion_script::story::StoryIssue>>;

pub(crate) struct State {
    title: String,
    set: String,
    time: String,
    /// Selected characters and their start positions.
    cast: std::collections::BTreeMap<String, String>,
    actions: String,
    preview: Option<Preview>,
}

struct Preview {
    /// Revision and interpreter input the preview was made from.
    revision: u64,
    input: String,
    outcome: Outcome,
}

enum Outcome {
    /// The header or the whole input was rejected.
    Rejected(Vec<String>),
    Interpreted {
        report: Interpretation,
        /// `None` while sentences still need correcting.
        compiling: Option<mpsc::Receiver<Compiled>>,
        compiled: Option<Box<Compiled>>,
    },
}

impl Default for State {
    fn default() -> Self {
        Self {
            title: "Oma kohtaus".into(),
            set: "toimisto".into(),
            time: TIMES_OF_DAY[0].into(),
            cast: [("VEIKKO", "left"), ("SISU", "right")]
                .map(|(id, place)| (id.to_string(), place.to_string()))
                .into(),
            actions: "Veikko walks to center.\nSisu looks at Veikko.\nVeikko says: \"Hello!\""
                .into(),
            preview: None,
        }
    }
}

impl State {
    /// The interpreter input: header from the pickers, then the typed actions.
    fn input(&self) -> String {
        let one_line = |text: &str| text.replace(['\n', '\r'], " ");
        let cast: Vec<&str> = self.cast.keys().map(String::as_str).collect();
        let start: Vec<String> = self
            .cast
            .iter()
            .map(|(id, place)| format!("{id} {place}"))
            .collect();
        format!(
            "Title: {}\nSet: {}\nLanguage: en\nTime: {}\nCast: {}\nStart: {}\n---\n{}",
            one_line(&self.title),
            self.set,
            self.time,
            cast.join(", "),
            start.join(", "),
            self.actions
        )
    }
}

/// Lines before the first typed action in [`State::input`].
const HEADER_LINES: usize = 7;

/// Interpret, keeping the unsupported list even when nothing was understood
/// (the library then returns only a summary error).
fn interpret(input: &str) -> Result<Interpretation, Vec<String>> {
    let errors = match interpret_en(input) {
        Ok(report) => return Ok(report),
        Err(errors) => errors,
    };
    if errors.iter().any(|e| e.message == NOTHING_UNDERSTOOD) {
        // A known-good sentence lets the interpreter return its report.
        if let Ok(mut report) = interpret_en(&format!("{input}\nPause.")) {
            report.resolved.pop();
            if !report.unresolved.is_empty() {
                return Ok(report);
            }
            return Err(vec!["Kirjoita ainakin yksi toiminto.".into()]);
        }
    }
    Err(errors.iter().map(|e| diagnostic_fi(&e.message)).collect())
}

const NOTHING_UNDERSTOOD: &str = "no clause could be interpreted";

fn diagnostic_fi(message: &str) -> String {
    match message {
        "header needs `Title:`" => "Anna kohtaukselle nimi.".into(),
        "header needs `Cast:` with at least one character" => "Valitse ainakin yksi hahmo.".into(),
        other => format!("Syötettä ei voitu lukea: {other}"),
    }
}

/// Finnish text for an `Unresolved::reason`.
fn reason_fi(reason: &str) -> String {
    let quoted = || reason.split('`').nth(1).unwrap_or_default();
    match reason {
        "the sentence does not start with a character from `Cast:`" => {
            "Lauseen on alettava valitun hahmon nimellä.".into()
        }
        "empty dialogue" => "Vuorosana on tyhjä.".into(),
        "dialogue must be in double quotes" => {
            "Kirjoita vuorosana lainausmerkkeihin: Veikko says: \"Hi\".".into()
        }
        "a dialogue sentence is only `X says: \"...\"`" => {
            "Vuorosanalauseessa saa olla vain muoto Veikko says: \"Hi\". Kirjoita muu omaksi lauseekseen."
                .into()
        }
        "pause length must be 0–30 seconds" => "Tauon pituus on enintään 30 sekuntia.".into(),
        "a pause is `Pause` or `Pause N seconds`" => {
            "Tauko kirjoitetaan Pause tai Pause 2 seconds.".into()
        }
        "missing target" => "Kohde puuttuu.".into(),
        "looks at a character, not a position" => {
            "Katseen kohteen on oltava hahmo, ei paikka.".into()
        }
        "approaches a character, not a position" => {
            "approaches tarvitsee kohteeksi hahmon, ei paikkaa.".into()
        }
        "sentence shape is not in the vocabulary" => "Komentoa ei tueta.".into(),
        r if r.ends_with("is not a known position or character") => {
            format!("Tuntematon paikka tai hahmo: {}.", quoted())
        }
        r if r.ends_with("is not a known emotion") => format!("Tuntematon tunne: {}.", quoted()),
        other => format!("Ei tuettu: {other}"),
    }
}

/// Finnish text for a `Resolved::note` (parts that were only approximated).
fn note_fi(note: &str) -> String {
    let mut parts = Vec::new();
    if note.contains("whisper is not rendered") {
        parts.push("kuiskausta ei tueta, puhutaan normaalisti".to_string());
    }
    if note.contains("`startled` shown") {
        parts.push("startled näytetään yllättyneenä".into());
    }
    if note.contains("no fear emotion") {
        parts.push("pelkoa ei tueta, näytetään yllättyneenä".into());
    }
    if let Some((_, words)) = note.split_once("manner not applied: ") {
        parts.push(format!("tapaa ei toteuteta: {words}"));
    }
    if parts.is_empty() {
        note.to_string()
    } else {
        parts.join("; ")
    }
}

impl Studio {
    pub(crate) fn controlled_actions_ui(&mut self, ui: &mut egui::Ui) {
        egui::CollapsingHeader::new("Luo kohtaus toiminnoista (englanti)")
            .default_open(false)
            .show(ui, |ui| {
                self.controlled_fields_ui(ui);
                self.controlled_preview_ui(ui);
            });
    }

    fn controlled_fields_ui(&mut self, ui: &mut egui::Ui) {
        ui.label("Kirjoita yksinkertaisia englanninkielisiä lauseita, yksi teko lauseessa.");
        ui.weak(format!(
            "X walks to left / runs to Sisu / approaches Sisu / looks at Sisu / stops / is happy / says: \"...\" / Pause 2 seconds. Paikat: {}.",
            POSITIONS.map(|(name, _)| name).join(", ")
        ));
        // Own rigged characters join the pack; the interpreter needs upper-case ids.
        let mut characters: Vec<String> = CHARACTERS.map(String::from).into();
        if let Some(script) = &self.script {
            characters.extend(
                script
                    .characters
                    .iter()
                    .filter(|(id, c)| {
                        c.rig.is_some()
                            && !CHARACTERS.contains(&id.as_str())
                            && **id == id.to_ascii_uppercase()
                    })
                    .map(|(id, _)| id.clone()),
            );
        }
        let state = &mut self.controlled;
        state.cast.retain(|id, _| characters.contains(id));
        ui.horizontal_wrapped(|ui| {
            ui.label("Nimi");
            ui.add(egui::TextEdit::singleline(&mut state.title).char_limit(80))
                .named("Kohtauksen nimi");
            for (label, value, options) in [
                ("Paikka", &mut state.set, &SETS[..]),
                ("Aika", &mut state.time, &TIMES_OF_DAY[..]),
            ] {
                ui.label(label);
                egui::ComboBox::from_id_salt(("controlled", label))
                    .selected_text(value.as_str())
                    .show_ui(ui, |ui| {
                        for option in options {
                            ui.selectable_value(value, option.to_string(), *option);
                        }
                    });
            }
        });
        ui.horizontal_wrapped(|ui| {
            for id in &characters {
                let mut chosen = state.cast.contains_key(id);
                if ui.checkbox(&mut chosen, id).changed() {
                    if chosen {
                        state.cast.insert(id.clone(), "center".into());
                    } else {
                        state.cast.remove(id);
                    }
                }
                if let Some(place) = state.cast.get_mut(id) {
                    egui::ComboBox::from_id_salt(("controlled_start", id))
                        .selected_text(place.as_str())
                        .show_ui(ui, |ui| {
                            for (name, _) in POSITIONS {
                                ui.selectable_value(place, name.to_string(), name);
                            }
                        });
                }
            }
        });
        ui.add(
            egui::TextEdit::multiline(&mut state.actions)
                .desired_rows(5)
                .desired_width(f32::INFINITY)
                .char_limit(MAX_ACTION_CHARS),
        )
        .named("Toiminnot englanniksi");
        if ui
            .add_enabled(
                self.editing_idle(),
                egui::Button::new("Esikatsele toiminnot"),
            )
            .on_hover_text("Näyttää, mitä ymmärrettiin. Projektia ei vielä muuteta.")
            .clicked()
        {
            self.preview_controlled_actions(ui.ctx());
        }
    }

    fn preview_controlled_actions(&mut self, ctx: &egui::Context) {
        let input = self.controlled.input();
        let outcome = match interpret(&input) {
            Err(errors) => Outcome::Rejected(errors),
            Ok(report) => {
                let compiling = report.unresolved.is_empty().then(|| {
                    let (sender, receiver) = mpsc::channel();
                    let yaml = report.story_yaml.clone();
                    let project = self.story_project();
                    let ctx = ctx.clone();
                    // Set artwork is assembled off the event loop.
                    std::thread::spawn(move || {
                        let _ = sender.send(story_import::build_with(&yaml, None, &project));
                        ctx.request_repaint();
                    });
                    receiver
                });
                Outcome::Interpreted {
                    report,
                    compiling,
                    compiled: None,
                }
            }
        };
        self.controlled.preview = Some(Preview {
            revision: self.document_revision,
            input,
            outcome,
        });
    }

    fn controlled_preview_ui(&mut self, ui: &mut egui::Ui) {
        // Any change to the input or the project makes the preview stale.
        let input = self.controlled.input();
        let revision = self.document_revision;
        self.controlled
            .preview
            .take_if(|p| p.input != input || p.revision != revision);
        let idle = self.editing_idle();
        let Some(preview) = &mut self.controlled.preview else {
            return;
        };
        let error = settings::error_color(ui.visuals());
        let mut apply = false;
        match &mut preview.outcome {
            Outcome::Rejected(errors) => {
                for message in errors {
                    ui.colored_label(error, message.as_str());
                }
            }
            Outcome::Interpreted {
                report,
                compiling,
                compiled,
            } => {
                if let Some(receiver) = compiling {
                    match receiver.try_recv() {
                        Ok(result) => {
                            *compiled = Some(Box::new(result));
                            *compiling = None;
                        }
                        Err(mpsc::TryRecvError::Empty) => {
                            ui.spinner();
                        }
                        Err(mpsc::TryRecvError::Disconnected) => {
                            *compiling = None;
                            ui.colored_label(error, "Koonti keskeytyi. Esikatsele uudelleen.");
                        }
                    }
                }
                let line = |source: usize| source.saturating_sub(HEADER_LINES);
                if !report.unresolved.is_empty() {
                    ui.colored_label(
                        error,
                        format!(
                            "Korjaa {} kohtaa ennen käyttöä. Mitään ei jätetä hiljaa pois.",
                            report.unresolved.len()
                        ),
                    );
                    for item in &report.unresolved {
                        ui.colored_label(
                            error,
                            format!(
                                "Rivi {}: {} — {}",
                                line(item.line),
                                item.clause,
                                reason_fi(&item.reason)
                            ),
                        );
                    }
                }
                for item in &report.resolved {
                    let note = item
                        .note
                        .as_deref()
                        .map(|n| format!(" (huomaa: {})", note_fi(n)))
                        .unwrap_or_default();
                    ui.label(format!(
                        "Ymmärretty, rivi {}: {}{note}",
                        line(item.line),
                        item.clause
                    ));
                }
                match compiled.as_deref() {
                    Some(Err(issues)) => {
                        ui.colored_label(error, "Kohtausta ei voitu koota:");
                        for issue in issues.iter().take(10) {
                            ui.colored_label(error, issue.to_string());
                        }
                    }
                    Some(Ok(built)) => {
                        let compilation = &built.compilation;
                        ui.label(format!(
                            "Tulos: {} s, {} otosta, {} vuorosanaa. Kestot ovat arvioita.",
                            fmt_ui::Num(compilation.duration),
                            compilation.shot_count,
                            compilation.lines.len()
                        ));
                        for note in compilation.review.iter().take(10) {
                            ui.weak(story_import::review_text(note));
                        }
                        ui.weak(
                            "Käyttö korvaa nykyisen projektin uudella. Kumoa palauttaa sen yhdellä askeleella.",
                        );
                        apply = ui
                            .add_enabled(idle, egui::Button::new("Käytä kohtausta"))
                            .on_hover_text("Luo projektin esikatsellusta kohtauksesta")
                            .clicked();
                    }
                    None => {}
                }
            }
        }
        if apply {
            self.apply_controlled_actions();
        }
    }

    fn apply_controlled_actions(&mut self) {
        let Some(Preview {
            outcome:
                Outcome::Interpreted {
                    compiled: Some(compiled),
                    ..
                },
            ..
        }) = self.controlled.preview.take()
        else {
            return;
        };
        if let Ok(built) = *compiled {
            self.apply_story(built);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(actions: &str) -> State {
        State {
            actions: actions.into(),
            ..State::default()
        }
    }

    #[test]
    fn every_unsupported_sentence_is_listed_in_finnish() {
        let report = interpret(
            &state(concat!(
                "Veikko flies to left.\n",
                "Bob stops.\n",
                "Veikko walks to moon.\n",
                "Veikko is purple.\n",
                "Veikko looks at left.\n",
                "Veikko approaches left.\n",
                "Veikko walks to.\n",
                "Veikko says: hi.\n",
                "Veikko says: \"\".\n",
                "Veikko says: \"Hi\" and walks to left.\n",
                "Veikko says angrily: \"Hi\".\n",
                "Pause 99 seconds.\n",
                "Pause 1 second and wave.",
            ))
            .input(),
        )
        .expect("the list survives when nothing is understood");
        assert!(report.resolved.is_empty());
        assert_eq!(report.unresolved.len(), 13);
        assert_eq!(report.unresolved[0].line - HEADER_LINES, 1);
        for item in &report.unresolved {
            let text = reason_fi(&item.reason);
            assert!(!text.starts_with("Ei tuettu:"), "{}: {text}", item.clause);
        }
    }

    #[test]
    fn empty_actions_and_missing_cast_are_explained() {
        assert_eq!(
            interpret(&state("").input()).unwrap_err(),
            vec!["Kirjoita ainakin yksi toiminto."]
        );
        let mut nobody = State::default();
        nobody.cast.clear();
        assert!(interpret(&nobody.input())
            .unwrap_err()
            .contains(&"Valitse ainakin yksi hahmo.".to_string()));
    }

    #[test]
    fn preview_leaves_the_project_and_apply_is_one_undo_step() {
        let ctx = egui::Context::default();
        let mut studio = Studio::default();
        studio.validate();
        let original = studio.source.clone();
        studio.preview_controlled_actions(&ctx);
        let Some(Preview {
            outcome:
                Outcome::Interpreted {
                    compiling,
                    compiled,
                    ..
                },
            ..
        }) = &mut studio.controlled.preview
        else {
            panic!("the default actions must be understood");
        };
        let result = compiling.take().unwrap().recv().unwrap();
        assert!(result.is_ok(), "{:?}", result.err());
        *compiled = Some(Box::new(result));
        assert_eq!(studio.source, original);
        studio.apply_controlled_actions();
        assert_ne!(studio.source, original);
        studio.undo_edit(false);
        assert_eq!(studio.source, original);
    }

    #[test]
    fn the_panel_draws_and_drops_a_stale_preview() {
        let ctx = egui::Context::default();
        let mut studio = Studio::default();
        studio.controlled.actions = "Veikko flies.".into();
        studio.preview_controlled_actions(&ctx);
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| studio.controlled_preview_ui(ui));
        });
        assert!(studio.controlled.preview.is_some());
        studio.controlled.actions.push('!');
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| studio.controlled_preview_ui(ui));
        });
        assert!(studio.controlled.preview.is_none());
    }
}
