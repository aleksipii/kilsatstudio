//! Bone-attached artwork is saved as format version 3; everything else stays
//! version 2 byte for byte, and older files load unchanged.
use motion_art::{BlendMode, Color, Content, Layer, Plane, Rect};
use motion_project::{decode, encode, ProjectDocument, BONE_LAYERS_FORMAT_VERSION, FORMAT_VERSION};

const SOURCE: &str = "characters:\n  PUPPET:\n    asset: custom\n    rig:\n      version: 1\n      id: puppet\n      joints: [{id: root, parent: null}, {id: arm, parent: root, x: 10, y: -20}]\n      parts: [{id: body, joint: root, points: [[0,0],[10,0],[0,10]], color: [20,40,80,255]}]\nscenes: [{id: intro, duration: 2, events: []}]\n";

fn layer(bone: Option<&str>) -> Layer {
    Layer {
        id: "badge".into(),
        scene_id: "intro".into(),
        name: "Badge".into(),
        visible: true,
        plane: Plane::Foreground,
        active: None,
        opacity: 1.0,
        attachment: Some("PUPPET".into()),
        bone: bone.map(Into::into),
        clip: None,
        clip_shape: None,
        blend: BlendMode::Normal,
        angle: None,
        content: Content::Rectangle {
            rect: Rect {
                x: -4.0,
                y: 0.0,
                width: 8.0,
                height: 30.0,
            },
            color: Color {
                r: 200,
                g: 30,
                b: 30,
                a: 255,
            },
        },
    }
}

fn document(bone: Option<&str>) -> ProjectDocument {
    let mut document = ProjectDocument::new(SOURCE).unwrap();
    document.art.layers.push(layer(bone));
    document.validate().unwrap();
    document
}

fn saved_version(bytes: &[u8]) -> u64 {
    serde_json::from_slice::<serde_json::Value>(bytes).unwrap()["format_version"]
        .as_u64()
        .unwrap()
}

#[test]
fn actor_attached_artwork_still_saves_as_version_2_without_a_bone_field() {
    let bytes = encode(&document(None)).unwrap();
    assert_eq!(saved_version(&bytes), u64::from(FORMAT_VERSION));
    assert!(!String::from_utf8_lossy(&bytes).contains("\"bone\""));
    assert_eq!(decode(&bytes).unwrap().art, document(None).art);
}

#[test]
fn bone_attached_artwork_saves_as_version_3_and_round_trips() {
    let original = document(Some("arm"));
    assert_eq!(original.saved_format_version(), BONE_LAYERS_FORMAT_VERSION);
    let bytes = encode(&original).unwrap();
    assert_eq!(saved_version(&bytes), u64::from(BONE_LAYERS_FORMAT_VERSION));
    let loaded = decode(&bytes).unwrap();
    // Loaded into the current in-memory model, unchanged.
    assert_eq!(loaded.format_version, FORMAT_VERSION);
    assert_eq!(loaded.art, original.art);
    assert_eq!(encode(&loaded).unwrap(), bytes);
}

#[test]
fn inconsistent_or_dangling_bone_references_are_rejected() {
    // A version 2 file cannot carry bone-attached artwork.
    let mut value: serde_json::Value =
        serde_json::from_slice(&encode(&document(Some("arm"))).unwrap()).unwrap();
    value["format_version"] = 2.into();
    let error = decode(&serde_json::to_vec(&value).unwrap()).unwrap_err();
    assert!(error.to_string().contains("version 3"), "{error}");
    // A bone the character's rig does not have.
    let mut bad = document(None);
    bad.art.layers[0].bone = Some("tail".into());
    let error = bad.validate().unwrap_err().to_string();
    assert!(
        error.contains("tail") && error.contains("PUPPET"),
        "{error}"
    );
    // A bone without an actor.
    let mut bad = document(Some("arm"));
    bad.art.layers[0].attachment = None;
    assert!(bad.validate().is_err());
}
