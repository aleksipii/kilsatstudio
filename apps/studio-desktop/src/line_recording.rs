//! One microphone take for one spoken line: record, listen, then accept or
//! discard. A take stays a temporary WAV until it is accepted; accepting it
//! runs the same import as "Tuo WAV…", so the line's previous audio is kept in
//! the project and one undo step brings it back. Capturing and converting run
//! on their own thread; this module never touches the device on the UI thread.
use super::{a11y::Named, asset_worker, line_audio::PendingLine, settings, shell::Stage, Studio};
use eframe::egui;
use motion_audio::AudioBuffer;
use motion_script::Event;
use std::{
    any::Any,
    path::{Path, PathBuf},
    sync::{mpsc, Arc, Mutex},
    time::{Duration, Instant},
};

/// The longest take. Recording stops by itself here.
pub(crate) const MAX_SECONDS: u32 = 60;
const OUTPUT_RATE: u32 = 24_000;
/// A take quieter than this holds no signal: macOS delivers silence, not an
/// error, to an app that may not use the microphone.
const SILENCE_PEAK: f32 = 1.0e-4;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum CaptureError {
    #[cfg(any(target_os = "macos", test))]
    NoDevice,
    #[cfg(any(target_os = "macos", test))]
    PermissionDenied,
    #[cfg(any(target_os = "macos", test))]
    Interrupted,
    Device(String),
}

impl CaptureError {
    pub(crate) fn message(&self) -> String {
        match self {
            #[cfg(any(target_os = "macos", test))]
            Self::NoDevice => "Mikrofonia ei löytynyt. Kytke mikrofoni ja valitse se kohdassa Järjestelmäasetukset > Ääni > Sisääntulo.".into(),
            #[cfg(any(target_os = "macos", test))]
            Self::PermissionDenied => "Mikrofonin käyttö on estetty. Salli Koeta Studio kohdassa Järjestelmäasetukset > Tietosuoja ja suojaus > Mikrofoni ja yritä uudelleen.".into(),
            #[cfg(any(target_os = "macos", test))]
            Self::Interrupted => "Äänitys keskeytyi, koska mikrofoni irrotettiin tai vaihtui. Otto hylättiin; repliikki ei muuttunut.".into(),
            Self::Device(detail) => format!("Mikrofonin avaaminen tai äänitys epäonnistui: {detail}"),
        }
    }
}

const SILENT_MESSAGE: &str = "Mikrofonista ei tullut ääntä. Tarkista, että Koeta Studiolla on lupa kohdassa Järjestelmäasetukset > Tietosuoja ja suojaus > Mikrofoni ja että sisääntulon taso ei ole nollassa. Repliikki ei muuttunut.";

/// Where a capture source puts what it hears: mono, bounded to `MAX_SECONDS`.
#[derive(Default)]
pub(crate) struct Sink {
    state: Mutex<Heard>,
}

#[derive(Default)]
struct Heard {
    rate: u32,
    samples: Vec<f32>,
    full: bool,
    error: Option<CaptureError>,
}

impl Sink {
    /// Append interleaved frames; several channels are averaged into one.
    #[cfg(any(target_os = "macos", test))]
    pub(crate) fn push(&self, rate: u32, channels: u16, data: &[f32]) {
        let Ok(mut heard) = self.state.lock() else {
            return;
        };
        if rate == 0 || channels == 0 || heard.full {
            return;
        }
        if heard.rate == 0 {
            heard.rate = rate;
        } else if heard.rate != rate {
            heard.error = Some(CaptureError::Interrupted);
            return;
        }
        let limit = rate as usize * MAX_SECONDS as usize;
        for frame in data.chunks_exact(usize::from(channels)) {
            if heard.samples.len() == limit {
                heard.full = true;
                break;
            }
            let sum: f32 = frame.iter().sum();
            heard.samples.push(sum / f32::from(channels));
        }
    }

    #[cfg(any(target_os = "macos", test))]
    pub(crate) fn fail(&self, error: CaptureError) {
        if let Ok(mut heard) = self.state.lock() {
            heard.error.get_or_insert(error);
        }
    }

