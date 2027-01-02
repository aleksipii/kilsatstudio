//! No test opens a real microphone or plays through a real device: the source
//! and the player are injected.
use super::*;
use crate::{export_worker, file_dialog, shell, welcome::tests::Harness};
use std::cell::Cell;

struct Fake {
    result: Result<Vec<f32>, CaptureError>,
    /// Reported after the samples, like a device unplugged mid-take.
    then: Option<CaptureError>,
}

impl CaptureSource for Fake {
    fn open(&self, sink: Arc<Sink>) -> Result<Box<dyn Any>, CaptureError> {
        let samples = self.result.clone()?;
        // Stereo at 48 kHz, as a Mac input often is.
        let stereo: Vec<f32> = samples.iter().flat_map(|&s| [s, s]).collect();
        sink.push(48_000, 2, &stereo);
        if let Some(error) = self.then.clone() {
            sink.fail(error);
        }
        Ok(Box::new(()))
    }
}

fn tone(seconds: f32, hz: f32, rate: u32) -> Vec<f32> {
    (0..(seconds * rate as f32) as u32)
        .map(|i| (i as f32 * hz * std::f32::consts::TAU / rate as f32).sin() * 0.5)
        .collect()
}

fn voice() -> Fake {
    Fake {
        result: Ok(tone(0.5, 440.0, 48_000)),
        then: None,
    }
}

const SCRIPT: &str = "project: {title: Otto, fps: 6, width: 960, height: 540}\ncharacters:\n  EMMA:\n    asset: characters/emma\n    voice: {provider: kokoro, preset: af_heart, language: en-us, speed: 1.0}\nscenes:\n  - id: s1\n    duration: 2\n    events:\n      - {type: speak, actor: EMMA, at: 0.25, text: Hello there}\n";
const HEADER: &str = "Äänitä repliikki mikrofonilla";
const RECORD: &str = "Äänitä repliikki 1: EMMA";

thread_local! {
    static LISTENED: Cell<usize> = const { Cell::new(0) };
}

fn heard(_: &mut Studio, audio: Arc<AudioBuffer>) {
    LISTENED.with(|frames| frames.set(audio.frames()));
}

fn no_picker(_: file_dialog::Purpose, _: &str) -> Option<PathBuf> {
    None
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "koeta-take-test-{name}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn view(projects: &Path, source: Fake) -> Harness {
    let mut harness = Harness::new();
    let studio = &mut harness.studio;
    studio.projects_dir = Some(projects.to_path_buf());
    studio.file_picker = Some(no_picker);
    studio.line_recording.source = Some(Arc::new(source));
    studio.line_recording.play = heard;
    studio.source = SCRIPT.into();
    studio.document_changed();
    studio.validate();
    studio.set_stage(shell::Stage::Export);
    studio.export_format = export_worker::Format::Png;
    harness.frames(3);
    harness.click(HEADER);
    harness.frames(20);
    harness
}

/// Frames until the recording thread has delivered what `done` waits for.
fn until(harness: &mut Harness, done: impl Fn(&LineRecording) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while !done(&harness.studio.line_recording) {
        assert!(Instant::now() < deadline, "{}", harness.studio.status);
        std::thread::sleep(Duration::from_millis(5));
        harness.studio.poll();
        harness.frames(1);
    }
    harness.frames(2);
}

fn recording(state: &LineRecording) -> bool {
    matches!(
        state.current,
        Some((_, Phase::Recording { since: Some(_), .. }))
    )
}

fn ready(state: &LineRecording) -> bool {
    matches!(state.current, Some((_, Phase::Ready { .. })))
}

fn take_path(harness: &Harness) -> PathBuf {
    match &harness.studio.line_recording.current {
        Some((_, Phase::Ready { take, .. })) => take.path.clone(),
        _ => panic!("no take: {}", harness.studio.status),
    }
}

fn record_one_take(harness: &mut Harness) {
    harness.click(RECORD);
    until(harness, recording);
    harness.click("Lopeta otto");
    until(harness, ready);
}

