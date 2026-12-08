//! Applies a scene's mixer settings to prepared dialogue and cues. Preview and
//! export both read the buffer this produces.
use crate::{cues::CueClip, export::SAMPLE_RATE, timeline::DialogueClip};
use motion_audio::{
    clock::seconds_to_sample,
    mix::{mix_shaped, Duck, ShapedClip},
    AudioBuffer,
};
use motion_script::{AudioMix, AudioTrack};
use motion_tts::SpeechError;

fn failed(error: impl std::fmt::Display) -> SpeechError {
    SpeechError(error.to_string())
}

/// Inputs must already be validated 24 kHz mono within the scene.
pub(crate) fn mix_scene(
    clips: &[DialogueClip],
    cues: &[CueClip],
    mix: &AudioMix,
    total_frames: usize,
) -> Result<AudioBuffer, SpeechError> {
    let neutral = mix.is_default()
        && cues.iter().all(|c| {
            c.track == AudioTrack::Effects
                && c.pan == 0.0
                && c.fade_in_frames == 0
                && c.fade_out_frames == 0
        });
    if neutral {
        // The unchanged path of projects that use none of the mixer settings.
        let mut placed: Vec<_> = clips.iter().map(DialogueClip::mix_clip).collect();
        placed.extend(cues.iter().map(CueClip::mix_clip));
        return motion_audio::mix_timeline(&placed, SAMPLE_RATE, 1, total_frames).map_err(failed);
    }
    let mut shaped = Vec::with_capacity(clips.len() + cues.len());
    let mut keys = Vec::new();
    if mix.audible(&mix.dialogue) {
        let track = &mix.dialogue;
        for clip in clips {
            let duration = clip.audio.frames() as u64 - clip.trim_start_frame;
            if track.gain > 0.0 && clip.gain != 0.0 {
                keys.push((clip.start_frame, clip.start_frame + duration));
            }
            shaped.push(ShapedClip {
                samples: &clip.audio.samples,
                start_frame: clip.start_frame,
                trim_start_frame: clip.trim_start_frame,
                duration_frames: duration,
                gain: clip.gain * track.gain as f32,
                pan: track.pan as f32,
                fade_in_frames: 0,
                fade_out_frames: 0,
                ducked: false,
            });
        }
    }
    for cue in cues {
        let track = mix.track(cue.track);
        if !mix.audible(track) {
            continue;
        }
        shaped.push(ShapedClip {
            samples: &cue.audio.samples,
            start_frame: cue.start_frame,
            trim_start_frame: cue.trim_start_frame,
            duration_frames: cue.duration_frames,
            gain: cue.gain * track.gain as f32,
            pan: (cue.pan + track.pan as f32).clamp(-1.0, 1.0),
            fade_in_frames: cue.fade_in_frames,
            fade_out_frames: cue.fade_out_frames,
            ducked: cue.track == AudioTrack::Music,
        });
    }
    let duck = match &mix.ducking {
        Some(d) => Some(Duck {
            gain: d.gain as f32,
            attack_frames: seconds_to_sample(d.attack).map_err(failed)?,
            release_frames: seconds_to_sample(d.release).map_err(failed)?,
            keys: &keys,
        }),
        None => None,
    };
    let channels = if shaped.iter().any(|c| c.pan != 0.0) {
        2
    } else {
        1
    };
    mix_shaped(&shaped, duck.as_ref(), SAMPLE_RATE, channels, total_frames).map_err(failed)
}
