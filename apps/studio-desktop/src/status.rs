//! Status line severity and staleness.
//!
//! The status bar shows one message. Code that knows the outcome sets its
//! severity explicitly ([`StatusTracker::set`]); older call sites that only
//! assign text get a conservative severity from [`classify`]. A message is
//! stale when the document changed after it was shown and nothing replaced
//! it; [`StatusTracker::refresh`] then swaps it for a current summary.
use eframe::egui;

/// How the status bar presents a message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    Info,
    Success,
    Warning,
    Error,
}

impl Severity {
    /// Text colour of the message; `None` keeps the theme colour.
    pub fn color(self, visuals: &egui::Visuals) -> Option<egui::Color32> {
        match self {
            Severity::Error => Some(crate::settings::error_color(visuals)),
            Severity::Warning => Some(crate::settings::warning_color(visuals)),
            Severity::Info | Severity::Success => None,
        }
    }

    /// Spoken/hover prefix so colour is never the only cue.
    pub fn label(self) -> &'static str {
        match self {
            Severity::Info => "Tila",
            Severity::Success => "Valmis",
            Severity::Warning => "Huomio",
            Severity::Error => "Virhe",
        }
    }
}

/// Text shown in the status bar. Failures are always presented in Finnish,
/// whichever code path assigned them (`localize` is idempotent); other
/// severities are shown as written.
pub fn display_text(text: &str, severity: Severity) -> String {
    if severity == Severity::Error {
        crate::fi_errors::localize(text)
    } else {
        text.to_owned()
    }
}

/// Severity guessed from Finnish message text. Only clear failure and
/// warning wording counts; everything else is informational.
pub fn classify(text: &str) -> Severity {
    let lower = text.to_lowercase();
    const ERROR: [&str; 12] = [
        "epäonnistui",
        "virhe",
        "hylättiin",
        "ei voitu",
        "ei voi ",
        "ylittää",
        "ylittäisi",
        "puuttuu",
        "ei löytynyt",
        "ei muutettu:",
        "keskeneräinen",
        "error",
    ];
    const WARNING: [&str; 4] = ["peruttiin", "vanhentun", "varoitus", "tarkista ensin"];
    if ERROR.iter().any(|word| lower.contains(word)) {
        Severity::Error
    } else if WARNING.iter().any(|word| lower.contains(word)) {
        Severity::Warning
    } else {
        Severity::Info
    }
}

/// Remembers the explicit severity of the current message and whether it
/// still describes the current document.
#[derive(Debug, Default)]
pub struct StatusTracker {
    explicit: Option<(String, Severity)>,
    seen_text: String,
    seen_revision: u64,
}

impl StatusTracker {
    /// Record `severity` for `text`, the message just assigned.
    pub fn set(&mut self, text: &str, severity: Severity) {
        self.explicit = Some((text.to_owned(), severity));
    }

    /// Severity of `text`: the explicit one while the text is unchanged,
    /// otherwise the classified one.
    pub fn severity(&self, text: &str) -> Severity {
        match &self.explicit {
            Some((explicit, severity)) if explicit == text => *severity,
            _ => classify(text),
        }
    }

    /// Call once per frame. When the document revision moved on but the
    /// message did not change in the same frame, the message is about an
    /// older document: returns the replacement from `summary`.
    pub fn refresh(
        &mut self,
        text: &str,
        revision: u64,
        summary: impl FnOnce() -> String,
    ) -> Option<String> {
        let stale = revision != self.seen_revision && text == self.seen_text && !text.is_empty();
        let replacement = stale.then(summary);
        self.seen_text = replacement.clone().unwrap_or_else(|| text.to_owned());
        self.seen_revision = revision;
        if let Some(replacement) = &replacement {
            self.set(replacement, Severity::Info);
        }
        replacement
    }
}

/// Short summary of the current scene for messages that replace stale text
/// or report a check: never claims dialogue that is not there.
pub fn scene_summary(script: Option<&motion_script::Script>, scene_index: usize) -> String {
    let Some(script) = script else {
        return "Käsikirjoitusta ei ole tarkistettu. Paina Tarkista.".into();
    };
    let Some(scene) = script.scenes.get(scene_index) else {
        return format!("Käsikirjoituksessa on {} kohtausta.", script.scenes.len());
    };
    let lines = scene
        .events
        .iter()
        .filter(|event| matches!(event, motion_script::Event::Speak { .. }))
        .count();
    let dialogue = match lines {
        0 => "ei repliikkejä".to_owned(),
        1 => "1 repliikki".to_owned(),
        n => format!("{n} repliikkiä"),
    };
    format!(
        "{}: {} tapahtumaa, {dialogue}, {:.1} s.",
        crate::direct_manipulation::scene_heading(&scene.id),
        scene.events.len(),
        crate::fmt_ui::Num(scene.duration)
    )
}

/// True when the scene speaks, so a hint about preparing audio applies.
pub fn scene_has_dialogue(script: Option<&motion_script::Script>, scene_index: usize) -> bool {
    script
        .and_then(|script| script.scenes.get(scene_index))
        .is_some_and(|scene| {
            scene
                .events
                .iter()
                .any(|event| matches!(event, motion_script::Event::Speak { .. }))
        })
}

/// The "prepare audio again" hint, only for scenes with dialogue.
pub fn audio_hint(script: Option<&motion_script::Script>, scene_index: usize) -> &'static str {
    if scene_has_dialogue(script, scene_index) {
        " Valmistele kohtauksen ääni uudelleen ennen toistoa tai vientiä."
    } else {
        ""
    }
}

