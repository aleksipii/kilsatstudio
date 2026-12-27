//! Project and export folders the app chooses by itself, so basic use never
//! needs a typed path. Nothing here replaces an existing file or folder: a
//! taken name gets a number.
use super::Studio;
use std::path::{Path, PathBuf};

const MAX_NAME_CHARS: usize = 60;
const MAX_SUFFIX: u32 = 1000;

/// `Documents/Koeta Studio` of the current user.
pub(crate) fn default_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|home| home.is_absolute())
        .map(|home| home.join("Documents/Koeta Studio"))
}

/// A project title as one safe file name.
pub(crate) fn safe_name(title: &str) -> String {
    let cleaned: String = title
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' => '-',
            c if c.is_control() => ' ',
            c => c,
        })
        .take(MAX_NAME_CHARS)
        .collect();
    // A leading dot would hide the folder; `.` and `..` are not names.
    let name = cleaned.trim().trim_start_matches('.').trim();
    if name.is_empty() {
        "Jakso".into()
    } else {
        name.into()
    }
}

/// `parent/name`, or `parent/name 2` and so on, whichever does not exist yet.
pub(crate) fn unused_path(parent: &Path, name: &str) -> Result<PathBuf, String> {
    (1..MAX_SUFFIX)
        .map(|n| match n {
            1 => parent.join(name),
            n => parent.join(format!("{name} {n}")),
        })
        // `symlink_metadata` also sees a dangling link.
        .find(|path| std::fs::symlink_metadata(path).is_err())
        .ok_or_else(|| "Samannimisiä kansioita on liikaa.".to_owned())
}

/// Like [`unused_path`], with the number before the extension.
pub(crate) fn unused_file(parent: &Path, stem: &str, extension: &str) -> Result<PathBuf, String> {
    (1..MAX_SUFFIX)
        .map(|n| match n {
            1 => parent.join(format!("{stem}.{extension}")),
            n => parent.join(format!("{stem} {n}.{extension}")),
        })
        .find(|path| std::fs::symlink_metadata(path).is_err())
        .ok_or_else(|| "Samannimisiä tiedostoja on liikaa.".to_owned())
}

/// Creates a folder that did not exist before.
fn create_new_folder(parent: &Path, name: &str) -> Result<PathBuf, String> {
    let fail = |e: std::io::Error| {
        format!(
            "Projektikansiota ei voitu luoda Dokumentit-kansioon: {}",
            crate::file_dialog::io_error(&e)
        )
    };
    std::fs::create_dir_all(parent).map_err(fail)?;
    loop {
        let path = unused_path(parent, name)?;
        match std::fs::create_dir(&path) {
            Ok(()) => return Ok(path),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(fail(e)),
        }
    }
}

