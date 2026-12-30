//! Avaa…, Tallenna nimellä… and the Cmd+S / Cmd+Shift+S / Cmd+O shortcuts.
//!
//! The native panel exists only in the macOS app. Tests and other platforms
//! have no picker, so no dialog can ever open during a test; the path field in
//! the MotionScript tab stays the fallback. Every save still goes through
//! `save_script`, so `save_target_problem`, the unsaved-changes guard and the
//! recovery copy apply exactly as for the Tallenna button.
use super::{unsaved_guard, Studio};
use eframe::egui;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Purpose {
    Open,
    SaveAs,
    /// Choose a program (FFmpeg); no file-type filter.
    Program,
    /// Any file to copy into the project.
    Any,
    Video,
    Audio,
    /// Save or open a reusable room (`room_panel`).
    SaveRoom,
    OpenRoom,
    /// An existing folder.
    Folder,
}

/// Asks the user for a path; `None` when cancelled. The second argument is
/// the current path, used for the start folder and the suggested name.
pub(crate) type Picker = fn(Purpose, &str) -> Option<PathBuf>;

/// The platform's native file panel, if any.
pub(crate) fn native() -> Option<Picker> {
    #[cfg(target_os = "macos")]
    {
        Some(native_panel)
    }
    #[cfg(not(target_os = "macos"))]
    {
        None
    }
}

/// Runs the modal NSOpenPanel / NSSavePanel on the main thread. It blocks the
/// frame while open, like every modal macOS panel; it is never used in tests.
#[cfg(target_os = "macos")]
fn native_panel(purpose: Purpose, current: &str) -> Option<PathBuf> {
    let current = Path::new(current);
    if purpose == Purpose::Program {
        let mut dialog = rfd::FileDialog::new().set_title("Valitse FFmpeg-ohjelma");
        if let Some(folder) = current.parent().filter(|folder| folder.is_dir()) {
            dialog = dialog.set_directory(folder);
        }
        return dialog.pick_file();
    }
    if matches!(purpose, Purpose::SaveRoom | Purpose::OpenRoom) {
        let dialog = rfd::FileDialog::new().add_filter("Huone (.kilsat)", &["kilsat"]);
        return if purpose == Purpose::SaveRoom {
            dialog
                .set_title("Tallenna huone")
                .set_file_name("huone.kilsat")
                .save_file()
        } else {
            dialog.set_title("Tuo huone").pick_file()
        };
    }
    let choose = match purpose {
        Purpose::Any => return rfd::FileDialog::new().pick_file(),
        Purpose::Folder => return rfd::FileDialog::new().pick_folder(),
        Purpose::Video => Some(("Video", &["mp4", "mov", "m4v"][..])),
        Purpose::Audio => Some(("WAV-äänite", &["wav"][..])),
        _ => None,
    };
    if let Some((name, extensions)) = choose {
        return rfd::FileDialog::new()
            .add_filter(name, extensions)
            .pick_file();
    }
    let mut dialog = rfd::FileDialog::new()
        .add_filter("Koeta Studio -projekti (.kilsat)", &["kilsat"])
        .add_filter("MotionScript-käsikirjoitus (YAML)", &["yaml", "yml"]);
    if let Some(folder) = current.parent().filter(|folder| folder.is_dir()) {
        dialog = dialog.set_directory(folder);
    }
    match purpose {
        Purpose::Program
        | Purpose::Any
        | Purpose::Video
        | Purpose::Audio
        | Purpose::SaveRoom
        | Purpose::OpenRoom
        | Purpose::Folder => None,
        Purpose::Open => dialog.set_title("Avaa projekti").pick_file(),
        Purpose::SaveAs => {
            let name = current
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("jakso.kilsat");
            dialog
                .set_title("Tallenna nimellä")
                .set_file_name(name)
                .save_file()
        }
    }
}

/// Asks the user for a folder; `None` when cancelled. It blocks, so callers
/// run it on a worker thread. The argument is the current path.
pub(crate) type FolderPicker = fn(&str) -> Option<PathBuf>;

/// The platform's native folder panel, if any.
pub(crate) fn native_folder() -> Option<FolderPicker> {
    #[cfg(target_os = "macos")]
    {
        Some(native_folder_panel)
    }
    #[cfg(not(target_os = "macos"))]
    {
        None
    }
}

/// Runs the NSOpenPanel for folders. Never used in tests.
#[cfg(target_os = "macos")]
fn native_folder_panel(current: &str) -> Option<PathBuf> {
    let mut dialog = rfd::FileDialog::new().set_title("Valitse tuloskansion sijainti");
    if let Some(folder) = Path::new(current).parent().filter(|folder| folder.is_dir()) {
        dialog = dialog.set_directory(folder);
    }
    dialog.pick_folder()
}

