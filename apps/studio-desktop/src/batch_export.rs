//! Vientijono (K28): several saved episode projects exported one after another
//! through the sequence export (`sequence_worker::execute`), on one thread.
//!
//! The chosen folder holds `vientijono.json`: per finished episode a hash of
//! its inputs and the size and hash of every output file. A rerun skips an
//! episode only when all of them still match. Each export is written to a
//! hidden work folder and renamed into place when complete; nothing the user
//! can see is ever overwritten or deleted.
use super::{art_resources, export_worker::Format, file_dialog, projects, sequence_worker, Studio};
use eframe::egui;
use motion_tts::{CancellationToken, KokoroConfig};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    io::Read,
    path::{Path, PathBuf},
    sync::{mpsc, Arc, Mutex},
    time::{Duration, UNIX_EPOCH},
};

const LEDGER: &str = "vientijono.json";
const LOCK: &str = ".vientijono.lock";
const WORK_PREFIX: &str = ".kesken-";
const MAX_EPISODES: usize = 64;
const MAX_LEDGER_BYTES: u64 = 16 * 1024 * 1024;

/// A snapshot of the export settings, taken when the button is pressed.
struct Job {
    projects: Vec<PathBuf>,
    folder: PathBuf,
    format: Format,
    ffmpeg: PathBuf,
    config: KokoroConfig,
    piper_config: Option<PathBuf>,
    cancel: CancellationToken,
}

#[derive(Default, Serialize, Deserialize)]
struct Ledger {
    version: u32,
    /// Keyed by the canonical path of the project file.
    episodes: BTreeMap<String, Entry>,
}

#[derive(Serialize, Deserialize)]
struct Entry {
    inputs: String,
    /// Output folder name inside the batch folder.
    folder: String,
    files: Vec<OutputFile>,
}

#[derive(Serialize, Deserialize, PartialEq)]
struct OutputFile {
    name: String,
    bytes: u64,
    sha256: String,
}

#[derive(Debug, Clone, PartialEq)]
enum Outcome {
    Exported(String),
    /// Finished earlier and unchanged since.
    Skipped(String),
    Failed(String),
    Cancelled,
}

#[derive(Debug, Clone, Default)]
struct Progress {
    episode: usize,
    total: usize,
    name: String,
    phase: &'static str,
    frames: Option<(u64, u64)>,
    done: Vec<(String, Outcome)>,
}

fn localize(error: impl std::fmt::Display) -> String {
    crate::fi_errors::localize(&error.to_string())
}

fn io(error: std::io::Error) -> String {
    file_dialog::io_error(&error)
}

fn check(cancel: &CancellationToken) -> Result<(), String> {
    cancel.check().map_err(localize)
}

fn hex(hash: Sha256) -> String {
    hash.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// Length and SHA-256 of a regular file, read in blocks.
fn hash_file(path: &Path, cancel: &CancellationToken) -> Result<(u64, String), String> {
    let mut file = fs::File::open(path).map_err(io)?;
    let mut hash = Sha256::new();
    let mut block = vec![0; 1 << 16];
    let mut bytes = 0u64;
    loop {
        check(cancel)?;
        let read = file.read(&mut block).map_err(io)?;
        if read == 0 {
            return Ok((bytes, hex(hash)));
        }
        hash.update(&block[..read]);
        bytes += read as u64;
    }
}

/// Size and modification time: identity of a large installed runtime file.
fn stamp(path: &Path) -> String {
    let Ok(meta) = fs::metadata(path) else {
        return "missing".into();
    };
    let time = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_nanos());
    format!("{}:{time}", meta.len())
}

struct Episode {
    path: PathBuf,
    root: PathBuf,
    name: String,
    document: motion_project::ProjectDocument,
    script: motion_script::Script,
    /// Hash of everything that decides what the export contains.
    inputs: String,
}

