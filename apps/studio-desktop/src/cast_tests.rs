use super::*;
use motion_library::character_builder::{Body, Recipe};

struct Folder(PathBuf);
impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "koeta-cast-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }
    fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn slim() -> Recipe {
    Recipe {
        body: Body::Slim,
        ..Default::default()
    }
}

fn studio() -> Studio {
    let mut studio = Studio::default();
    studio.validate();
    studio
}

fn set_voice(studio: &mut Studio, actor: &str, preset: &str) {
    let mut voice = studio.script.as_ref().unwrap().characters[actor]
        .voice
        .clone()
        .unwrap_or(motion_script::VoiceConfig {
            provider: "kokoro".into(),
            preset: String::new(),
            language: "en-us".into(),
            speed: 1.0,
        });
    voice.preset = preset.into();
    let source = motion_script::apply_voice(&studio.source, actor, Some(voice));
    studio.apply_structure(source);
    assert_eq!(preset_of(studio, actor), preset, "{}", studio.status);
}

fn preset_of(studio: &Studio, actor: &str) -> String {
    studio.script.as_ref().unwrap().characters[actor]
        .voice
        .as_ref()
        .unwrap()
        .preset
        .clone()
}

fn character(studio: &Studio, id: &str) -> Character {
    studio.script.as_ref().unwrap().characters[id].clone()
}

fn recipe_of(studio: &Studio, id: &str) -> Option<Recipe> {
    studio
        .character_builder
        .recipes_for(studio.script.as_ref().unwrap())
        .get(id)
        .copied()
}

/// An episode with a built character `AINO` and its own voices.
fn first_episode() -> Studio {
    let mut studio = studio();
    studio.add_built_character("AINO", &slim());
    set_voice(&mut studio, "AINO", "af_bella");
    set_voice(&mut studio, "EMMA", "am_michael");
    studio
}

#[test]
fn cast_is_reused_with_ids_voices_and_recipe_as_one_undo_step() {
    let folder = Folder::new("reuse");
    let mut first = first_episode();
    let cast = folder.file("näyttelijät.kilsat");
    first.save_cast(&cast);
    assert!(cast.is_file(), "{}", first.status);

    let mut second = studio();
    let before = second.source.clone();
    let events = second.script.as_ref().unwrap().scenes[0].events.clone();
    second.import_cast(&cast);

    assert!(
        second.status.starts_with("Näyttelijät tuotu."),
        "{}",
        second.status
    );
    for id in ["AINO", "EMMA"] {
        assert_eq!(character(&second, id), character(&first, id));
    }
    // Lines written for an id keep working.
    assert_eq!(second.script.as_ref().unwrap().scenes[0].events, events);
    assert_eq!(recipe_of(&second, "AINO"), Some(slim()));

    // The second episode saves and reopens with the same cast.
    let saved = folder.file("jakso2.kilsat");
    assert!(
        second.save_as(saved.to_string_lossy().into_owned()),
        "{}",
        second.status
    );
    let reopened = motion_project::load(&saved).unwrap();
    assert_eq!(reopened.source, second.source);
    assert_eq!(reopened.character_recipes.get("AINO"), Some(&slim()));

    let merged = second.source.clone();
    second.undo_edit(false);
    assert_eq!(second.source, before);
    assert_eq!(recipe_of(&second, "AINO"), None);
    second.undo_edit(true);
    assert_eq!(second.source, merged);
    assert_eq!(recipe_of(&second, "AINO"), Some(slim()));
}

