//! macOS audio preview. The reported clock is Rodio's consumed source position,
//! sampled about every 10 ms, not a measurement of hardware output latency.
//! Mouth evaluation must use this clock rather than elapsed wall time.
use motion_audio::AudioBuffer;
use std::sync::Arc;

#[derive(Clone, Debug, Default)]
pub struct PlaybackState {
    pub loaded: bool,
    /// Clip-local sample frame, including the most recent seek offset.
    pub position_frame: u64,
    pub playing: bool,
    pub finished: bool,
    pub error: Option<String>,
}

#[cfg(all(test, target_os = "macos"))]
pub(crate) use macos::heard;
#[cfg(target_os = "macos")]
pub use macos::Playback;

#[cfg(not(target_os = "macos"))]
pub struct Playback;
#[cfg(not(target_os = "macos"))]
impl Playback {
    pub fn new() -> Result<Self, String> {
        Err("Äänilaitteen esikuuntelu vaatii macOS:n. Käytä tässä aaltomuodon selausta tai aja sovellusta Macilla, jossa on äänilaite.".into())
    }
    pub fn play(&self, _: Arc<AudioBuffer>, _: u64) -> Result<(), String> {
        Self::new().map(|_| ())
    }
    pub fn pause(&self) -> Result<(), String> {
        Self::new().map(|_| ())
    }
    pub fn resume(&self) -> Result<(), String> {
        Self::new().map(|_| ())
    }
    pub fn seek(&self, _: u64) -> Result<(), String> {
        Self::new().map(|_| ())
    }
    pub fn stop(&self) -> Result<(), String> {
        Self::new().map(|_| ())
    }
    pub fn snapshot(&self) -> PlaybackState {
        PlaybackState::default()
    }
}

#[cfg(any(target_os = "macos", test))]
fn source_frame(position: std::time::Duration, rate: u32, base: u64, end: u64) -> u64 {
    let frames = position.as_nanos().saturating_mul(rate as u128) / 1_000_000_000;
    base.saturating_add(frames.min(u64::MAX as u128) as u64)
        .min(end)
}

#[cfg(target_os = "macos")]
mod macos {
    use super::*;
    use rodio::{
        cpal::BufferSize, mixer::Mixer, ChannelCount, DeviceSinkBuilder, DeviceSinkError,
        MixerDeviceSink, Player, SampleRate, Source,
    };
    use std::{
        sync::{
            mpsc::{self, SyncSender, TrySendError},
            Mutex,
        },
        time::Duration,
    };