fn load_episode(project: &Path, job: &Job) -> Result<Episode, String> {
    let path = fs::canonicalize(project).map_err(io)?;
    let root = path
        .parent()
        .ok_or("Projektin kansiota ei löydy")?
        .to_path_buf();
    // The bytes hashed are the bytes decoded.
    let mut bytes = Vec::new();
    fs::File::open(&path)
        .map_err(io)?
        .take(16 * 1024 * 1024)
        .read_to_end(&mut bytes)
        .map_err(io)?;
    let document = motion_project::decode(&bytes).map_err(localize)?;
    let script = motion_script::parse(&document.source).map_err(localize)?;
    let dialogue = motion_voice::dialogue_jobs(&script, &root).map_err(localize)?;

    let mut hash = Sha256::new();
    let mut add = |part: &[u8]| {
        hash.update((part.len() as u64).to_le_bytes());
        hash.update(part);
    };
    add(env!("CARGO_PKG_VERSION").as_bytes());
    add(job.format.label().as_bytes());
    if matches!(job.format, Format::Mp4 | Format::StreamingMp4) {
        add(job.ffmpeg.to_string_lossy().as_bytes());
        add(stamp(&job.ffmpeg).as_bytes());
    }
    add(&bytes);

    let cues = script
        .scenes
        .iter()
        .flat_map(|s| &s.composition.audio_cues)
        .map(|cue| root.join(&cue.asset));
    let files: std::collections::BTreeSet<PathBuf> = document
        .assets
        .iter()
        .map(|asset| root.join(&asset.path))
        .chain(cues)
        .chain(dialogue.iter().filter_map(|d| d.imported_audio.clone()))
        .collect();
    for file in files {
        add(file.to_string_lossy().as_bytes());
        match hash_file(&file, &job.cancel) {
            Ok((_, digest)) => add(digest.as_bytes()),
            // The export reports a missing file if it needs it.
            Err(_) => add(b"missing"),
        }
        check(&job.cancel)?;
    }

    if dialogue.iter().any(|d| d.imported_audio.is_none()) {
        let c = &job.config;
        add(c.model_version.as_bytes());
        for file in [
            &c.python,
            &c.runtime_script,
            &c.model_config,
            &c.model_weights,
            &c.voices_directory,
        ] {
            add(file.to_string_lossy().as_bytes());
            add(stamp(file).as_bytes());
        }
        if let Some(profile) = &job.piper_config {
            add(profile.to_string_lossy().as_bytes());
            add(fs::read(profile).unwrap_or_default().as_slice());
        }
    }

    let name = projects::safe_name(
        &path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default(),
    );
    Ok(Episode {
        path,
        root,
        name,
        document,
        script,
        inputs: hex(hash),
    })
}

/// Prepare and export the whole project through the sequence worker's code.
fn export_episode(
    episode: &Episode,
    destination: &Path,
    job: &Job,
    status: &Mutex<Progress>,
) -> Result<(), String> {
    let set = |phase, frames| {
        if let Ok(mut status) = status.lock() {
            status.phase = phase;
            status.frames = frames;
        }
    };
    set("valmistellaan ääntä", None);
    let request = sequence_worker::PrepareRequest {
        generation: 0,
        script: episode.script.clone(),
        root: episode.root.clone(),
        config: job.config.clone(),
        piper_config: job.piper_config.clone(),
        alignments: episode.document.timing.scene.clone(),
        art: motion_export::ArtContext {
            document: episode.document.art.clone(),
            images: art_resources::decode(&episode.root, &episode.document.assets)?,
            screen_videos: Default::default(),
        },
        cancel: job.cancel.clone(),
        policy: episode.document.model_policy,
        viseme_edits: episode.document.viseme_edits.clone(),
    };
    let sequence_worker::Update::Prepared { result, .. } =
        sequence_worker::execute(sequence_worker::Task::Prepare(Box::new(request)), &|_| {})
    else {
        return Err("Projektin valmistelu ei palauttanut tulosta".into());
    };
    let format = match job.format {
        Format::Svg => sequence_worker::ExportFormat::Svg,
        Format::Png => sequence_worker::ExportFormat::Png,
        Format::Mp4 => sequence_worker::ExportFormat::Mp4 {
            ffmpeg: job.ffmpeg.clone(),
        },
        Format::StreamingMp4 => sequence_worker::ExportFormat::StreamingMp4 {
            ffmpeg: job.ffmpeg.clone(),
        },
    };
    set("viedään", None);
    let task = sequence_worker::Task::Export {
        generation: 0,
        prepared: result?,
        destination: destination.to_path_buf(),
        format,
        captions: episode.document.caption_mode,
        cancel: job.cancel.clone(),
    };
    let update = sequence_worker::execute(task, &|update| {
        if let sequence_worker::Update::ExportProgress { progress, .. } = update {
            set(
                "viedään",
                Some((progress.completed_frames, progress.total_frames)),
            );
        }
    });
    match update {
        sequence_worker::Update::Exported { result, .. } => result.map(drop),
        _ => Err("Projektin vienti ei palauttanut tulosta".into()),
    }
}