#[test]
fn saving_again_keeps_the_earlier_cast_and_old_episodes() {
    let folder = Folder::new("versions");
    let mut first = first_episode();
    let episode = folder.file("jakso1.kilsat");
    assert!(first.save_as(episode.to_string_lossy().into_owned()));
    let episode_bytes = std::fs::read(&episode).unwrap();

    let cast = folder.file("näyttelijät.kilsat");
    first.save_cast(&cast);
    let original = std::fs::read(&cast).unwrap();
    // An unchanged cast adds no version.
    first.save_cast(&cast);
    let version = folder.file("näyttelijät (versio 1).kilsat");
    assert!(!version.exists());

    // A second episode changes the voice and replaces the shared cast.
    let mut second = studio();
    second.import_cast(&cast);
    set_voice(&mut second, "AINO", "af_sky");
    second.save_cast(&cast);
    assert!(second.status.contains("versio 1"), "{}", second.status);
    assert_eq!(std::fs::read(&version).unwrap(), original);

    // The old episode is untouched and opens with its own voices and ids.
    assert_eq!(std::fs::read(&episode).unwrap(), episode_bytes);
    let mut old = studio();
    old.open_path(episode.to_string_lossy().into_owned());
    assert_eq!(old.source, first.source, "{}", old.status);
    assert_eq!(preset_of(&old, "AINO"), "af_bella");

    // Both cast versions can still be brought in.
    for (path, preset) in [(&version, "af_bella"), (&cast, "af_sky")] {
        let mut third = studio();
        third.import_cast(path);
        assert_eq!(preset_of(&third, "AINO"), preset, "{}", third.status);
    }
}

#[test]
fn an_episode_is_never_overwritten_by_a_cast() {
    let folder = Folder::new("no-overwrite");
    let mut studio = first_episode();
    let episode = folder.file("jakso.kilsat");
    assert!(studio.save_as(episode.to_string_lossy().into_owned()));
    let bytes = std::fs::read(&episode).unwrap();
    studio.save_cast(&episode);
    assert!(studio.status.contains("ei korvata"), "{}", studio.status);
    assert_eq!(std::fs::read(&episode).unwrap(), bytes);
}

#[test]
fn replacing_a_built_character_keeps_each_recipe_through_undo() {
    let folder = Folder::new("recipes");
    let cast = folder.file("cast.kilsat");
    first_episode().save_cast(&cast);

    let mut second = studio();
    second.add_built_character("AINO", &Recipe::default());
    second.import_cast(&cast);
    assert_eq!(
        recipe_of(&second, "AINO"),
        Some(slim()),
        "{}",
        second.status
    );
    second.undo_edit(false);
    assert_eq!(recipe_of(&second, "AINO"), Some(Recipe::default()));
    second.undo_edit(true);
    assert_eq!(recipe_of(&second, "AINO"), Some(slim()));
}

#[test]
fn a_whole_episode_can_be_the_source_and_own_spoken_forms_win() {
    let folder = Folder::new("episode-source");
    let mut first = first_episode();
    let mut script = motion_script::parse(&first.source).unwrap();
    script
        .pronunciations
        .insert("aino".into(), "say: Eye no".into());
    script
        .pronunciations
        .insert("rane".into(), "say: Ra neh".into());
    first.apply_structure(motion_script::to_source(&script));
    let episode = folder.file("jakso1.kilsat");
    assert!(first.save_as(episode.to_string_lossy().into_owned()));

    let mut second = studio();
    let mut own = motion_script::parse(&second.source).unwrap();
    own.pronunciations.insert("aino".into(), "say: I no".into());
    second.apply_structure(motion_script::to_source(&own));
    second.import_cast(&episode);
    let words = &second.script.as_ref().unwrap().pronunciations;
    assert_eq!(words["aino"], "say: I no", "{}", second.status);
    assert_eq!(words["rane"], "say: Ra neh");
    assert!(second.status.contains("aino"), "{}", second.status);
    assert_eq!(character(&second, "AINO"), character(&first, "AINO"));

    // Importing the same cast again changes nothing.
    let source = second.source.clone();
    second.import_cast(&episode);
    assert_eq!(second.source, source);
    assert!(second.status.contains("jo samat"), "{}", second.status);
}

