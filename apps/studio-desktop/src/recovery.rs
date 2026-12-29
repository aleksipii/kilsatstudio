//! A copy of unsaved work that survives quitting or a crash, plus the checks
//! that keep a save from losing data.

use super::{ui_levels, Studio};
use eframe::egui;
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

const INTERVAL: Duration = Duration::from_secs(1);

#[derive(serde::Serialize, serde::Deserialize)]
struct Copy {
    source: String,
    document: Option<motion_project::ProjectDocument>,
    line_timing: String,
    scene_timing: String,
    caption_mode: motion_script::CaptionMode,
    model_policy: motion_project::ModelPolicy,
    production: motion_project::ProductionDocument,
    event_log: Option<motion_script::event_log::EventLog>,
    script_path: String,
    project_root: String,
}

#[derive(Default)]
pub(crate) struct Recovery {
    /// `None` disables writing (tests and machines without a home folder).
    path: Option<PathBuf>,
    /// A copy left by an earlier session, waiting for the user's decision.
    offered: Option<Box<Copy>>,
    written: String,
    checked: Option<Instant>,
    /// Set when the user chose to discard changes and close: the exit hook
    /// must not write the discarded changes back as a recovery copy.
    suppressed: bool,
    /// Finnish notice about an unreadable recovery file that was kept aside.
    notice: Option<String>,
}

/// How many `recovery.corrupt-*.json` files are kept next to the recovery copy.
const MAX_CORRUPT_COPIES: usize = 5;

impl Recovery {
    pub(crate) fn enable(&mut self) {
        if let Some(home) = std::env::var_os("HOME") {
            self.open(
                PathBuf::from(home).join("Library/Application Support/Koeta Studio/recovery.json"),
            );
        }
    }

    fn open(&mut self, path: PathBuf) {
        self.offered = None;
        match std::fs::read(&path) {
            Ok(bytes) => match serde_json::from_slice::<Copy>(&bytes) {
                Ok(copy) => self.offered = Some(Box::new(copy)),
                Err(_) => self.keep_unreadable(&path),
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => self.keep_unreadable(&path),
        }
        self.path = Some(path);
    }

    /// Move an unreadable recovery file aside so the next write cannot
    /// overwrite it, and remember a notice for the user.
    fn keep_unreadable(&mut self, path: &Path) {
        let Some(folder) = path.parent() else {
            return;
        };
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis());
        let kept = folder.join(format!("recovery.corrupt-{stamp}.json"));
        self.notice = Some(match std::fs::rename(path, &kept) {
            Ok(()) => {
                prune_corrupt_copies(folder);
                format!(
                    "Palautuskopiota ei voitu lukea. Tiedosto säilytettiin: {}",
                    kept.display()
                )
            }
            Err(e) => format!(
                "Palautuskopiota ei voitu lukea eikä sitä voitu siirtää talteen ({}). Seuraava palautuskopio korvaa sen.",
                crate::file_dialog::io_error(&e)
            ),
        });
    }
}

/// Keep only the newest `MAX_CORRUPT_COPIES` kept-aside files.
fn prune_corrupt_copies(folder: &Path) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    let mut kept: Vec<(u128, PathBuf)> = entries
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            let stamp = name
                .strip_prefix("recovery.corrupt-")?
                .strip_suffix(".json")?
                .parse::<u128>()
                .ok()?;
            Some((stamp, e.path()))
        })
        .collect();
    kept.sort();
    let excess = kept.len().saturating_sub(MAX_CORRUPT_COPIES);
    for (_, old) in kept.into_iter().take(excess) {
        let _ = std::fs::remove_file(old);
    }
}