fn load_ledger(folder: &Path) -> Result<Ledger, String> {
    let unreadable = |reason: String| {
        format!("Vientijonon kirjanpitoa ({LEDGER}) ei voi lukea: {reason}. Valitse toinen kansio tai siirrä tiedosto pois.")
    };
    let file = match fs::File::open(folder.join(LEDGER)) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Ledger {
                version: 1,
                ..Default::default()
            })
        }
        Err(e) => return Err(unreadable(io(e))),
    };
    let mut bytes = Vec::new();
    file.take(MAX_LEDGER_BYTES)
        .read_to_end(&mut bytes)
        .map_err(|e| unreadable(io(e)))?;
    let ledger: Ledger =
        serde_json::from_slice(&bytes).map_err(|_| unreadable("sisältö ei kelpaa".into()))?;
    if ledger.version != 1 {
        return Err(unreadable("tuntematon versio".into()));
    }
    Ok(ledger)
}

/// A single file or folder name: the ledger never points outside its folder.
fn plain(name: &str) -> bool {
    Path::new(name).file_name().is_some_and(|n| n == name)
}

/// Whether every recorded output still exists with the same content.
fn complete(folder: &Path, entry: &Entry, cancel: &CancellationToken) -> bool {
    plain(&entry.folder)
        && !entry.files.is_empty()
        && entry.files.iter().all(|file| {
            let path = folder.join(&entry.folder).join(&file.name);
            plain(&file.name)
                && fs::metadata(&path).is_ok_and(|m| m.is_file() && m.len() == file.bytes)
                && hash_file(&path, cancel).is_ok_and(|(_, digest)| digest == file.sha256)
        })
}

fn outputs(directory: &Path, cancel: &CancellationToken) -> Result<Vec<OutputFile>, String> {
    let mut files = Vec::new();
    for entry in fs::read_dir(directory).map_err(io)? {
        let entry = entry.map_err(io)?;
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| "Viennin tiedostonimi ei kelpaa")?;
        let (bytes, sha256) = hash_file(&entry.path(), cancel)?;
        files.push(OutputFile {
            name,
            bytes,
            sha256,
        });
    }
    files.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(files)
}

/// Writes one episode into the given new folder.
type Export<'a> = dyn Fn(&Episode, &Path, &Job, &Mutex<Progress>) -> Result<(), String> + 'a;

