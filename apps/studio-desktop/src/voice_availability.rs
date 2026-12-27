//! Whether a chosen voice can speak on this Mac, in plain words. Only checks
//! that files exist; it opens no model and starts nothing.
use super::Studio;
use motion_script::{Event, VoiceConfig};
use std::path::Path;

impl Studio {
    /// What to do when `voice` cannot speak here; `None` when it can.
    pub(crate) fn voice_problem(&self, voice: &VoiceConfig) -> Option<String> {
        let problem = match voice.provider.as_str() {
            "piper" if !Path::new(self.piper_config_path.trim()).is_file() => {
                "Suomenkielistä ääntä ei ole tässä asennuksessa. Käytä Koeta Studion versiota, jossa puhe tulee mukana, tai lisää repliikeille omat äänitteet."
            }
            "kokoro"
                if !Path::new(self.config.trim()).is_file()
                    || !Path::new(self.weights.trim()).is_file()
                    || !Path::new(self.voices.trim())
                        .join(format!("{}.pt", voice.preset))
                        .is_file() =>
            {
                "Valittua englanninkielistä ääntä ei ole asennettu. Käytä Koeta Studion versiota, jossa puhe tulee mukana, asenna ääni Puhe-välilehdeltä asiantuntijatyökaluilla tai lisää repliikeille omat äänitteet."
            }
            _ => return None,
        };
        Some(match &self.bundled_error {
            Some(error) => format!("{problem} {error}"),
            None => problem.to_owned(),
        })
    }

    /// A speech error, led by the plain explanation when a voice that the
    /// selected scene needs is missing.
    pub(crate) fn speech_failure(&self, error: &str) -> String {
        let problem = self.script.as_ref().and_then(|script| {
            let scene = script.scenes.get(self.scene_index)?;
            scene.events.iter().find_map(|event| match event {
                Event::Speak {
                    actor, audio: None, ..
                } => self.voice_problem(script.characters.get(actor)?.voice.as_ref()?),
                _ => None,
            })
        });
        match problem {
            Some(problem) => format!("{problem} Tekninen virhe: {error}"),
            None => error.to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn voice(provider: &str) -> VoiceConfig {
        VoiceConfig {
            provider: provider.into(),
            preset: "x".into(),
            language: "fi-fi".into(),
            speed: 1.0,
        }
    }

    #[test]
    fn a_missing_voice_says_what_to_do_without_naming_files() {
        let studio = Studio::default();
        for provider in ["piper", "kokoro"] {
            let text = studio.voice_problem(&voice(provider)).unwrap();
            assert!(text.contains("omat äänitteet"), "{text}");
            assert!(!text.contains(".json") && !text.contains('/'), "{text}");
        }
        assert_eq!(studio.voice_problem(&voice("system")), None);
    }

    #[test]
    fn an_installed_voice_has_no_problem() {
        let file = std::env::temp_dir().join(format!("kilsat-voice-{}", std::process::id()));
        std::fs::write(&file, b"x").unwrap();
        let mut studio = Studio::default();
        studio.piper_config_path = file.to_string_lossy().into_owned();
        assert_eq!(studio.voice_problem(&voice("piper")), None);
        std::fs::remove_file(file).unwrap();
    }
}