#[test]
fn image_characters_and_unreadable_files_are_refused() {
    let studio = first_episode();
    let mut script = motion_script::parse(&studio.source).unwrap();
    let rig = script
        .characters
        .get_mut("AINO")
        .unwrap()
        .rig
        .as_mut()
        .unwrap();
    rig.parts[0].texture = Some(motion_rig::PartTextureDefinition {
        asset: "kuva".into(),
        uv: [0.0, 0.0, 1.0, 1.0],
    });
    let error = cast_project(&script, Default::default()).unwrap_err();
    assert!(error.contains("AINO"), "{error}");
    let error = merge(&studio.source, &script, 0).err().unwrap();
    assert!(error.contains("Kuvatiedostoihin"), "{error}");

    let folder = Folder::new("broken");
    let broken = folder.file("rikki.kilsat");
    std::fs::write(&broken, b"ei projekti").unwrap();
    let mut second = self::studio();
    let before = second.source.clone();
    second.import_cast(&broken);
    assert_eq!(second.source, before);
    assert!(
        second.status.contains("Näyttelijöitä ei tuotu"),
        "{}",
        second.status
    );
}

fn found(studio: &Studio) -> Vec<(String, motion_script::CastAspect, bool)> {
    studio
        .cast_differences()
        .into_iter()
        .map(|d| (d.actor.clone(), d.aspect, d.intentional()))
        .collect()
}

#[test]
fn continuity_reports_changes_and_an_exception_is_one_undo_step_that_persists() {
    use motion_script::CastAspect::{Appearance, Voice};
    let folder = Folder::new("continuity");
    let cast = folder.file("näyttelijät.kilsat");
    first_episode().save_cast(&cast);

    let mut second = studio();
    second.import_cast(&cast);
    second.check_cast(&cast);
    assert_eq!(found(&second), vec![], "{}", second.status);

    // A new costume and a new voice.
    let dressed = character_builder_panel::dress_in_source(
        &second.source,
        "AINO",
        &Recipe {
            top_color: [10, 200, 10],
            ..slim()
        },
    )
    .unwrap();
    second.apply_structure(Ok(dressed));
    second.character_builder.remember(
        "AINO",
        Recipe {
            top_color: [10, 200, 10],
            ..slim()
        },
    );
    set_voice(&mut second, "EMMA", "af_sky");
    assert_eq!(
        found(&second),
        vec![
            ("AINO".into(), Appearance, false),
            ("EMMA".into(), Voice, false),
        ]
    );
    let message = second.cast_differences()[0].message.clone();
    assert!(message.contains("yläosan väri"), "{message}");

    // Accepting the costume leaves the voice warning, as one undo step.
    let before = second.source.clone();
    let costume = second.cast_differences()[0].clone();
    second.set_cast_exception(&costume, true);
    let marked = second.source.clone();
    assert_eq!(
        found(&second),
        vec![
            ("AINO".into(), Appearance, true),
            ("EMMA".into(), Voice, false),
        ],
        "{}",
        second.status
    );
    second.undo_edit(false);
    assert_eq!(second.source, before);
    second.undo_edit(true);
    assert_eq!(second.source, marked);

    // Saved in the ordinary format and still there after reopening.
    let saved = folder.file("jakso2.kilsat");
    assert!(second.save_as(saved.to_string_lossy().into_owned()));
    assert_eq!(
        motion_project::load(&saved).unwrap().source,
        second.source,
        "{}",
        second.status
    );
    let mut reopened = studio();
    reopened.open_path(saved.to_string_lossy().into_owned());
    reopened.check_cast(&cast);
    assert_eq!(found(&reopened), found(&second), "{}", reopened.status);

    // Withdrawing it warns again.
    let costume = reopened.cast_differences()[0].clone();
    reopened.set_cast_exception(&costume, false);
    assert!(!found(&reopened)[0].2, "{}", reopened.status);
}

#[test]
fn an_unreadable_cast_opens_no_continuity_check() {
    let folder = Folder::new("continuity-broken");
    let broken = folder.file("rikki.kilsat");
    std::fs::write(&broken, b"ei projekti").unwrap();
    let mut studio = studio();
    studio.check_cast(&broken);
    assert!(studio.cast_check.is_none());
    assert!(
        studio.status.contains("Jatkuvuutta ei voitu tarkistaa"),
        "{}",
        studio.status
    );
}