    enum Command {
        Play(Arc<AudioBuffer>, u64),
        Pause,
        Resume,
        Seek(u64),
        Stop,
    }
    pub struct Playback {
        tx: SyncSender<Command>,
        state: Arc<Mutex<PlaybackState>>,
    }
    impl Playback {
        /// Starts one worker; the device is opened on Play. Failures appear in snapshot().
        pub fn new() -> Result<Self, String> {
            let (tx, rx) = mpsc::sync_channel(8);
            let state = Arc::new(Mutex::new(PlaybackState::default()));
            let updates = state.clone();
            std::thread::Builder::new().name("audio-preview".into()).spawn(move || {
                // Created lazily on Play; retained until worker shutdown. Retrying
                // Play after a failed open retries the current default device.
                let mut output: Option<MixerDeviceSink> = None;
                let mut active: Option<Active> = None;
                let mut error: Option<String> = None;
                loop {
                    match rx.recv_timeout(Duration::from_millis(10)) {
                        Ok(command) => {
                            if output.is_none() && matches!(&command, Command::Play(..)) {
                                match open_output() {
                                    Ok(stream) => output = Some(stream),
                                    Err(e) => {
                                        error = Some(format!("Oletusäänilaitteen avaaminen: {e}. Tarkista macOS:n Ääni-asetukset, kytke äänilaite uudelleen ja yritä toistoa uudelleen."));
                                    }
                                }
                            }
                            if let Some(device) = &output {
                                match handle_command(command, device.mixer(), &mut active) {
                                    Ok(()) => error = None,
                                    Err(e) => {
                                        if let Some(track) = active.take() { track.player.stop(); }
                                        error = Some(e);
                                    }
                                }
                            }
                        }
                        Err(mpsc::RecvTimeoutError::Disconnected) => break,
                        Err(mpsc::RecvTimeoutError::Timeout) => {}
                    }
                    let mut snapshot = active.as_ref().map(Active::snapshot).unwrap_or_default();
                    snapshot.error = error.clone();
                    publish(&updates, snapshot);
                }
            }).map_err(|e| format!("Äänentoiston taustatyön käynnistys: {e}"))?;
            Ok(Self { tx, state })
        }
        fn send(&self, command: Command) -> Result<(), String> {
            self.tx.try_send(command).map_err(|e| match e {
                TrySendError::Full(_) => {
                    "Äänen ohjaus on varattu; yritä uudelleen, kun edellinen komento valmistuu."
                        .into()
                }
                TrySendError::Disconnected(_) => {
                    "Äänen taustatyö pysähtyi; tarkista äänilaite ja avaa sovellus uudelleen."
                        .into()
                }
            })
        }
        pub fn play(&self, audio: Arc<AudioBuffer>, start_frame: u64) -> Result<(), String> {
            self.send(Command::Play(audio, start_frame))
        }
        pub fn pause(&self) -> Result<(), String> {
            self.send(Command::Pause)
        }
        pub fn resume(&self) -> Result<(), String> {
            self.send(Command::Resume)
        }
        pub fn seek(&self, frame: u64) -> Result<(), String> {
            self.send(Command::Seek(frame))
        }
        pub fn stop(&self) -> Result<(), String> {
            self.send(Command::Stop)
        }
        pub fn snapshot(&self) -> PlaybackState {
            self.state.try_lock().map(|s| s.clone()).unwrap_or_default()
        }
    }
    fn publish(state: &Mutex<PlaybackState>, snapshot: PlaybackState) {
        if let Ok(mut state) = state.lock() {
            *state = snapshot;
        }
    }
    /// Opens the default device, falling back to other devices if it fails.
    fn open_output() -> Result<MixerDeviceSink, DeviceSinkError> {
        // Keep the device's own buffer size: rodio's ~50 ms default would make the
        // consumed-position clock advance in coarser steps, further ahead of the speaker.
        let mut output = DeviceSinkBuilder::from_default_device()
            .and_then(|builder| {
                builder
                    .with_buffer_size(BufferSize::Default)
                    .open_sink_or_fallback()
            })
            .or_else(|_| DeviceSinkBuilder::open_default_sink())?;
        output.log_on_drop(false);
        Ok(output)
    }
    struct Active {
        player: Player,
        audio: Arc<AudioBuffer>,
        base: u64,
    }
    impl Active {
        fn new(
            mixer: &Mixer,
            audio: Arc<AudioBuffer>,
            frame: u64,
            paused: bool,
        ) -> Result<Self, String> {
            audio
                .validate()
                .map_err(|e| crate::fi_errors::localize(&e.to_string()))?;
            let (Some(channels), Some(sample_rate)) = (
                ChannelCount::new(audio.channels),
                SampleRate::new(audio.sample_rate),
            ) else {
                return Err("Äänen näytteenottotaajuus tai kanavamäärä on nolla.".into());
            };
            let base = frame.min(audio.frames() as u64);
            let (player, output) = Player::new();
            player.pause();
            player.append(PcmSource {
                index: base as usize * audio.channels as usize,
                audio: audio.clone(),
                channels,
                sample_rate,
            });
            if !paused {
                player.play();
            }
            // Added only after append: the mixer reads the queue's format when it is
            // added, and an empty queue would report 48 kHz mono.
            mixer.add(output);
            Ok(Self {
                player,
                audio,
                base,
            })
        }
        fn snapshot(&self) -> PlaybackState {
            let finished = self.player.empty();
            PlaybackState {
                loaded: true,
                position_frame: if finished {
                    self.audio.frames() as u64
                } else {
                    source_frame(
                        self.player.get_pos(),
                        self.audio.sample_rate,
                        self.base,
                        self.audio.frames() as u64,
                    )
                },
                playing: !finished && !self.player.is_paused(),
                finished,
                error: None,
            }
        }
    }
    fn handle_command(
        command: Command,
        mixer: &Mixer,
        active: &mut Option<Active>,
    ) -> Result<(), String> {
        match command {
            Command::Play(audio, frame) => {
                if let Some(old) = active.take() {
                    old.player.stop();
                }
                *active = Some(Active::new(mixer, audio, frame, false)?);
            }
            Command::Pause => {
                if let Some(track) = active {
                    track.player.pause();
                }
            }
            Command::Resume => {
                if let Some(track) = active {
                    track.player.play();
                }
            }
            Command::Seek(frame) => {
                if let Some(old) = active.take() {
                    let paused = old.player.is_paused();
                    old.player.stop();
                    // Recreate an exact frame slice. Player::try_seek waits for the device
                    // callback; rebuilding avoids that wait if an output device stalls.
                    *active = Some(Active::new(mixer, old.audio, frame, paused)?);
                }
            }
            Command::Stop => {
                if let Some(old) = active.take() {
                    old.player.stop();
                }
            }
        }
        Ok(())
    }
    /// Shared immutable PCM, avoiding a full audio copy on each play/seek.
    struct PcmSource {
        audio: Arc<AudioBuffer>,
        index: usize,
        channels: ChannelCount,
        sample_rate: SampleRate,
    }
    impl Iterator for PcmSource {
        type Item = f32;
        fn next(&mut self) -> Option<f32> {
            let sample = self.audio.samples.get(self.index).copied()?;
            self.index += 1;
            // Clip as the exported WAV does, so an over-range mix sounds the same.
            Some(motion_audio::clip_sample(sample))
        }
    }
    impl Source for PcmSource {
        fn current_span_len(&self) -> Option<usize> {
            None
        }
        fn channels(&self) -> ChannelCount {
            self.channels
        }
        fn sample_rate(&self) -> SampleRate {
            self.sample_rate
        }
        fn total_duration(&self) -> Option<Duration> {
            Some(Duration::from_secs_f64(
                (self.audio.samples.len() - self.index) as f64
                    / self.audio.channels as f64
                    / self.audio.sample_rate as f64,
            ))
        }
    }

