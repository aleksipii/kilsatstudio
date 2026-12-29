//! Starting points for "Uusi jakso": built from the same editable
//! screenplay as everything else, with plain Finnish text and no audio files.
use crate::{direct_manipulation, quick_start};

/// What a new episode starts with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Template {
    /// One empty scene with the two starter characters.
    #[default]
    Empty,
    /// One character who waves and introduces herself.
    Introduction,
    /// Two characters talking in turns.
    Conversation,
}

impl Template {
    pub const ALL: [Template; 3] = [
        Template::Empty,
        Template::Introduction,
        Template::Conversation,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Template::Empty => "Tyhjä",
            Template::Introduction => "Yhden hahmon esittely",
            Template::Conversation => "Kahden hahmon keskustelu",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Template::Empty => "Tyhjä kohtaus ja kaksi hahmoa. Lisäät kaiken itse.",
            Template::Introduction => "Emma tulee näkyviin, vilkuttaa ja esittelee itsensä.",
            Template::Conversation => {
                "Emma ja Alex puhuvat vuorotellen. Muokkaa repliikit omiksesi."
            }
        }
    }
}

const FINNISH_VOICE: (&str, &str, &str) = ("piper", "piper_harri", "fi-fi");

/// The source of a new episode called `title`.
pub fn build(template: Template, title: &str) -> Result<String, String> {
    let empty = direct_manipulation::new_episode(title)?;
    let dialogue = match template {
        Template::Empty => return finnish(&empty),
        Template::Introduction => "EMMA: Hei! Minä olen Emma.\nEMMA: Tämä on ensimmäinen animaationi.",
        Template::Conversation => {
            "EMMA: Hei Alex! Mitä kuuluu?\nALEX: Hyvää kiitos! Tehdäänkö animaatio?\nEMMA: Tehdään. Aloitetaan heti!"
        }
    };
    let draft = quick_start::Draft {
        dialogue: dialogue.into(),
        seconds_per_line: 4.0,
    };
    let (source, _) = quick_start::append_scene(&empty, &draft)?;
    let mut script = motion_script::parse(&source).map_err(|e| e.to_string())?;
    // The empty starter scene gives way to the written one.
    script.scenes.remove(0);
    if template == Template::Introduction {
        script.characters.remove("ALEX");
        for scene in &mut script.scenes {
            scene.composition.actor_tracks.remove("ALEX");
            scene.composition.layers.remove("ALEX");
        }
    }
    finnish(&motion_script::to_source(&script).map_err(|e| e.to_string())?)
}

/// The starter characters come from an English example. A new episode in this
/// Finnish app speaks Finnish, and its only scene is scene number one.
fn finnish(source: &str) -> Result<String, String> {
    let mut script = motion_script::parse(source).map_err(|e| e.to_string())?;
    if let Some(scene) = script.scenes.first_mut() {
        scene.id = "scene_1".into();
    }
    for character in script.characters.values_mut() {
        if let Some(voice) = &mut character.voice {
            voice.provider = FINNISH_VOICE.0.into();
            voice.preset = FINNISH_VOICE.1.into();
            voice.language = FINNISH_VOICE.2.into();
        }
    }
    motion_script::to_source(&script).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_template_is_a_valid_project_with_the_right_content() {
        for template in Template::ALL {
            let source = build(template, "Kokeilu").unwrap();
            let script = motion_script::parse(&source).unwrap();
            assert_eq!(script.project.title, "Kokeilu");
            assert_eq!(script.scenes.len(), 1, "{template:?}");
            let speaks = script.scenes[0]
                .events
                .iter()
                .filter(|e| matches!(e, motion_script::Event::Speak { .. }))
                .count();
            let (characters, lines) = match template {
                Template::Empty => (2, 0),
                Template::Introduction => (1, 2),
                Template::Conversation => (2, 3),
            };
            assert_eq!(script.characters.len(), characters, "{template:?}");
            assert_eq!(speaks, lines, "{template:?}");
            // Every scene evaluates, so the preview and export can draw it.
            for time in [0.0, 1.0, script.scenes[0].duration] {
                motion_scene::evaluate(&script, 0, time).unwrap();
            }
            assert_eq!(script.scenes[0].id, "scene_1", "{template:?}");
        }
    }

    #[test]
    fn templates_keep_no_audio_references_and_use_a_finnish_voice() {
        for template in Template::ALL {
            let source = build(template, "Kokeilu").unwrap();
            assert!(!source.contains(".wav"), "{source}");
            let script = motion_script::parse(&source).unwrap();
            for character in script.characters.values() {
                let voice = character.voice.as_ref().unwrap();
                assert_eq!(voice.language, "fi-fi", "{template:?}");
                assert_eq!(voice.provider, "piper", "{template:?}");
            }
        }
    }

    #[test]
    fn a_bad_title_is_an_error_not_a_panic() {
        assert!(build(Template::Conversation, "  ").is_err());
    }
}