impl Studio {
    /// Why the current save path must not be used.
    pub(crate) fn save_target_problem(&self) -> Option<&'static str> {
        if self.script_path.trim().is_empty() {
            return Some("Anna ensin tallennuspolku, esimerkiksi projektikansion jakso.kilsat.");
        }
        let demo = self.demo_assets.as_ref()?;
        let parent = Path::new(&self.script_path).parent()?;
        let inside = std::fs::canonicalize(parent)
            .ok()?
            .starts_with(std::fs::canonicalize(&demo.root).ok()?);
        inside.then_some(
            "Ääniesimerkin väliaikaiskansio poistetaan sovelluksen sulkeutuessa. Valitse toinen kansio ja projektikansio.",
        )
    }

    /// Data that only a `.kilsat` document can hold.
    pub(crate) fn holds_project_only_data(&self) -> bool {
        self.model_policy.is_strict()
            || self.drag_recorder.project_log().is_some()
            || self.caption_mode != Default::default()
            || !self.production.is_empty()
            || self
                .project_document
                .as_ref()
                .is_some_and(|d| !d.assets.is_empty())
    }

    /// The user discarded the unsaved changes and is closing the app.
    pub(crate) fn suppress_recovery(&mut self) {
        self.recovery.suppressed = true;
        self.discard_recovery();
    }

    pub(crate) fn write_recovery(&mut self) {
        if self.recovery.suppressed {
            return;
        }
        let Some(path) = self.recovery.path.clone() else {
            return;
        };
        if self.recovery.offered.is_some() {
            return;
        }
        if !self.has_unsaved_changes() {
            if !self.recovery.written.is_empty() {
                self.discard_recovery();
            }
            return;
        }
        let copy = Copy {
            source: self.source.clone(),
            document: self.project_document.clone(),
            line_timing: self.alignment.clone(),
            scene_timing: self.scene_alignment.clone(),
            caption_mode: self.caption_mode,
            model_policy: self.model_policy,
            production: self.production.clone(),
            event_log: self.drag_recorder.project_log(),
            script_path: self.script_path.clone(),
            project_root: self.project_root.clone(),
        };
        let result = serde_json::to_string(&copy)
            .map_err(std::io::Error::other)
            .and_then(|text| {
                if text == self.recovery.written {
                    return Ok(());
                }
                if let Some(parent) = path.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                let temporary = path.with_extension("tmp");
                std::fs::write(&temporary, &text)?;
                std::fs::rename(&temporary, &path)?;
                self.recovery.written = text;
                Ok(())
            });
        if let Err(error) = result {
            self.status = format!("Palautuskopion kirjoitus epäonnistui: {error}");
        }
    }

    pub(crate) fn discard_recovery(&mut self) {
        if let Some(path) = &self.recovery.path {
            let _ = std::fs::remove_file(path);
        }
        self.recovery.written.clear();
    }

    fn restore(&mut self, copy: Copy) {
        // The file on disk now belongs to this session: a save removes it.
        self.recovery.written = serde_json::to_string(&copy).unwrap_or_default();
        self.source = copy.source;
        self.project_document = copy.document;
        self.caption_mode = copy.caption_mode;
        self.production = copy.production;
        self.set_model_policy(copy.model_policy);
        self.drag_recorder =
            ui_levels::DragRecorder::from_project(copy.event_log).unwrap_or_default();
        self.script_path = copy.script_path;
        self.project_root = copy.project_root;
        self.shot_board.reset();
        self.line_editor.forget_edits();
        self.art_editor.reset();
        self.document_changed();
        self.history.reset(&self.source);
        self.pending_text_edit = None;
        self.alignment = copy.line_timing;
        self.scene_alignment = copy.scene_timing;
        self.preview = None;
        self.scene_index = 0;
        self.selected_actor = None;
        self.validate();
        self.mark_unsaved();
        self.status = "Tallentamattomat muutokset palautettu. Tallenna projekti.".into();
    }

    pub(crate) fn recovery_ui(&mut self, ctx: &egui::Context) {
        if let Some(notice) = self.recovery.notice.take() {
            self.status = notice;
        }
        if self.recovery.offered.is_some() {
            let mut choice = None;
            egui::Modal::new(egui::Id::new("recovery_offer")).show(ctx, |ui| {
                ui.heading("Palautetaanko tallentamattomat muutokset?");
                ui.label("Edellinen istunto päättyi, ennen kuin muutokset tallennettiin.");
                ui.horizontal(|ui| {
                    if ui.button("Palauta").clicked() {
                        choice = Some(true);
                    }
                    if ui.button("Poista kopio").clicked() {
                        choice = Some(false);
                    }
                });
            });
            match choice {
                Some(true) => {
                    if let Some(copy) = self.recovery.offered.take() {
                        self.restore(*copy);
                    }
                }
                Some(false) => {
                    self.recovery.offered = None;
                    self.discard_recovery();
                }
                None => {}
            }
            return;
        }
        if self.recovery.path.is_none() {
            return;
        }
        match self.recovery.checked.map(|checked| checked.elapsed()) {
            // This frame may have changed something: look again when due, even
            // if no further input arrives.
            Some(since) if since < INTERVAL => ctx.request_repaint_after(INTERVAL - since),
            _ => {
                self.recovery.checked = Some(Instant::now());
                self.write_recovery();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsaved_work_survives_a_restart_and_unsafe_saves_are_refused() {
        let folder =
            std::env::temp_dir().join(format!("koeta-recovery-test-{}", std::process::id()));
        let path = folder.join("recovery.json");
        let mut studio = Studio::default();
        studio.validate();
        studio.mark_saved();
        studio.recovery.open(path.clone());
        studio.source = format!("# kept\n{}", studio.source);
        let edited = studio.source.clone();
        studio.write_recovery();

        let mut next = Studio::default();
        next.recovery.open(path.clone());
        let copy = next.recovery.offered.take().unwrap();
        next.restore(*copy);
        assert_eq!(next.source, edited);
        assert!(next.has_unsaved_changes());

        next.save_script();
        assert!(next.status.contains("tallennuspolku"));
        next.script_path = folder.join("a.yaml").to_string_lossy().into_owned();
        next.set_model_policy(motion_project::ModelPolicy::Strict);
        next.save_script();
        assert!(!Path::new(&next.script_path).exists());

        next.load_sound_check();
        assert!(next.save_target_problem().is_some());
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn discard_and_close_leaves_no_recovery_copy_but_a_crash_does() {
        let folder =
            std::env::temp_dir().join(format!("koeta-recovery-discard-{}", std::process::id()));
        let path = folder.join("recovery.json");
        let mut studio = Studio::default();
        studio.validate();
        studio.mark_saved();
        studio.recovery.open(path.clone());
        studio.source = format!("# edited\n{}", studio.source);
        studio.write_recovery();
        // Simulated crash: the copy stays for the next start.
        assert!(path.exists());

        studio.request_discard(crate::unsaved_guard::Action::Close);
        assert!(studio.answer_guard(crate::unsaved_guard::Choice::Discard));
        assert!(!path.exists());
        // eframe's on_exit hook runs after the close; it must not rewrite it.
        studio.write_recovery();
        assert!(!path.exists());
        let mut next = Studio::default();
        next.recovery.open(path);
        assert!(next.recovery.offered.is_none());
        let _ = std::fs::remove_dir_all(folder);
    }

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("koeta-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    /// A session with unsaved work whose recovery copy is on disk.
    fn interrupted(path: &Path) -> String {
        let mut studio = Studio::default();
        studio.validate();
        studio.mark_saved();
        studio.recovery.open(path.to_path_buf());
        studio.source = format!("# interrupted\n{}", studio.source);
        studio.write_recovery();
        studio.source.clone()
    }

    fn next_start(path: &Path) -> Studio {
        let mut studio = Studio::default();
        studio.validate();
        studio.mark_saved();
        studio.recovery.open(path.to_path_buf());
        studio
    }

    fn frame(ctx: &egui::Context, studio: &mut Studio) -> egui::FullOutput {
        ctx.run(Default::default(), |ctx| studio.recovery_ui(ctx))
    }

    #[test]
    fn saving_recovered_work_removes_the_copy() {
        let folder = folder("recovery-saved");
        let path = folder.join("recovery.json");
        let edited = interrupted(&path);

        let mut studio = next_start(&path);
        let copy = studio.recovery.offered.take().unwrap();
        studio.restore(*copy);
        assert_eq!(studio.source, edited);
        // Saved at once, before any periodic write of this session.
        studio.script_path = folder.join("a.yaml").to_string_lossy().into_owned();
        assert!(studio.save_script());
        studio.write_recovery();
        assert!(next_start(&path).recovery.offered.is_none());
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn a_dismissed_or_discarded_copy_is_not_offered_again() {
        let folder = folder("recovery-dismissed");
        let path = folder.join("recovery.json");
        let edited = interrupted(&path);
        // Quitting while the offer is unanswered keeps the copy.
        let mut undecided = next_start(&path);
        undecided.write_recovery();
        assert!(path.exists());

        // Recover, then discard while quitting: it stays discarded.
        let copy = undecided.recovery.offered.take().unwrap();
        undecided.restore(*copy);
        assert_eq!(undecided.source, edited);
        undecided.request_discard(crate::unsaved_guard::Action::Close);
        assert!(undecided.answer_guard(crate::unsaved_guard::Choice::Discard));
        undecided.write_recovery();
        assert!(next_start(&path).recovery.offered.is_none());

        // "Poista kopio" on the offer, through the real window.
        interrupted(&path);
        let mut studio = next_start(&path);
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        frame(&ctx, &mut studio);
        let update = frame(&ctx, &mut studio)
            .platform_output
            .accesskit_update
            .unwrap();
        let button = update
            .nodes
            .iter()
            .find(|(_, node)| node.label() == Some("Poista kopio"))
            .unwrap()
            .0;
        let click = egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
            action: egui::accesskit::Action::Click,
            target: button,
            data: None,
        });
        let input = egui::RawInput {
            events: vec![click],
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| studio.recovery_ui(ctx));
        assert!(studio.recovery.offered.is_none());
        assert!(!path.exists());
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn a_change_between_two_checks_is_written_without_further_input() {
        let folder = folder("recovery-trailing");
        let path = folder.join("recovery.json");
        let mut studio = next_start(&path);
        let ctx = egui::Context::default();
        for _ in 0..3 {
            frame(&ctx, &mut studio);
        }
        // A change with no undo entry, right after a check.
        studio.set_model_policy(motion_project::ModelPolicy::Strict);
        let output = frame(&ctx, &mut studio);
        assert!(!path.exists());
        let delay = output.viewport_output[&egui::ViewportId::ROOT].repaint_delay;
        assert!(delay <= INTERVAL, "a later frame is scheduled: {delay:?}");
        studio.recovery.checked = Instant::now().checked_sub(INTERVAL);
        frame(&ctx, &mut studio);
        assert!(path.exists());
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn unreadable_recovery_file_is_kept_and_reported() {
        let folder =
            std::env::temp_dir().join(format!("koeta-recovery-corrupt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("recovery.json");
        std::fs::write(&path, b"{ not valid json").unwrap();

        let mut studio = Studio::default();
        studio.recovery.open(path.clone());
        assert!(studio.recovery.offered.is_none());
        assert!(!path.exists(), "the broken file is moved aside");
        let notice = studio.recovery.notice.clone().unwrap();
        assert!(notice.contains("Palautuskopiota ei voitu lukea"));
        let kept: Vec<_> = std::fs::read_dir(&folder)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| {
                e.file_name()
                    .to_string_lossy()
                    .starts_with("recovery.corrupt-")
            })
            .collect();
        assert_eq!(kept.len(), 1);
        assert_eq!(std::fs::read(kept[0].path()).unwrap(), b"{ not valid json");
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn kept_unreadable_copies_are_bounded() {
        let folder =
            std::env::temp_dir().join(format!("koeta-recovery-prune-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        for stamp in 1..=8u32 {
            std::fs::write(folder.join(format!("recovery.corrupt-{stamp}.json")), b"x").unwrap();
        }
        prune_corrupt_copies(&folder);
        let mut left: Vec<String> = std::fs::read_dir(&folder)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        left.sort();
        assert_eq!(left.len(), MAX_CORRUPT_COPIES);
        assert!(left.contains(&"recovery.corrupt-8.json".to_string()));
        assert!(!left.contains(&"recovery.corrupt-1.json".to_string()));
        let _ = std::fs::remove_dir_all(folder);
    }
}
