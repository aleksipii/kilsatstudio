//! Comments through the real window: written, saved, and followed back to
//! their frame by a studio that has only the project file.
use super::*;
use crate::{shell, welcome::tests::Harness};
use std::path::{Path, PathBuf};

const SOURCE: &str = "characters: {}\nscenes:\n  - {id: a, duration: 3, events: []}\n  - {id: b, duration: 4, events: []}\n";

fn temp_dir(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("koeta-comment-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::canonicalize(dir).unwrap()
}

fn studio_with_source() -> Harness {
    let mut harness = Harness::new();
    let studio = &mut harness.studio;
    studio.source = SOURCE.into();
    studio.document_changed();
    studio.validate();
    studio.set_stage(shell::Stage::Preview);
    harness.frames(3);
    harness
}

fn write(harness: &mut Harness, scene: usize, frame: u32, text: &str) {
    let studio = &mut harness.studio;
    studio.scene_index = scene;
    studio.reset_scene();
    studio.seek_scene(f64::from(frame) / 24.0);
    studio.shot_board.comments.draft = text.into();
    harness.click("Lisää kommentti");
}

fn save(harness: &mut Harness, dir: &Path) -> String {
    let path = dir.join("jakso.kilsat").to_string_lossy().into_owned();
    harness.studio.script_path = path.clone();
    harness.studio.project_root = dir.to_string_lossy().into_owned();
    assert!(harness.studio.save_script(), "{}", harness.studio.status);
    path
}

fn reopen(path: &str) -> Harness {
    let mut harness = Harness::new();
    harness.studio.script_path = path.into();
    assert!(harness.studio.open_script(), "{}", harness.studio.status);
    harness.studio.set_stage(shell::Stage::Preview);
    harness.frames(3);
    harness.click("Kommentit");
    harness
}

fn frame_shown(studio: &Studio) -> (usize, u64) {
    (
        studio.scene_index,
        crate::display_frame(studio.playhead, 24),
    )
}

#[test]
fn a_comment_leads_to_its_frame_after_restart() {
    let dir = temp_dir("restart");
    let mut harness = studio_with_source();
    harness.click("Kommentit");
    write(&mut harness, 1, 61, "Käsi nousee liian myöhään");
    write(&mut harness, 0, 13, "Katse väärään suuntaan");
    assert!(harness.studio.has_unsaved_changes());
    let path = save(&mut harness, &dir);
    assert!(!harness.studio.has_unsaved_changes());
    drop(harness);

    let mut harness = reopen(&path);
    assert_eq!(frame_shown(&harness.studio), (0, 0));
    assert!(harness.visible_text().contains("Käsi nousee liian myöhään"));
    harness.click("b · ruutu 61");
    harness.frames(5);
    assert_eq!(frame_shown(&harness.studio), (1, 61));
    harness.click("a · ruutu 13");
    assert_eq!(frame_shown(&harness.studio), (0, 13));
    assert!(
        !harness.studio.has_unsaved_changes(),
        "looking is not editing"
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_removed_comment_can_be_restored_and_a_removed_scene_is_reported() {
    let mut harness = studio_with_source();
    harness.click("Kommentit");
    write(&mut harness, 1, 5, "Tarkista");
    harness.click("Poista");
    assert!(harness.studio.production.comments.is_empty());
    harness.click("Palauta poistettu kommentti");
    assert_eq!(harness.studio.production.comments.len(), 1);

    let studio = &mut harness.studio;
    studio.source = SOURCE.replace("id: b,", "id: c,");
    studio.document_changed();
    studio.validate();
    assert!(harness
        .visible_text()
        .contains("Kommentin kohtausta ei enää ole."));
    assert!(
        harness.find("b · ruutu 5").is_none(),
        "the jump is disabled"
    );
    harness.studio.show_comment(0);
    assert!(harness.studio.status.contains("ei enää ole"));
}

#[test]
fn a_comment_keeps_its_moment_when_the_scene_or_frame_rate_changes() {
    let mut harness = studio_with_source();
    harness.click("Kommentit");
    write(&mut harness, 0, 48, "Kahden sekunnin kohdalla");
    let studio = &mut harness.studio;
    studio.source = format!("project: {{title: T, fps: 30, width: 640, height: 360}}\n{SOURCE}");
    studio.document_changed();
    studio.validate();
    studio.show_comment(0);
    assert_eq!(crate::display_frame(studio.playhead, 30), 60);

    studio.source = SOURCE.replace("duration: 3", "duration: 1");
    studio.document_changed();
    studio.validate();
    studio.show_comment(0);
    assert_eq!(studio.playhead, 1.0);
    assert!(studio.status.contains("on lyhentynyt"), "{}", studio.status);
}

#[test]
fn every_frame_is_reached_exactly_at_any_frame_rate() {
    for fps in 1..=240 {
        for frame in [0, 1, 7, 61, 1000, 14_401] {
            let comment = FrameComment {
                scene: "s".into(),
                frame,
                fps,
                text: "x".into(),
            };
            assert_eq!(
                crate::display_frame(playhead_of(&comment), fps),
                frame,
                "{fps} fps"
            );
        }
    }
}

#[test]
fn a_comment_in_a_never_saved_studio_counts_as_unsaved_work() {
    let mut studio = Studio::default();
    studio.validate();
    assert!(!studio.has_unsaved_changes());
    studio
        .production
        .add_comment(FrameComment {
            scene: "intro".into(),
            frame: 0,
            fps: 24,
            text: "x".into(),
        })
        .unwrap();
    assert!(studio.has_unsaved_changes());
}
