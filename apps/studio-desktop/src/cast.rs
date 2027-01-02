//! Carry an episode's cast, with voices, to another episode (K27). A cast file
//! is an ordinary `.kilsat` project with one empty scene, so no new format is
//! involved, and any episode's `.kilsat` can be imported the same way.
//!
//! Character ids stay the same, so lines and moves already written for an id
//! keep working. Importing is one undo step and copies the characters: other
//! episodes never change. Saving over an earlier cast file first keeps it as
//! `<name> (versio N).kilsat`.
//!
//! The same file also serves as the series reference (K29): "Tarkista
//! jatkuvuus" lists where this episode's characters look or sound different,
//! and a difference can be marked intentional (`motion_script::compare_cast`).
use super::{character_builder_panel, file_dialog, status, Studio, MAX_SOURCE_BYTES};
use crate::a11y::Named;
use crate::file_dialog::Purpose;
use eframe::egui;
use motion_library::character_builder::{build_character, Recipe};
use motion_project::ProjectDocument;
use motion_script::{CastAspect, CastDifference, Character, Script};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Id of the only scene of a cast file; also how one is recognised.
const CAST_SCENE: &str = "nayttelijat";
const CAST_FILE: &str = "näyttelijät.kilsat";
const MAX_VERSIONS: u32 = 999;

/// Characters drawn from project image files cannot travel without the files.
fn refuse_textures<'a>(
    characters: impl Iterator<Item = (&'a String, &'a Character)>,
) -> Result<(), String> {
    let textured: Vec<&str> = characters
        .filter(|(_, c)| {
            c.rig
                .as_ref()
                .is_some_and(|rig| rig.image_assets().next().is_some())
        })
        .map(|(id, _)| id.as_str())
        .collect();
    if textured.is_empty() {
        return Ok(());
    }
    Err(format!(
        "Kuvatiedostoihin perustuvia hahmoja ei voi vielä siirtää jaksosta toiseen: {}.",
        textured.join(", ")
    ))
}

/// The cast file of `script`: every character, its builder recipe and the
/// spoken forms of words, which are part of how the voices sound.
fn cast_project(
    script: &Script,
    recipes: BTreeMap<String, Recipe>,
) -> Result<ProjectDocument, String> {
    if script.characters.is_empty() {
        return Err("Jaksossa ei ole vielä yhtään hahmoa.".into());
    }
    refuse_textures(script.characters.iter())?;
    let mut cast = script.clone();
    cast.animation_clips.clear();
    cast.rig_clips.clear();
    cast.rules = Default::default();
    cast.project.title = "Näyttelijät".into();
    cast.project.captions = None;
    cast.scenes = vec![motion_script::Scene {
        composition: Default::default(),
        background: None,
        id: CAST_SCENE.into(),
        duration: 1.0,
        events: Vec::new(),
    }];
    let source = motion_script::to_source(&cast).map_err(|e| e.to_string())?;
    let mut document = ProjectDocument::new(source).map_err(|e| e.to_string())?;
    document.character_recipes = recipes;
    Ok(document)
}

/// True for a file this module wrote. Only such a file is ever replaced, so a
/// cast can never be saved over an episode.
fn is_cast(document: &ProjectDocument) -> bool {
    document.assets.is_empty()
        && document.art == Default::default()
        && motion_script::parse(&document.source).is_ok_and(|script| {
            matches!(&script.scenes[..], [scene] if scene.id == CAST_SCENE && scene.events.is_empty())
        })
}

/// Copy the earlier cast next to `path` under the first free version number.
fn keep_version(path: &Path, bytes: &[u8]) -> Result<PathBuf, String> {
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or("Virheellinen tiedostonimi.")?;
    for number in 1..=MAX_VERSIONS {
        let version = path.with_file_name(format!("{stem} (versio {number}).kilsat"));
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&version)
        {
            Ok(mut file) => {
                use std::io::Write;
                return match file.write_all(bytes).and_then(|()| file.sync_all()) {
                    Ok(()) => Ok(version),
                    Err(error) => {
                        let _ = std::fs::remove_file(&version);
                        Err(file_dialog::io_error(&error))
                    }
                };
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(file_dialog::io_error(&error)),
        }
    }
    Err("Näyttelijätiedostolla on jo liian monta aiempaa versiota; valitse uusi nimi.".into())
}

