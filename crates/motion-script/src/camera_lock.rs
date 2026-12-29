//! A scene camera the creator has locked (`composition.camera_lock`).
//!
//! The lock covers the whole camera track of one scene, so every shot in it.
//! Typed edits (`apply_composition`), rule cameras and a new story build keep
//! the track as it is. Only `set_camera_lock` locks or unlocks; editing the
//! screenplay text by hand stays possible.

use crate::{edit_source, parse, Composition, Error, Script};

/// Reject a typed edit that would move or silently unlock a locked camera.
pub(crate) fn guard(scene: &str, current: &Composition, next: &Composition) -> Result<(), Error> {
    if current.camera_lock && (!next.camera_lock || next.camera != current.camera) {
        return Err(Error::Validation(format!(
            "scene {scene}: the camera is locked; unlock it before changing the camera"
        )));
    }
    Ok(())
}

/// Lock or unlock one scene's camera as a single source transaction.
///
/// Locking first writes the camera keys that rules currently add to the scene
/// into the track, so the picture does not change when rules stop applying.
/// Unlocking keeps those keys as ordinary authored keys.
pub fn set_camera_lock(source: &str, scene_index: usize, locked: bool) -> Result<String, Error> {
    edit_source(source, |candidate| {
        let missing = || Error::Validation("selected scene no longer exists".into());
        let baked = if locked && !candidate.rules.is_empty() {
            let expanded = candidate
                .expand_rules()
                .map_err(|e| Error::Validation(e.to_string()))?;
            let scene = expanded.scenes.get(scene_index).ok_or_else(missing)?;
            Some(scene.composition.camera.clone())
        } else {
            None
        };
        let scene = candidate.scenes.get_mut(scene_index).ok_or_else(missing)?;
        if let Some(camera) = baked {
            if !scene.composition.camera_lock {
                scene.composition.camera = camera;
            }
        }
        scene.composition.camera_lock = locked;
        Ok(())
    })
}

/// Why a rebuilt screenplay cannot keep the previous locked cameras.
#[derive(Debug, thiserror::Error)]
pub enum LockedCameraError {
    #[error("the current screenplay has a camera lock but cannot be read: {0}")]
    PreviousUnreadable(Error),
    #[error("scene {scene} has a locked camera and is not in the new screenplay")]
    SceneMissing { scene: String },
    #[error(
        "scene {scene} has a locked camera with a key at {last_key} s \
         but the new scene lasts {duration} s"
    )]
    SceneShorter {
        scene: String,
        duration: f64,
        last_key: f64,
    },
    #[error(transparent)]
    Invalid(#[from] Error),
}

/// Carry every locked camera of `previous` into `next`, matching scenes by id.
///
/// Returns the source to use and the ids of the scenes whose camera was kept;
/// `next` is returned unchanged when nothing is locked. Nothing is dropped
/// silently: a locked scene that `next` lacks, or cannot hold, is an error.
pub fn keep_locked_cameras(
    previous: &str,
    next: &str,
) -> Result<(String, Vec<String>), LockedCameraError> {
    let previous: Script = match parse(previous) {
        Ok(script) => script,
        Err(error) if previous.contains("camera_lock") => {
            return Err(LockedCameraError::PreviousUnreadable(error))
        }
        Err(_) => return Ok((next.to_owned(), Vec::new())),
    };
    let locked: Vec<_> = previous
        .scenes
        .iter()
        .filter(|scene| scene.composition.camera_lock)
        .collect();
    if locked.is_empty() {
        return Ok((next.to_owned(), Vec::new()));
    }
    let built = parse(next)?;
    for old in &locked {
        let new = built
            .scenes
            .iter()
            .find(|scene| scene.id == old.id)
            .ok_or_else(|| LockedCameraError::SceneMissing {
                scene: old.id.clone(),
            })?;
        if let Some(key) = old.composition.camera.last() {
            if key.at > new.duration {
                return Err(LockedCameraError::SceneShorter {
                    scene: old.id.clone(),
                    duration: new.duration,
                    last_key: key.at,
                });
            }
        }
    }
    let source = edit_source(next, |candidate| {
        for old in &locked {
            for scene in candidate.scenes.iter_mut().filter(|s| s.id == old.id) {
                scene.composition.camera = old.composition.camera.clone();
                scene.composition.camera_lock = true;
            }
        }
        Ok(())
    })?;
    Ok((source, locked.iter().map(|s| s.id.clone()).collect()))
}