#[test]
fn a_take_is_listened_to_accepted_as_one_undo_step_and_replaced_the_same_way() {
    let dir = temp_dir("accept");
    let mut harness = view(&dir, voice());
    record_one_take(&mut harness);
    let first = take_path(&harness);
    let spec = hound::WavReader::open(&first).unwrap().spec();
    assert_eq!((spec.channels, spec.sample_rate), (1, 24_000));
    assert_eq!(harness.studio.source, SCRIPT, "nothing changed yet");

    harness.click("Kuuntele otto");
    assert_eq!(LISTENED.with(Cell::get), 12_000);

    harness.click("Hyväksy otto");
    harness.wait_for_export();
    assert!(
        harness.studio.source.contains("audio: resources/"),
        "{}",
        harness.studio.status
    );
    assert!(harness.studio.line_recording.current.is_none());
    assert!(!first.exists(), "the temporary take is removed");
    let accepted = harness.studio.source.clone();

    // A second accepted take keeps the first one behind one undo step.
    record_one_take(&mut harness);
    harness.click("Hyväksy otto");
    harness.wait_for_export();
    assert_ne!(harness.studio.source, accepted, "{}", harness.studio.status);
    harness.studio.undo_edit(false);
    assert_eq!(harness.studio.source, accepted);
    harness.studio.undo_edit(false);
    assert_eq!(harness.studio.source, SCRIPT);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_discarded_take_leaves_the_line_and_the_project_as_they_were() {
    let dir = temp_dir("discard");
    let mut harness = view(&dir, voice());
    record_one_take(&mut harness);
    let path = take_path(&harness);
    harness.click("Hylkää otto");
    assert!(harness.studio.line_recording.current.is_none());
    assert!(!path.exists());
    assert_eq!(harness.studio.source, SCRIPT);
    assert!(harness.studio.project_document.is_none());
    assert!(harness.find(RECORD).is_some());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_cancelled_recording_keeps_nothing() {
    let dir = temp_dir("cancel");
    let mut harness = view(&dir, voice());
    harness.click(RECORD);
    until(&mut harness, recording);
    harness.click("Peru otto");
    assert!(harness.studio.line_recording.current.is_none());
    assert_eq!(harness.studio.source, SCRIPT);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn leaving_the_export_view_stops_the_recording_and_keeps_the_take() {
    let dir = temp_dir("leave");
    let mut harness = view(&dir, voice());
    harness.click(RECORD);
    until(&mut harness, recording);
    harness.studio.set_stage(shell::Stage::Preview);
    until(&mut harness, ready);
    assert_eq!(harness.studio.source, SCRIPT);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_take_does_not_land_on_a_line_that_changed_meanwhile() {
    let dir = temp_dir("stale");
    let mut harness = view(&dir, voice());
    record_one_take(&mut harness);
    let changed = SCRIPT.replace("Hello there", "Goodbye now");
    harness.studio.source = changed.clone();
    harness.studio.document_changed();
    harness.studio.validate();
    harness.frames(2);
    harness.click("Hyväksy otto");
    assert_eq!(harness.studio.source, changed);
    assert!(harness.visible_text().contains("Repliikki on muuttunut"));
    assert!(harness.studio.line_audio_pending.is_none());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn missing_permission_device_silence_and_interruption_are_explained_in_finnish() {
    let cases = [
        (
            Err(CaptureError::PermissionDenied),
            None,
            "Mikrofonin käyttö on estetty",
        ),
        (Err(CaptureError::NoDevice), None, "Mikrofonia ei löytynyt"),
        (Ok(vec![0.0; 4800]), None, "Mikrofonista ei tullut ääntä"),
        (
            Ok(tone(0.1, 440.0, 48_000)),
            Some(CaptureError::Interrupted),
            "Äänitys keskeytyi",
        ),
    ];
    for (result, then, expected) in cases {
        let dir = temp_dir("errors");
        let interrupted = then.is_some();
        let silent = matches!(&result, Ok(samples) if samples.iter().all(|s| *s == 0.0));
        let mut harness = view(&dir, Fake { result, then });
        harness.click(RECORD);
        if silent && !interrupted {
            until(&mut harness, recording);
            harness.click("Lopeta otto");
        }
        until(&mut harness, |state| state.error.is_some());
        assert!(
            harness.visible_text().contains(expected),
            "{}",
            harness.studio.status
        );
        assert!(harness.studio.line_recording.current.is_none());
        assert_eq!(harness.studio.source, SCRIPT);
        std::fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn without_a_microphone_source_nothing_is_offered() {
    let mut harness = Harness::new();
    harness.studio.source = SCRIPT.into();
    harness.studio.document_changed();
    harness.studio.validate();
    harness.studio.set_stage(shell::Stage::Export);
    harness.frames(3);
    assert!(harness.find(HEADER).is_none());
}

#[test]
fn a_take_stops_at_the_length_limit_and_resampling_keeps_length_and_pitch() {
    let sink = Sink::default();
    let block = vec![0.25; 8_000];
    for _ in 0..70 {
        sink.push(8_000, 1, &block);
    }
    assert!(sink.done());
    assert_eq!(sink.take().unwrap().1.len(), 8_000 * MAX_SECONDS as usize);

    for rate in [44_100, 48_000, 96_000, 16_000] {
        let out = resample(&tone(1.0, 1_000.0, rate), rate);
        assert_eq!(out.len(), 24_000, "{rate}");
        let want = tone(1.0, 1_000.0, 24_000);
        let worst = out[100..23_900]
            .iter()
            .zip(&want[100..23_900])
            .map(|(a, b)| (a - b).abs())
            .fold(0.0_f32, f32::max);
        assert!(worst < 0.01, "{rate}: {worst}");
    }
    // Above the output's Nyquist frequency nothing folds back.
    let folded = resample(&tone(1.0, 18_000.0, 48_000), 48_000);
    assert!(folded[100..23_900].iter().all(|s| s.abs() < 0.02));
}
