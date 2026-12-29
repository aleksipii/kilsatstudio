//! K20: a locked scene camera survives edits, rule cameras and rebuilds.

use motion_script::{
    apply_composition, keep_locked_cameras, parse, set_camera_lock, CameraKey, LockedCameraError,
    Status, Suppression,
};

const PLAIN: &str = "characters: {}
scenes: [{id: intro, duration: 4, events: [], composition: {camera: [{at: 0, x: 10, y: 0, zoom: 2}, {at: 2, x: 0, y: 0, zoom: 1}]}}]
";

const RULED: &str = "characters: {}
rules:
  push: {on: time, at: 1, then: {type: camera, preset: push_in, duration: 1}}
scenes: [{id: intro, duration: 4, events: []}]
";

fn camera(source: &str) -> Vec<CameraKey> {
    parse(source).unwrap().scenes[0].composition.camera.clone()
}

#[test]
fn lock_is_written_only_when_set_and_unlocking_removes_it() {
    assert!(!PLAIN.contains("camera_lock"));
    let locked = set_camera_lock(PLAIN, 0, true).unwrap();
    assert!(parse(&locked).unwrap().scenes[0].composition.camera_lock);
    assert_eq!(camera(&locked), camera(PLAIN));
    let open = set_camera_lock(&locked, 0, false).unwrap();
    assert!(!open.contains("camera_lock"));
    assert_eq!(camera(&open), camera(PLAIN));
    assert!(set_camera_lock(PLAIN, 1, true).is_err());
}

#[test]
fn typed_edits_cannot_move_or_silently_unlock_a_locked_camera() {
    let locked = set_camera_lock(PLAIN, 0, true).unwrap();
    let current = parse(&locked).unwrap().scenes[0].composition.clone();
    let mut moved = current.clone();
    moved.camera[0].zoom = 3.0;
    let mut unlocked = current.clone();
    unlocked.camera_lock = false;
    for next in [moved, unlocked] {
        let error = apply_composition(&locked, 0, next).unwrap_err();
        assert!(error.to_string().contains("camera is locked"), "{error}");
    }
    // Other composition edits stay possible.
    let mut faded = current;
    faded.fade_in = 0.5;
    assert!(apply_composition(&locked, 0, faded).is_ok());
}

#[test]
fn locking_keeps_the_rule_camera_picture_and_stops_the_rule() {
    let before = parse(RULED).unwrap().expand_rules().unwrap();
    let locked = set_camera_lock(RULED, 0, true).unwrap();
    let script = parse(&locked).unwrap();
    let expansion = script.expand_rules_with_provenance().unwrap();
    assert_eq!(
        expansion.script.scenes[0].composition.camera,
        before.scenes[0].composition.camera
    );
    assert_eq!(expansion.firings.len(), 1);
    assert_eq!(
        expansion.firings[0].provenance.status,
        Status::Suppressed {
            by: Suppression::CameraLocked
        }
    );
}

#[test]
fn a_lock_stops_a_rule_that_is_added_later() {
    let locked = set_camera_lock(PLAIN, 0, true).unwrap();
    let ruled = locked.replace(
        "scenes:",
        "rules:\n  push: {on: time, at: 3, then: {type: camera, preset: push_in, duration: 0.5}}\nscenes:",
    );
    let expanded = parse(&ruled).unwrap().expand_rules().unwrap();
    assert_eq!(expanded.scenes[0].composition.camera, camera(PLAIN));
}

#[test]
fn a_rebuild_keeps_the_locked_camera_after_a_timing_change() {
    let locked = set_camera_lock(PLAIN, 0, true).unwrap();
    let rebuilt = "characters: {}
scenes: [{id: intro, duration: 5, events: [], composition: {camera: [{at: 0, x: 0, y: 0, zoom: 1}]}}]
";
    let (source, kept) = keep_locked_cameras(&locked, rebuilt).unwrap();
    assert_eq!(kept, ["intro"]);
    assert_eq!(camera(&source), camera(PLAIN));
    assert!(parse(&source).unwrap().scenes[0].composition.camera_lock);
    assert_eq!(parse(&source).unwrap().scenes[0].duration, 5.0);
}

#[test]
fn a_rebuild_that_cannot_hold_the_locked_camera_is_refused() {
    let locked = set_camera_lock(PLAIN, 0, true).unwrap();
    let short = "characters: {}\nscenes: [{id: intro, duration: 1, events: []}]\n";
    assert!(matches!(
        keep_locked_cameras(&locked, short),
        Err(LockedCameraError::SceneShorter { .. })
    ));
    let missing = "characters: {}\nscenes: [{id: other, duration: 4, events: []}]\n";
    assert!(matches!(
        keep_locked_cameras(&locked, missing),
        Err(LockedCameraError::SceneMissing { .. })
    ));
    let broken = "scenes: [{composition: {camera_lock: true";
    assert!(matches!(
        keep_locked_cameras(broken, short),
        Err(LockedCameraError::PreviousUnreadable(_))
    ));
}

#[test]
fn without_a_lock_the_rebuild_is_returned_byte_for_byte() {
    let next = "# comment\ncharacters: {}\nscenes: [{id: other, duration: 1, events: []}]\n";
    assert_eq!(
        keep_locked_cameras(PLAIN, next).unwrap(),
        (next.to_owned(), vec![])
    );
}
