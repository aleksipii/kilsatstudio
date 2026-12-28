//! A small local history of saved screenplays and the panel that lists what
//! changed since an earlier save (K35).
//!
//! After each successful save a copy of the screenplay is written under the
//! app's data folder, one folder per project file, at most [`MAX_COPIES`] per
//! project. The history is a convenience: it never fails or undoes a save, and
//! it is neither part of the project format nor of the recovery copy.
use super::*;
use motion_script::version_diff::{
    compare_versions, ChangeKind, Line, LineChange, LineField, ShotChange, ShotField, VersionDiff,
};
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Copies kept for each project; the oldest goes first.
const MAX_COPIES: usize = 10;

/// One stored copy.
#[derive(Debug, Clone, PartialEq)]
struct Entry {
    /// Save time in milliseconds since 1970; also the file name.
    saved_ms: u64,
    path: PathBuf,
}

#[derive(Default)]
pub(crate) struct History {
    /// `None` (the default, and in tests) stores and lists nothing.
    root: Option<PathBuf>,
    /// The copies of the project file named by the first field.
    listed: Option<(String, Vec<Entry>)>,
    chosen: Option<u64>,
    /// The comparison of one copy with one source text.
    compared: Option<(u64, String, Result<VersionDiff, String>)>,
    /// The latest save could not be copied.
    failed: bool,
}

impl History {
    /// Use the history folder of the current user.
    pub(crate) fn enable(&mut self) {
        self.root = std::env::var_os("HOME")
            .map(PathBuf::from)
            .filter(|home| home.is_absolute())
            .map(|home| home.join("Library/Application Support/Koeta Studio/save-history"));
    }

    fn record(&mut self, project: &str, source: &str) {
        let Some(root) = &self.root else {
            return;
        };
        self.failed = write_copy(root, Path::new(project), source).is_err();
        self.listed = None;
    }

    /// Newest first.
    fn entries(&mut self, project: &str) -> &[Entry] {
        if self.listed.as_ref().is_none_or(|(name, _)| name != project) {
            let entries = self
                .root
                .as_ref()
                .and_then(|root| project_folder(root, Path::new(project)).ok())
                .and_then(|folder| copies(&folder).ok())
                .unwrap_or_default();
            self.listed = Some((project.to_owned(), entries));
            self.compared = None;
        }
        self.listed.as_ref().map_or(&[], |(_, entries)| entries)
    }
}

/// The history folder of one project file, named by a digest of its full path.
fn project_folder(root: &Path, project: &Path) -> std::io::Result<PathBuf> {
    let full = std::fs::canonicalize(project)?;
    let digest = Sha256::digest(full.as_os_str().as_encoded_bytes());
    Ok(root.join(
        digest
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>(),
    ))
}

/// The copies in `folder`, newest first. Other files are left alone.
fn copies(folder: &Path) -> std::io::Result<Vec<Entry>> {
    let mut entries: Vec<Entry> = std::fs::read_dir(folder)?
        .filter_map(Result::ok)
        .filter_map(|file| {
            let name = file.file_name().into_string().ok()?;
            let saved_ms = name.strip_suffix(".yaml")?.parse().ok()?;
            Some(Entry {
                saved_ms,
                path: file.path(),
            })
        })
        .collect();
    entries.sort_by_key(|entry| std::cmp::Reverse(entry.saved_ms));
    Ok(entries)
}

fn read_copy(path: &Path) -> std::io::Result<String> {
    let mut text = String::new();
    std::fs::File::open(path)?
        .take(MAX_SOURCE_BYTES as u64 + 1)
        .read_to_string(&mut text)?;
    if text.len() > MAX_SOURCE_BYTES {
        return Err(std::io::Error::other("copy is too large"));
    }
    Ok(text)
}

