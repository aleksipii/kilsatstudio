use motion_project::{decode, encode, ProjectDocument, SUBTITLE_EDITS_FORMAT_VERSION};

const SOURCE: &str = "project: {title: T, fps: 24, width: 320, height: 180}\ncharacters:\n  EMMA: {asset: characters/emma}\nscenes:\n  - id: intro\n    duration: 3\n    events: []\n";

#[test]
fn caption_edits_raise_the_saved_version_and_only_then() {
    let plain = ProjectDocument::new(SOURCE).unwrap();
    assert_eq!(plain.saved_format_version(), 2);
    let edited = SOURCE.replace("height: 180}", "height: 180, speaker_names: {EMMA: Emma}}");
    let document = ProjectDocument::new(edited.clone()).unwrap();
    assert_eq!(
        document.saved_format_version(),
        SUBTITLE_EDITS_FORMAT_VERSION
    );
    let bytes = encode(&document).unwrap();
    assert!(String::from_utf8_lossy(&bytes).contains("\"format_version\": 7"));
    assert_eq!(decode(&bytes).unwrap().source, edited);
}
