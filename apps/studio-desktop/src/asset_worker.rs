//! Bounded local file operations, never performed on the UI thread.
use motion_project::{AssetKind, ProjectDocument};
use std::{path::PathBuf, sync::mpsc};
pub enum Operation {
    Import {
        source: PathBuf,
        id: String,
        kind: AssetKind,
    },
    /// Audio for a spoken line: checked before anything is copied.
    ImportDialogue {
        source: PathBuf,
        id: String,
    },
    Relink {
        id: String,
        path: String,
    },
    Remove {
        id: String,
    },
}
pub struct Task {
    pub project_path: PathBuf,
    pub document: ProjectDocument,
    pub operation: Operation,
}
pub struct Worker {
    tx: mpsc::SyncSender<Task>,
    rx: mpsc::Receiver<Result<ProjectDocument, String>>,
}
impl Worker {
    pub fn new() -> Self {
        let (tx, tasks) = mpsc::sync_channel::<Task>(1);
        let (results, rx) = mpsc::sync_channel(1);
        std::thread::spawn(move || {
            while let Ok(mut task) = tasks.recv() {
                let result = match task.operation {
                    Operation::Import { source, id, kind } => motion_project::import_asset(
                        &task.project_path,
                        &mut task.document,
                        &source,
                        &id,
                        kind,
                    )
                    .map(|_| ()),
                    Operation::ImportDialogue { source, id } => check_dialogue_wav(&source)
                        .and_then(|()| {
                            motion_project::import_asset(
                                &task.project_path,
                                &mut task.document,
                                &source,
                                &id,
                                AssetKind::Audio,
                            )
                            .map(|_| ())
                        }),
                    Operation::Relink { id, path } => motion_project::relink_asset(
                        &task.project_path,
                        &mut task.document,
                        &id,
                        &path,
                    ),
                    Operation::Remove { id } => {
                        motion_project::remove_asset(&mut task.document, &id).map(|_| ())
                    }
                }
                .map(|()| task.document)
                .map_err(|e| e.to_string());
                if results.send(result).is_err() {
                    break;
                }
            }
        });
        Self { tx, rx }
    }
    pub fn start(&self, task: Task) -> Result<(), String> {
        self.tx.try_send(task).map_err(|e| e.to_string())
    }
    pub fn poll(&self) -> Option<Result<ProjectDocument, String>> {
        self.rx.try_recv().ok()
    }
}

/// The same format contract that speech preparation applies to imported lines.
fn check_dialogue_wav(path: &std::path::Path) -> Result<(), motion_project::Error> {
    let usable = hound::WavReader::open(path).is_ok_and(|reader| {
        let spec = reader.spec();
        spec.channels == 1
            && spec.sample_rate == 24_000
            && spec.bits_per_sample == 16
            && spec.sample_format == hound::SampleFormat::Int
            && reader.duration() > 0
    });
    if usable {
        Ok(())
    } else {
        Err(motion_project::Error::Validation(
            "äänitiedostoa ei voi käyttää; tarvitaan 24 kHz mono 16-bittinen (PCM16) WAV".into(),
        ))
    }
}
