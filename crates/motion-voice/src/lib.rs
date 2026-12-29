//! Bounded single-worker orchestration. UI submits and polls; synthesis stays off its thread.
use motion_script::{Event, Script};
use motion_tts::{
    CancellationToken, SpeechError, SpeechProvider, SpeechRequest, SpeechResult, VoiceSettings,
};
use std::sync::{mpsc, Arc};

#[derive(Clone, Debug)]
pub struct DialogueJob {
    pub id: u64,
    pub scene: String,
    pub actor: String,
    pub at: f64,
    pub request: SpeechRequest,
    /// Imported audio is the explicit offline fallback, never fabricated speech.
    pub imported_audio: Option<std::path::PathBuf>,
}
#[derive(Debug)]
pub enum VoiceUpdate {
    Started(u64),
    Finished {
        id: u64,
        result: Result<SpeechResult, SpeechError>,
    },
}
pub struct VoiceWorker {
    sender: mpsc::SyncSender<(DialogueJob, CancellationToken)>,
    updates: mpsc::Receiver<VoiceUpdate>,
}
impl VoiceWorker {
    pub fn new(provider: Arc<dyn SpeechProvider>, capacity: usize) -> Self {
        let (sender, receiver) =
            mpsc::sync_channel::<(DialogueJob, CancellationToken)>(capacity.clamp(1, 64));
        // Bound both queues; a paused UI cannot accumulate unbounded completions.
        let (progress, updates) = mpsc::sync_channel(capacity.clamp(1, 64) * 2);
        std::thread::spawn(move || {
            while let Ok((job, cancel)) = receiver.recv() {
                if progress.send(VoiceUpdate::Started(job.id)).is_err() {
                    break;
                }
                let result = cancel
                    .check()
                    .and_then(|_| match &job.imported_audio {
                        Some(path) => imported(path),
                        None => std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                            provider.synthesize_cancellable(job.request, &cancel)
                        }))
                        .unwrap_or_else(|_| {
                            Err(SpeechError("speech provider panicked; job failed".into()))
                        }),
                    })
                    .and_then(|result| {
                        cancel.check()?;
                        Ok(result)
                    });
                if progress
                    .send(VoiceUpdate::Finished { id: job.id, result })
                    .is_err()
                {
                    break;
                }
            }
        });
        Self { sender, updates }
    }
    // Return ownership of queued work so callers can retry without cloning its text.
    #[allow(clippy::result_large_err)]
    pub fn submit(&self, job: DialogueJob) -> Result<(), mpsc::TrySendError<DialogueJob>> {
        self.submit_cancellable(job, CancellationToken::default())
            .map_err(|error| match error {
                mpsc::TrySendError::Full((job, _)) => mpsc::TrySendError::Full(job),
                mpsc::TrySendError::Disconnected((job, _)) => mpsc::TrySendError::Disconnected(job),
            })
    }
    /// Queue a job with a caller-owned cooperative cancellation token.
    #[allow(clippy::result_large_err)]
    pub fn submit_cancellable(
        &self,
        job: DialogueJob,
        cancel: CancellationToken,
    ) -> Result<(), mpsc::TrySendError<(DialogueJob, CancellationToken)>> {
        self.sender.try_send((job, cancel))
    }
    pub fn poll(&self) -> Option<VoiceUpdate> {
        self.updates.try_recv().ok()
    }
}
fn imported(path: &std::path::Path) -> Result<SpeechResult, SpeechError> {
    // Same 24kHz mono PCM16 contract as synthesized assets.
    let mut reader = hound_reader(path)?;
    let count = reader.duration() as u64;
    for sample in reader.samples::<i16>() {
        sample.map_err(|e| SpeechError(e.to_string()))?;
    }
    Ok(SpeechResult {
        audio_path: path.into(),
        sample_rate: 24000,
        sample_count: count,
        cache_key: String::new(),
        phonemes: String::new(),
        cached: false,
    })
}
fn hound_reader(
    path: &std::path::Path,
) -> Result<hound::WavReader<std::io::BufReader<std::fs::File>>, SpeechError> {
    let r = hound::WavReader::open(path).map_err(|e| SpeechError(format!("import audio: {e}")))?;
    let s = r.spec();
    if s.channels != 1
        || s.sample_rate != 24000
        || s.bits_per_sample != 16
        || s.sample_format != hound::SampleFormat::Int
        || r.duration() == 0
    {
        return Err(SpeechError(
            "import requires nonempty 24kHz mono PCM16 WAV; convert before import".into(),
        ));
    }
    Ok(r)
}
/// What a voice reads for a written line: the project's respellings, and for
/// Finnish the numbers, units and abbreviations as words. Captions keep `text`.
pub fn spoken_text(
    pronunciations: &std::collections::BTreeMap<String, String>,
    text: &str,
    language: &str,
) -> String {
    let text = motion_script::respell(pronunciations, text);
    if language == "fi-fi" {
        motion_script::finnish_spoken_form(&text)
    } else {
        text
    }
}
/// Deterministic IDs follow scene/event order; imported paths resolve against project root.
pub fn dialogue_jobs(
    script: &Script,
    root: &std::path::Path,
) -> Result<Vec<DialogueJob>, SpeechError> {
    script.validate().map_err(|e| SpeechError(e.to_string()))?;
    let mut jobs = Vec::new();
    for scene in &script.scenes {
        for event in &scene.events {
            let Event::Speak {
                at,
                actor,
                text,
                emotion,
                audio,
                ..
            } = event
            else {
                continue;
            };
            let voice = script.characters[actor].voice.as_ref();
            let settings = voice
                .map(|v| VoiceSettings {
                    preset: v.preset.clone(),
                    language: v.language.clone(),
                    speed: v.speed,
                    style: emotion.clone(),
                })
                .unwrap_or_default();
            jobs.push(DialogueJob {
                id: jobs.len() as u64,
                scene: scene.id.clone(),
                actor: actor.clone(),
                at: *at,
                request: SpeechRequest {
                    // Imported audio keeps the text its saved timings are bound to.
                    text: match audio {
                        Some(_) => motion_script::respell(&script.pronunciations, text),
                        None => spoken_text(&script.pronunciations, text, &settings.language),
                    },
                    voice: settings,
                },
                imported_audio: audio.as_ref().map(|p| root.join(p)),
            });
        }
    }
    Ok(jobs)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compiles_character_voice_and_timeline() {
        let script = motion_script::parse(include_str!("../../../examples/dialogue.yaml")).unwrap();
        let jobs = dialogue_jobs(&script, std::path::Path::new(".")).unwrap();
        assert_eq!(jobs.len(), 2);
        assert_eq!(jobs[0].request.voice.preset, "af_heart");
        assert_eq!(jobs[1].at, 5.0);
        assert_eq!(jobs[0].request.voice.style.as_deref(), Some("happy"));
    }
    #[test]
    fn finnish_voice_reads_words_and_the_screenplay_keeps_the_written_form() {
        let script = motion_script::parse(
            "characters:\n  AINO: {asset: a, voice: {provider: piper, preset: piper_harri, language: fi-fi, speed: 1.0}}\n  EMMA: {asset: b, voice: {provider: kokoro, preset: af_heart, language: en-us, speed: 1.0}}\nscenes:\n  - id: scene\n    duration: 20.0\n    events:\n      - {type: speak, at: 0.0, actor: AINO, text: \"Se maksaa 25 €.\"}\n      - {type: speak, at: 5.0, actor: EMMA, text: \"It is 25 €.\"}\n      - {type: speak, at: 10.0, actor: AINO, text: \"25 €\", audio: a.wav}\n",
        )
        .unwrap();
        let jobs = dialogue_jobs(&script, std::path::Path::new(".")).unwrap();
        let texts: Vec<_> = jobs.iter().map(|job| job.request.text.as_str()).collect();
        assert_eq!(
            texts,
            ["Se maksaa kaksikymmentäviisi euroa.", "It is 25 €.", "25 €"]
        );
        let Event::Speak { text, .. } = &script.scenes[0].events[0] else {
            panic!("expected speech");
        };
        assert_eq!(text, "Se maksaa 25 €.");
    }
}

pub mod mix;
pub mod timeline;

pub mod cues;

pub mod export;

pub mod scene_audio;

/// Dialogue, effects and music as separate, sample-aligned buffers and WAVs.
pub mod stems;

/// Shared sequence-clock audio composition.
pub mod sequence;

/// Typed non-fatal preparation diagnostics (low-confidence pronunciations, poor fits).
pub mod diagnostics;

/// Strict model-free preparation: imported audio only, checked before any provider call.
pub mod model_free;

/// AudioTimeline v1 built from a prepared scene.
pub mod audio_timeline;

/// Hand-edited viseme bars applied to a prepared scene manifest.
pub mod viseme_edits;
