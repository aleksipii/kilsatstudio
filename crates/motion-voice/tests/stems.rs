//! Stems share the mix's placement: same start, same length, sample for sample.
use motion_audio::{read_wav, write_wav, AudioBuffer};
use motion_tts::{CancellationToken, SpeechError, SpeechProvider, SpeechRequest, SpeechResult};
use motion_voice::{
    scene_audio::prepare_scene,
    stems::{mix_sequence_stems, render_scene_stems, SceneStems, Stems},
};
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

struct Project(PathBuf);
impl Project {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!(
            "kilsat-stems-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::create_dir_all(&root).unwrap();
        for (name, value, frames) in [
            ("line.wav", 0.5, 2400),
            ("hit.wav", 0.25, 100),
            ("bed.wav", 0.125, 24000),
        ] {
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

    /// Speech at sample 6000, a hit at sample 12001, optionally a music bed.
    fn stems(&self, mix: &str, hit: &str, music: bool) -> SceneStems {
        let bed = if music {
            ", {id: bed, asset: bed.wav, at: 0.0, track: music}"
        } else {
            ""
        };
        let at = 12001.0 / 24000.0;
        let script = motion_script::parse(&format!(
            "characters: {{EMMA: {{asset: characters/emma}}}}\nscenes:\n  - id: a\n    duration: 1.0\n    composition:\n      audio_mix: {mix}\n      audio_cues: [{{id: hit, asset: hit.wav, at: {at}{hit}}}{bed}]\n    events:\n      - {{type: speak, at: 0.25, actor: EMMA, text: Hi, audio: line.wav}}\n"
        ))
        .unwrap();
        let scene =
            prepare_scene(&script, 0, &self.0, &NoSynthesis, &BTreeMap::new(), |_| {}).unwrap();
        let stems = render_scene_stems(
            "a",
            1.0,
            &scene.clips,
            &scene.cues,
            &script.scenes[0].composition.audio_mix,
        )
        .unwrap();
        assert_eq!(stems.mix.audio.samples, scene.rendered.audio.samples);
        stems
    }
}
impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Half-open interval of frames holding any non-zero sample.
fn sounding(audio: &AudioBuffer) -> Option<(usize, usize)> {
    let channels = usize::from(audio.channels);
    let loud = |frame: &[f32]| frame.iter().any(|s| *s != 0.0);
    let first = audio.samples.chunks(channels).position(loud)?;
    let last = audio.samples.chunks(channels).rposition(loud)?;
    Some((first, last + 1))
}

/// Every stem has the mix's format, and together they are the mix.
fn assert_stems_make_the_mix(mix: &AudioBuffer, stems: &Stems) {
    let mut sum = vec![0.0f32; mix.samples.len()];
    for (name, audio) in stems.tracks() {
        assert_eq!(
            (audio.sample_rate, audio.channels, audio.samples.len()),
            (mix.sample_rate, mix.channels, mix.samples.len()),
            "{name}"
        );
        for (total, sample) in sum.iter_mut().zip(&audio.samples) {
            *total += sample;
        }
    }
    for (index, (sum, mixed)) in sum.iter().zip(&mix.samples).enumerate() {
        assert!((sum - mixed).abs() < 1e-6, "sample {index}: {sum} {mixed}");
    }
}

#[test]
fn stems_start_and_end_on_exact_samples() {
    let p = Project::new();
    let scene = p.stems("{}", "", false);
    assert_eq!(scene.stems.dialogue.frames(), 24000);
    assert_eq!(sounding(&scene.stems.dialogue), Some((6000, 8400)));
    assert_eq!(sounding(&scene.stems.effects), Some((12001, 12101)));
    assert!(scene.stems.music.is_none());
    assert_stems_make_the_mix(&scene.mix.audio, &scene.stems);

    let scene = p.stems("{}", "", true);
    assert_eq!(
        sounding(scene.stems.music.as_ref().unwrap()),
        Some((0, 24000))
    );
    assert_stems_make_the_mix(&scene.mix.audio, &scene.stems);
}

#[test]
fn pan_and_ducking_keep_every_stem_in_the_mix_format() {
    let p = Project::new();
    let scene = p.stems(
        "{ducking: {gain: 0.5, attack: 0.1, release: 0.2}}",
        ", pan: -1",
        true,
    );
    // Only the hit is panned, yet all stems are stereo like the mix.
    assert_eq!(scene.mix.audio.channels, 2);
    assert_stems_make_the_mix(&scene.mix.audio, &scene.stems);
    let music = scene.stems.music.as_ref().unwrap();
    let left = |frame: usize| music.samples[2 * frame];
    let full = left(0);
    assert!((full - 0.125).abs() < 1e-4);
    assert!((left(6000) - full * 0.5).abs() < 1e-6);
    assert_eq!(left(8400 + 4800), full);
}

#[test]
fn mute_and_solo_silence_stems_as_they_silence_the_mix() {
    let p = Project::new();
    let muted = p.stems("{dialogue: {mute: true}, ducking: {gain: 0.5}}", "", true);
    assert_eq!(sounding(&muted.stems.dialogue), None);
    // Muted speech ducks nothing.
    let music = muted.stems.music.as_ref().unwrap();
    assert_eq!(music.samples[6000], music.samples[0]);
    assert_stems_make_the_mix(&muted.mix.audio, &muted.stems);

    let solo = p.stems("{effects: {solo: true}}", "", true);
    assert_eq!(sounding(&solo.stems.dialogue), None);
    assert_eq!(sounding(solo.stems.music.as_ref().unwrap()), None);
    assert_eq!(sounding(&solo.stems.effects), Some((12001, 12101)));
    assert_stems_make_the_mix(&solo.mix.audio, &solo.stems);
}

#[test]
fn sequence_stems_follow_crossfade_placement_and_round_trip_as_wav() {
    let p = Project::new();
    // Mono scene without music, then a stereo scene with it.
    let first = p.stems("{}", "", false);
    let second = p.stems("{}", ", pan: 1", true);
    let script = motion_script::parse(
        "characters: {}\nscenes:\n  - {id: a, duration: 1.0, events: [], composition: {transition: {type: crossfade, duration: 0.25}}}\n  - {id: b, duration: 1.0, events: []}\n",
    )
    .unwrap();
    let timeline = motion_scene::SequenceTimeline::compile(&script).unwrap();
    let mut second = second;
    second.mix.manifest.scene_id = "b".into();
    let scenes = [first, second];
    let cancel = CancellationToken::default();
    let stems = mix_sequence_stems(&timeline, &scenes, &cancel).unwrap();
    let rendered: Vec<_> = scenes.iter().map(|s| s.mix.clone()).collect();
    let mix = motion_voice::sequence::mix_sequence(&timeline, &rendered, &cancel).unwrap();
    assert_eq!((mix.channels, mix.frames()), (2, 42000));
    assert_stems_make_the_mix(&mix, &stems);
    // The second scene starts at sample 18000.
    assert_eq!(
        sounding(stems.music.as_ref().unwrap()),
        Some((18001, 42000))
    );

    let directory = p.0.join("stems");
    let written = stems.write_wavs(&directory).unwrap();
    assert_eq!(written.len(), 3);
    for path in &written {
        let audio = read_wav(path).unwrap();
        assert_eq!((audio.channels, audio.frames()), (2, 42000));
    }
    let before = std::fs::read(&written[0]).unwrap();
    assert!(stems.write_wavs(&directory).is_err());
    assert_eq!(std::fs::read(&written[0]).unwrap(), before);
}
