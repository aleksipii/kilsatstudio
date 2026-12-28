//! Project files with and without shot approval digests.
use motion_project::{
    decode, encode, ProjectDocument, ShotStatus, APPROVAL_FORMAT_VERSION, FORMAT_VERSION,
};

const SOURCE: &str = "characters: {}\nscenes: [{id: s, duration: 2, events: []}]\n";

fn saved_version(bytes: &[u8]) -> u64 {
    serde_json::from_slice::<serde_json::Value>(bytes).unwrap()["format_version"]
        .as_u64()
        .unwrap()
}

#[test]
fn approval_digests_round_trip_with_their_own_format_version() {
    let script = motion_script::parse(SOURCE).unwrap();
    let shots = motion_script::shot_list(&script).unwrap();
    let mut document = ProjectDocument::new(SOURCE).unwrap();
    document
        .production
        .set(&shots[0], ShotStatus::Layout, "")
        .unwrap();
    let bytes = encode(&document).unwrap();
    assert_eq!(saved_version(&bytes), u64::from(FORMAT_VERSION));
    assert!(!String::from_utf8_lossy(&bytes).contains("approved_digest"));

    document
        .production
        .set(&shots[0], ShotStatus::Done, "")
        .unwrap();
    let bytes = encode(&document).unwrap();
    assert_eq!(saved_version(&bytes), u64::from(APPROVAL_FORMAT_VERSION));
    let loaded = decode(&bytes).unwrap();
    assert_eq!(loaded.format_version, FORMAT_VERSION);
    assert_eq!(loaded.production, document.production);
}