/// Write `cast` to `path`. Returns where the earlier version went, if the
/// file held a different cast.
fn write_cast(path: &Path, cast: &ProjectDocument) -> Result<Option<PathBuf>, String> {
    let bytes = motion_project::encode(cast).map_err(|e| e.to_string())?;
    let mut kept = None;
    if path.exists() {
        if !motion_project::load(path).is_ok_and(|old| is_cast(&old)) {
            return Err(
                "Valittu tiedosto ei ole näyttelijätiedosto, joten sitä ei korvata. Anna uusi nimi."
                    .into(),
            );
        }
        let old = std::fs::read(path).map_err(|e| file_dialog::io_error(&e))?;
        if old == bytes {
            return Ok(None);
        }
        kept = Some(keep_version(path, &old)?);
    }
    file_dialog::write_atomic(path, &bytes).map_err(|e| file_dialog::io_error(&e))?;
    Ok(kept)
}

struct Merged {
    source: String,
    added: Vec<String>,
    updated: Vec<String>,
    /// Words the two episodes say differently; this episode's form stays.
    kept_words: Vec<String>,
}

/// `source` with the characters of `cast`. A character with the same id takes
/// the cast's look and voice and keeps its lines and moves; a new one appears
/// in scene `scene_index` in its own spot.
fn merge(source: &str, cast: &Script, scene_index: usize) -> Result<Merged, String> {
    let mut script = motion_script::parse(source).map_err(|e| e.to_string())?;
    if cast.characters.is_empty() {
        return Err("Tiedostossa ei ole yhtään hahmoa.".into());
    }
    refuse_textures(cast.characters.iter())?;
    let (mut added, mut updated, mut kept_words) = (Vec::new(), Vec::new(), Vec::new());
    let mut changed = false;
    for (word, spoken) in &cast.pronunciations {
        match script.pronunciations.get(word) {
            None => {
                script.pronunciations.insert(word.clone(), spoken.clone());
                changed = true;
            }
            Some(own) if own != spoken => kept_words.push(word.clone()),
            Some(_) => {}
        }
    }
    let mut new = Vec::new();
    for (id, character) in &cast.characters {
        match script.characters.get_mut(id) {
            Some(own) if own != character => {
                *own = character.clone();
                updated.push(id.clone());
                changed = true;
            }
            Some(_) => {}
            None => new.push((id, character)),
        }
    }
    let mut merged = if changed {
        motion_script::to_source_preserving(&script, source).map_err(|e| e.to_string())?
    } else {
        source.to_owned()
    };
    for (id, character) in new {
        merged = character_builder_panel::add_character_to_source(
            &merged,
            id,
            character.clone(),
            scene_index,
        )?;
        added.push(id.clone());
    }
    // The edits must also read back: events that the new look cannot perform
    // are reported here rather than after the change.
    motion_script::parse(&merged).map_err(|e| e.to_string())?;
    Ok(Merged {
        source: merged,
        added,
        updated,
        kept_words,
    })
}

/// The saved cast an open continuity check compares against.
pub(crate) struct Check {
    name: String,
    cast: Script,
    recipes: BTreeMap<String, Recipe>,
}

/// The builder choices that differ between two recipes, in Finnish.
fn changed_parts(own: &Recipe, cast: &Recipe) -> Vec<&'static str> {
    macro_rules! changed {
        ($($field:ident => $label:literal),+) => {
            [$((own.$field != cast.$field, $label)),+]
        };
    }
    changed!(
        body => "vartalo", height => "pituus", head => "pään muoto", head_size => "pään koko",
        hair => "hiukset", hair_color => "hiusten väri", eyes => "silmät", glasses => "silmälasit",
        facial_hair => "parta", skin_color => "ihon väri", top => "yläosa",
        top_color => "yläosan väri", legs => "alaosa", legs_color => "alaosan väri",
        shoe_color => "kenkien väri", hat => "päähine", neckwear => "kaulakoriste",
        accessory_color => "asusteiden väri"
    )
    .into_iter()
    .filter_map(|(differs, label)| differs.then_some(label))
    .collect()
}

impl Studio {
    /// Start comparing the episode with the cast (or episode) file at `path`.
    pub(crate) fn check_cast(&mut self, path: &Path) {
        let loaded = motion_project::load(path)
            .map_err(|e| e.to_string())
            .and_then(|file| {
                let cast = motion_script::parse(&file.source).map_err(|e| e.to_string())?;
                if cast.characters.is_empty() {
                    return Err("Tiedostossa ei ole yhtään hahmoa.".into());
                }
                Ok(Check {
                    name: path
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned(),
                    cast,
                    recipes: file.character_recipes,
                })
            });
        match loaded {
            Ok(check) => {
                self.cast_check = Some(check);
                let count = self.cast_differences().len();
                self.set_status(
                    format!("Jatkuvuus tarkistettu: {count} eroa näyttelijätiedostoon."),
                    status::Severity::Info,
                );
            }
            Err(error) => self.set_error(format!("Jatkuvuutta ei voitu tarkistaa: {error}")),
        }
    }