/// Exports one episode, or skips it when it is already finished.
fn episode(
    project: &Path,
    index: usize,
    job: &Job,
    ledger: &mut Ledger,
    status: &Mutex<Progress>,
    export: &Export<'_>,
) -> Result<Outcome, String> {
    let loaded = load_episode(project, job)?;
    let key = loaded.path.to_string_lossy().into_owned();
    if let Some(entry) = ledger.episodes.get(&key) {
        if entry.inputs == loaded.inputs && complete(&job.folder, entry, &job.cancel) {
            return Ok(Outcome::Skipped(entry.folder.clone()));
        }
    }
    check(&job.cancel)?;
    let work = job.folder.join(format!("{WORK_PREFIX}{index}"));
    let result = (|| {
        export(&loaded, &work, job, status)?;
        // An export of a source that was edited meanwhile is not the episode.
        if load_episode(project, job)?.inputs != loaded.inputs {
            return Err(
                "Projekti tai sen tiedosto muuttui viennin aikana. Aja jono uudelleen.".into(),
            );
        }
        let files = outputs(&work, &job.cancel)?;
        let target = projects::unused_path(&job.folder, &loaded.name)?;
        let name = projects::file_name(&target);
        // Recorded before the rename: stopped in between, the next run finds
        // no such folder and exports the episode again under the same name.
        ledger.episodes.insert(
            key,
            Entry {
                inputs: loaded.inputs.clone(),
                folder: name.clone(),
                files,
            },
        );
        let bytes = serde_json::to_vec_pretty(ledger).map_err(localize)?;
        file_dialog::write_atomic(&job.folder.join(LEDGER), &bytes).map_err(io)?;
        fs::rename(&work, &target).map_err(io)?;
        Ok(Outcome::Exported(name))
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(&work);
    }
    result
}

/// The batch folder's lock, held while a queue runs in the folder.
struct FolderLock(fs::File);

impl FolderLock {
    fn take(folder: &Path) -> Result<Self, String> {
        let file = fs::File::create(folder.join(LOCK)).map_err(io)?;
        file.try_lock()
            .map_err(|_| "Toinen vientijono käyttää tätä kansiota")?;
        Ok(Self(file))
    }
}

impl Drop for FolderLock {
    /// Closing the file is not enough: a process being started on another
    /// thread holds a copy of the handle, and with it the lock, until its exec.
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

/// Runs the queue. A failed episode does not stop the rest; cancel does.
fn run(job: &Job, status: &Mutex<Progress>, export: &Export) -> Result<(), String> {
    fs::create_dir_all(&job.folder).map_err(io)?;
    let _lock = FolderLock::take(&job.folder)?;
    // Left by a run that was killed; ours alone while the lock is held.
    for entry in fs::read_dir(&job.folder).map_err(io)?.flatten() {
        if entry.file_name().to_string_lossy().starts_with(WORK_PREFIX)
            && entry.file_type().is_ok_and(|t| t.is_dir())
        {
            fs::remove_dir_all(entry.path()).map_err(io)?;
        }
    }
    let mut ledger = load_ledger(&job.folder)?;
    for (index, project) in job.projects.iter().enumerate() {
        if job.cancel.is_cancelled() {
            break;
        }
        let name = projects::file_name(project);
        if let Ok(mut status) = status.lock() {
            status.episode = index + 1;
            status.name = name.clone();
            status.phase = "tarkistetaan";
            status.frames = None;
        }
        let outcome = match episode(project, index, job, &mut ledger, status, export) {
            Ok(outcome) => outcome,
            Err(_) if job.cancel.is_cancelled() => Outcome::Cancelled,
            Err(error) => Outcome::Failed(error),
        };
        if let Ok(mut status) = status.lock() {
            status.done.push((name, outcome));
        }
    }
    Ok(())
}

struct Running {
    receiver: mpsc::Receiver<Result<(), String>>,
    progress: Arc<Mutex<Progress>>,
    cancel: CancellationToken,
}

#[derive(Default)]
pub(crate) struct State {
    projects: Vec<PathBuf>,
    /// Typed path for platforms without a file panel.
    typed: String,
    folder: String,
    picking: Option<mpsc::Receiver<Option<PathBuf>>>,
    running: Option<Running>,
    results: Vec<(String, Outcome)>,
    error: Option<String>,
}

impl Drop for State {
    fn drop(&mut self) {
        if let Some(running) = &self.running {
            running.cancel.cancel();
        }
    }
}

fn outcome_text(name: &str, outcome: &Outcome) -> String {
    match outcome {
        Outcome::Exported(folder) => format!("{name}: viety kansioon {folder}"),
        Outcome::Skipped(folder) => {
            format!("{name}: ohitettu, valmis ja ennallaan kansiossa {folder}")
        }
        Outcome::Failed(error) => format!("{name}: epäonnistui: {error}"),
        Outcome::Cancelled => format!("{name}: peruttu, keskeneräiset tiedostot poistettiin"),
    }
}

impl Studio {
    pub(crate) fn batch_export_ui(&mut self, ui: &mut egui::Ui) {
        egui::CollapsingHeader::new("Vientijono: useita jaksoja")
            .id_salt("batch-export")
            .show(ui, |ui| self.batch_export_body(ui));
    }

    fn batch_export_body(&mut self, ui: &mut egui::Ui) {
        ui.weak("Vie tallennetut jaksoprojektit kokonaan, yksi kerrallaan, yllä valitussa muodossa. Sama kansio uudelleen: valmiit ja ennallaan olevat ohitetaan. Mitään ei korvata.");
        let idle = self.batch.running.is_none()
            && !self.busy
            && !self.diagnostics_busy
            && !self.export_busy;
        let mut remove = None;
        for (index, project) in self.batch.projects.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(format!("{}. {}", index + 1, projects::file_name(project)))
                    .on_hover_text(project.display().to_string());
                if ui
                    .add_enabled(idle, egui::Button::new("Poista jonosta").small())
                    .on_hover_text("Poistaa vain jonosta; projekti säilyy")
                    .clicked()
                {
                    remove = Some(index);
                }
            });
        }
        if let Some(index) = remove {
            self.batch.projects.remove(index);
        }
        if let Some(picker) = self.file_picker {
            if ui
                .add_enabled(idle, egui::Button::new("Lisää jakso…"))
                .on_hover_text("Valitse tallennettu .kilsat-projekti")
                .clicked()
            {
                if let Some(path) = picker(file_dialog::Purpose::Open, "") {
                    self.batch_add(path);
                }
            }
        } else {
            ui.label("Jaksoprojektin (.kilsat) koko polku");
            ui.text_edit_singleline(&mut self.batch.typed);
            if ui
                .add_enabled(idle, egui::Button::new("Lisää jakso"))
                .on_hover_text("Lisää kirjoitettu projekti jonoon")
                .clicked()
            {
                let path = PathBuf::from(std::mem::take(&mut self.batch.typed).trim());
                self.batch_add(path);
            }
        }
        ui.label("Jonon tuloskansio (koko polku)");
        ui.text_edit_singleline(&mut self.batch.folder);
        if self.folder_picker.is_some()
            && ui
                .add_enabled(
                    idle && self.batch.picking.is_none(),
                    egui::Button::new("Valitse jonon kansio…"),
                )
                .on_hover_text("Sama kansio uudelleen jatkaa keskeytynyttä jonoa")
                .clicked()
        {
            self.choose_batch_folder();
        }
        if ui
            .add_enabled(
                idle && !self.batch.projects.is_empty(),
                egui::Button::new("Vie jono"),
            )
            .on_hover_text("Vie jaksot yksi kerrallaan ja ohittaa jo valmiit")
            .clicked()
        {
            self.start_batch();
        }
        if let Some(running) = &self.batch.running {
            let progress = running
                .progress
                .lock()
                .map(|p| p.clone())
                .unwrap_or_default();
            ui.horizontal_wrapped(|ui| {
                ui.spinner();
                ui.label(format!(
                    "Jakso {} / {}: {} ({})",
                    progress.episode, progress.total, progress.name, progress.phase
                ));
            });
            if let Some((done, total)) = progress.frames {
                ui.add(egui::ProgressBar::new(done as f32 / total.max(1) as f32).show_percentage());
            }
            if ui
                .button("Peruuta jono")
                .on_hover_text("Valmiit jaksot säilyvät")
                .clicked()
            {
                running.cancel.cancel();
            }
            for (name, outcome) in &progress.done {
                ui.label(outcome_text(name, outcome));
            }
        }
        for (name, outcome) in &self.batch.results {
            ui.label(outcome_text(name, outcome));
        }
        if let Some(error) = &self.batch.error {
            ui.colored_label(ui.visuals().error_fg_color, error);
        }
    }

    fn batch_add(&mut self, path: PathBuf) {
        self.batch.error = None;
        if !path.is_absolute() || path.extension().is_none_or(|e| e != "kilsat") {
            self.batch.error = Some("Valitse tallennettu .kilsat-projekti (koko polku).".into());
        } else if self.batch.projects.len() >= MAX_EPISODES {
            self.batch.error = Some(format!("Jonoon mahtuu enintään {MAX_EPISODES} jaksoa."));
        } else if !self.batch.projects.contains(&path) {
            self.batch.projects.push(path);
        }
    }

    fn choose_batch_folder(&mut self) {
        let Some(picker) = self.folder_picker else {
            return;
        };
        let start = self.batch.folder.clone();
        let (sender, receiver) = mpsc::channel();
        match std::thread::Builder::new()
            .name("batch-folder-picker".into())
            .spawn(move || {
                let _ = sender.send(picker(&start));
            }) {
            Ok(_) => self.batch.picking = Some(receiver),
            Err(error) => {
                self.batch.error = Some(format!("Kansionvalitsinta ei voitu avata: {error}"))
            }
        }
    }

    fn start_batch(&mut self) {
        self.batch.error = None;
        self.batch.results.clear();
        let folder = PathBuf::from(self.batch.folder.trim());
        let problem = if !folder.is_absolute() {
            Some("anna jonon tuloskansion koko polku tai valitse kansio")
        } else if matches!(self.export_format, Format::Mp4 | Format::StreamingMp4)
            && !Path::new(self.ffmpeg_path.trim()).is_absolute()
        {
            Some("MP4 tarvitsee FFmpeg-ohjelman koko polun; valitse muuten PNG tai SVG")
        } else {
            None
        };
        if let Some(problem) = problem {
            self.batch.error = Some(format!("Vientijono ei alkanut: {problem}."));
            return;
        }
        let cancel = CancellationToken::new();
        let job = Job {
            projects: self.batch.projects.clone(),
            folder,
            format: self.export_format,
            ffmpeg: self.ffmpeg_path.trim().into(),
            config: self.kokoro_config(),
            piper_config: self.piper_profile(),
            cancel: cancel.clone(),
        };
        let progress = Arc::new(Mutex::new(Progress {
            total: job.projects.len(),
            ..Default::default()
        }));
        let status = Arc::clone(&progress);
        let (sender, receiver) = mpsc::channel();
        match std::thread::Builder::new()
            .name("batch-export".into())
            .spawn(move || {
                let _ = sender.send(run(&job, &status, &export_episode));
            }) {
            Ok(_) => {
                self.stop_playback();
                self.batch.running = Some(Running {
                    receiver,
                    progress,
                    cancel,
                });
                self.busy = true;
            }
            Err(error) => {
                self.batch.error = Some(format!("Vientijonoa ei voitu käynnistää: {error}"))
            }
        }
    }

    pub(crate) fn poll_batch(&mut self, ctx: &egui::Context) {
        if let Some(receiver) = &self.batch.picking {
            match receiver.try_recv() {
                Err(mpsc::TryRecvError::Empty) => {}
                choice => {
                    self.batch.picking = None;
                    if let Some(folder) = choice.ok().flatten() {
                        self.batch.folder = folder.to_string_lossy().into_owned();
                    }
                }
            }
        }
        if let Some(running) = &self.batch.running {
            match running.receiver.try_recv() {
                Err(mpsc::TryRecvError::Empty) => {}
                result => {
                    let done = running
                        .progress
                        .lock()
                        .map(|p| p.done.clone())
                        .unwrap_or_default();
                    let cancelled = running.cancel.is_cancelled();
                    self.batch.running = None;
                    self.busy = false;
                    match result {
                        Ok(Ok(())) => {
                            let count =
                                |f: fn(&Outcome) -> bool| done.iter().filter(|(_, o)| f(o)).count();
                            self.status = format!(
                                "Vientijono {}: {} viety, {} ohitettu, {} epäonnistui.",
                                if cancelled { "peruttiin" } else { "valmis" },
                                count(|o| matches!(o, Outcome::Exported(_))),
                                count(|o| matches!(o, Outcome::Skipped(_))),
                                count(|o| matches!(o, Outcome::Failed(_))),
                            );
                        }
                        Ok(Err(error)) => {
                            self.batch.error = Some(format!("Vientijono epäonnistui: {error}"))
                        }
                        Err(_) => {
                            self.batch.error =
                                Some("Vientijonon taustatyö kaatui; aja jono uudelleen.".into())
                        }
                    }
                    self.batch.results = done;
                }
            }
        }
        if self.batch.picking.is_some() || self.batch.running.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }
}

#[cfg(test)]
#[path = "batch_export_tests.rs"]
mod tests;
