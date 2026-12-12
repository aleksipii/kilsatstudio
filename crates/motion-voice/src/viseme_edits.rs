//! Applies hand-edited viseme bars (`motion_lipsync::viseme_edit`) to a prepared
//! scene manifest. Preview, single-scene export and sequence export all read the
//! manifest this returns, so they evaluate the same mouth at the same sample.
//!
//! A manifest's dialogue clips are the scene's spoken lines in screenplay order
//! (see `scene_audio::prepare_scene_common`), so line `n` of an edit is clip `n`.
//! An edit applies only when the line still has the same actor, text and audible
//! length; otherwise it is reported as stale and the prepared timing is kept.
use crate::export::{DialogueManifest, SampleViseme, SceneManifest, SAMPLE_RATE};
use motion_lipsync::{
    viseme_edit::{LineVisemeEdit, VisemeBar, VisemeEdits},
    AlignmentSource,
};
use motion_script::{Event, Script};

/// What happened to one dialogue clip of the scene.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LineEditState {
    /// No edit is stored; the prepared timing is used.
    Prepared,
    /// The stored bars replaced the prepared timing (provenance `manual`).
    Applied,
    /// An edit is stored but no longer matches this line; it is not applied.
    Stale(String),
}

/// One spoken line of a scene, in screenplay order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpokenLine<'a> {
    pub actor: &'a str,
    pub text: &'a str,
}