    /// Current differences, with the changed builder parts named when both
    /// looks come from the character builder.
    pub(crate) fn cast_differences(&self) -> Vec<CastDifference> {
        let (Some(check), Some(script)) = (&self.cast_check, &self.script) else {
            return Vec::new();
        };
        let mut found = motion_script::compare_cast(script, &check.cast, &self.source);
        if found.iter().any(|d| d.aspect == CastAspect::Appearance) {
            let own = self.character_builder.recipes_for(script);
            for difference in &mut found {
                let id = &difference.actor;
                if difference.aspect != CastAspect::Appearance {
                    continue;
                }
                // A recipe only describes a look that it still builds.
                let builds = |recipe: &Recipe, script: &Script| {
                    build_character(id, recipe)
                        .ok()
                        .is_some_and(|built| script.characters[id].rig.as_ref() == Some(&built))
                };
                let (Some(a), Some(b)) = (own.get(id), check.recipes.get(id)) else {
                    continue;
                };
                let parts = changed_parts(a, b);
                if !parts.is_empty() && builds(a, script) && builds(b, &check.cast) {
                    difference
                        .message
                        .push_str(&format!(" Muuttunut: {}.", parts.join(", ")));
                }
            }
        }
        found
    }

    /// Mark `difference` intentional, or withdraw that, as one undo step.
    pub(crate) fn set_cast_exception(&mut self, difference: &CastDifference, intentional: bool) {
        if !self.editing_idle() {
            return;
        }
        let source = if intentional {
            motion_script::allow_cast_difference(&self.source, difference)
        } else {
            motion_script::withdraw_cast_exception(
                &self.source,
                &difference.actor,
                difference.aspect,
            )
        };
        self.apply_structure(Ok(source.clone()));
        if self.source == source {
            let done = if intentional {
                "Ero merkitty tarkoitukselliseksi."
            } else {
                "Poikkeus poistettu."
            };
            self.set_status(
                format!("{done} Kumoa palauttaa edellisen."),
                status::Severity::Success,
            );
        }
    }

