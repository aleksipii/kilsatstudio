//! A locked camera is a version 6 project, so older builds reject it.

use motion_project::{decode, encode, ProjectDocument, CAMERA_LOCK_FORMAT_VERSION, FORMAT_VERSION};

const SOURCE: &str = "characters: {}\nscenes: [{id: intro, duration: 2, events: []}]\n";

fn saved_version(bytes: &[u8]) -> u64 {
    serde_json::from_slice::<serde_json::Value>(bytes).unwrap()["format_version"]
        .as_u64()
        .unwrap()
}

#[test]
fn a_camera_lock_raises_the_saved_version_and_unlocking_restores_it() {
    let locked = motion_script::set_camera_lock(SOURCE, 0, true).unwrap();
    let bytes = encode(&ProjectDocument::new(locked.clone()).unwrap()).unwrap();
    assert_eq!(saved_version(&bytes), u64::from(CAMERA_LOCK_FORMAT_VERSION));
    let loaded = decode(&bytes).unwrap();
    assert_eq!(loaded.format_version, FORMAT_VERSION);
    assert_eq!(loaded.source, locked);

    let open = motion_script::set_camera_lock(&locked, 0, false).unwrap();
    let bytes = encode(&ProjectDocument::new(open).unwrap()).unwrap();
    assert_eq!(saved_version(&bytes), u64::from(FORMAT_VERSION));
}
