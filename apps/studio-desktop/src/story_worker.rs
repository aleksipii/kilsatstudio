//! Bounded off-thread story compilation and automatic dialogue directing.
//! Both are pure CPU work on user-sized input (a story up to 64 KiB builds the
//! pack library and artwork; a screenplay up to 256 KiB is parsed and directed),
//! so they never run on the desktop event loop. One job runs at a time; the
//! request queue holds one more. Results carry the generation they were asked
//! for so the UI can discard stale ones.
use crate::story_import::{Built, ProjectContent};
use motion_script::auto_direction::{self, DirectionResult};
use motion_script::story::StoryIssue;
use std::{
    sync::{mpsc, Arc, Mutex},
    thread,
};

/// What a finished story build is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoryPurpose {
    /// "Luonnos ilman puhetta": replace the project with the estimated draft.
    Draft,
    /// Validation before speech synthesis is started.
    SpeechCheck,
}

pub enum Job {
    Story {
        text: String,
        project: Box<ProjectContent>,
        purpose: StoryPurpose,
    },
    Direct {
        source: String,
        dialogue: String,
    },
}
pub struct Request {
    pub generation: u64,
    pub job: Job,
}
pub enum Output {
    Story {
        purpose: StoryPurpose,
        result: Result<Box<Built>, Vec<StoryIssue>>,
    },
    Direct(Result<DirectionResult, String>),
    /// The job panicked; nothing was changed.
    Crashed,
}
pub struct Update {
    pub generation: u64,
    pub output: Output,
}

pub struct Worker {
    sender: mpsc::SyncSender<Request>,
    updates: mpsc::Receiver<Update>,
    /// Number of submitted jobs whose update has not been sent yet.
    in_flight: Arc<Mutex<usize>>,
}
impl Worker {
    pub fn new() -> Self {
        let (sender, requests) = mpsc::sync_channel::<Request>(1);
        let (results, updates) = mpsc::sync_channel::<Update>(4);
        let in_flight = Arc::new(Mutex::new(0usize));
        let counter = Arc::clone(&in_flight);
        thread::spawn(move || {
            while let Ok(request) = requests.recv() {
                let generation = request.generation;
                let output =
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(request.job)))
                        .unwrap_or(Output::Crashed);
                if let Ok(mut count) = counter.lock() {
                    *count = count.saturating_sub(1);
                }
                let update = Update { generation, output };
                if results.send(update).is_err() {
                    break;
                }
            }
        });
        Self {
            sender,
            updates,
            in_flight,
        }
    }
    pub fn submit(&self, request: Request) -> Result<(), String> {
        let mut count = self
            .in_flight
            .lock()
            .map_err(|_| "Taustatyön tila ei ole saatavilla".to_string())?;
        match self.sender.try_send(request) {
            Ok(()) => {
                *count += 1;
                Ok(())
            }
            Err(error) => Err(format!("Taustatyön jono: {error}")),
        }
    }
    pub fn poll(&self) -> Option<Update> {
        self.updates.try_recv().ok()
    }
}

fn run(job: Job) -> Output {
    match job {
        Job::Story {
            text,
            project,
            purpose,
        } => Output::Story {
            purpose,
            result: crate::story_import::build_with(&text, None, &project).map(Box::new),
        },
        Job::Direct { source, dialogue } => {
            Output::Direct(auto_direction::direct(&source, &dialogue, None))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};
    const SOURCE: &str = include_str!("../../../examples/hello-emma.yaml");
    const STORY: &str = include_str!("../../../examples/story/kahvitauko.yaml");
    fn wait(worker: &Worker) -> Update {
        let deadline = Instant::now() + Duration::from_secs(60);
        loop {
            if let Some(update) = worker.poll() {
                return update;
            }
            assert!(Instant::now() < deadline, "worker did not answer");
            thread::sleep(Duration::from_millis(5));
        }
    }
    fn story(text: &str, purpose: StoryPurpose, generation: u64) -> Request {
        Request {
            generation,
            job: Job::Story {
                text: text.into(),
                project: Box::default(),
                purpose,
            },
        }
    }
    #[test]
    fn story_is_built_off_thread_and_keeps_generation_and_purpose() {
        let worker = Worker::new();
        worker
            .submit(story(STORY, StoryPurpose::SpeechCheck, 7))
            .unwrap();
        let update = wait(&worker);
        assert_eq!(update.generation, 7);
        match update.output {
            Output::Story {
                purpose: StoryPurpose::SpeechCheck,
                result: Ok(built),
            } => assert!(built.compilation.shot_count > 0),
            _ => panic!("expected a built story"),
        }
    }
    #[test]
    fn invalid_story_returns_issues_not_a_panic() {
        let worker = Worker::new();
        worker
            .submit(story("not a story", StoryPurpose::Draft, 1))
            .unwrap();
        match wait(&worker).output {
            Output::Story {
                purpose: StoryPurpose::Draft,
                result: Err(issues),
            } => assert!(!issues.is_empty()),
            _ => panic!("expected issues"),
        }
    }
    #[test]
    fn dialogue_is_directed_and_errors_are_returned() {
        let worker = Worker::new();
        let direct = |generation, dialogue: &str| Request {
            generation,
            job: Job::Direct {
                source: SOURCE.into(),
                dialogue: dialogue.into(),
            },
        };
        worker
            .submit(direct(2, "EMMA: Hei!\n\nALEX: Moi."))
            .unwrap();
        let update = wait(&worker);
        assert_eq!(update.generation, 2);
        match update.output {
            Output::Direct(Ok(result)) => assert!(result.shot_count > 0),
            _ => panic!("expected a direction result"),
        }
        worker.submit(direct(3, "NOBODY: Hei!")).unwrap();
        let update = wait(&worker);
        assert_eq!(update.generation, 3);
        assert!(matches!(update.output, Output::Direct(Err(_))));
    }
    #[test]
    fn full_queue_is_rejected_instead_of_growing() {
        let worker = Worker::new();
        let mut rejected = 0;
        let mut accepted = 0;
        for generation in 0..32 {
            match worker.submit(story(STORY, StoryPurpose::Draft, generation)) {
                Ok(()) => accepted += 1,
                Err(error) => {
                    assert!(error.starts_with("Taustatyön jono"));
                    rejected += 1;
                }
            }
        }
        assert!(rejected > 0, "queue must be bounded");
        assert!(accepted >= 1);
        for _ in 0..accepted {
            wait(&worker);
        }
        assert_eq!(*worker.in_flight.lock().unwrap(), 0);
        assert!(worker.poll().is_none());
    }
}
