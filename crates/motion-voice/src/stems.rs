//! Separate dialogue, effects and music tracks on the mix's sample clock.
//!
//! Every stem starts at sample 0 of the scene or sequence and has the mix's rate,
//! channel count and length, so stems dropped at one position in an editor line up.
//!
//! A stem is what its track contributes to the mix: clip and track gain, pan,
//! fades, trims, mute, solo and ducking all apply. A muted or soloed-out track
//! therefore gives a silent stem, and ducking lowers the music stem exactly as it
//! lowers music in the mix. Adding the stems reproduces the mix up to `f32`
//! summation order; in WAVs also up to PCM16 rounding, and only while nothing
//! clips, since each file is clipped on its own.
use crate::{
    cues::CueClip,
    export::{render_scene_mixed, RenderedScene},
    mix::{mix_scene, Stem},
    sequence::mix_sequence,
    timeline::DialogueClip,
};
use motion_audio::{write_wav, AudioBuffer};
use motion_script::{AudioMix, AudioTrack};
use motion_tts::{CancellationToken, SpeechError};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct Stems {
    pub dialogue: AudioBuffer,
    pub effects: AudioBuffer,
    /// Present when a music cue exists, even if the mixer silences it.
    pub music: Option<AudioBuffer>,
}

impl Stems {
    /// Present stems with their file names.
    pub fn tracks(&self) -> impl Iterator<Item = (&'static str, &AudioBuffer)> {
        [
            ("dialogue.wav", Some(&self.dialogue)),
            ("effects.wav", Some(&self.effects)),
            ("music.wav", self.music.as_ref()),
        ]
        .into_iter()
        .filter_map(|(name, audio)| Some((name, audio?)))
    }

    /// Writes PCM16 WAVs into a new directory, so nothing is ever overwritten.
    /// A failed write removes what this call created.
    pub fn write_wavs(&self, directory: &Path) -> Result<Vec<PathBuf>, SpeechError> {
        std::fs::create_dir(directory)
            .map_err(|e| SpeechError(format!("stem directory {}: {e}", directory.display())))?;
        let mut written = Vec::new();
        for (name, audio) in self.tracks() {
            let path = directory.join(name);
            if let Err(error) = write_wav(&path, audio) {
                for created in written.iter().chain([&path]) {
                    let _ = std::fs::remove_file(created);
                }
                let _ = std::fs::remove_dir(directory);
                return Err(SpeechError(format!("stem {name}: {error}")));
            }
            written.push(path);
        }
        Ok(written)
    }
}

/// One scene's full mix together with its stems.
#[derive(Clone)]
pub struct SceneStems {
    pub mix: RenderedScene,
    pub stems: Stems,
}

/// Takes the same inputs, with the same validation, as [`render_scene_mixed`].
pub fn render_scene_stems(
    scene_id: &str,
    duration_seconds: f64,
    clips: &[DialogueClip],
    cues: &[CueClip],
    mix: &AudioMix,
) -> Result<SceneStems, SpeechError> {
    let rendered = render_scene_mixed(scene_id, duration_seconds, clips, cues, mix)?;
    let total_frames = rendered.manifest.total_frames as usize;
    let render = |stem| mix_scene(clips, cues, mix, total_frames, Some(stem));
    let stems = Stems {
        dialogue: render(Stem::Dialogue)?,
        effects: render(Stem::Cues(AudioTrack::Effects))?,
        music: cues
            .iter()
            .any(|c| c.track == AudioTrack::Music)
            .then(|| render(Stem::Cues(AudioTrack::Music)))
            .transpose()?,
    };
    Ok(SceneStems {
        mix: rendered,
        stems,
    })
}

/// Joins scene stems with the same placement and crossfades as [`mix_sequence`].
/// Scenes without music are silent in the music stem.
pub fn mix_sequence_stems(
    timeline: &motion_scene::SequenceTimeline,
    scenes: &[SceneStems],
    cancel: &CancellationToken,
) -> Result<Stems, SpeechError> {
    let has_music = scenes.iter().any(|s| s.stems.music.is_some());
    let join = |pick: fn(&Stems) -> Option<&AudioBuffer>| {
        let sources: Vec<_> = scenes
            .iter()
            .map(|scene| {
                let audio = pick(&scene.stems).cloned().unwrap_or_else(|| AudioBuffer {
                    samples: vec![0.0; scene.mix.audio.samples.len()],
                    ..scene.mix.audio
                });
                RenderedScene {
                    audio,
                    manifest: scene.mix.manifest.clone(),
                }
            })
            .collect();
        mix_sequence(timeline, &sources, cancel)
    };
    Ok(Stems {
        dialogue: join(|s| Some(&s.dialogue))?,
        effects: join(|s| Some(&s.effects))?,
        music: has_music.then(|| join(|s| s.music.as_ref())).transpose()?,
    })
}
