//! World-location panel. Lists the library locations that carry a `world`
//! (`Manifest.world`), shows what the chosen one derives to and carries its
//! lights into the scene artwork as one undoable artwork transaction.
//!
//! Loading a library reads many files, so it runs on a short-lived worker
//! thread; the UI thread only polls the result. The lights are the ones the
//! assembler adds (`WorldModel::derive`); they are re-keyed per scene because
//! light ids are unique in a project's artwork.
//!
//! Not included: weather. `motion_art::weather` is a pure, seek-safe function
//! of time, but the artwork `Document` has no field that holds time-varying
//! particles or clouds and the renderer has no weather pass, so a deterministic
//! document-level test is not possible without a new artwork type.
use crate::a11y::Named;
use crate::art_editor::Editor as ArtEditor;
use crate::file_dialog::{Picker, Purpose};
use eframe::egui;
use motion_art::{Document, Light};
use motion_library::library::{Library, Policy};
use motion_library::world::WorldModel;
use std::path::{Path, PathBuf};
use std::sync::mpsc;

/// Prefix of the light ids this panel owns inside a scene.
const LIGHT_PREFIX: &str = "world/";

/// One library location with a world model, as listed in the panel.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Location {
    pub id: String,
    pub name: String,
    pub world: WorldModel,
    pub summary: Summary,
}

/// What a world derives to, computed off the UI thread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Summary {
    pub width: u32,
    pub height: u32,
    pub zones: usize,
    pub openings: usize,
    pub entities: usize,
    pub lights: usize,
}

/// Finnish one-line description of a derived world.
pub(crate) fn summary_text(s: &Summary) -> String {
    format!(
        "{} × {} yksikköä: {} aluetta, {} aukkoa, {} esinettä, {} valoa",
        s.width, s.height, s.zones, s.openings, s.entities, s.lights
    )
}

/// Load a pack and list its world locations in id order. Pure and
/// synchronous: callers run it on a worker.
pub(crate) fn list_locations(pack_root: &Path) -> Result<Vec<Location>, String> {
    let (library, _warnings) = Library::load(pack_root, Policy::Authoring)
        .map_err(|e| crate::fi_errors::localize(&e.to_string()))?;
    let mut found = Vec::new();
    for manifest in library.iter() {
        let Some(world) = &manifest.world else {
            continue;
        };
        let view = world.derive("preview").map_err(|e| {
            format!(
                "{}: {}",
                manifest.id,
                crate::fi_errors::localize(&e.to_string())
            )
        })?;
        found.push(Location {
            id: manifest.id.clone(),
            name: manifest.name.clone(),
            summary: Summary {
                width: world.width.round() as u32,
                height: world.height.round() as u32,
                zones: world.zones.len(),
                openings: world.openings.len(),
                entities: world.entities.len(),
                lights: view.document.lights.len(),
            },
            world: world.clone(),
        });
    }
    found.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(found)
}

/// The lights the location contributes to `scene_id`, with ids unique per scene.
pub(crate) fn scene_lights(world: &WorldModel, scene_id: &str) -> Result<Vec<Light>, String> {
    let view = world
        .derive(scene_id)
        .map_err(|e| crate::fi_errors::localize(&e.to_string()))?;
    Ok(view
        .document
        .lights
        .into_iter()
        .map(|mut light| {
            let tail = light.id.strip_prefix(LIGHT_PREFIX).unwrap_or(&light.id);
            light.id = format!("{LIGHT_PREFIX}{scene_id}/{tail}");
            light
        })
        .collect())
}

/// A copy of `art` whose `scene_id` carries exactly the location's lights;
/// earlier world lights of that scene are replaced, other lights are kept.
pub(crate) fn with_world_lights(
    art: &Document,
    scene_id: &str,
    world: &WorldModel,
) -> Result<Document, String> {
    let mut next = art.clone();
    next.lights
        .retain(|l| !(l.scene_id == scene_id && l.id.starts_with(LIGHT_PREFIX)));
    next.lights.extend(scene_lights(world, scene_id)?);
    next.validate()
        .map_err(|e| crate::fi_errors::localize(&e.to_string()))?;
    Ok(next)
}

type LoadResult = Result<Vec<Location>, String>;

#[derive(Default)]
pub(crate) struct WorldPanel {
    /// Basic use: choose the library folder instead of typing it.
    pub(crate) picker: Option<Picker>,
    path: String,
    locations: Vec<Location>,
    selected: usize,
    loading: Option<mpsc::Receiver<LoadResult>>,
    status: Option<(bool, String)>,
}

impl WorldPanel {
    /// Start loading `path` on a worker thread (one load at a time).
    pub(crate) fn start_load(&mut self, path: PathBuf) {
        if self.loading.is_some() {
            return;
        }
        let (tx, rx) = mpsc::sync_channel(1);
        std::thread::spawn(move || {
            let _ = tx.send(list_locations(&path));
        });
        self.loading = Some(rx);
        self.status = None;
    }

    /// Collect a finished load; true while one is still running.
    pub(crate) fn poll(&mut self) -> bool {
        let Some(rx) = &self.loading else {
            return false;
        };
        match rx.try_recv() {
            Ok(result) => {
                self.loading = None;
                match result {
                    Ok(locations) => {
                        self.status = Some((
                            true,
                            if locations.is_empty() {
                                "Kirjastossa ei ole maailmapaikkoja.".into()
                            } else {
                                format!("Löytyi {} maailmapaikkaa.", locations.len())
                            },
                        ));
                        self.selected = 0;
                        self.locations = locations;
                    }
                    Err(error) => {
                        self.locations.clear();
                        self.status = Some((false, error));
                    }
                }
                false
            }
            Err(mpsc::TryRecvError::Empty) => true,
            Err(mpsc::TryRecvError::Disconnected) => {
                self.loading = None;
                self.status = Some((false, "Kirjaston lataus keskeytyi.".into()));
                false
            }
        }
    }