/// Store `source` as the newest copy. A save that changed nothing in the
/// screenplay adds none, so repeated saving cannot push out older versions.
fn write_copy(root: &Path, project: &Path, source: &str) -> std::io::Result<()> {
    let folder = project_folder(root, project)?;
    std::fs::create_dir_all(&folder)?;
    let existing = copies(&folder)?;
    let newest = existing.first();
    if newest.is_some_and(|entry| read_copy(&entry.path).is_ok_and(|text| text == source)) {
        return Ok(());
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64);
    // Strictly increasing even if the clock steps backwards.
    let saved_ms = newest.map_or(now, |entry| now.max(entry.saved_ms.saturating_add(1)));
    file_dialog::write_atomic(&folder.join(format!("{saved_ms}.yaml")), source.as_bytes())?;
    for old in existing.iter().skip(MAX_COPIES - 1) {
        std::fs::remove_file(&old.path)?;
    }
    Ok(())
}

fn age(saved_ms: u64, now_ms: u64) -> String {
    match now_ms.saturating_sub(saved_ms) / 60_000 {
        0 => "alle minuutti sitten".into(),
        m @ 1..=59 => format!("{m} min sitten"),
        m @ 60..=1439 => format!("{} h sitten", m / 60),
        m => format!("{} pv sitten", m / 1440),
    }
}

fn line_field(field: LineField) -> &'static str {
    match field {
        LineField::Scene => "kohtaus",
        LineField::Speaker => "puhuja",
        LineField::Text => "teksti",
        LineField::Emotion => "tunne",
        LineField::Audio => "äänite",
        LineField::Timing => "ajoitus",
    }
}

fn shot_field(field: ShotField) -> &'static str {
    match field {
        ShotField::Scene => "kohtaus",
        ShotField::Dialogue => "vuorosanat",
        ShotField::Actions => "toiminnot",
        ShotField::Camera => "kamera",
        ShotField::Duration => "kesto",
        ShotField::Setting => "lavastus ja äänet",
    }
}

/// For example "Muutettu, siirretty: teksti, ajoitus".
fn heading(kind: ChangeKind, moved: bool, fields: Vec<&str>) -> String {
    let mut text = match kind {
        ChangeKind::Inserted => "Lisätty".to_owned(),
        ChangeKind::Removed => "Poistettu".to_owned(),
        ChangeKind::Changed if fields.is_empty() => "Siirretty".to_owned(),
        ChangeKind::Changed if moved => "Muutettu ja siirretty".to_owned(),
        ChangeKind::Changed => "Muutettu".to_owned(),
    };
    if !fields.is_empty() {
        text = format!("{text}: {}", fields.join(", "));
    }
    text
}

fn line_text(line: &Line) -> String {
    format!(
        "{} · rivi {} · {}: {}",
        line.scene_id, line.number, line.actor, line.text
    )
}

/// Scene id and scene-local time to show.
type Target = (String, f64);

/// Draw the changes. Returns the place the user asked to see.
fn changes_ui(ui: &mut egui::Ui, diff: &VersionDiff, can_show: bool) -> Option<Target> {
    let mut target = None;
    if diff.is_empty() {
        ui.label("Ei muutoksia valittuun tallennukseen verrattuna.");
        return None;
    }
    if diff.outside_scenes_changed {
        ui.label(
            "Myös hahmot, projektin asetukset, säännöt, klipit tai ääntämisohjeet ovat muuttuneet.",
        );
    }
    let mut show = |ui: &mut egui::Ui, name: String, place: Target| {
        if ui
            .add_enabled(can_show, egui::Button::new("Näytä"))
            .on_hover_text("Siirry tähän kohtaan Esikatselussa")
            .on_disabled_hover_text("Paina ensin Tarkista")
            .named(name)
            .clicked()
        {
            target = Some(place);
        }
    };
    ui.strong(format!("Vuorosanat: {} muutosta", diff.lines.len()));
    for LineChange {
        kind,
        old,
        new,
        moved,
        fields,
    } in &diff.lines
    {
        let fields = fields.iter().copied().map(line_field).collect();
        ui.label(heading(*kind, *moved, fields));
        if let Some(old) = old {
            ui.weak(format!("Ennen: {}", line_text(old)));
        }
        if let Some(new) = new {
            ui.label(format!("Nyt: {}", line_text(new)));
            let name = format!("Näytä rivi {} kohtauksessa {}", new.number, new.scene_id);
            show(ui, name, (new.scene_id.clone(), new.at));
        }
        ui.separator();
    }
    ui.strong(format!("Otokset: {} muutosta", diff.shots.len()));
    for ShotChange {
        kind,
        old,
        new,
        moved,
        fields,
    } in &diff.shots
    {
        let fields = fields.iter().copied().map(shot_field).collect();
        ui.label(heading(*kind, *moved, fields));
        if let Some(old) = old {
            ui.weak(format!("Ennen: otos {}", old.id));
        }
        if let Some(new) = new {
            ui.label(format!("Nyt: otos {}", new.id));
            let name = format!("Näytä otos {}", new.id);
            show(ui, name, (new.scene_id.clone(), new.start));
        }
        ui.separator();
    }
    target
}