/// Message after a successful check: counts what is there instead of
/// reporting "0 repliikkiä".
pub fn check_summary(script: &motion_script::Script, dialogue_jobs: usize) -> String {
    let scenes = script.scenes.len();
    let scene_word = if scenes == 1 { "kohtaus" } else { "kohtausta" };
    if dialogue_jobs == 0 {
        format!(
            "Käsikirjoitus on kunnossa: {scenes} {scene_word}, ei repliikkejä. Äänen valmistelua ei tarvita."
        )
    } else {
        let line_word = if dialogue_jobs == 1 {
            "repliikki"
        } else {
            "repliikkiä"
        };
        format!(
            "Käsikirjoitus on kunnossa: {scenes} {scene_word}, {dialogue_jobs} {line_word}. Puheääni, nopeus ja kieli määräytyvät käsikirjoituksesta."
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SILENT: &str = "characters: {A: {asset: a}}\nscenes:\n  - id: s1\n    duration: 2\n    events:\n      - {type: emotion, at: 0, actor: A, value: happy}\n";

    fn speaking() -> String {
        SILENT.replace(
            "value: happy}",
            "value: happy}\n      - {type: speak, at: 1, actor: A, text: Hei, audio: a.wav}",
        )
    }

    #[test]
    fn failures_classify_as_errors_and_plain_text_as_info() {
        assert_eq!(
            classify("Tallennus epäonnistui: levy täynnä"),
            Severity::Error
        );
        assert_eq!(
            classify("Muutos ylittää käsikirjoituksen 256 KiB:n kokorajan."),
            Severity::Error
        );
        assert_eq!(classify("Historiaa ei muutettu: tyhjä"), Severity::Error);
        assert_eq!(classify("Aikajanan muokkaus peruttiin."), Severity::Warning);
        assert_eq!(classify("Projekti tallennettu."), Severity::Info);
        assert_eq!(
            Severity::Error.color(&crate::settings::visuals_for(true, false, false)),
            Some(egui::Color32::from_rgb(255, 130, 130))
        );
        assert_eq!(Severity::Info.color(&egui::Visuals::dark()), None);
    }

    #[test]
    fn explicit_severity_holds_only_for_its_own_text() {
        let mut tracker = StatusTracker::default();
        tracker.set("Tarinan puhe: malli ei vastaa", Severity::Error);
        assert_eq!(
            tracker.severity("Tarinan puhe: malli ei vastaa"),
            Severity::Error
        );
        // A later plain assignment is classified again, not painted red.
        assert_eq!(tracker.severity("Projekti tallennettu."), Severity::Info);
        tracker.set("Valmis", Severity::Success);
        assert_eq!(tracker.severity("Valmis"), Severity::Success);
    }

    #[test]
    fn unchanged_message_after_a_document_change_is_replaced() {
        let mut tracker = StatusTracker::default();
        assert_eq!(tracker.refresh("Tallennettu", 0, || "x".into()), None);
        // Same frame: text and revision both change, the message is current.
        assert_eq!(
            tracker.refresh("Tapahtuma poistettu", 1, || "x".into()),
            None
        );
        // Next document change without a new message: the old one is stale.
        let replaced = tracker.refresh("Tapahtuma poistettu", 2, || "Kohtaus s1".into());
        assert_eq!(replaced.as_deref(), Some("Kohtaus s1"));
        assert_eq!(tracker.severity("Kohtaus s1"), Severity::Info);
        // Nothing changes afterwards: no repeated replacement.
        assert_eq!(tracker.refresh("Kohtaus s1", 2, || "y".into()), None);
        // A stale error is replaced as well.
        tracker.set("Tallennus epäonnistui", Severity::Error);
        assert_eq!(
            tracker.refresh("Tallennus epäonnistui", 2, || "z".into()),
            None
        );
        assert_eq!(
            tracker
                .refresh("Tallennus epäonnistui", 3, || "z".into())
                .as_deref(),
            Some("z")
        );
    }

    #[test]
    fn audio_hint_and_summaries_follow_the_dialogue_in_the_scene() {
        let silent = motion_script::parse(SILENT).unwrap();
        let spoken = motion_script::parse(&speaking()).unwrap();
        assert_eq!(audio_hint(Some(&silent), 0), "");
        assert!(audio_hint(Some(&spoken), 0).contains("Valmistele"));
        assert_eq!(audio_hint(None, 0), "");
        assert!(!check_summary(&silent, 0).contains("0 repliikkiä"));
        assert!(check_summary(&silent, 0).contains("ei repliikkejä"));
        assert!(check_summary(&spoken, 1).contains("1 repliikki."));
        assert!(scene_summary(Some(&silent), 0).contains("ei repliikkejä"));
        assert!(scene_summary(Some(&spoken), 0).contains("1 repliikki"));
        assert!(scene_summary(None, 0).contains("Tarkista"));
    }

    #[test]
    fn error_status_is_always_shown_in_finnish() {
        // Call sites that assign `self.status` directly bypass `set_error`;
        // the status bar still presents the failure in Finnish.
        let tracker = StatusTracker::default();
        for raw in [
            "Hahmon lisääminen epäonnistui: unknown actor Ä",
            "Pään muokkaus epäonnistui: duration must be finite",
            "Tallennus epäonnistui: File exists (os error 17)",
            "Äänen valmistelu epäonnistui: The renderer could not allocate a frame",
        ] {
            let severity = tracker.severity(raw);
            assert_eq!(severity, Severity::Error, "{raw}");
            let shown = display_text(raw, severity);
            assert!(crate::fi_errors::is_presentable(&shown), "{shown}");
            assert_ne!(shown, raw, "{raw}");
            // Idempotent for already localized text.
            assert_eq!(display_text(&shown, severity), shown);
        }
        // Non-errors are never rewritten.
        let info = "Projekti tallennettu: the demo";
        assert_eq!(display_text(info, Severity::Info), info);
    }
}
