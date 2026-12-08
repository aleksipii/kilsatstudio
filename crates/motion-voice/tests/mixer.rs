//! Mixer settings from MotionScript through to scene and sequence PCM.
use motion_audio::{write_wav, AudioBuffer};
use motion_tts::{SpeechError, SpeechProvider, SpeechRequest, SpeechResult};
use motion_voice::scene_audio::{prepare_scene, PreparedScene};
use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
};

struct NoSynthesis;
impl SpeechProvider for NoSynthesis {
    fn synthesize(&self, _: SpeechRequest) -> Result<SpeechResult, SpeechError> {
        Err(SpeechError("dialogue uses imported audio".into()))
    }
}

/// Half a second of speech and a one second bed.
struct Project(PathBuf);
impl Project {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!(
            "kilsat-mixer-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::create_dir_all(&root).unwrap();
        for (name, value, frames) in [("line.wav", 0.5, 12000), ("bed.wav", 0.25, 24000)] {
            write_wav(
                root.join(name),
                &AudioBuffer {
                    sample_rate: 24000,
                    channels: 1,
                    samples: vec![value; frames],
                },
            )
            .unwrap();
        }
        Self(root)
    }
    /// Speech starts at 0.25 s; the cue covers the whole scene.
    fn mixed(&self, mix: &str, cue: &str) -> PreparedScene {
        let script = motion_script::parse(&format!(
            "characters: {{EMMA: {{asset: characters/emma}}}}\nscenes:\n  - id: a\n    duration: 1.0\n    composition:\n      audio_mix: {mix}\n      audio_cues: [{{id: bed, asset: bed.wav, at: 0.0{cue}}}]\n    events:\n      - {{type: speak, at: 0.25, actor: EMMA, text: Hi, audio: line.wav}}\n"
        ))
        .unwrap();
        prepare_scene(&script, 0, &self.0, &NoSynthesis, &BTreeMap::new(), |_| {}).unwrap()
    }
}
impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// PCM16 round-trips make exact comparisons to authored values inexact.
fn close(actual: f32, expected: f32) {
    assert!((actual - expected).abs() < 1e-4, "{actual} != {expected}");
}

#[test]
fn default_mixer_settings_leave_the_mix_and_manifest_unchanged() {
    let p = Project::new();
    let scene = p.mixed("{}", ", track: effects, pan: 0, fade_in: 0");
    let mut clips: Vec<_> = scene.clips.iter().map(|c| c.mix_clip()).collect();
    clips.extend(scene.cues.iter().map(|c| c.mix_clip()));
    let before = motion_audio::mix_timeline(&clips, 24000, 1, 24000).unwrap();
    assert_eq!(scene.rendered.audio.channels, 1);
    assert_eq!(scene.rendered.audio.samples, before.samples);
    let manifest = serde_json::to_string(&scene.rendered.manifest.cues).unwrap();
    for added in ["track", "pan", "fade"] {
        assert!(!manifest.contains(added), "{manifest}");
    }
    // The shaped path without any audible effect gives the same samples.
    let music = p.mixed("{}", ", track: music");
    assert_eq!(music.rendered.audio.samples, before.samples);
}

#[test]
fn music_ducks_under_dialogue_on_exact_samples() {
    let p = Project::new();
    let scene = p.mixed(
        "{ducking: {gain: 0.5, attack: 0.1, release: 0.2}}",
        ", track: music",
    );
    let a = &scene.rendered.audio.samples;
    // Line [6000, 18000); ramps [3600, 6000) and [18000, 22800).
    close(a[3600], 0.25);
    close(a[4800], 0.1875);
    close(a[6000], 0.625);
    close(a[17999], 0.625);
    close(a[18000], 0.125);
    close(a[20400], 0.1875);
    close(a[22800], 0.25);
    // Effects are not ducked, and muted dialogue ducks nothing.
    let effects = p.mixed("{ducking: {gain: 0.5}}", "");
    close(effects.rendered.audio.samples[6000], 0.75);
    let muted = p.mixed(
        "{dialogue: {mute: true}, ducking: {gain: 0.5}}",
        ", track: music",
    );
    for sample in &muted.rendered.audio.samples {
        close(*sample, 0.25);
    }
}

#[test]
fn solo_gain_fades_and_pan_reach_the_scene_and_sequence_audio() {
    let p = Project::new();
    let solo = p.mixed("{music: {solo: true, gain: 2}}", ", track: music");
    assert_eq!(solo.rendered.audio.channels, 1);
    for sample in &solo.rendered.audio.samples {
        close(*sample, 0.5);
    }

    let scene = p.mixed("{}", ", track: music, pan: -1, fade_in: 0.5");
    let audio = &scene.rendered.audio;
    assert_eq!((audio.channels, scene.rendered.manifest.channels), (2, 2));
    assert_eq!(audio.frames(), 24000);
    let frame = |n: usize, left: f32, right: f32| {
        close(audio.samples[2 * n], left);
        close(audio.samples[2 * n + 1], right);
    };
    frame(0, 0.0, 0.0);
    frame(6000, 0.625, 0.5); // music left, speech centred
    frame(23999, 0.25, 0.0);
    let cue = &scene.rendered.manifest.cues[0];
    assert_eq!((cue.pan, cue.fade_in_frames), (-1.0, 12000));

    let script =
        motion_script::parse("characters: {}\nscenes: [{id: a, duration: 1.0, events: []}]\n")
            .unwrap();
    let timeline = motion_scene::SequenceTimeline::compile(&script).unwrap();
    let sequence = motion_voice::sequence::mix_sequence(
        &timeline,
        std::slice::from_ref(&scene.rendered),
        &motion_tts::CancellationToken::default(),
    )
    .unwrap();
    assert_eq!(sequence.channels, 2);
    assert_eq!(sequence.samples, audio.samples);
}