    fn done(&self) -> bool {
        self.state
            .lock()
            .map_or(true, |heard| heard.full || heard.error.is_some())
    }

    fn take(&self) -> Result<(u32, Vec<f32>), CaptureError> {
        let mut heard = self
            .state
            .lock()
            .map_err(|_| CaptureError::Device("äänityspuskuri rikkoutui".into()))?;
        match heard.error.take() {
            Some(error) => Err(error),
            None => Ok((heard.rate, std::mem::take(&mut heard.samples))),
        }
    }
}

/// An input device. `open` runs on the recording thread; capture runs until the
/// returned guard is dropped there. Tests inject their own source.
pub(crate) trait CaptureSource: Send + Sync {
    fn open(&self, sink: Arc<Sink>) -> Result<Box<dyn Any>, CaptureError>;
}

/// The Mac's default input. Other platforms offer no recording.
pub(crate) fn native() -> Option<Arc<dyn CaptureSource>> {
    #[cfg(target_os = "macos")]
    {
        Some(Arc::new(macos::DefaultInput))
    }
    #[cfg(not(target_os = "macos"))]
    {
        None
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use super::*;
    use objc2::{class, msg_send, runtime::AnyObject};
    use rodio::cpal::{
        self,
        traits::{DeviceTrait, HostTrait, StreamTrait},
        ErrorKind, SampleFormat,
    };

    #[link(name = "AVFoundation", kind = "framework")]
    extern "C" {
        static AVMediaTypeAudio: &'static AnyObject;
    }

    /// AVAuthorizationStatus restricted (1) or denied (2). Not yet asked (0)
    /// passes: opening the stream is what makes macOS ask.
    fn access_refused() -> bool {
        // SAFETY: a documented class method of AVCaptureDevice that takes an
        // AVMediaType constant and returns an NSInteger; both live in the
        // linked AVFoundation framework.
        let status: isize = unsafe {
            msg_send![class!(AVCaptureDevice), authorizationStatusForMediaType: AVMediaTypeAudio]
        };
        matches!(status, 1 | 2)
    }

    fn classify(error: cpal::Error) -> CaptureError {
        match error.kind() {
            ErrorKind::PermissionDenied => CaptureError::PermissionDenied,
            ErrorKind::DeviceNotAvailable => CaptureError::NoDevice,
            _ => CaptureError::Device(error.to_string()),
        }
    }

    pub(super) struct DefaultInput;

    impl CaptureSource for DefaultInput {
        fn open(&self, sink: Arc<Sink>) -> Result<Box<dyn Any>, CaptureError> {
            if access_refused() {
                return Err(CaptureError::PermissionDenied);
            }
            let device = cpal::default_host()
                .default_input_device()
                .ok_or(CaptureError::NoDevice)?;
            let supported = device.default_input_config().map_err(classify)?;
            let format = supported.sample_format();
            let config = supported.config();
            let (rate, channels) = (config.sample_rate, config.channels);
            let failures = sink.clone();
            let failed = move |error: cpal::Error| match error.kind() {
                ErrorKind::DeviceNotAvailable | ErrorKind::StreamInvalidated => {
                    failures.fail(CaptureError::Interrupted)
                }
                ErrorKind::PermissionDenied => failures.fail(CaptureError::PermissionDenied),
                // Overruns and priority warnings leave the stream running.
                _ => {}
            };
            let stream = match format {
                SampleFormat::F32 => device.build_input_stream(
                    config,
                    move |data: &[f32], _: &_| sink.push(rate, channels, data),
                    failed,
                    None,
                ),
                SampleFormat::I16 => device.build_input_stream(
                    config,
                    move |data: &[i16], _: &_| {
                        let data: Vec<f32> =
                            data.iter().map(|&s| f32::from(s) / 32_768.0).collect();
                        sink.push(rate, channels, &data);
                    },
                    failed,
                    None,
                ),
                SampleFormat::I32 => device.build_input_stream(
                    config,
                    move |data: &[i32], _: &_| {
                        let data: Vec<f32> =
                            data.iter().map(|&s| s as f32 / 2_147_483_648.0).collect();
                        sink.push(rate, channels, &data);
                    },
                    failed,
                    None,
                ),
                other => {
                    return Err(CaptureError::Device(format!(
                        "mikrofonin näytemuotoa {other} ei tueta"
                    )))
                }
            }
            .map_err(classify)?;
            stream.play().map_err(classify)?;
            Ok(Box::new(stream))
        }
    }
}

/// Band-limited conversion to the dialogue rate (windowed sinc).
fn resample(input: &[f32], from: u32) -> Vec<f32> {
    if from == OUTPUT_RATE || input.is_empty() {
        return input.to_vec();
    }
    let step = f64::from(from) / f64::from(OUTPUT_RATE);
    // Cut below the lower of the two Nyquist frequencies, relative to the input.
    let cutoff = (1.0 / step).min(1.0) * 0.95;
    let half = (16.0 / cutoff).ceil() as isize;
    let total = (input.len() as f64 / step).round() as usize;
    (0..total)
        .map(|i| {
            let at = i as f64 * step;
            let centre = at.floor() as isize;
            let (mut sum, mut weights) = (0.0_f64, 0.0_f64);
            for n in (centre - half + 1)..=(centre + half) {
                let x = at - n as f64;
                let arg = std::f64::consts::PI * x * cutoff;
                let sinc = if x == 0.0 { 1.0 } else { arg.sin() / arg };
                let window = 0.5 + 0.5 * (std::f64::consts::PI * x / half as f64).cos();
                let weight = sinc * window.max(0.0);
                // Past either end the edge sample repeats.
                let n = n.clamp(0, input.len() as isize - 1) as usize;
                sum += f64::from(input[n]) * weight;
                weights += weight;
            }
            (sum / weights) as f32
        })
        .collect()
}

/// A finished take: a temporary 24 kHz mono PCM16 WAV and the same sound in
/// memory for listening. The file goes away with the take.
pub(crate) struct Take {
    path: PathBuf,
    audio: Arc<AudioBuffer>,
}

impl Drop for Take {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

fn finish(sink: &Sink) -> Result<Take, String> {
    let (rate, samples) = sink.take().map_err(|e| e.message())?;
    let peak = samples.iter().fold(0.0_f32, |max, s| max.max(s.abs()));
    if !peak.is_finite() || peak < SILENCE_PEAK {
        return Err(SILENT_MESSAGE.into());
    }
    let samples: Vec<i16> = resample(&samples, rate)
        .into_iter()
        .map(|s| (s.clamp(-1.0, 1.0) * 32_767.0).round() as i16)
        .collect();
    if samples.is_empty() {
        return Err(SILENT_MESSAGE.into());
    }
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let path = std::env::temp_dir().join(format!(
        "koeta-otto-{}-{}.wav",
        std::process::id(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    let audio = Arc::new(AudioBuffer {
        sample_rate: OUTPUT_RATE,
        channels: 1,
        samples: samples.iter().map(|&s| f32::from(s) / 32_768.0).collect(),
    });
    let take = Take { path, audio };
    write_wav(&take.path, &samples)
        .map_err(|e| format!("Oton tallentaminen väliaikaistiedostoon epäonnistui: {e}"))?;
    Ok(take)
}

fn write_wav(path: &Path, samples: &[i16]) -> Result<(), hound::Error> {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: OUTPUT_RATE,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(path, spec)?;
    for &sample in samples {
        writer.write_sample(sample)?;
    }
    writer.finalize()
}

enum Update {
    Started,
    Done(Result<Take, String>),
}

/// The line a take belongs to, so it cannot land on another one.
#[derive(Clone)]
struct Target {
    project: String,
    scene_id: String,
    scene: usize,
    event: usize,
    actor: String,
    text: String,
}

enum Phase {
    Recording {
        stop: mpsc::Sender<()>,
        updates: mpsc::Receiver<Update>,
        since: Option<Instant>,
        stopping: bool,
    },
    Ready {
        take: Take,
        /// Set once the import has been started.
        asset_id: Option<String>,
    },
}

pub(crate) struct LineRecording {
    /// None: this build or test has no microphone, and nothing is offered.
    pub(crate) source: Option<Arc<dyn CaptureSource>>,
    pub(crate) play: fn(&mut Studio, Arc<AudioBuffer>),
    current: Option<(Target, Phase)>,
    error: Option<String>,
}

impl Default for LineRecording {
    fn default() -> Self {
        Self {
            source: None,
            play: Studio::play_take,
            current: None,
            error: None,
        }
    }
}

fn record(source: Arc<dyn CaptureSource>, stop: mpsc::Receiver<()>, updates: mpsc::Sender<Update>) {
    let sink = Arc::new(Sink::default());
    let guard = match source.open(sink.clone()) {
        Ok(guard) => guard,
        Err(error) => {
            let _ = updates.send(Update::Done(Err(error.message())));
            return;
        }
    };
    let _ = updates.send(Update::Started);
    let started = Instant::now();
    loop {
        match stop.recv_timeout(Duration::from_millis(20)) {
            Ok(()) => break,
            // Cancelled: drop the device and keep nothing.
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                // The clock bounds a device that stops delivering samples.
                if sink.done() || started.elapsed().as_secs() >= u64::from(MAX_SECONDS) {
                    break;
                }
            }
        }
    }
    drop(guard);
    let _ = updates.send(Update::Done(finish(&sink)));
}

impl Studio {
    fn line_target(&self, event: usize) -> Option<Target> {
        let scene = self.script.as_ref()?.scenes.get(self.scene_index)?;
        let Event::Speak { actor, text, .. } = scene.events.get(event)? else {
            return None;
        };
        Some(Target {
            project: self.script_path.clone(),
            scene_id: scene.id.clone(),
            scene: self.scene_index,
            event,
            actor: actor.clone(),
            text: text.clone(),
        })
    }

    fn still_there(&self, target: &Target) -> bool {
        self.script
            .as_ref()
            .and_then(|script| script.scenes.get(target.scene))
            .filter(|scene| scene.id == target.scene_id)
            .and_then(|scene| scene.events.get(target.event))
            .is_some_and(|event| {
                matches!(event, Event::Speak { actor, text, .. }
                    if *actor == target.actor && *text == target.text)
            })
    }

    fn start_recording(&mut self, event: usize) {
        let (Some(source), Some(target)) =
            (self.line_recording.source.clone(), self.line_target(event))
        else {
            return;
        };
        // The speakers must not end up in the take.
        self.stop_playback();
        self.line_recording.error = None;
        let (stop, stopped) = mpsc::channel();
        let (sender, updates) = mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name("line-recording".into())
            .spawn(move || record(source, stopped, sender));
        match spawned {
            Ok(_) => {
                self.line_recording.current = Some((
                    target,
                    Phase::Recording {
                        stop,
                        updates,
                        since: None,
                        stopping: false,
                    },
                ));
            }
            Err(error) => self.recording_failed(format!("Äänityksen käynnistys: {error}")),
        }
    }

    fn recording_failed(&mut self, message: String) {
        self.line_recording.current = None;
        self.line_recording.error = Some(message.clone());
        self.set_error(message);
    }

    pub(crate) fn poll_line_recording(&mut self) {
        let Some((target, phase)) = &mut self.line_recording.current else {
            return;
        };
        // Another project was opened: the take belongs to the previous one.
        // An unsaved project getting its first file name is the same project.
        if !target.project.is_empty() && target.project != self.script_path {
            self.line_recording.current = None;
            return;
        }
        let Phase::Recording {
            stop,
            updates,
            since,
            stopping,
        } = phase
        else {
            return;
        };
        // No microphone stays open out of sight; the take is kept.
        if self.stage != Stage::Export && !*stopping {
            *stopping = stop.send(()).is_ok();
        }
        loop {
            match updates.try_recv() {
                Ok(Update::Started) => *since = Some(Instant::now()),
                Ok(Update::Done(Ok(take))) => {
                    *phase = Phase::Ready {
                        take,
                        asset_id: None,
                    };
                    self.status =
                        "Otto on valmis. Kuuntele se ja hyväksy tai hylkää; repliikki ei ole vielä muuttunut."
                            .into();
                    return;
                }
                Ok(Update::Done(Err(message))) => return self.recording_failed(message),
                Err(mpsc::TryRecvError::Empty) => return,
                Err(mpsc::TryRecvError::Disconnected) => {
                    return self.recording_failed("Äänitys pysähtyi odottamatta.".into())
                }
            }
        }
    }

    fn play_take(&mut self, audio: Arc<AudioBuffer>) {
        self.stop_playback();
        let player = super::playback::Playback::new().and_then(|player| {
            player.play(audio, 0)?;
            Ok(player)
        });
        match player {
            Ok(player) => self.test_player = Some(player),
            Err(error) => self.recording_failed_to_play(error),
        }
    }

    fn recording_failed_to_play(&mut self, error: String) {
        // The take stays: it can still be accepted or discarded.
        self.line_recording.error = Some(error.clone());
        self.set_error(error);
    }

    /// Import the take and point the line at it, as one undo step.
    fn accept_take(&mut self) {
        let Some((target, Phase::Ready { take, .. })) = &self.line_recording.current else {
            return;
        };
        let (target, source) = (target.clone(), take.path.clone());
        if !self.still_there(&target) {
            self.line_recording.error = Some(
                "Repliikki on muuttunut äänityksen jälkeen. Hylkää otto ja äänitä uudelleen."
                    .into(),
            );
            return;
        }
        self.stop_playback();
        self.line_recording.error = None;
        let base = format!("repliikki-{}-{}", target.scene + 1, target.event + 1);
        let asset_id = self.free_asset_id(base);
        self.start_asset(asset_worker::Operation::ImportDialogue {
            source,
            id: asset_id.clone(),
        });
        if self.asset_pending.is_none() {
            // Not started (for example the project could not be saved): keep the take.
            return;
        }
        self.line_audio_pending = Some(PendingLine {
            scene: target.scene,
            event: target.event,
            asset_id: asset_id.clone(),
        });
        if let Some((_, Phase::Ready { asset_id: id, .. })) = &mut self.line_recording.current {
            *id = Some(asset_id);
        }
    }

    /// The imported take is now the line's audio.
    pub(crate) fn take_attached(&mut self, attached: &str) {
        if matches!(&self.line_recording.current,
            Some((_, Phase::Ready { asset_id: Some(id), .. })) if id == attached)
        {
            self.line_recording.current = None;
        }
    }

    fn discard_take(&mut self) {
        self.stop_playback();
        self.line_recording.current = None;
        self.line_recording.error = None;
        self.status = "Otto hylättiin. Repliikin aiempi ääni säilyi.".into();
    }

    pub(crate) fn line_recording_ui(&mut self, ui: &mut egui::Ui) {
        if self.line_recording.source.is_none() {
            return;
        }
        let Some(scene) = self
            .script
            .as_ref()
            .and_then(|script| script.scenes.get(self.scene_index))
        else {
            return;
        };
        let lines: Vec<(usize, String, String, bool)> = scene
            .events
            .iter()
            .enumerate()
            .filter_map(|(index, event)| match event {
                Event::Speak {
                    actor, text, audio, ..
                } => {
                    let mut short: String = text.chars().take(40).collect();
                    if short.len() < text.len() {
                        short.push('…');
                    }
                    Some((index, actor.clone(), short, audio.is_some()))
                }
                _ => None,
            })
            .collect();
        if lines.is_empty() {
            return;
        }
        egui::CollapsingHeader::new("Äänitä repliikki mikrofonilla")
            .id_salt("line_recording")
            .show(ui, |ui| self.recording_rows(ui, &lines));
    }

    fn recording_rows(&mut self, ui: &mut egui::Ui, lines: &[(usize, String, String, bool)]) {
        ui.weak(format!(
            "Otto pysyy erillisenä, kunnes hyväksyt sen. Enintään {MAX_SECONDS} sekuntia."
        ));
        if let Some(error) = &self.line_recording.error {
            ui.colored_label(settings::error_color(ui.visuals()), error);
        }
        let idle = self.editing_idle() && !self.setup_busy;
        let busy_with = self
            .line_recording
            .current
            .as_ref()
            .map(|(target, _)| (target.scene, target.event));
        let (mut record, mut stop, mut cancel, mut listen, mut accept) =
            (None, false, false, None, false);
        for (number, (event, actor, text, has_audio)) in lines.iter().enumerate() {
            let number = number + 1;
            let note = if *has_audio {
                " (äänite liitetty)"
            } else {
                ""
            };
            ui.label(format!("{actor}: {text}{note}"));
            match &self.line_recording.current {
                Some((target, phase))
                    if (target.scene, target.event) == (self.scene_index, *event) =>
                {
                    match phase {
                        Phase::Recording {
                            since, stopping, ..
                        } => {
                            ui.ctx().request_repaint_after(Duration::from_millis(100));
                            ui.label(match since {
                                _ if *stopping => "Käsitellään ottoa…".to_string(),
                                Some(since) => {
                                    format!("Äänitetään… {:.0} s", since.elapsed().as_secs_f32())
                                }
                                None => {
                                    "Avataan mikrofonia… Hyväksy macOS:n lupakysely, jos se näkyy."
                                        .into()
                                }
                            });
                            ui.horizontal_wrapped(|ui| {
                                stop |= ui
                                    .add_enabled(
                                        since.is_some() && !*stopping,
                                        egui::Button::new("Lopeta otto"),
                                    )
                                    .on_hover_text("Lopettaa äänityksen; repliikki ei vielä muutu")
                                    .clicked();
                                cancel |= ui
                                    .button("Peru otto")
                                    .on_hover_text("Keskeyttää äänityksen ja hylkää oton")
                                    .clicked();
                            });
                        }
                        Phase::Ready { take, .. } => {
                            ui.label(format!(
                                "Otto valmis ({:.1} s).",
                                take.audio.duration_seconds()
                            ));
                            ui.horizontal_wrapped(|ui| {
                                if ui
                                    .add_enabled(idle, egui::Button::new("Kuuntele otto"))
                                    .on_hover_text("Soittaa oton ennen päätöstä")
                                    .clicked()
                                {
                                    listen = Some(take.audio.clone());
                                }
                                accept |= ui
                                    .add_enabled(idle, egui::Button::new("Hyväksy otto"))
                                    .on_hover_text(
                                        "Liittää oton repliikkiin; Kumoa palauttaa aiemman äänen",
                                    )
                                    .clicked();
                                cancel |= ui
                                    .add_enabled(idle, egui::Button::new("Hylkää otto"))
                                    .on_hover_text("Poistaa oton; repliikin aiempi ääni säilyy")
                                    .clicked();
                            });
                        }
                    }
                }
                _ => {
                    if ui
                        .add_enabled(idle && busy_with.is_none(), egui::Button::new("Äänitä"))
                        .named(format!("Äänitä repliikki {number}: {actor}"))
                        .on_hover_text("Äänittää uuden oton Macin oletusmikrofonilla")
                        .clicked()
                    {
                        record = Some(*event);
                    }
                }
            }
        }
        // A take from another scene still needs a way out.
        if let Some((target, _)) = &self.line_recording.current {
            if target.scene != self.scene_index {
                ui.label(format!(
                    "Keskeneräinen otto on kohtauksessa {}.",
                    target.scene_id
                ));
                cancel |= ui
                    .button("Hylkää otto")
                    .on_hover_text("Poistaa toisen kohtauksen oton")
                    .clicked();
            }
        }
        if let Some(event) = record {
            self.start_recording(event);
        }
        if stop {
            if let Some((_, Phase::Recording { stop, stopping, .. })) =
                &mut self.line_recording.current
            {
                *stopping = stop.send(()).is_ok();
            }
        }
        if let Some(audio) = listen {
            (self.line_recording.play)(self, audio);
        }
        if accept {
            self.accept_take();
        }
        if cancel {
            self.discard_take();
        }
    }
}

#[cfg(test)]
#[path = "line_recording_tests.rs"]
mod tests;
