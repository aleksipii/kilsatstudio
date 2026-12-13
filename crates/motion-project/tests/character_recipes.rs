//! Character builder recipes are saved as format version 3 only when present;
//! projects without them stay version 2 byte for byte and load unchanged.
use motion_library::character_builder::{Hair, Recipe};
use motion_project::{
    decode, encode, Error, ProjectDocument, FORMAT_VERSION, RECIPES_FORMAT_VERSION,
};

const SOURCE: &str = include_str!("../../../examples/hello-emma.yaml");

fn saved_version(bytes: &[u8]) -> u64 {
    serde_json::from_slice::<serde_json::Value>(bytes).unwrap()["format_version"]
        .as_u64()
        .unwrap()
}

fn with_recipe() -> ProjectDocument {
    let mut document = ProjectDocument::new(SOURCE).unwrap();
    let recipe = Recipe {
        hair: Hair::Long,
        skin_color: [10, 20, 30],
        ..Recipe::default()
    };
    document.character_recipes.insert("EMMA".into(), recipe);
    document
}

#[test]
fn a_project_without_recipes_is_unchanged_version_2() {
    let document = ProjectDocument::new(SOURCE).unwrap();
    let bytes = encode(&document).unwrap();
    assert_eq!(saved_version(&bytes), u64::from(FORMAT_VERSION));
    assert!(!String::from_utf8_lossy(&bytes).contains("character_recipes"));
    assert!(decode(&bytes).unwrap().character_recipes.is_empty());
}

#[test]
fn recipes_round_trip_as_version_3() {
    let original = with_recipe();
    assert_eq!(original.saved_format_version(), RECIPES_FORMAT_VERSION);
    let bytes = encode(&original).unwrap();
    assert_eq!(saved_version(&bytes), u64::from(RECIPES_FORMAT_VERSION));
    let loaded = decode(&bytes).unwrap();
    assert_eq!(loaded.format_version, FORMAT_VERSION);
    assert_eq!(loaded.character_recipes, original.character_recipes);
}

#[test]
fn recipes_in_a_version_2_file_are_rejected() {
    let mut value: serde_json::Value =
        serde_json::from_slice(&encode(&with_recipe()).unwrap()).unwrap();
    value["format_version"] = 2.into();
    let error = decode(&serde_json::to_vec(&value).unwrap()).unwrap_err();
    assert!(matches!(error, Error::Validation(_)), "{error}");
}

#[test]
fn a_recipe_for_a_missing_character_is_a_typed_error() {
    let mut document = ProjectDocument::new(SOURCE).unwrap();
    document
        .character_recipes
        .insert("NOBODY".into(), Recipe::default());
    assert!(matches!(encode(&document), Err(Error::Validation(m)) if m.contains("NOBODY")));
}

#[test]
fn an_unknown_recipe_version_or_field_is_rejected() {
    let mut document = with_recipe();
    document.character_recipes.get_mut("EMMA").unwrap().version = 99;
    assert!(matches!(encode(&document), Err(Error::Validation(_))));

    let mut value: serde_json::Value =
        serde_json::from_slice(&encode(&with_recipe()).unwrap()).unwrap();
    value["character_recipes"]["EMMA"]["surprise"] = true.into();
    assert!(decode(&serde_json::to_vec(&value).unwrap()).is_err());
}