/// The scene's spoken lines in the order their clips appear in its manifest.
pub fn spoken_lines(script: &Script, scene_index: usize) -> Vec<SpokenLine<'_>> {
    script
        .scenes
        .get(scene_index)
        .map(|scene| {
            scene
                .events
                .iter()
                .filter_map(|event| match event {
                    Event::Speak { actor, text, .. } => Some(SpokenLine { actor, text }),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Clip-relative bars of a prepared clip: its mouth track as the lane shows it.
pub fn clip_bars(clip: &DialogueManifest) -> Vec<VisemeBar> {
    let end = clip.start_frame.saturating_add(clip.duration_frames);
    clip.visemes
        .iter()
        .filter_map(|v| {
            let start = v.start_frame.max(clip.start_frame);
            let stop = v.end_frame.min(end);
            (start < stop).then(|| VisemeBar {
                start: start - clip.start_frame,
                end: stop - clip.start_frame,
                viseme: v.viseme,
            })
        })
        .collect()
}

/// A new edit for line `line` holding `bars`. The identity comes from the script
/// and the *prepared* (unedited) manifest; `derived_from` is the prepared clip's
/// provenance, or the previous edit's origin when one exists.
pub fn line_edit(
    base: &SceneManifest,
    script: &Script,
    scene_index: usize,
    line: usize,
    bars: Vec<VisemeBar>,
    previous: Option<&LineVisemeEdit>,
) -> Result<LineVisemeEdit, String> {
    let lines = spoken_lines(script, scene_index);
    let scene = script
        .scenes
        .get(scene_index)
        .ok_or("the scene no longer exists")?;
    if scene.id != base.scene_id || lines.len() != base.dialogue.len() {
        return Err("prepare the scene again: its dialogue changed".into());
    }
    let clip = base.dialogue.get(line).ok_or("the line no longer exists")?;
    let spoken = &lines[line];
    if spoken.actor != clip.actor {
        return Err("prepare the scene again: the speaker changed".into());
    }
    let edit = LineVisemeEdit {
        scene: scene.id.clone(),
        line: u32::try_from(line).map_err(|_| "too many lines")?,
        actor: clip.actor.clone(),
        text_sha256: motion_lipsync::viseme_edit::text_fingerprint(spoken.text),
        duration_samples: clip.duration_frames,
        derived_from: match previous {
            Some(previous) => previous.derived_from.clone(),
            None => clip.alignment_source.clone(),
        },
        bars,
    };
    edit.validate().map_err(|e| e.to_string())?;
    Ok(edit)
}

/// Replace each edited line's mouth track in `manifest` and report every clip.
/// Bars are shifted onto the scene clock by the clip's start sample; the clip's
/// provenance becomes `manual`. The manifest is left untouched when it does not
/// describe this scene of the script.
pub fn apply(
    manifest: &mut SceneManifest,
    script: &Script,
    scene_index: usize,
    edits: &VisemeEdits,
) -> Vec<LineEditState> {
    let lines = spoken_lines(script, scene_index);
    let Some(scene) = script.scenes.get(scene_index) else {
        return vec![];
    };
    let consistent = scene.id == manifest.scene_id
        && lines.len() == manifest.dialogue.len()
        && manifest.sample_rate == SAMPLE_RATE;
    manifest
        .dialogue
        .iter_mut()
        .enumerate()
        .map(|(index, clip)| {
            let Some(edit) = u32::try_from(index)
                .ok()
                .and_then(|line| edits.get(&scene.id, line))
            else {
                return LineEditState::Prepared;
            };
            if !consistent {
                return LineEditState::Stale(
                    "the prepared scene does not match the screenplay".into(),
                );
            }
            let spoken = &lines[index];
            if spoken.actor != clip.actor || edit.actor != clip.actor {
                return LineEditState::Stale(format!(
                    "edited for {}, the line is now spoken by {}",
                    edit.actor, clip.actor
                ));
            }
            if !edit.matches(&clip.actor, spoken.text, clip.duration_frames) {
                return LineEditState::Stale(
                    if edit.duration_samples != clip.duration_frames {
                        format!(
                            "edited for {} samples of audio, the line now has {}",
                            edit.duration_samples, clip.duration_frames
                        )
                    } else {
                        "the line's text changed after the edit".into()
                    },
                );
            }
            if let Err(error) = edit.validate() {
                return LineEditState::Stale(error.to_string());
            }
            clip.visemes = edit
                .bars
                .iter()
                .map(|bar| SampleViseme {
                    start_frame: clip.start_frame + bar.start,
                    end_frame: clip.start_frame + bar.end,
                    viseme: bar.viseme,
                })
                .collect();
            clip.alignment_source = Some(AlignmentSource::Manual);
            LineEditState::Applied
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use motion_lipsync::{viseme_edit, Viseme};

    const SOURCE: &str = r#"
characters:
  EMMA: { asset: characters/emma }
  NOA: { asset: characters/noa }
scenes:
  - id: one
    duration: 4.0
    events:
      - { type: speak, at: 0.5, actor: EMMA, text: Hello there, audio: a.wav }
      - { type: speak, at: 2.0, actor: NOA, text: Hi, audio: b.wav }
"#;
    fn script() -> Script {
        motion_script::parse(SOURCE).unwrap()
    }
    fn manifest() -> SceneManifest {
        SceneManifest {
            schema_version: 1,
            scene_id: "one".into(),
            sample_rate: SAMPLE_RATE,
            channels: 1,
            total_frames: 96_000,
            dialogue: vec![
                DialogueManifest {
                    actor: "EMMA".into(),
                    start_frame: 12_000,
                    duration_frames: 24_000,
                    trim_start_frame: 0,
                    gain: 1.0,
                    alignment_source: Some(AlignmentSource::Estimated {
                        tool: "text".into(),
                        version: "1".into(),
                    }),
                    visemes: vec![SampleViseme {
                        start_frame: 12_000,
                        end_frame: 18_000,
                        viseme: Viseme::A,
                    }],
                },
                DialogueManifest {
                    actor: "NOA".into(),
                    start_frame: 48_000,
                    duration_frames: 12_000,
                    trim_start_frame: 0,
                    gain: 1.0,
                    alignment_source: None,
                    visemes: vec![],
                },
            ],
            cues: vec![],
        }
    }
    fn bar(start: u64, end: u64, viseme: Viseme) -> VisemeBar {
        VisemeBar { start, end, viseme }
    }

    #[test]
    fn spoken_lines_follow_manifest_order() {
        let script = script();
        let lines = spoken_lines(&script, 0);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[1].actor, "NOA");
        assert!(spoken_lines(&script, 9).is_empty());
    }

    #[test]
    fn clip_bars_are_clip_relative_and_clipped() {
        let mut clip = manifest().dialogue[0].clone();
        clip.visemes.push(SampleViseme {
            start_frame: 30_000,
            end_frame: 99_000,
            viseme: Viseme::O,
        });
        assert_eq!(
            clip_bars(&clip),
            [bar(0, 6_000, Viseme::A), bar(18_000, 24_000, Viseme::O)]
        );
    }

    #[test]
    fn applied_edit_moves_onto_scene_clock_with_manual_provenance() {
        let script = script();
        let base = manifest();
        let edit = line_edit(
            &base,
            &script,
            0,
            0,
            vec![bar(0, 1_000, Viseme::Closed), bar(1_000, 5_000, Viseme::O)],
            None,
        )
        .unwrap();
        assert!(matches!(
            edit.derived_from,
            Some(AlignmentSource::Estimated { .. })
        ));
        let mut edits = VisemeEdits::default();
        edits.put(edit);
        let mut edited = base.clone();
        let states = apply(&mut edited, &script, 0, &edits);
        assert_eq!(states, [LineEditState::Applied, LineEditState::Prepared]);
        let clip = &edited.dialogue[0];
        assert_eq!(clip.alignment_source, Some(AlignmentSource::Manual));
        assert_eq!(
            clip.visemes,
            [
                SampleViseme {
                    start_frame: 12_000,
                    end_frame: 13_000,
                    viseme: Viseme::Closed
                },
                SampleViseme {
                    start_frame: 13_000,
                    end_frame: 17_000,
                    viseme: Viseme::O
                }
            ]
        );
        // Untouched line keeps its prepared provenance.
        assert_eq!(edited.dialogue[1].alignment_source, None);
        // Deterministic: applying twice to the same base gives the same manifest.
        let mut again = base.clone();
        apply(&mut again, &script, 0, &edits);
        assert_eq!(
            serde_json::to_string(&again).unwrap(),
            serde_json::to_string(&edited).unwrap()
        );
        // A re-edit keeps the original origin rather than recording "manual".
        let second = line_edit(&base, &script, 0, 0, vec![], edits.get("one", 0)).unwrap();
        assert!(matches!(
            second.derived_from,
            Some(AlignmentSource::Estimated { .. })
        ));
    }

    #[test]
    fn retimed_line_carries_its_edit_along() {
        let script = script();
        let base = manifest();
        let mut edits = VisemeEdits::default();
        edits.put(line_edit(&base, &script, 0, 1, vec![bar(100, 200, Viseme::U)], None).unwrap());
        let mut moved = base.clone();
        moved.dialogue[1].start_frame = 60_000;
        assert_eq!(apply(&mut moved, &script, 0, &edits)[1], LineEditState::Applied);
        assert_eq!(moved.dialogue[1].visemes[0].start_frame, 60_100);
    }

    #[test]
    fn stale_edits_are_reported_and_not_applied() {
        let script = script();
        let base = manifest();
        let mut edits = VisemeEdits::default();
        edits.put(line_edit(&base, &script, 0, 0, vec![bar(0, 10, Viseme::U)], None).unwrap());

        let mut longer = base.clone();
        longer.dialogue[0].duration_frames += 1;
        let states = apply(&mut longer, &script, 0, &edits);
        assert!(matches!(&states[0], LineEditState::Stale(m) if m.contains("samples")));
        assert_eq!(longer.dialogue[0].visemes, base.dialogue[0].visemes);

        let changed = motion_script::parse(&SOURCE.replace("Hello there", "Hello you")).unwrap();
        let mut copy = base.clone();
        let states = apply(&mut copy, &changed, 0, &edits);
        assert!(matches!(&states[0], LineEditState::Stale(m) if m.contains("text")));

        let mut short = base.clone();
        short.dialogue.pop();
        let states = apply(&mut short, &script, 0, &edits);
        assert!(matches!(states[0], LineEditState::Stale(_)));

        let mut corrupt = edits.clone();
        corrupt.lines[0].bars = vec![bar(5, 5, Viseme::A)];
        let mut copy = base.clone();
        assert!(matches!(
            apply(&mut copy, &script, 0, &corrupt)[0],
            LineEditState::Stale(_)
        ));
        assert_eq!(copy.dialogue[0].visemes, base.dialogue[0].visemes);
    }

    #[test]
    fn edits_of_other_scenes_are_ignored() {
        let script = script();
        let mut edits = VisemeEdits::default();
        let mut edit = line_edit(&manifest(), &script, 0, 0, vec![], None).unwrap();
        edit.scene = "other".into();
        edits.put(edit);
        let mut copy = manifest();
        assert_eq!(
            apply(&mut copy, &script, 0, &edits),
            [LineEditState::Prepared, LineEditState::Prepared]
        );
        assert!(viseme_edit::validate_bars(&[], 1).is_ok());
    }

    #[test]
    fn line_edit_refuses_mismatched_preparation() {
        let script = script();
        let mut base = manifest();
        base.dialogue[0].actor = "NOA".into();
        assert!(line_edit(&base, &script, 0, 0, vec![], None).is_err());
        assert!(line_edit(&manifest(), &script, 0, 5, vec![], None).is_err());
        assert!(line_edit(
            &manifest(),
            &script,
            0,
            0,
            vec![bar(0, 99_999, Viseme::A)],
            None
        )
        .is_err());
    }
}