impl Studio {
    /// Copy the screenplay that was just saved into the local history.
    pub(crate) fn remember_save(&mut self) {
        self.save_history.record(&self.script_path, &self.source);
    }

    pub(crate) fn save_history_ui(&mut self, ui: &mut egui::Ui) {
        let target = egui::CollapsingHeader::new("Aiemmat tallennukset")
            .show(ui, |ui| self.save_history_contents(ui))
            .body_returned
            .flatten();
        if let Some(target) = target {
            self.show_place(target);
        }
    }

    fn save_history_contents(&mut self, ui: &mut egui::Ui) -> Option<Target> {
        ui.weak(format!(
            "Jokaisesta tallennuksesta säilyy tällä koneella kopio käsikirjoituksesta, enintään {MAX_COPIES} projektia kohti. Vertailu koskee vain käsikirjoitusta."
        ));
        if self.save_history.failed {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                "Viimeisin tallennus onnistui, mutta sen kopiota ei saatu historiaan.",
            );
        }
        let entries = self.save_history.entries(&self.script_path).to_vec();
        let history = &mut self.save_history;
        if entries.is_empty() {
            ui.label("Aiempia tallennuksia ei vielä ole.");
            return None;
        }
        let chosen = history
            .chosen
            .filter(|ms| entries.iter().any(|entry| entry.saved_ms == *ms))
            .unwrap_or_else(|| {
                // The newest copy usually equals what is open, so start from
                // the newest one that differs.
                entries
                    .iter()
                    .find(|entry| read_copy(&entry.path).is_ok_and(|text| text != self.source))
                    .unwrap_or(&entries[0])
                    .saved_ms
            });
        history.chosen = Some(chosen);
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64);
        let label = |ms: u64| {
            let number = entries.iter().position(|e| e.saved_ms == ms).unwrap_or(0);
            format!("Tallennus {} · {}", entries.len() - number, age(ms, now))
        };
        egui::ComboBox::from_id_salt("save_history_version")
            .selected_text(label(chosen))
            .show_ui(ui, |ui| {
                for entry in &entries {
                    ui.selectable_value(
                        &mut history.chosen,
                        Some(entry.saved_ms),
                        label(entry.saved_ms),
                    );
                }
            })
            .named("Vertailtava tallennus");
        let chosen = history.chosen?;
        if history
            .compared
            .as_ref()
            .is_none_or(|(ms, source, _)| *ms != chosen || *source != self.source)
        {
            let result = entries
                .iter()
                .find(|entry| entry.saved_ms == chosen)
                .ok_or_else(|| "Tallennusta ei löydy.".to_owned())
                .and_then(|entry| {
                    read_copy(&entry.path)
                        .map_err(|e| format!("kopion lukeminen: {}", file_dialog::io_error(&e)))
                })
                .and_then(|old| {
                    compare_versions(&old, &self.source)
                        .map_err(|e| fi_errors::localize(&e.to_string()))
                });
            history.compared = Some((chosen, self.source.clone(), result));
        }
        let can_show = self.script.is_some() && !self.busy && !self.export_busy;
        match &history.compared {
            Some((_, _, Ok(diff))) => {
                egui::ScrollArea::vertical()
                    .id_salt("save_history_changes")
                    .max_height(360.0)
                    .show(ui, |ui| changes_ui(ui, diff, can_show))
                    .inner
            }
            Some((_, _, Err(error))) => {
                ui.label(format!("Vertailua ei voi tehdä: {error}"));
                None
            }
            None => None,
        }
    }

    /// Open the preview at a scene and time of the current screenplay.
    fn show_place(&mut self, (scene_id, at): Target) {
        let Some(index) = self
            .script
            .as_ref()
            .and_then(|script| script.scenes.iter().position(|scene| scene.id == scene_id))
        else {
            self.status = "Kohtausta ei löydy. Paina Tarkista ja yritä uudelleen.".into();
            return;
        };
        self.stop_playback();
        if index != self.scene_index {
            self.scene_index = index;
            self.reset_scene();
        }
        self.set_stage(shell::Stage::Preview);
        self.playhead = at;
        if let Some(clock) = &mut self.scene_transport {
            let _ = clock.seek_seconds(at);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Folder(PathBuf);
    impl Folder {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!(
                "kilsat-save-history-{name}-{}-{}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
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

    fn texts(history: &mut History, project: &str) -> Vec<String> {
        history
            .entries(project)
            .iter()
            .map(|entry| read_copy(&entry.path).unwrap())
            .collect()
    }

    #[test]
    fn keeps_the_newest_ten_copies_of_each_project() {
        let folder = Folder::new("limit");
        let project = folder.0.join("a.yaml");
        let other = folder.0.join("b.yaml");
        std::fs::write(&project, "a").unwrap();
        std::fs::write(&other, "b").unwrap();
        let project = project.to_str().unwrap();
        let mut history = History {
            root: Some(folder.0.join("history")),
            ..Default::default()
        };
        history.record(other.to_str().unwrap(), "other");
        for n in 0..13 {
            history.record(project, &format!("version {n}"));
            history.record(project, &format!("version {n}"));
        }
        assert!(!history.failed);
        let expected: Vec<String> = (3..13).rev().map(|n| format!("version {n}")).collect();
        assert_eq!(texts(&mut history, project), expected);
        assert_eq!(texts(&mut history, other.to_str().unwrap()), ["other"]);
    }

    #[test]
    fn a_save_adds_a_copy_and_a_broken_history_never_fails_it() {
        let folder = Folder::new("save");
        let file = folder.0.join("jakso.yaml");
        let mut studio = Studio::default();
        studio.script_path = file.to_str().unwrap().into();
        studio.save_history.root = Some(folder.0.join("history"));
        assert!(studio.save_script());
        let project = studio.script_path.clone();
        assert_eq!(
            texts(&mut studio.save_history, &project),
            [studio.source.clone()]
        );

        // A file where the history folder should be.
        let blocked = folder.0.join("blocked");
        std::fs::write(&blocked, "").unwrap();
        studio.save_history.root = Some(blocked);
        studio.source.push('\n');
        assert!(studio.save_script());
        assert!(studio.save_history.failed);
        assert!(!studio.has_unsaved_changes());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), studio.source);
    }

    #[test]
    fn without_a_data_folder_nothing_is_stored() {
        assert!(Studio::default().save_history.root.is_none());
    }

    #[test]
    fn the_panel_compares_and_shows_a_changed_place() {
        let folder = Folder::new("panel");
        let mut studio = Studio::default();
        studio.validate();
        studio.script_path = folder.0.join("jakso.yaml").to_str().unwrap().into();
        studio.save_history.root = Some(folder.0.join("history"));
        assert!(studio.save_script());
        let ctx = egui::Context::default();
        let draw = |studio: &mut Studio| {
            let _ = ctx.run(Default::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    studio.save_history_contents(ui);
                });
            });
        };
        draw(&mut studio);
        let Some((_, _, Ok(diff))) = &studio.save_history.compared else {
            panic!("no comparison");
        };
        assert!(diff.is_empty());

        let scene = studio.script.as_ref().unwrap().scenes[0].id.clone();
        studio.show_place((scene, 1.0));
        assert_eq!(studio.stage, shell::Stage::Preview);
        assert_eq!(studio.playhead, 1.0);
    }
}