    pub(crate) fn ui(
        &mut self,
        ui: &mut egui::Ui,
        art: &mut Document,
        scene_id: &str,
        editor: &mut ArtEditor,
    ) {
        let busy = self.poll();
        egui::CollapsingHeader::new("Maailmapaikka")
            .default_open(false)
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if let Some(picker) = self.picker {
                        if ui.button("Valitse kirjastokansio…").clicked() {
                            if let Some(folder) = picker(Purpose::Folder, &self.path) {
                                self.path = folder.to_string_lossy().into_owned();
                            }
                        }
                        if !self.path.is_empty() {
                            ui.label(crate::projects::file_name(Path::new(&self.path)));
                        }
                    } else {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.path).hint_text("Kirjastokansio"),
                        )
                        .named("Kirjastokansio");
                    }
                    let load = egui::Button::new("Lataa paikat");
                    if ui
                        .add_enabled(!busy && !self.path.trim().is_empty(), load)
                        .clicked()
                    {
                        self.start_load(PathBuf::from(self.path.trim()));
                    }
                });
                if busy {
                    ui.spinner();
                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
                }
                if let Some(location) = self.locations.get(self.selected).cloned() {
                    egui::ComboBox::from_id_salt("world-location")
                        .selected_text(&location.name)
                        .show_ui(ui, |ui| {
                            for (index, l) in self.locations.iter().enumerate() {
                                ui.selectable_value(&mut self.selected, index, &l.name);
                            }
                        })
                        .named("Maailmapaikka");
                    ui.small(summary_text(&location.summary));
                    if ui.button("Käytä paikan valot kohtauksessa").clicked() {
                        match with_world_lights(art, scene_id, &location.world) {
                            Ok(next) => {
                                editor.commit(art, next);
                                self.status = Some(match editor.error.clone() {
                                    Some(error) => (false, error),
                                    None => (
                                        true,
                                        "Paikan valot lisätty kohtaukseen. Kumoa palauttaa edellisen."
                                            .into(),
                                    ),
                                });
                            }
                            Err(error) => self.status = Some((false, error)),
                        }
                    }
                    ui.small("Vain valot siirretään; paikan kuvaa ei lisätä taustaksi. Sää ei ole mukana.");
                }
                if let Some((ok, status)) = &self.status {
                    let color = if *ok {
                        ui.visuals().weak_text_color()
                    } else {
                        ui.visuals().warn_fg_color
                    };
                    ui.colored_label(color, status);
                }
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pack() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/world-server-room")
    }

    #[test]
    fn lists_only_world_locations_with_a_summary() {
        let found = list_locations(&pack()).unwrap();
        assert_eq!(found.len(), 1, "{found:?}");
        let s = &found[0].summary;
        assert!(s.zones > 0 && s.entities > 0 && s.lights > 0, "{s:?}");
        assert!(summary_text(s).contains("valoa"));
        // A pack without worlds lists nothing; a missing folder is an error.
        let none = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/stick-studio");
        assert!(list_locations(&none).unwrap().is_empty());
        assert!(list_locations(&pack().join("puuttuu")).is_err());
    }

    #[test]
    fn world_lights_are_scoped_replaced_and_deterministic() {
        let world = list_locations(&pack()).unwrap().remove(0).world;
        let base = Document::default();
        let a = with_world_lights(&base, "s1", &world).unwrap();
        assert!(!a.lights.is_empty());
        assert!(a.lights.iter().all(|l| l.scene_id == "s1"));
        // Applying twice replaces rather than duplicates.
        assert_eq!(with_world_lights(&a, "s1", &world).unwrap(), a);
        // A second scene gets its own ids; the first scene is untouched.
        let b = with_world_lights(&a, "s2", &world).unwrap();
        assert_eq!(b.lights.len(), 2 * a.lights.len());
        assert_eq!(
            b.lights.iter().filter(|l| l.scene_id == "s1").count(),
            a.lights.len()
        );
        // Unrelated lights survive.
        let mut own = a.clone();
        own.lights[0].id = "mine".into();
        let c = with_world_lights(&own, "s1", &world).unwrap();
        assert!(c.lights.iter().any(|l| l.id == "mine"));
    }

    #[test]
    fn lights_commit_through_the_editor_and_undo() {
        let world = list_locations(&pack()).unwrap().remove(0).world;
        let mut studio = crate::Studio::default();
        studio.validate();
        studio.project_document =
            Some(motion_project::ProjectDocument::new(studio.source.clone()).unwrap());
        studio.mark_saved();
        let scene = studio.script.as_ref().unwrap().scenes[0].id.clone();
        let document = studio.project_document.as_mut().unwrap();
        let next = with_world_lights(&document.art, &scene, &world).unwrap();
        studio.art_editor.commit(&mut document.art, next);
        studio.record_art_transaction();
        assert!(!studio
            .project_document
            .as_ref()
            .unwrap()
            .art
            .lights
            .is_empty());
        assert!(studio.has_unsaved_changes());
        assert!(studio.history.can_undo());
    }

    #[test]
    fn loading_runs_on_a_worker_and_reports_errors() {
        let mut panel = WorldPanel::default();
        panel.start_load(pack());
        let mut spins = 0;
        while panel.poll() {
            spins += 1;
            assert!(spins < 5000, "load did not finish");
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert_eq!(panel.locations.len(), 1);
        panel.start_load(pack().join("puuttuu"));
        while panel.poll() {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert!(panel.locations.is_empty());
        assert!(matches!(panel.status, Some((false, _))));
    }
}