    /// What a device would receive when playing `audio` from `start`, pulled
    /// from rodio's mixer at the source's own rate and channel count.
    #[cfg(test)]
    pub(crate) fn heard(audio: Arc<AudioBuffer>, start: u64) -> Vec<f32> {
        let channels = ChannelCount::new(audio.channels).unwrap();
        let rate = SampleRate::new(audio.sample_rate).unwrap();
        let count = (audio.frames() - start as usize) * usize::from(audio.channels);
        let (mixer, mut output) = rodio::mixer::mixer(channels, rate);
        let _track = Active::new(&mixer, audio, start, false).unwrap();
        (0..count).map(|_| output.next().unwrap_or(0.0)).collect()
    }

    /// Device-free: samples are pulled from rodio's mixer instead of a sound card.
    #[cfg(test)]
    mod tests {
        use super::*;
        use rodio::{math::nz, mixer::mixer};

        const FRAMES: usize = 24_000;

        /// One second of 24 kHz mono where each sample identifies its own frame.
        fn ramp() -> Arc<AudioBuffer> {
            Arc::new(AudioBuffer {
                sample_rate: 24_000,
                channels: 1,
                samples: (0..FRAMES)
                    .map(|i| (i + 1) as f32 / (FRAMES * 2) as f32)
                    .collect(),
            })
        }
        fn pull(output: &mut impl Iterator<Item = f32>, count: usize) -> Vec<f32> {
            (0..count).map(|_| output.next().unwrap_or(0.0)).collect()
        }

