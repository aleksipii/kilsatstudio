//! Hand edits of captions and sidecar subtitles: line breaks, speaker display
//! names and sound cue captions. They are screenplay content, so they are saved
//! with the project and undone like any other edit. Burned-in captions and
//! SRT/WebVTT files read them through one cue plan.
use crate::{edit_source, missing_event, Error, Event, Script};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

/// Longest speaker display name, in characters.
pub const MAX_SPEAKER_NAME_CHARS: usize = 64;
/// Longest edited caption or sound caption, in bytes.
pub const MAX_SUBTITLE_BYTES: usize = 1024;
/// Most lines one edited caption may have.
pub const MAX_SUBTITLE_LINES: usize = 12;
/// Most edited dialogue captions in one scene.
pub const MAX_SUBTITLE_EDITS: usize = 1024;

/// Caption edits of one scene (`composition.subtitles`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SceneSubtitles {
    /// Dialogue captions with authored line breaks. An entry applies to every
    /// line of the scene with exactly the same words, so it follows a line that
    /// is moved or retimed and stops applying when its words change.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub lines: Vec<String>,
    /// Captions describing sounds, by audio cue id.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub sounds: BTreeMap<String, String>,
}

/// The words of a caption with all whitespace collapsed to single spaces.
pub fn caption_words(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Line breaks kept, spacing inside lines collapsed and empty lines dropped.
pub fn caption_lines(text: &str) -> String {
    text.lines()
        .map(caption_words)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

impl SceneSubtitles {
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty() && self.sounds.is_empty()
    }

    /// The caption of a spoken line. A newline in the result is always an
    /// authored break: newlines in the screenplay text itself are spaces.
    pub fn caption_for<'a>(&self, spoken: &'a str) -> Cow<'a, str> {
        if !self.lines.is_empty() {
            let words = caption_words(spoken);
            if let Some(edit) = self.lines.iter().find(|e| caption_words(e) == words) {
                return Cow::Owned(caption_lines(edit));
            }
        }
        if spoken.contains(['\n', '\r']) {
            Cow::Owned(caption_words(spoken))
        } else {
            Cow::Borrowed(spoken)
        }
    }
}

fn check_caption(text: &str) -> Result<(), &'static str> {
    if text.trim().is_empty() {
        Err("is empty")
    } else if text.len() > MAX_SUBTITLE_BYTES {
        Err("exceeds 1024 bytes")
    } else if text.lines().count() > MAX_SUBTITLE_LINES {
        Err("has more than 12 lines")
    } else if text.chars().any(|c| c.is_control() && !c.is_whitespace()) {
        Err("contains control characters")
    } else {
        Ok(())
    }
}

pub(crate) fn validate(script: &Script) -> Result<(), Error> {
    for (id, name) in &script.project.speaker_names {
        let fail = |m: &str| Error::Validation(format!("project.speaker_names: {id}: {m}"));
        if !script.characters.contains_key(id) {
            return Err(fail("unknown character"));
        }
        if name.trim().is_empty()
            || name.chars().count() > MAX_SPEAKER_NAME_CHARS
            || name.chars().any(char::is_control)
        {
            return Err(fail("name must be 1..64 characters on one line"));
        }
    }
    for scene in &script.scenes {
        let edits = &scene.composition.subtitles;
        let fail = |m: String| Error::Validation(format!("{}: subtitles: {m}", scene.id));
        if edits.lines.len() > MAX_SUBTITLE_EDITS {
            return Err(fail("too many edited lines".into()));
        }
        let mut seen = BTreeSet::new();
        for line in &edits.lines {
            check_caption(line).map_err(|m| fail(format!("line {m}")))?;
            if !seen.insert(caption_words(line)) {
                return Err(fail(format!("two entries for the words {line:?}")));
            }
        }
        for (cue, text) in &edits.sounds {
            if !scene.composition.audio_cues.iter().any(|c| c.id == *cue) {
                return Err(fail(format!("sound caption names unknown audio cue {cue}")));
            }
            check_caption(text).map_err(|m| fail(format!("sound caption {cue} {m}")))?;
        }
    }
    Ok(())
}

impl Script {
    /// Whether the screenplay holds any caption edit.
    pub fn has_subtitle_edits(&self) -> bool {
        !self.project.speaker_names.is_empty()
            || self
                .scenes
                .iter()
                .any(|s| !s.composition.subtitles.is_empty())
    }
}

/// Replace all speaker display names and one scene's caption edits in a single
/// edit. Blank names and sound captions, entries without a line break and
/// entries whose words no line of the scene has any more are dropped.
pub fn apply_subtitle_edits(
    source: &str,
    scene_index: usize,
    speaker_names: &BTreeMap<String, String>,
    subtitles: &SceneSubtitles,
) -> Result<String, Error> {
    edit_source(source, |candidate| {
        candidate.project.speaker_names = speaker_names
            .iter()
            .map(|(id, name)| (id.clone(), name.trim().to_owned()))
            .filter(|(_, name)| !name.is_empty())
            .collect();
        let scene = candidate
            .scenes
            .get_mut(scene_index)
            .ok_or_else(missing_event)?;
        let spoken: BTreeSet<String> = scene
            .events
            .iter()
            .filter_map(|event| match event {
                Event::Speak { text, .. } => Some(caption_words(text)),
                _ => None,
            })
            .collect();
        scene.composition.subtitles = SceneSubtitles {
            lines: subtitles
                .lines
                .iter()
                .map(|line| caption_lines(line))
                .filter(|line| line.contains('\n') && spoken.contains(&caption_words(line)))
                .collect(),
            sounds: subtitles
                .sounds
                .iter()
                .map(|(cue, text)| (cue.clone(), caption_lines(text)))
                .filter(|(_, text)| !text.is_empty())
                .collect(),
        };
        Ok(())
    })
}