/// Opens the Finder with `path` selected. Only starts the system tool.
pub(crate) fn reveal(path: &Path) -> Result<(), String> {
    let mut child = std::process::Command::new("/usr/bin/open")
        .arg("-R")
        .arg(path)
        .spawn()
        .map_err(|e| format!("Finderia ei voitu avata: {e}"))?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

pub(crate) fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

impl Studio {
    /// Basic use: path fields are hidden and the app picks the folders.
    pub(crate) fn automatic_paths(&self) -> bool {
        !self.expert && self.projects_dir.is_some()
    }

    fn project_name(&self) -> String {
        safe_name(
            self.script
                .as_ref()
                .map_or("", |script| script.project.title.as_str()),
        )
    }

    /// Files the project already refers to by a path relative to its folder.
    fn refers_to_project_files(&self) -> bool {
        self.project_document
            .as_ref()
            .is_some_and(|document| !document.assets.is_empty())
            || self.jobs.iter().any(|job| job.imported_audio.is_some())
            || self.script.as_ref().is_some_and(|script| {
                script
                    .scenes
                    .iter()
                    .any(|scene| !scene.composition.audio_cues.is_empty())
            })
    }

    /// First save of a project without a file: a new `.kilsat` in its own new
    /// folder. A project that refers to files stays in its current folder
    /// under a new file name.
    pub(crate) fn save_automatically(&mut self) -> bool {
        let Some(base) = self.projects_dir.clone() else {
            return false;
        };
        let name = self.project_name();
        let bound = self.refers_to_project_files()
            && self.project_root != "."
            && Path::new(&self.project_root).is_dir();
        let target = if bound {
            unused_file(Path::new(&self.project_root), &name, "kilsat").map(|path| (path, None))
        } else {
            create_new_folder(&base, &name)
                .map(|folder| (folder.join(format!("{name}.kilsat")), Some(folder)))
        };
        let (path, created) = match target {
            Ok(target) => target,
            Err(error) => {
                self.set_error(format!("Projektin tallentaminen: {error}"));
                return false;
            }
        };
        let previous_path =
            std::mem::replace(&mut self.script_path, path.to_string_lossy().into_owned());
        let previous_root = self.project_root.clone();
        if let Some(folder) = &created {
            self.project_root = folder.to_string_lossy().into_owned();
        }
        let saved = self.save_script();
        if saved {
            self.status = format!("Projekti tallennettu nimellä {}.", file_name(&path));
        } else {
            self.script_path = previous_path;
            self.project_root = previous_root;
            if let Some(folder) = created {
                // Removes only an empty folder.
                let _ = std::fs::remove_dir(folder);
            }
        }
        saved
    }

    /// Speech and imports write into the project folder. In basic use the
    /// project gets one now if it has none.
    pub(crate) fn ensure_project_folder(&mut self) -> bool {
        let root = Path::new(self.project_root.trim());
        if root.is_absolute() && root.is_dir() {
            return true;
        }
        if !self.automatic_paths() {
            return false;
        }
        if self.script_path.trim().is_empty() {
            return self.save_automatically();
        }
        match Path::new(&self.script_path)
            .parent()
            .filter(|folder| folder.is_absolute() && folder.is_dir())
        {
            Some(folder) => {
                self.project_root = folder.to_string_lossy().into_owned();
                true
            }
            None => false,
        }
    }

    /// The `Viennit` folder of the saved project, or the shared one.
    pub(crate) fn exports_dir(&self) -> Option<PathBuf> {
        let base = self.projects_dir.as_ref()?;
        let project = Path::new(&self.script_path)
            .parent()
            .filter(|folder| folder.is_absolute() && folder.is_dir())
            // The sound check lives in a temporary folder that is removed.
            .filter(|_| self.demo_assets.is_none());
        Some(project.unwrap_or(base).join("Viennit"))
    }

    /// Where the next export goes: the typed or chosen folder, or a new one
    /// the app picks.
    pub(crate) fn export_destination(&self) -> Result<PathBuf, String> {
        let typed = PathBuf::from(self.export_path.trim());
        if !self.export_path.trim().is_empty() {
            // In basic use the chosen folder may already hold the last export.
            if self.automatic_paths() && typed.is_absolute() {
                if let Some(parent) = typed.parent() {
                    return unused_path(parent, &file_name(&typed));
                }
            }
            return Ok(typed);
        }
        let Some(parent) = self.exports_dir() else {
            return Ok(typed);
        };
        std::fs::create_dir_all(&parent).map_err(|e| {
            format!(
                "Viennit-kansiota ei voitu luoda: {}",
                crate::file_dialog::io_error(&e)
            )
        })?;
        unused_path(
            &parent,
            &format!("{} kohtaus {}", self.project_name(), self.scene_index + 1),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Folder(PathBuf);
    impl Folder {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!(
                "kilsat-projects-{name}-{}-{}",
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

    fn studio(folder: &Folder) -> Studio {
        let mut studio = Studio::default();
        studio.projects_dir = Some(folder.0.join("Koeta Studio"));
        studio.validate();
        studio
    }

    #[test]
    fn names_are_single_safe_components() {
        assert_eq!(safe_name("Ilta/yö: osa 1"), "Ilta-yö- osa 1");
        assert_eq!(safe_name("  ..  "), "Jakso");
        assert_eq!(safe_name("../x"), "-x");
        assert_eq!(safe_name(&"ä".repeat(200)).chars().count(), 60);
    }

    #[test]
    fn a_taken_file_name_gets_a_number_before_the_extension() {
        let folder = Folder::new("file");
        std::fs::write(folder.0.join("a.kilsat"), b"1").unwrap();
        std::fs::write(folder.0.join("a 2.kilsat"), b"2").unwrap();
        assert_eq!(
            unused_file(&folder.0, "a", "kilsat").unwrap(),
            folder.0.join("a 3.kilsat")
        );
    }

    #[test]
    fn saving_without_a_path_makes_new_folders_and_never_overwrites() {
        let folder = Folder::new("save");
        let mut first = studio(&folder);
        first.save_now();
        assert!(Path::new(&first.script_path).is_file(), "{}", first.status);
        assert!(!first.has_unsaved_changes());
        let bytes = std::fs::read(&first.script_path).unwrap();

        let mut second = studio(&folder);
        second.save_now();
        assert!(
            Path::new(&second.script_path).is_file(),
            "{}",
            second.status
        );
        assert_ne!(first.script_path, second.script_path);
        assert_eq!(std::fs::read(&first.script_path).unwrap(), bytes);

        let mut reopened = Studio::default();
        reopened.open_path(first.script_path.clone());
        assert_eq!(reopened.source, first.source, "{}", reopened.status);
    }

    #[test]
    fn exports_get_an_unused_folder_next_to_the_project() {
        let folder = Folder::new("export");
        let mut studio = studio(&folder);
        studio.save_now();
        let first = studio.export_destination().unwrap();
        let project = Path::new(&studio.script_path).parent().unwrap();
        assert_eq!(first.parent().unwrap(), project.join("Viennit"));
        assert!(!first.exists());
        std::fs::create_dir(&first).unwrap();
        assert_ne!(studio.export_destination().unwrap(), first);
        // A chosen folder that was already used is not reused either.
        studio.export_path = first.to_string_lossy().into_owned();
        assert_ne!(studio.export_destination().unwrap(), first);
        studio.expert = true;
        assert_eq!(studio.export_destination().unwrap(), first);
    }

    #[test]
    fn speech_gets_a_project_folder_only_in_basic_use() {
        let folder = Folder::new("speech");
        let mut studio = studio(&folder);
        studio.expert = true;
        assert!(!studio.ensure_project_folder());
        assert!(studio.script_path.is_empty());
        studio.expert = false;
        assert!(studio.ensure_project_folder(), "{}", studio.status);
        assert!(Path::new(&studio.project_root).is_dir());
    }

    fn visible_text(studio: &mut Studio, ctx: &eframe::egui::Context) -> String {
        let mut text = String::new();
        for _ in 0..3 {
            let input = eframe::egui::RawInput {
                screen_rect: Some(eframe::egui::Rect::from_min_size(
                    Default::default(),
                    eframe::egui::vec2(1440.0, 2000.0),
                )),
                ..Default::default()
            };
            let output = ctx.run(input, |ctx| studio.workspace_ui(ctx));
            text = output
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    eframe::egui::Shape::Text(t) => Some(t.galley.text().to_owned()),
                    _ => None,
                })
                .collect::<Vec<_>>()
                .join("\n");
        }
        text
    }

    #[test]
    fn basic_script_and_export_stages_ask_for_no_paths() {
        let folder = Folder::new("ui");
        let mut studio = studio(&folder);
        let ctx = eframe::egui::Context::default();
        for stage in [crate::shell::Stage::Script, crate::shell::Stage::Export] {
            studio.set_stage(stage);
            let text = visible_text(&mut studio, &ctx);
            assert!(!text.contains("koko polku"), "{text}");
        }
        studio.expert = true;
        assert!(visible_text(&mut studio, &ctx).contains("koko polku"));
    }

    #[test]
    fn a_motion_export_needs_no_typed_path_and_can_be_repeated() {
        let folder = Folder::new("motion");
        let mut studio = studio(&folder);
        studio.export_format = crate::export_worker::Format::Svg;
        let mut made = Vec::new();
        for _ in 0..2 {
            studio.start_export(true);
            assert!(studio.export_busy, "{}", studio.status);
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
            while studio.busy && std::time::Instant::now() < deadline {
                studio.poll();
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            let output = studio.last_export.clone().unwrap();
            assert!(output.join("manifest.json").is_file(), "{}", studio.status);
            made.push(output);
        }
        assert_ne!(made[0], made[1]);
    }
}