        #[test]
        fn play_starts_at_requested_frame_and_reports_consumed_position() {
            let audio = ramp();
            let (mixer, mut output) = mixer(nz!(1), nz!(24000));
            let track = Active::new(&mixer, audio.clone(), 6000, false).unwrap();
            assert_eq!(track.snapshot().position_frame, 6000);
            assert_eq!(pull(&mut output, 2400), audio.samples[6000..8400]);
            let state = track.snapshot();
            assert!(state.playing && !state.finished);
            // The position is refreshed every 5 ms (120 frames).
            assert!((8280..=8400).contains(&state.position_frame), "{state:?}");
        }

        #[test]
        fn source_rate_is_kept_on_a_faster_stereo_device() {
            let (mixer, mut output) = mixer(nz!(2), nz!(48000));
            let track = Active::new(&mixer, ramp(), 0, false).unwrap();
            pull(&mut output, 9600); // 100 ms of device output
            let position = track.snapshot().position_frame;
            assert!((2280..=2402).contains(&position), "{position}");
        }

        #[test]
        fn pause_resume_and_seek_keep_the_sample_clock() {
            let audio = ramp();
            let (mixer, mut output) = mixer(nz!(1), nz!(24000));
            let mut active = None;
            handle_command(Command::Play(audio.clone(), 0), &mixer, &mut active).unwrap();
            pull(&mut output, 1200);
            handle_command(Command::Pause, &mixer, &mut active).unwrap();
            pull(&mut output, 240);
            let held = active.as_ref().unwrap().snapshot().position_frame;
            assert!(pull(&mut output, 2400).iter().all(|x| *x == 0.0));
            let state = active.as_ref().unwrap().snapshot();
            assert!(!state.playing);
            assert_eq!(state.position_frame, held);

            handle_command(Command::Seek(12_000), &mixer, &mut active).unwrap();
            assert!(pull(&mut output, 240).iter().all(|x| *x == 0.0));
            let state = active.as_ref().unwrap().snapshot();
            assert!(!state.playing);
            assert_eq!(state.position_frame, 12_000);

            handle_command(Command::Resume, &mixer, &mut active).unwrap();
            let resumed = pull(&mut output, 1200);
            let start = resumed.iter().position(|x| *x != 0.0).unwrap();
            assert!(start <= 120);
            assert_eq!(resumed[start..], audio.samples[12_000..13_200 - start]);
            assert!(active.as_ref().unwrap().snapshot().playing);

            handle_command(Command::Stop, &mixer, &mut active).unwrap();
            assert!(active.is_none());
        }

        #[test]
        fn end_of_audio_and_seek_past_end_finish_at_last_frame() {
            let (mixer, mut output) = mixer(nz!(1), nz!(24000));
            let track = Active::new(&mixer, ramp(), FRAMES as u64 - 100, false).unwrap();
            pull(&mut output, 1000);
            let state = track.snapshot();
            assert!(state.finished && !state.playing);
            assert_eq!(state.position_frame, FRAMES as u64);

            let track = Active::new(&mixer, ramp(), u64::MAX, false).unwrap();
            pull(&mut output, 1000);
            assert!(track.snapshot().finished);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    #[test]
    fn clock_uses_frames_offset_and_clamps_to_end() {
        assert_eq!(
            source_frame(Duration::from_millis(125), 24000, 100, 10000),
            3100
        );
        assert_eq!(
            source_frame(Duration::from_secs(99), 24000, 100, 10000),
            10000
        );
        assert_eq!(source_frame(Duration::ZERO, 24000, 75, 10000), 75);
        assert_eq!(source_frame(Duration::MAX, u32::MAX, u64::MAX, 100), 100);
    }
    #[cfg(not(target_os = "macos"))]
    #[test]
    fn unavailable_device_backend_is_actionable() {
        assert!(Playback::new().err().unwrap().contains("vaatii macOS:n"));
    }
}