    pub(crate) fn cast_check_ui(&mut self, ui: &mut egui::Ui) {
        let Some(check) = &self.cast_check else {
            return;
        };
        let heading = format!("Jatkuvuus: vertailu tiedostoon {}", check.name);
        let compared = self.script.as_ref().map(|script| {
            script
                .characters
                .keys()
                .filter(|id| check.cast.characters.contains_key(*id))
                .count()
        });
        let differences = self.cast_differences();
        let mut close = false;
        let mut choice = None;
        ui.group(|ui| {
            ui.horizontal_wrapped(|ui| {
                ui.strong(heading);
                close = ui.button("Sulje tarkistus").clicked();
            });
            match compared {
                None => {
                    ui.label("Korjaa ensin käsikirjoituksen virheet.");
                }
                Some(0) => {
                    ui.label("Jaksossa ja tiedostossa ei ole yhtään samannimistä hahmoa.");
                }
                Some(count) if differences.is_empty() => {
                    ui.label(format!("Ei eroja ({count} hahmoa verrattu)."));
                }
                Some(_) => {}
            }
            for difference in &differences {
                let intentional = difference.intentional();
                let (mark, action) = if intentional {
                    ("Tarkoituksellinen", "Peru poikkeus")
                } else {
                    ("Varoitus", "Merkitse tarkoitukselliseksi")
                };
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!("{mark}. {}", difference.message));
                    let name = format!(
                        "{action}: {} {}",
                        difference.actor,
                        difference.aspect.label().to_lowercase()
                    );
                    if ui.button(action).named(name).clicked() {
                        choice = Some((difference.clone(), !intentional));
                    }
                });
            }
        });
        if let Some((difference, intentional)) = choice {
            self.set_cast_exception(&difference, intentional);
        }
        if close {
            self.cast_check = None;
        }
    }

    pub(crate) fn cast_buttons_ui(&mut self, ui: &mut egui::Ui) {
        if ui
            .button("Tallenna näyttelijät…")
            .on_hover_text("Tallentaa jakson hahmot ja niiden äänet tiedostoon toista jaksoa varten. Aiempi näyttelijätiedosto säilytetään versiona.")
            .clicked()
        {
            let folder = Path::new(&self.script_path).with_file_name(CAST_FILE);
            if let Some(path) = self.pick_cast(Purpose::SaveAs, &folder.to_string_lossy()) {
                self.save_cast(&path);
            }
        }
        if ui
            .button("Tuo näyttelijät…")
            .on_hover_text("Tuo hahmot ja äänet näyttelijätiedostosta tai toisen jakson projektista. Samanniminen hahmo päivittyy. Kumoa peruu koko tuonnin.")
            .clicked()
        {
            let current = self.script_path.clone();
            if let Some(path) = self.pick_cast(Purpose::Open, &current) {
                self.import_cast(&path);
            }
        }
        if ui
            .button("Tarkista jatkuvuus…")
            .on_hover_text(
                "Vertaa jakson hahmojen ulkoasua ja ääniä näyttelijätiedostoon. Ei muuta jaksoa.",
            )
            .clicked()
        {
            let folder = Path::new(&self.script_path).with_file_name(CAST_FILE);
            if let Some(path) = self.pick_cast(Purpose::Open, &folder.to_string_lossy()) {
                self.check_cast(&path);
            }
        }
    }

    fn pick_cast(&mut self, purpose: Purpose, current: &str) -> Option<PathBuf> {
        let Some(picker) = self.file_picker else {
            self.set_error("Näyttelijöiden tallennus ja tuonti tarvitsevat macOS-sovelluksen tiedostovalitsimen.");
            return None;
        };
        picker(purpose, current)
    }

    pub(crate) fn save_cast(&mut self, path: &Path) {
        let result = motion_script::parse(&self.source)
            .map_err(|e| e.to_string())
            .and_then(|script| {
                let recipes = self.character_builder.recipes_for(&script);
                let cast = cast_project(&script, recipes)?;
                Ok((script.characters.len(), write_cast(path, &cast)?))
            });
        match result {
            Ok((count, kept)) => {
                let earlier = kept
                    .as_deref()
                    .and_then(Path::file_name)
                    .map(|name| format!(" Aiempi versio: {}.", name.to_string_lossy()))
                    .unwrap_or_default();
                self.set_status(
                    format!("Näyttelijät tallennettu ({count} hahmoa).{earlier}"),
                    status::Severity::Success,
                );
            }
            Err(error) => self.set_error(format!("Näyttelijöitä ei tallennettu: {error}")),
        }
    }

    pub(crate) fn import_cast(&mut self, path: &Path) {
        if !self.editing_idle() {
            return;
        }
        let result = motion_project::load(path)
            .map_err(|e| e.to_string())
            .and_then(|file| {
                let cast = motion_script::parse(&file.source).map_err(|e| e.to_string())?;
                let merged = merge(&self.source, &cast, self.scene_index)?;
                if merged.source.len() > MAX_SOURCE_BYTES {
                    return Err("Tuonti ylittää käsikirjoituksen 256 KiB:n kokorajan.".into());
                }
                let attached = file.art.layers.iter().any(|layer| {
                    layer
                        .attachment
                        .as_ref()
                        .is_some_and(|actor| cast.characters.contains_key(actor))
                });
                Ok((file, cast, merged, attached))
            });
        let (file, cast, merged, attached) = match result {
            Ok(ready) => ready,
            Err(error) => return self.set_error(format!("Näyttelijöitä ei tuotu: {error}")),
        };
        if merged.source == self.source {
            return self.set_status("Jakson näyttelijät ovat jo samat.", status::Severity::Info);
        }
        self.apply_structure(Ok(merged.source.clone()));
        if self.source != merged.source {
            // `apply_structure` has said why, for example artwork that follows
            // a bone the new look does not have.
            return;
        }
        for id in merged.added.iter().chain(&merged.updated) {
            match (file.character_recipes.get(id), &cast.characters[id].rig) {
                (Some(recipe), _) => self.character_builder.remember(id, *recipe),
                (None, Some(rig)) => self.character_builder.disown(id, rig.clone()),
                (None, None) => {}
            }
        }
        let mut message = String::from("Näyttelijät tuotu.");
        for (label, ids) in [
            ("Lisätty", &merged.added),
            ("Päivitetty", &merged.updated),
            ("Tämän jakson ääntämys säilyi", &merged.kept_words),
        ] {
            if !ids.is_empty() {
                message.push_str(&format!(" {label}: {}.", ids.join(", ")));
            }
        }
        if attached {
            message.push_str(" Hahmoihin kiinnitetyt kuvitustasot eivät siirry.");
        }
        message.push_str(" Kumoa palauttaa edelliset.");
        self.set_status(message, status::Severity::Success);
    }
}

#[cfg(test)]
#[path = "cast_tests.rs"]
mod tests;
