//! K33: the mixer sounds the same in preview and export. Preview samples are
//! pulled from the player that feeds the sound card (at 24 kHz, so no device
//! resampling); export samples are read back from the WAV each export writes.
use super::{
    export_worker::{self, Format, Sound},
    playback, sequence_worker, Studio,
};
use motion_audio::{read_wav, write_wav, AudioBuffer};
use motion_script::CaptionMode;
use motion_tts::{CancellationToken, SpeechError, SpeechProvider, SpeechRequest, SpeechResult};
use motion_voice::scene_audio::{prepare_scene, PreparedScene};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};

struct NoSynthesis;
impl SpeechProvider for NoSynthesis {
    fn synthesize(&self, _: SpeechRequest) -> Result<SpeechResult, SpeechError> {
        Err(SpeechError("dialogue uses imported audio".into()))
    }
}

/// PCM16 is written with a scale of 32767 and read with 32768.
const PCM16_ERROR: f32 = 1.5 / 32768.0;
/// Levels of the constant sources, so every expected mix value is arithmetic.
const LINE: f32 = 0.5;
const BED: f32 = 0.25;
const HIT: f32 = 0.125;

struct Folder(PathBuf);
impl Folder {
    fn new(tag: &str) -> Self {
        let root = std::env::temp_dir().join(format!("kilsat-k33-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        for (name, value, frames) in [
            ("line.wav", LINE, 6000),
            ("bed.wav", BED, 24000),
            ("hit.wav", HIT, 1200),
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
}
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// One second: a music bed, speech over `[6000, 12000)`, a hit over
/// `[18000, 19200)`.
fn scene(id: &str, mix: &str, transition: &str) -> String {
    format!(
        "  - id: {id}
    duration: 1.0
    composition:
      audio_mix: {mix}
{transition}      audio_cues: [{{id: bed, asset: bed.wav, at: 0.0, track: music}}, {{id: hit, asset: hit.wav, at: 0.75}}]
    events: [{{type: speak, at: 0.25, actor: EMMA, text: Hi, audio: line.wav}}]
"
    )
}

fn script(scenes: &[String]) -> motion_script::Script {
    motion_script::parse(&format!(
        "project: {{fps: 10, width: 320, height: 180}}
characters: {{EMMA: {{asset: characters/emma}}}}
scenes:
{}",
        scenes.concat()
    ))
    .unwrap()
}

fn until<T>(mut poll: impl FnMut() -> Option<T>) -> T {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        if let Some(value) = poll() {
            return value;
        }
        assert!(Instant::now() < deadline, "worker did not finish");
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// Runs the Export view's worker and reads the WAV it wrote.
fn export_scene(
    script: &motion_script::Script,
    scene: &PreparedScene,
    destination: &Path,
) -> AudioBuffer {
    let worker = export_worker::Worker::new();
    worker
        .submit(export_worker::Request {
            art: Default::default(),
            format: Format::Svg,
            ffmpeg: PathBuf::new(),
            script: script.clone(),
            scene_index: 0,
            sound: Sound::Prepared {
                audio: Arc::new(scene.rendered.audio.clone()),
                manifest: Arc::new(scene.rendered.manifest.clone()),
            },
            destination: destination.into(),
            captions: CaptionMode::Follow,
            cancel: CancellationToken::new(),
        })
        .unwrap();
    until(|| match worker.poll() {
        Some(export_worker::Update::Finished(result)) => Some(result),
        _ => None,
    })
    .unwrap();
    read_wav(destination.join("scene.wav")).unwrap()
}

/// Sample for sample, from the start and after a seek into the middle.
fn assert_preview_is_export(label: &str, preview: &AudioBuffer, export: &AudioBuffer) {
    assert_eq!(
        (preview.sample_rate, preview.channels, preview.frames()),
        (export.sample_rate, export.channels, export.frames()),
        "{label}"
    );
    let audio = Arc::new(preview.clone());
    for start in [0, 7001] {
        let heard = playback::heard(Arc::clone(&audio), start);
        let written = &export.samples[start as usize * usize::from(export.channels)..];
        assert_eq!(heard.len(), written.len(), "{label}");
        for (index, (heard, written)) in heard.iter().zip(written).enumerate() {
            assert!(
                (heard - written).abs() <= PCM16_ERROR,
                "{label}, from {start}, sample {index}: preview {heard}, export {written}"
            );
        }
    }
}

/// Left and right of one exported frame; a mono mix is heard on both sides.
fn frame(audio: &AudioBuffer, at: usize) -> (f32, f32) {
    let channels = usize::from(audio.channels);
    let first = audio.samples[at * channels];
    (first, audio.samples[at * channels + channels - 1])
}

fn assert_level(label: &str, audio: &AudioBuffer, at: usize, expected: (f32, f32)) {
    let (left, right) = frame(audio, at);
    assert!(
        (left - expected.0).abs() < 1e-4 && (right - expected.1).abs() < 1e-4,
        "{label}, frame {at}: ({left}, {right}) is not {expected:?}"
    );
}

#[test]
fn every_mixer_setting_sounds_the_same_in_scene_preview_and_export() {
    let folder = Folder::new("scene");
    // Expected (left, right) under speech (frame 9000) and during the hit (18600).
    let cases = [
        ("default", "{}", (0.75, 0.75), (0.375, 0.375)),
        (
            "mute",
            "{dialogue: {mute: true}}",
            (0.25, 0.25),
            (0.375, 0.375),
        ),
        (
            "solo",
            "{effects: {solo: true}}",
            (0.0, 0.0),
            (0.125, 0.125),
        ),
        (
            "levels",
            "{dialogue: {gain: 0.5}, music: {gain: 2.0}, effects: {gain: 0.0}}",
            (0.75, 0.75),
            (0.5, 0.5),
        ),
        (
            "pan",
            "{dialogue: {pan: -1.0}, music: {pan: 0.5}}",
            (0.625, 0.25),
            (0.25, 0.375),
        ),
        (
            "ducking",
            "{ducking: {gain: 0.2, attack: 0.1, release: 0.1}}",
            (0.55, 0.55),
            (0.375, 0.375),
        ),
        // 4 x 0.5 + 0.25 is far over full scale: both sides must clip alike.
        (
            "clipping",
            "{dialogue: {gain: 4.0}}",
            (1.0, 1.0),
            (0.375, 0.375),
        ),
    ];
    for (label, mix, speech, hit) in cases {
        let script = script(&[scene("a", mix, "")]);
        let prepared = prepare_scene(
            &script,
            0,
            &folder.0,
            &NoSynthesis,
            &BTreeMap::new(),
            |_| {},
        )
        .unwrap();
        let export = export_scene(&script, &prepared, &folder.0.join(label));
        assert_preview_is_export(label, &prepared.rendered.audio, &export);
        assert_level(label, &export, 9000, speech);
        assert_level(label, &export, 18600, hit);
    }
}

#[test]
fn a_scene_transition_sounds_the_same_in_project_preview_and_export() {
    let folder = Folder::new("sequence");
    // A ducked, over-range first scene crossfades into a panned scene with its
    // music muted.
    let script = script(&[
        scene(
            "a",
            "{dialogue: {gain: 4.0}, ducking: {gain: 0.2}}",
            "      transition: {type: crossfade, duration: 0.5}\n",
        ),
        scene("b", "{effects: {pan: 1.0}, music: {mute: true}}", ""),
    ]);
    let worker = sequence_worker::Worker::new();
    let cache_directory = folder.0.join("cache");
    let never = PathBuf::from("/never-execute");
    worker
        .submit(sequence_worker::Task::Prepare(Box::new(
            sequence_worker::PrepareRequest {
                generation: 1,
                script,
                root: folder.0.clone(),
                config: motion_tts::KokoroConfig {
                    python: never.clone(),
                    runtime_script: never.clone(),
                    model_config: never.clone(),
                    model_weights: never.clone(),
                    voices_directory: never,
                    cache_directory,
                    model_version: "test".into(),
                    timeout: Duration::from_secs(1),
                },
                piper_config: None,
                alignments: String::new(),
                art: Default::default(),
                cancel: CancellationToken::new(),
                policy: Default::default(),
                viseme_edits: Default::default(),
            },
        )))
        .unwrap();
    let prepared = until(|| match worker.poll() {
        Some(sequence_worker::Update::Prepared { result, .. }) => Some(result),
        _ => None,
    })
    .unwrap();
    let destination = folder.0.join("export");
    worker
        .submit(sequence_worker::Task::Export {
            generation: 1,
            prepared: Arc::clone(&prepared),
            destination: destination.clone(),
            format: sequence_worker::ExportFormat::Svg,
            captions: CaptionMode::Follow,
            cancel: CancellationToken::new(),
        })
        .unwrap();
    until(|| match worker.poll() {
        Some(sequence_worker::Update::Exported { result, .. }) => Some(result),
        _ => None,
    })
    .unwrap();
    let export = read_wav(destination.join("audio.wav")).unwrap();
    assert_preview_is_export("sequence", &prepared.audio, &export);
    assert_eq!((export.channels, export.frames()), (2, 36000));
    // First scene alone: speech clips.
    assert_level("first", &export, 9000, (1.0, 1.0));
    // Halfway through the overlap, frame 18000 is half of the first scene (its
    // bed 70 % back from ducking plus the hit, 0.3) and half of the second
    // scene's speech at its frame 6000 (0.5).
    assert_level("overlap", &export, 18000, (0.4, 0.4));
    // Second scene alone: its music is muted and its hit is on the right.
    assert_level("muted", &export, 27000, (0.0, 0.0));
    assert_level("panned", &export, 30600, (0.0, 0.125));
}

#[test]
fn a_mixer_change_drops_the_prepared_sound_before_it_can_be_exported() {
    let mut studio = Studio::default();
    studio.load_sound_check();
    let prepare = |studio: &mut Studio| {
        studio.prepare_scene_audio();
        until(|| {
            studio.poll();
            (!studio.busy).then_some(())
        });
    };
    until(|| {
        studio.poll();
        (!studio.busy).then_some(())
    });
    prepare(&mut studio);
    assert!(studio.prepared_for_export(), "{}", studio.status);
    let before = Arc::clone(&studio.scene_preview.as_ref().unwrap().audio);
    assert!(before.samples.iter().any(|s| *s != 0.0));

    let scene = &studio.script.as_ref().unwrap().scenes[studio.scene_index];
    let mut draft = super::cue_rule_editor::CueDraft::new(scene, studio.scene_index);
    draft.mix.dialogue.mute = true;
    draft.mix.effects.mute = true;
    draft.mix.music.mute = true;
    studio.cue_draft = Some((studio.source.clone(), draft));
    studio.apply_cue_draft();
    assert!(studio.scene_preview.is_none(), "{}", studio.status);
    assert!(!studio.prepared_for_export());

    prepare(&mut studio);
    let after = &studio.scene_preview.as_ref().expect("prepared again").audio;
    assert!(after.samples.iter().all(|s| *s == 0.0));
}

/// The MP4 the user shares carries the same channels and levels. AAC is lossy,
/// so this compares the mean of steady stretches instead of single samples.
#[test]
#[ignore = "requires explicit REAL_FFMPEG absolute local encoder"]
fn mp4_export_keeps_the_previewed_levels_and_channels() {
    let ffmpeg = PathBuf::from(std::env::var("REAL_FFMPEG").expect("REAL_FFMPEG"));
    let folder = Folder::new("mp4");
    let script = script(&[scene(
        "a",
        "{dialogue: {pan: -1.0}, music: {pan: 0.5}, effects: {mute: true}}",
        "",
    )]);
    let prepared = prepare_scene(
        &script,
        0,
        &folder.0,
        &NoSynthesis,
        &BTreeMap::new(),
        |_| {},
    )
    .unwrap();
    let preview = &prepared.rendered.audio;
    let destination = folder.0.join("video");
    let worker = export_worker::Worker::new();
    worker
        .submit(export_worker::Request {
            art: Default::default(),
            format: Format::Mp4,
            ffmpeg: ffmpeg.clone(),
            script: script.clone(),
            scene_index: 0,
            sound: Sound::Prepared {
                audio: Arc::new(preview.clone()),
                manifest: Arc::new(prepared.rendered.manifest.clone()),
            },
            destination: destination.clone(),
            captions: CaptionMode::Follow,
            cancel: CancellationToken::new(),
        })
        .unwrap();
    until(|| match worker.poll() {
        Some(export_worker::Update::Finished(result)) => Some(result),
        _ => None,
    })
    .unwrap();
    let video = std::fs::read_dir(&destination)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| path.extension().is_some_and(|e| e == "mp4"))
        .expect("an mp4");
    let decoded = std::process::Command::new(ffmpeg)
        .args(["-v", "error", "-i"])
        .arg(video)
        .args(["-vn", "-ar", "24000", "-f", "f32le", "pipe:1"])
        .output()
        .unwrap();
    assert!(decoded.status.success());
    let decoded: Vec<f32> = decoded
        .stdout
        .as_chunks::<4>()
        .0
        .iter()
        .map(|bytes| f32::from_le_bytes(*bytes))
        .collect();
    assert_eq!(preview.channels, 2);
    assert!(decoded.len() >= preview.samples.len(), "{}", decoded.len());
    for window in [1000..5000, 7000..11000, 13000..17000, 18000..19200] {
        for channel in 0..2 {
            let mean = |samples: &[f32]| {
                window
                    .clone()
                    .map(|frame| samples[2 * frame + channel])
                    .sum::<f32>()
                    / window.len() as f32
            };
            let (heard, shared) = (mean(&preview.samples), mean(&decoded));
            assert!(
                (heard - shared).abs() < 0.02,
                "frames {window:?} channel {channel}: preview {heard}, mp4 {shared}"
            );
        }
    }
}
