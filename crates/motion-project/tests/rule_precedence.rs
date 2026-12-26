//! `priority` and `enabled` raise the saved project format version; projects
//! without them are saved exactly as before.
use motion_project::{
    decode, encode, ProjectDocument, FORMAT_VERSION, RULE_PRECEDENCE_FORMAT_VERSION,
};

const SOURCE: &str = "characters: {A: {asset: a, voice: {provider: kokoro, preset: af_heart, language: en-us, speed: 1.0}}}
scenes: [{id: s, duration: 6, events: [{type: speak, at: 1, actor: A, text: Hi}]}]
rules:
  cam:
    on: speak
    then: {type: camera, preset: push_in, duration: 2}
";

fn version(bytes: &[u8]) -> u64 {
    serde_json::from_slice::<serde_json::Value>(bytes).unwrap()["format_version"]
        .as_u64()
        .unwrap()
}

#[test]
fn rules_without_the_new_keys_keep_the_old_version() {
    let document = ProjectDocument::new(SOURCE).unwrap();
    let bytes = encode(&document).unwrap();
    assert_eq!(version(&bytes), u64::from(FORMAT_VERSION));
    assert_eq!(encode(&decode(&bytes).unwrap()).unwrap(), bytes);
}

#[test]
fn priority_or_enabled_saves_the_new_version_and_loads_back() {
    for key in ["    priority: 2\n", "    enabled: false\n"] {
        let source = format!("{SOURCE}{key}");
        let document = ProjectDocument::new(&source).unwrap();
        let bytes = encode(&document).unwrap();
        assert_eq!(version(&bytes), u64::from(RULE_PRECEDENCE_FORMAT_VERSION));
        let loaded = decode(&bytes).unwrap();
        assert_eq!(loaded.format_version, FORMAT_VERSION);
        assert_eq!(loaded.source, source);
        assert_eq!(encode(&loaded).unwrap(), bytes);
    }
}
