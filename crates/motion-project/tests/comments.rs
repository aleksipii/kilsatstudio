//! Frame comments are saved as format version 8 only when present; projects
//! without them stay as they were and older files keep loading.
use motion_project::{
    decode, encode, load, save_atomic, FrameComment, ProjectDocument, COMMENT_FORMAT_VERSION,
    FORMAT_VERSION,
};

const SOURCE: &str = "characters: {}\nscenes: [{id: s, duration: 2, events: []}]\n";

fn saved_version(bytes: &[u8]) -> u64 {
    serde_json::from_slice::<serde_json::Value>(bytes).unwrap()["format_version"]
        .as_u64()
        .unwrap()
}

fn comment(frame: u64, text: &str) -> FrameComment {
    FrameComment {
        scene: "s".into(),
        frame,
        fps: 24,
        text: text.into(),
    }
}

#[test]
fn comments_survive_a_save_with_their_own_format_version() {
    let mut document = ProjectDocument::new(SOURCE).unwrap();
    let plain = encode(&document).unwrap();
    assert_eq!(saved_version(&plain), u64::from(FORMAT_VERSION));
    assert!(!String::from_utf8_lossy(&plain).contains("comments"));
    assert!(decode(&plain).unwrap().production.comments.is_empty());

    document
        .production
        .add_comment(comment(37, "Käsi nousee liian myöhään"))
        .unwrap();
    assert!(!document.production.is_empty());
    let path = std::env::temp_dir().join(format!("kilsat-comments-{}.kilsat", std::process::id()));
    save_atomic(&path, &document).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    let loaded = load(&path);
    std::fs::remove_file(&path).unwrap();
    assert_eq!(saved_version(&bytes), u64::from(COMMENT_FORMAT_VERSION));
    let loaded = loaded.unwrap();
    assert_eq!(loaded.format_version, FORMAT_VERSION);
    assert_eq!(loaded.production, document.production);

    // A comment outlives its scene: saving the project still works.
    document.source = SOURCE.replace("id: s,", "id: t,");
    let bytes = encode(&document).unwrap();
    assert_eq!(decode(&bytes).unwrap().production.comments.len(), 1);
}

#[test]
fn invalid_comments_are_rejected_without_changing_the_document() {
    let mut document = ProjectDocument::new(SOURCE).unwrap();
    for bad in [
        comment(0, "   "),
        comment(0, &"x".repeat(2001)),
        comment(u64::from(u32::MAX) + 1, "x"),
        FrameComment {
            fps: 0,
            ..comment(0, "x")
        },
        FrameComment {
            scene: String::new(),
            ..comment(0, "x")
        },
    ] {
        assert!(document.production.add_comment(bad.clone()).is_err());
        assert!(document.production.is_empty());
        document.production.comments.push(bad);
        assert!(encode(&document).is_err());
        document.production.comments.clear();
    }
}