static TEMP_COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Write `bytes` to `path` atomically: an exclusive temporary file in the same
/// folder is written and synced, then renamed over the destination. A failure
/// leaves the previous file untouched and removes the temporary file.
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut created = None;
    for _ in 0..32 {
        let temp = parent.join(format!(
            ".koeta-save-{}-{}.tmp",
            std::process::id(),
            TEMP_COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)
        {
            Ok(file) => {
                created = Some((temp, file));
                break;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    let (temp, mut file) = created.ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            "väliaikaistiedostoa ei voitu varata",
        )
    })?;
    let result = (|| -> std::io::Result<()> {
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&temp, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    result
}

/// Finnish text for a file-system error shown to the user.
pub(crate) fn io_error(error: &std::io::Error) -> String {
    use std::io::ErrorKind;
    let text = match error.kind() {
        ErrorKind::NotFound => "tiedostoa tai kansiota ei löydy",
        ErrorKind::PermissionDenied => "ei käyttöoikeutta",
        ErrorKind::AlreadyExists => "tiedosto on jo olemassa",
        ErrorKind::InvalidData => "tiedoston sisältö ei kelpaa",
        ErrorKind::InvalidInput => "virheellinen polku",
        ErrorKind::IsADirectory => "polku on kansio, ei tiedosto",
        ErrorKind::NotADirectory => "polun osa ei ole kansio",
        ErrorKind::StorageFull => "levy on täynnä",
        ErrorKind::ReadOnlyFilesystem => "levy on vain luettavissa",
        _ => return format!("tiedostovirhe ({error})"),
    };
    text.to_owned()
}

/// Keyboard command of the document, read once per frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Shortcut {
    Open,
    Save,
    SaveAs,
}

pub(crate) fn read_shortcut(input: &mut egui::InputState) -> Option<Shortcut> {
    use egui::{Key, KeyboardShortcut, Modifiers};
    let mut take = |modifiers, key| input.consume_shortcut(&KeyboardShortcut::new(modifiers, key));
    if take(Modifiers::COMMAND | Modifiers::SHIFT, Key::S) {
        Some(Shortcut::SaveAs)
    } else if take(Modifiers::COMMAND, Key::S) {
        Some(Shortcut::Save)
    } else if take(Modifiers::COMMAND, Key::O) {
        Some(Shortcut::Open)
    } else {
        None
    }
}

impl Studio {
    fn document_idle(&self) -> bool {
        !self.busy && !self.diagnostics_busy && !self.export_busy
    }

    pub(crate) fn run_shortcut(&mut self, shortcut: Shortcut) {
        match shortcut {
            Shortcut::Open => self.open_dialog(),
            Shortcut::Save => self.save_now(),
            Shortcut::SaveAs => self.save_as_dialog(),
        }
    }

    /// Avaa…: choose a file in the native panel, or open the path field when
    /// there is no panel. Unsaved changes are confirmed first either way.
    pub(crate) fn open_dialog(&mut self) {
        if !self.document_idle() {
            return;
        }
        match self.file_picker {
            Some(picker) => {
                if let Some(path) = picker(Purpose::Open, &self.script_path) {
                    let path = path.to_string_lossy().into_owned();
                    self.request_discard(unsaved_guard::Action::OpenPath(path));
                }
            }
            None => self.request_discard(unsaved_guard::Action::Open),
        }
    }

    /// Open `path`; on failure the previous path is kept, so a later save
    /// cannot overwrite the file that failed to open.
    pub(crate) fn open_path(&mut self, path: String) {
        let previous = std::mem::replace(&mut self.script_path, path);
        if !self.open_script() {
            self.script_path = previous;
        }
    }

    /// Tallenna / Cmd+S. Without a path the project gets its own new folder.
    pub(crate) fn save_now(&mut self) {
        if self.script_path.trim().is_empty() && self.projects_dir.is_some() {
            if self.document_idle() {
                self.save_automatically();
            }
        } else if self.script_path.trim().is_empty() && self.file_picker.is_some() {
            self.save_as_dialog();
        } else {
            self.save_script();
        }
    }

    pub(crate) fn save_as_dialog(&mut self) {
        if !self.document_idle() {
            return;
        }
        let Some(picker) = self.file_picker else {
            self.status = "Tallenna nimellä: kirjoita uusi polku käsikirjoitustekstin polkukenttään (asiantuntijatyökalut) ja paina Tallenna.".into();
            return;
        };
        if let Some(path) = picker(Purpose::SaveAs, &self.script_path) {
            self.save_as(path.to_string_lossy().into_owned());
        }
    }

    /// Save under a new path. A project never bound to a folder (and without
    /// resource references) adopts the chosen folder as its project folder; otherwise the usual rule that a
    /// `.kilsat` stays in its project folder applies. On failure the previous
    /// path and folder are restored.
    pub(crate) fn save_as(&mut self, path: String) -> bool {
        let previous_path = std::mem::replace(&mut self.script_path, path);
        let previous_root = self.project_root.clone();
        let is_project = Path::new(&self.script_path)
            .extension()
            .is_some_and(|extension| extension == "kilsat");
        // Unbound: no folder chosen yet and nothing that refers to files by a
        // path relative to the folder. A built-in example (Tikku-ukkostudio) or
        // a new episode carries a project document without resource references,
        // so adopting the chosen folder cannot break anything.
        let unbound = self.project_root == "."
            && self
                .project_document
                .as_ref()
                .is_none_or(|document| document.assets.is_empty())
            && self.jobs.iter().all(|job| job.imported_audio.is_none());
        if is_project && unbound {
            if let Some(folder) = Path::new(&self.script_path)
                .parent()
                .filter(|folder| folder.is_dir())
            {
                self.project_root = folder.to_string_lossy().into_owned();
            }
        }
        let saved = self.save_script();
        if !saved {
            self.script_path = previous_path;
            self.project_root = previous_root;
        }
        saved
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Folder(PathBuf);
    impl Folder {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!(
                "kilsat-file-dialog-{name}-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            std::fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn leftover_temporaries(folder: &Path) -> usize {
        std::fs::read_dir(folder)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .count()
    }

    #[test]
    fn atomic_write_replaces_the_file_and_leaves_no_temporary() {
        let folder = Folder::new("atomic-ok");
        let target = folder.0.join("script.yaml");
        write_atomic(&target, b"old").unwrap();
        write_atomic(&target, b"new").unwrap();
        assert_eq!(std::fs::read(&target).unwrap(), b"new");
        assert_eq!(leftover_temporaries(&folder.0), 0);
    }

    #[test]
    fn failed_atomic_write_keeps_the_destination_and_removes_the_temporary() {
        let folder = Folder::new("atomic-fail");
        // A non-empty directory cannot be replaced by a file, so the rename fails
        // after the temporary file was written.
        let target = folder.0.join("script.yaml");
        std::fs::create_dir_all(&target).unwrap();
        std::fs::write(target.join("keep.txt"), b"old").unwrap();
        assert!(write_atomic(&target, b"new").is_err());
        assert_eq!(std::fs::read(target.join("keep.txt")).unwrap(), b"old");
        assert_eq!(leftover_temporaries(&folder.0), 0);
        // A missing folder fails before anything is created.
        assert!(write_atomic(&folder.0.join("missing").join("a.yaml"), b"x").is_err());
    }

    fn cancel(_: Purpose, _: &str) -> Option<PathBuf> {
        None
    }

    #[test]
    fn tests_and_cancelled_panels_never_change_the_document() {
        let mut studio = Studio::default();
        assert!(studio.file_picker.is_none(), "tests must not open a panel");
        studio.validate();
        studio.mark_saved();
        let before = studio.snapshot();
        studio.file_picker = Some(cancel);
        studio.open_dialog();
        studio.save_as_dialog();
        assert_eq!(studio.snapshot(), before);
        assert!(studio.script_path.is_empty());
        assert!(!studio.has_unsaved_changes());
    }

    #[test]
    fn save_as_writes_a_new_project_and_a_failed_save_keeps_the_old_path() {
        let folder = Folder::new("save-as");
        let mut studio = Studio::default();
        studio.validate();
        let target = folder.0.join("jakso.kilsat");
        assert!(studio.save_as(target.to_string_lossy().into_owned()));
        assert!(target.is_file());
        assert_eq!(studio.script_path, target.to_string_lossy());
        assert!(!studio.has_unsaved_changes());

        // A bound project cannot move to another folder; the path is restored.
        let other = Folder::new("save-as-other");
        let elsewhere = other.0.join("toinen.kilsat");
        assert!(!studio.save_as(elsewhere.to_string_lossy().into_owned()));
        assert!(!elsewhere.exists());
        assert_eq!(studio.script_path, target.to_string_lossy());
        assert!(
            studio.status.contains("projektikansioon"),
            "{}",
            studio.status
        );

        // An unwritable path reports a Finnish error and restores the path.
        assert!(!studio.save_as("/nonexistent-kilsat-folder/x.yaml".into()));
        assert_eq!(studio.script_path, target.to_string_lossy());
        assert!(
            studio.status.contains("tiedostoa tai kansiota ei löydy"),
            "{}",
            studio.status
        );
    }

    #[test]
    fn loaded_example_without_assets_adopts_the_chosen_folder_on_save_as() {
        let folder = Folder::new("save-as-example");
        let mut studio = Studio::default();
        studio.load_stick_studio();
        assert!(studio.project_document.is_some(), "{}", studio.status);
        assert_eq!(studio.project_root, ".");
        let target = folder.0.join("tikku.kilsat");
        assert!(
            studio.save_as(target.to_string_lossy().into_owned()),
            "{}",
            studio.status
        );
        assert!(target.is_file());
        assert_eq!(
            std::fs::canonicalize(&studio.project_root).unwrap(),
            std::fs::canonicalize(&folder.0).unwrap()
        );
        // The saved project opens again from its own folder.
        let mut reopened = Studio::default();
        reopened.open_path(target.to_string_lossy().into_owned());
        assert_eq!(reopened.source, studio.source, "{}", reopened.status);
    }

    #[test]
    fn project_with_resource_references_stays_bound_and_outside_paths_are_rejected() {
        let folder = Folder::new("save-as-assets");
        let other = Folder::new("save-as-assets-other");
        let mut studio = Studio::default();
        studio.load_stick_studio();
        studio
            .project_document
            .as_mut()
            .unwrap()
            .assets
            .push(motion_project::AssetReference {
                id: "ääni".into(),
                path: "audio/a.wav".into(),
                kind: motion_project::AssetKind::Audio,
            });
        let target = folder.0.join("a.kilsat");
        assert!(!studio.save_as(target.to_string_lossy().into_owned()));
        assert!(!target.exists());
        assert_eq!(studio.project_root, ".");
        assert!(
            studio.status.contains("Projektikansio"),
            "{}",
            studio.status
        );
        // A bound folder still refuses a path outside it.
        studio.project_root = folder.0.to_string_lossy().into_owned();
        let outside = other.0.join("b.kilsat");
        assert!(!studio.save_as(outside.to_string_lossy().into_owned()));
        assert!(!outside.exists());
        assert_eq!(studio.project_root, folder.0.to_string_lossy());
        assert!(
            studio.status.contains("projektikansioon"),
            "{}",
            studio.status
        );
    }

    #[test]
    fn opening_a_missing_file_keeps_the_previous_path_and_document() {
        let mut studio = Studio::default();
        studio.validate();
        studio.script_path = "/tmp/olemassa.kilsat".into();
        let source = studio.source.clone();
        studio.open_path("/nonexistent-kilsat-folder/puuttuu.kilsat".into());
        assert_eq!(studio.script_path, "/tmp/olemassa.kilsat");
        assert_eq!(studio.source, source);
        assert!(
            studio.status.contains("tiedostoa tai kansiota ei löydy"),
            "{}",
            studio.status
        );
    }

    #[test]
    fn picked_path_waits_for_the_unsaved_changes_answer() {
        let folder = Folder::new("open-guard");
        let file = folder.0.join("toinen.yaml");
        std::fs::write(&file, Studio::default().source.clone()).unwrap();
        let mut studio = Studio::default();
        studio.validate();
        studio.mark_saved();
        studio.source.push_str("\n# muokattu\n");
        assert!(studio.has_unsaved_changes());
        studio.request_discard(unsaved_guard::Action::OpenPath(
            file.to_string_lossy().into_owned(),
        ));
        // Nothing is opened, and the save path is untouched, until confirmed.
        assert!(studio.script_path.is_empty());
        assert!(studio.source.ends_with("# muokattu\n"));
    }

    #[test]
    fn shortcuts_are_read_from_command_keys_only() {
        use egui::{Event, Key, Modifiers};
        let ctx = egui::Context::default();
        let read = |modifiers: Modifiers, key: Key| {
            let mut found = None;
            let _ = ctx.run(
                egui::RawInput {
                    modifiers,
                    events: vec![Event::Key {
                        key,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers,
                    }],
                    ..Default::default()
                },
                |ctx| found = ctx.input_mut(read_shortcut),
            );
            found
        };
        assert_eq!(read(Modifiers::COMMAND, Key::S), Some(Shortcut::Save));
        assert_eq!(
            read(Modifiers::COMMAND | Modifiers::SHIFT, Key::S),
            Some(Shortcut::SaveAs)
        );
        assert_eq!(read(Modifiers::COMMAND, Key::O), Some(Shortcut::Open));
        assert_eq!(read(Modifiers::NONE, Key::S), None);
    }
}
