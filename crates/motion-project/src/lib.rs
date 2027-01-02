//! Versioned project documents and explicit, bounded local asset management.
mod assets;
pub mod model_policy;
pub mod production;
pub use assets::{import_asset, relink_asset, remove_asset, MAX_IMPORT_BYTES};
pub use model_policy::{ModelBackedStep, ModelPolicy, PolicyViolation};
pub use production::{FrameComment, ProductionDocument, ShotRecord, ShotStatus, TrackedShot};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

/// In-memory document schema. Files without bone-attached artwork are saved
/// as this version, byte for byte as before.
pub const FORMAT_VERSION: u32 = 2;
/// Saved format of a project whose artwork follows individual bones
/// (`motion_art::Layer::bone`). Older builds reject it by version instead of
/// misreading it; this build loads it into the [`FORMAT_VERSION`] model.
pub const BONE_LAYERS_FORMAT_VERSION: u32 = 3;
/// Saved format of a project that keeps character builder recipes. Shares the
/// number 3 with bone layers: version 3 means "has fields version 2 lacks".
pub const RECIPES_FORMAT_VERSION: u32 = 3;
/// Saved format of a project whose screenplay rules use `priority` or
/// `enabled`. Builds that know only version 3 reject it by version.
pub const RULE_PRECEDENCE_FORMAT_VERSION: u32 = 4;
/// Saved when a shot record stores an approval digest, so that a build without
/// approval digests rejects the file by version.
pub const APPROVAL_FORMAT_VERSION: u32 = 5;
/// Saved when a scene has a locked camera (`composition.camera_lock`), so
/// that a build without the lock rejects the file by version.
pub const CAMERA_LOCK_FORMAT_VERSION: u32 = 6;
/// Saved when the screenplay holds caption edits (`project.speaker_names` or
/// `composition.subtitles`), so that a build without them rejects the file by
/// version.
pub const SUBTITLE_EDITS_FORMAT_VERSION: u32 = 7;
/// Saved when the project has frame comments, so that a build without them
/// rejects the file by version.
pub const COMMENT_FORMAT_VERSION: u32 = 8;
/// Most builder recipes one project may keep.
pub const MAX_CHARACTER_RECIPES: usize = 256;
pub const MAX_DOCUMENT_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_SOURCE_BYTES: usize = 1024 * 1024;
pub const MAX_ASSETS: usize = 4096;
pub const MAX_TIMING_BYTES: usize = 100_000;

/// Optional editor timing inputs. Syntax is checked here; exact audio/text
/// identity is checked when the selected dialogue audio is prepared.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct TimingDocument {
    #[serde(default)]
    pub line: String,
    #[serde(default)]
    pub scene: String,
}
impl TimingDocument {
    pub fn is_empty(&self) -> bool {
        self.line.is_empty() && self.scene.is_empty()
    }
    pub fn validate(&self) -> Result<(), Error> {
        for (name, text) in [("line", &self.line), ("scene", &self.scene)] {
            if text.len() > MAX_TIMING_BYTES {
                return invalid(&format!("{name} timing exceeds 100 KB"));
            }
            if text.trim().is_empty() {
                continue;
            }
            let value: serde_json::Value = serde_json::from_str(text)
                .map_err(|e| Error::Validation(format!("{name} timing JSON: {e}")))?;
            if !value.is_object() {
                return invalid(&format!("{name} timing must be a JSON object"));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AssetKind {
    Image,
    Audio,
    Other,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct AssetReference {
    pub id: String,
    pub path: String,
    pub kind: AssetKind,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectDocument {
    pub format_version: u32,
    pub source: String,
    pub assets: Vec<AssetReference>,
    pub art: motion_art::Document,
    #[serde(default, skip_serializing_if = "TimingDocument::is_empty")]
    pub timing: TimingDocument,
    /// Optional user-level caption choice layered over `project.captions`. It is a
    /// view/export option, not screenplay content: absent means "follow the
    /// screenplay" and is never written, so older projects stay byte-compatible.
    #[serde(default, skip_serializing_if = "motion_script::CaptionMode::is_follow")]
    pub caption_mode: motion_script::CaptionMode,
    /// Project-level model policy (ADR-A01-09). The default (local preprocessing)
    /// is never written, so older projects stay byte-compatible.
    #[serde(default, skip_serializing_if = "ModelPolicy::is_default")]
    pub model_policy: ModelPolicy,
    /// Recorded external input (EventLog v1, ORK-G1-03), e.g. canvas drags and
    /// releases. Absent when nothing was recorded. Validated against the screenplay.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event_log: Option<motion_script::event_log::EventLog>,
    /// Shot statuses and notes. Never written while empty, so older projects
    /// stay byte-compatible.
    #[serde(default, skip_serializing_if = "ProductionDocument::is_empty")]
    pub production: ProductionDocument,
    /// Hand-edited viseme bars per dialogue line (manual mouth timing on the
    /// 24 kHz dialogue clock). Never written while empty, so older projects stay
    /// byte-compatible. Edits that no longer match their line are kept but not
    /// applied; see `motion_voice::viseme_edits`.
    #[serde(
        default,
        skip_serializing_if = "motion_lipsync::viseme_edit::VisemeEdits::is_empty"
    )]
    pub viseme_edits: motion_lipsync::viseme_edit::VisemeEdits,
    /// Character builder recipes by stable character id, so a built character
    /// can be reopened in the builder after reload. Never written while empty,
    /// so older projects stay byte-compatible; a project that has any is saved
    /// as [`RECIPES_FORMAT_VERSION`].
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub character_recipes: BTreeMap<String, motion_library::character_builder::Recipe>,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Project I/O: {0}")]
    Io(#[from] std::io::Error),
    #[error("Project JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Project screenplay: {0}")]
    Script(#[from] motion_script::Error),
    #[error("Project validation: {0}")]
    Validation(String),
    #[error(
        "Unsupported project format version {0}; supported versions are 1, 2, 3, 4, 5, 6, 7 and 8"
    )]
    UnsupportedVersion(u32),
}

impl ProjectDocument {
    pub fn new(source: impl Into<String>) -> Result<Self, Error> {
        let document = Self {
            format_version: FORMAT_VERSION,
            source: source.into(),
            assets: vec![],
            art: motion_art::Document::default(),
            timing: TimingDocument::default(),
            caption_mode: motion_script::CaptionMode::default(),
            model_policy: ModelPolicy::default(),
            event_log: None,
            production: ProductionDocument::default(),
            viseme_edits: Default::default(),
            character_recipes: BTreeMap::new(),
        };
        document.validate()?;
        Ok(document)
    }
    /// The format version this document is saved as:
    /// [`COMMENT_FORMAT_VERSION`] when it has frame comments, else
    /// [`SUBTITLE_EDITS_FORMAT_VERSION`] when the screenplay has caption edits,
    /// else
    /// [`CAMERA_LOCK_FORMAT_VERSION`] when a scene's camera is locked, else
    /// [`APPROVAL_FORMAT_VERSION`] when a shot record has an approval digest,
    /// else
    /// [`RULE_PRECEDENCE_FORMAT_VERSION`] when a screenplay rule uses
    /// `priority` or `enabled`, else [`RECIPES_FORMAT_VERSION`] or
    /// [`BONE_LAYERS_FORMAT_VERSION`] when it has recipes or bone layers,
    /// otherwise [`FORMAT_VERSION`].
    pub fn saved_format_version(&self) -> u32 {
        let script = motion_script::parse(&self.source).ok();
        let precedence = script
            .as_ref()
            .is_some_and(|script| script.rules.values().any(|r| r.uses_precedence_keys()));
        let subtitles = script
            .as_ref()
            .is_some_and(|script| script.has_subtitle_edits());
        let camera_lock =
            script.is_some_and(|script| script.scenes.iter().any(|s| s.composition.camera_lock));
        if !self.production.comments.is_empty() {
            COMMENT_FORMAT_VERSION
        } else if subtitles {
            SUBTITLE_EDITS_FORMAT_VERSION
        } else if camera_lock {
            CAMERA_LOCK_FORMAT_VERSION
        } else if self.production.has_approval_digests() {
            APPROVAL_FORMAT_VERSION
        } else if precedence {
            RULE_PRECEDENCE_FORMAT_VERSION
        } else {
            self.layout_format_version()
        }
    }
    /// The version the document's own fields need, ignoring the screenplay.
    fn layout_format_version(&self) -> u32 {
        if !self.character_recipes.is_empty() {
            RECIPES_FORMAT_VERSION
        } else if self.art.layers.iter().any(|layer| layer.bone.is_some()) {
            BONE_LAYERS_FORMAT_VERSION
        } else {
            FORMAT_VERSION
        }
    }
    pub fn validate(&self) -> Result<(), Error> {
        if self.format_version != FORMAT_VERSION {
            return Err(Error::UnsupportedVersion(self.format_version));
        }
        if self.source.len() > MAX_SOURCE_BYTES {
            return invalid("screenplay exceeds one MiB");
        }
        if self.assets.len() > MAX_ASSETS {
            return invalid("more than 4096 asset references");
        }
        self.timing.validate()?;
        self.production.validate()?;
        self.viseme_edits
            .validate()
            .map_err(|e| Error::Validation(format!("viseme edits: {e}")))?;
        let script = motion_script::parse(&self.source)?;
        if self.character_recipes.len() > MAX_CHARACTER_RECIPES {
            return invalid("more than 256 character builder recipes");
        }
        for (id, recipe) in &self.character_recipes {
            if !script.characters.contains_key(id) {
                return Err(Error::Validation(format!(
                    "character recipe `{id}` belongs to a character that does not exist"
                )));
            }
            motion_library::character_builder::build_character(id, recipe)
                .map_err(|e| Error::Validation(format!("character recipe `{id}`: {e}")))?;
        }
        if let Some(log) = &self.event_log {
            log.validate_for(&script)
                .map_err(|e| Error::Validation(format!("event log: {e}")))?;
        }
        self.art
            .validate()
            .map_err(|e| Error::Validation(e.to_string()))?;
        let mut ids = BTreeSet::new();
        for asset in &self.assets {
            if asset.id.trim().is_empty() || asset.id.len() > 256 || !ids.insert(&asset.id) {
                return invalid("asset identifiers must be nonempty, unique and at most 256 bytes");
            }
            validate_path(&asset.path)?;
        }
        if missing_rig_texture_asset(&script, &self.assets).is_some() {
            return invalid("custom rig texture must reference an image asset in this project");
        }
        for group in &self.art.groups {
            if !script.scenes.iter().any(|scene| scene.id == group.scene_id) {
                return invalid("artwork group references a scene that does not exist");
            }
        }
        for light in &self.art.lights {
            let Some(scene) = script
                .scenes
                .iter()
                .find(|scene| scene.id == light.scene_id)
            else {
                return invalid("artwork light references a scene that does not exist");
            };
            light
                .validate_scene_duration(scene.duration)
                .map_err(|error| Error::Validation(error.to_string()))?;
            if let motion_art::LightSource::Radial {
                attachment: Some(actor),
                ..
            } = &light.source
            {
                if !script.characters.contains_key(actor) {
                    return invalid(
                        "artwork light attachment references a character that does not exist",
                    );
                }
            }
        }
        for layer in &self.art.layers {
            let Some(scene) = script
                .scenes
                .iter()
                .find(|scene| scene.id == layer.scene_id)
            else {
                return invalid("artwork references a scene that does not exist");
            };
            if layer.active.is_some_and(|range| range.end > scene.duration) {
                return invalid("artwork active interval exceeds its scene duration");
            }
            if let Some(shape) = &layer.clip_shape {
                shape
                    .validate_scene_duration(scene.duration)
                    .map_err(|error| Error::Validation(error.to_string()))?;
            }
            if layer
                .attachment
                .as_ref()
                .is_some_and(|actor| !script.characters.contains_key(actor))
            {
                return invalid("artwork attachment references a character that does not exist");
            }
            if let (Some(actor), Some(bone)) = (&layer.attachment, &layer.bone) {
                let rig = script.characters.get(actor).and_then(|c| c.rig.as_ref());
                if !rig.is_some_and(|rig| rig.joints.iter().any(|j| &j.id == bone)) {
                    return Err(Error::Validation(format!(
                        "artwork layer {} follows bone {bone}, but character {actor} has no such rig joint; pick another bone or clear it",
                        layer.id
                    )));
                }
            }
            for asset_id in layer.image_assets() {
                if !self
                    .assets
                    .iter()
                    .any(|asset| asset.id == *asset_id && asset.kind == AssetKind::Image)
                {
                    return invalid("artwork image must reference an image asset in this project");
                }
            }
            if let Some(angle) = &layer.angle {
                if !motion_script::CAMERA_ANGLES.contains(&angle.as_str()) {
                    return Err(Error::Validation(format!(
                        "artwork layer {}: camera angle {angle} is not supported; use {}",
                        layer.id,
                        motion_script::CAMERA_ANGLES.join(", ")
                    )));
                }
            }
        }
        self.validate_angles(&script)
    }
    /// A scene with artwork that cuts to another camera angle needs artwork
    /// drawn for that angle; otherwise the set would show unchanged behind
    /// actors who turned around.
    fn validate_angles(&self, script: &motion_script::Script) -> Result<(), Error> {
        for scene in &script.scenes {
            let layers: Vec<_> = self
                .art
                .layers
                .iter()
                .filter(|l| l.scene_id == scene.id && l.attachment.is_none())
                .collect();
            if layers.is_empty() {
                continue;
            }
            let used: BTreeSet<&str> = scene.composition.camera.iter().map(|k| k.angle()).collect();
            for angle in used {
                if angle != motion_art::FRONT_ANGLE
                    && !layers.iter().any(|l| l.angle.as_deref() == Some(angle))
                {
                    return Err(Error::Validation(format!(
                        "scene {}: the camera cuts to the {angle} angle, but no artwork is drawn for it; \
                         add layers with angle {angle} (the story importer mirrors vector sets automatically)",
                        scene.id
                    )));
                }
            }
        }
        Ok(())
    }
    /// Apply an artwork command only when the complete project remains valid.
    pub fn apply_art(&mut self, command: motion_art::Command) -> Result<(), Error> {
        let mut candidate = self.clone();
        candidate
            .art
            .apply(command)
            .map_err(|e| Error::Validation(e.to_string()))?;
        encode(&candidate)?;
        *self = candidate;
        Ok(())
    }
}
fn invalid<T>(message: &str) -> Result<T, Error> {
    Err(Error::Validation(message.into()))
}
/// First custom-rig texture or screen image asset that is not an image asset
/// in `assets`.
pub fn missing_rig_texture_asset<'a>(
    script: &'a motion_script::Script,
    assets: &[AssetReference],
) -> Option<&'a str> {
    script
        .characters
        .values()
        .filter_map(|character| character.rig.as_ref())
        .flat_map(|rig| rig.image_assets())
        .chain(script.screen_image_assets())
        .find(|id| {
            !assets
                .iter()
                .any(|asset| asset.id == *id && asset.kind == AssetKind::Image)
        })
}
fn validate_path(path: &str) -> Result<(), Error> {
    if path.is_empty()
        || path.len() > 4096
        || path
            .chars()
            .any(|c| c.is_control() || c == '\\' || c == ':')
        || path
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return invalid(
            "asset path must use portable relative slash-separated components without traversal",
        );
    }
    Ok(())
}

pub fn encode(document: &ProjectDocument) -> Result<Vec<u8>, Error> {
    document.validate()?;
    let version = document.saved_format_version();
    let bytes = if version == document.format_version {
        serde_json::to_vec_pretty(document)?
    } else {
        let mut saved = document.clone();
        saved.format_version = version;
        serde_json::to_vec_pretty(&saved)?
    };
    if bytes.len() > MAX_DOCUMENT_BYTES {
        return invalid("project exceeds four MiB");
    }
    Ok(bytes)
}
pub fn decode(bytes: &[u8]) -> Result<ProjectDocument, Error> {
    if bytes.len() > MAX_DOCUMENT_BYTES {
        return invalid("project exceeds four MiB");
    }
    // Version 1 has no artwork field. Migration is explicit and strict so an
    // unknown/artwork field cannot be accidentally discarded by an old schema.
    let value: serde_json::Value = serde_json::from_slice(bytes)?;
    let version = value
        .get("format_version")
        .and_then(|v| v.as_u64())
        .ok_or_else(|| Error::Validation("missing or invalid format_version".into()))?;
    let document: ProjectDocument = if version == 1 {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct V1 {
            format_version: u32,
            source: String,
            assets: Vec<AssetReference>,
        }
        let old: V1 = serde_json::from_slice(bytes)?;
        debug_assert_eq!(old.format_version, 1);
        ProjectDocument {
            format_version: FORMAT_VERSION,
            source: old.source,
            assets: old.assets,
            art: motion_art::Document::default(),
            timing: TimingDocument::default(),
            caption_mode: motion_script::CaptionMode::default(),
            model_policy: ModelPolicy::default(),
            event_log: None,
            production: Default::default(),
            viseme_edits: Default::default(),
            character_recipes: BTreeMap::new(),
        }
    } else if version == u64::from(FORMAT_VERSION)
        || version == u64::from(BONE_LAYERS_FORMAT_VERSION)
        || version == u64::from(RULE_PRECEDENCE_FORMAT_VERSION)
        || version == u64::from(APPROVAL_FORMAT_VERSION)
        || version == u64::from(CAMERA_LOCK_FORMAT_VERSION)
        || version == u64::from(SUBTITLE_EDITS_FORMAT_VERSION)
        || version == u64::from(COMMENT_FORMAT_VERSION)
    {
        let mut document: ProjectDocument = serde_json::from_slice(bytes)?;
        if version == u64::from(FORMAT_VERSION)
            && document.layout_format_version() != FORMAT_VERSION
        {
            return invalid(
                "bone-attached artwork or character recipes need project format version 3; this version 2 file is inconsistent",
            );
        }
        document.format_version = FORMAT_VERSION;
        document
    } else {
        return Err(match u32::try_from(version) {
            Ok(v) => Error::UnsupportedVersion(v),
            Err(_) => Error::Validation(format!(
                "unsupported project format version {version}; supported versions are 1, 2, 3, 4, 5, 6, 7 and 8"
            )),
        });
    };
    document.validate()?;
    Ok(document)
}
pub fn load(path: &Path) -> Result<ProjectDocument, Error> {
    let file = fs::File::open(path)?;
    let mut bytes = vec![];
    file.take((MAX_DOCUMENT_BYTES + 1) as u64)
        .read_to_end(&mut bytes)?;
    decode(&bytes)
}

static TEMP_ID: AtomicU64 = AtomicU64::new(0);
/// Save via an exclusive temporary file in the destination directory and rename.
/// Failed validation or writes leave the previous destination untouched. No fallback
/// removes the old file on platforms that cannot atomically replace it.
pub fn save_atomic(path: &Path, document: &ProjectDocument) -> Result<(), Error> {
    let bytes = encode(document)?;
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut created = None;
    for _ in 0..32 {
        let temp = parent.join(format!(
            ".kilsat-{}-{}.tmp",
            std::process::id(),
            TEMP_ID.fetch_add(1, Ordering::Relaxed)
        ));
        match OpenOptions::new().write(true).create_new(true).open(&temp) {
            Ok(file) => {
                created = Some((temp, file));
                break;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.into()),
        }
    }
    let (temp, mut file) =
        created.ok_or_else(|| Error::Validation("cannot reserve project temporary file".into()))?;
    let result = (|| -> Result<(), Error> {
        file.write_all(&bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temp, path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

/// Resolve an existing regular asset file beneath the canonical project directory.
/// Canonicalization rejects symlinks escaping that directory. As with any returned
/// filesystem path, callers must consider concurrent filesystem changes before use.
pub fn resolve_asset(project_path: &Path, asset: &AssetReference) -> Result<PathBuf, Error> {
    validate_path(&asset.path)?;
    let parent = project_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let root = parent.canonicalize()?;
    let resolved = root.join(&asset.path).canonicalize()?;
    if !resolved.starts_with(&root) || !resolved.is_file() {
        return invalid("asset must be a regular file inside the project directory");
    }
    Ok(resolved)
}

#[cfg(test)]
mod tests {
    use super::*;
    pub(super) const SOURCE: &str =
        "# preserve this comment\ncharacters: {}\nscenes: [{id: intro, duration: 2, events: []}]\n";
    pub(super) struct Dir(pub(super) PathBuf);
    impl Dir {
        pub(super) fn new() -> Self {
            let p = std::env::temp_dir().join(format!(
                "kilsat-project-test-{}-{}",
                std::process::id(),
                TEMP_ID.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&p).unwrap();
            Self(p)
        }
    }
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    #[test]
    fn timing_inputs_roundtrip_with_optional_legacy_default_and_bounded_json() {
        let mut doc = ProjectDocument::new(SOURCE).unwrap();
        let old = encode(&doc).unwrap();
        assert!(decode(&old).unwrap().timing.is_empty());
        doc.timing.line = "{\"alignment\":null}".into();
        doc.timing.scene = "{\"7\":{\"alignment\":null}}".into();
        let decoded = decode(&encode(&doc).unwrap()).unwrap();
        assert_eq!(decoded.timing, doc.timing);
        for invalid in [
            "[1]".to_owned(),
            "{".to_owned(),
            " ".repeat(MAX_TIMING_BYTES + 1),
        ] {
            doc.timing.line = invalid;
            assert!(encode(&doc).is_err());
        }
    }
    #[test]
    fn viseme_edits_are_optional_byte_compatible_strict_and_roundtrip() {
        use motion_lipsync::viseme_edit::{text_fingerprint, LineVisemeEdit, VisemeBar};
        let mut doc = ProjectDocument::new(SOURCE).unwrap();
        let old = encode(&doc).unwrap();
        assert!(!String::from_utf8(old.clone())
            .unwrap()
            .contains("viseme_edits"));
        let loaded = decode(&old).unwrap();
        assert!(loaded.viseme_edits.is_empty());
        assert_eq!(encode(&loaded).unwrap(), old);
        doc.viseme_edits.put(LineVisemeEdit {
            scene: "intro".into(),
            line: 0,
            actor: "EMMA".into(),
            text_sha256: text_fingerprint("Hi"),
            duration_samples: 24_000,
            derived_from: None,
            bars: vec![VisemeBar {
                start: 0,
                end: 1_000,
                viseme: motion_lipsync::Viseme::Closed,
            }],
        });
        let bytes = encode(&doc).unwrap();
        let decoded = decode(&bytes).unwrap();
        assert_eq!(decoded.viseme_edits, doc.viseme_edits);
        // Edits for lines that no longer exist are kept (reported stale), not refused.
        doc.viseme_edits.lines[0].scene = "gone".into();
        assert!(encode(&doc).is_ok());
        // Structurally invalid bars are refused at the boundary.
        doc.viseme_edits.lines[0].bars[0].end = 30_000;
        assert!(encode(&doc).is_err());
        let corrupt = String::from_utf8(bytes)
            .unwrap()
            .replace("\"end\": 1000", "\"end\": 0");
        assert!(decode(corrupt.as_bytes()).is_err());
    }
    #[test]
    fn caption_mode_is_optional_byte_compatible_and_roundtrips() {
        let mut doc = ProjectDocument::new(SOURCE).unwrap();
        let old = encode(&doc).unwrap();
        // Follow (the default) is never written: old projects keep their bytes.
        assert!(!String::from_utf8(old.clone())
            .unwrap()
            .contains("caption_mode"));
        let loaded = decode(&old).unwrap();
        assert_eq!(loaded.caption_mode, motion_script::CaptionMode::Follow);
        assert_eq!(encode(&loaded).unwrap(), old);
        doc.caption_mode = motion_script::CaptionMode::Hide;
        let bytes = encode(&doc).unwrap();
        assert!(String::from_utf8(bytes.clone())
            .unwrap()
            .contains("\"caption_mode\": \"hide\""));
        assert_eq!(
            decode(&bytes).unwrap().caption_mode,
            motion_script::CaptionMode::Hide
        );
        // The screenplay source is untouched by the option.
        assert_eq!(decode(&bytes).unwrap().source, SOURCE);
        let mut value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        value["caption_mode"] = serde_json::json!("sometimes");
        assert!(decode(&serde_json::to_vec(&value).unwrap()).is_err());
    }
    #[test]
    fn model_policy_is_optional_byte_compatible_and_roundtrips() {
        let mut doc = ProjectDocument::new(SOURCE).unwrap();
        let old = encode(&doc).unwrap();
        assert!(!String::from_utf8(old.clone())
            .unwrap()
            .contains("model_policy"));
        assert_eq!(
            decode(&old).unwrap().model_policy,
            ModelPolicy::LocalPreprocessing
        );
        doc.model_policy = ModelPolicy::Strict;
        let bytes = encode(&doc).unwrap();
        assert!(String::from_utf8(bytes.clone())
            .unwrap()
            .contains("\"model_policy\": \"strict\""));
        assert_eq!(decode(&bytes).unwrap().model_policy, ModelPolicy::Strict);
        let mut value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        value["model_policy"] = serde_json::json!("cloud");
        assert!(decode(&serde_json::to_vec(&value).unwrap()).is_err());
    }
    #[test]
    fn event_log_roundtrips_and_is_validated_against_the_screenplay() {
        use motion_script::event_log::{EventLog, EventSource, ExternalEvent, LoggedEvent};
        const ACTOR: &str =
            "characters: {mia: {asset: mia.svg}}\nscenes: [{id: intro, duration: 2, events: []}]\n";
        let mut doc = ProjectDocument::new(ACTOR).unwrap();
        assert!(!String::from_utf8(encode(&doc).unwrap())
            .unwrap()
            .contains("event_log"));
        let event = |value| LoggedEvent {
            scene: "intro".into(),
            sample: 12_000,
            source: EventSource::Pointer,
            value,
        };
        let mut log = EventLog::new(24_000);
        log.events.push(event(ExternalEvent::Drag {
            actor: "mia".into(),
            joint: "hip".into(),
            x: 1.5,
            y: -2.0,
        }));
        log.events.push(event(ExternalEvent::Release {
            actor: "mia".into(),
            joint: "hip".into(),
        }));
        doc.event_log = Some(log.clone());
        let decoded = decode(&encode(&doc).unwrap()).unwrap();
        assert_eq!(decoded.event_log, Some(log.clone()));
        // A drag naming an unknown actor is rejected on save and load.
        log.events[0].value = ExternalEvent::Drag {
            actor: "nobody".into(),
            joint: "hip".into(),
            x: 0.0,
            y: 0.0,
        };
        doc.event_log = Some(log);
        assert!(encode(&doc).is_err());
    }
    #[test]
    fn roundtrip_preserves_exact_source_and_assets() {
        let mut doc = ProjectDocument::new(SOURCE).unwrap();
        doc.assets.push(AssetReference {
            id: "background".into(),
            path: "assets/room.png".into(),
            kind: AssetKind::Image,
        });
        let decoded = decode(&encode(&doc).unwrap()).unwrap();
        assert_eq!(decoded.source, SOURCE);
        assert_eq!(decoded.assets, doc.assets);
        assert!(decode(br#"{"format_version":9,"future_field":true}"#)
            .unwrap_err()
            .to_string()
            .contains("version 9"));
        assert!(decode(&vec![b' '; MAX_DOCUMENT_BYTES + 1]).is_err());
        assert!(ProjectDocument::new("invalid yaml: [").is_err());
    }
    #[test]
    fn custom_rig_source_survives_project_roundtrip_and_rejects_invalid_version() {
        let source = "characters:\n  PUPPET:\n    asset: custom\n    rig:\n      version: 1\n      id: puppet\n      joints: [{id: root, parent: null, x: 10, y: -20}]\n      parts: [{id: body, joint: root, points: [[0,0],[10,0],[0,10]], color: [20,40,80,255]}]\nscenes: [{id: intro, duration: 2, events: []}]\n";
        let document = ProjectDocument::new(source).unwrap();
        let reopened = decode(&encode(&document).unwrap()).unwrap();
        assert_eq!(reopened.source, source);
        let script = motion_script::parse(&reopened.source).unwrap();
        let parts = script.characters["PUPPET"]
            .rig
            .as_ref()
            .unwrap()
            .evaluate_parts()
            .unwrap();
        assert_eq!(parts[0].points[1].x, 20.0);
        assert_eq!(parts[0].points[1].y, -20.0);
        assert!(ProjectDocument::new(source.replace("version: 1", "version: 2")).is_err());
    }
    #[test]
    fn rig_texture_must_reference_a_project_image_asset() {
        let source = "characters:\n  PUPPET:\n    asset: custom\n    rig:\n      version: 1\n      id: puppet\n      joints: [{id: root, parent: null}]\n      parts: [{id: body, joint: root, points: [[0,0],[10,0],[0,10]], color: [1,2,3,255], texture: {asset: skin}}]\nscenes: [{id: intro, duration: 2, events: []}]\n";
        assert!(ProjectDocument::new(source).is_err());
        let mut document = ProjectDocument::new(SOURCE).unwrap();
        document.source = source.into();
        for kind in [AssetKind::Audio, AssetKind::Other] {
            document.assets = vec![AssetReference {
                id: "skin".into(),
                path: "assets/skin.png".into(),
                kind,
            }];
            assert!(document.validate().is_err());
        }
        document.assets[0].kind = AssetKind::Image;
        document.validate().unwrap();
        let reopened = decode(&encode(&document).unwrap()).unwrap();
        assert_eq!(reopened.source, source);
    }
    #[test]
    fn artwork_group_missing_scene_is_rejected_before_project_save() {
        let mut document = ProjectDocument::new(SOURCE).unwrap();
        document.art.groups.push(motion_art::Group {
            id: "group".into(),
            scene_id: "missing".into(),
            plane: motion_art::Plane::Foreground,
            name: "Group".into(),
            visible: true,
            opacity: 1.0,
            blend: motion_art::BlendMode::Normal,
            children: Vec::new(),
        });
        document
            .art
            .order
            .push(motion_art::ArtUnit::Group("group".into()));
        assert!(document.art.validate().is_ok());
        let error = encode(&document).unwrap_err().to_string();
        assert!(error.contains("group references a scene"));
    }
    fn rectangle() -> motion_art::Layer {
        motion_art::Layer {
            id: "shape-1".into(),
            scene_id: "intro".into(),
            name: "Shape".into(),
            visible: true,
            plane: motion_art::Plane::Foreground,
            active: None,
            opacity: 0.75,
            attachment: None,
            bone: None,
            clip_shape: None,
            blend: motion_art::BlendMode::Normal,
            clip: None,
            content: motion_art::Content::Rectangle {
                rect: motion_art::Rect {
                    x: 1.0,
                    y: 2.0,
                    width: 30.0,
                    height: 40.0,
                },
                color: motion_art::Color {
                    r: 10,
                    g: 20,
                    b: 30,
                    a: 128,
                },
            },
            angle: None,
        }
    }
    #[test]
    fn painted_mask_input_fixture_validates_and_roundtrips_without_assets() {
        let fixture = include_str!("../../../examples/painted-mask-input.kilsat");
        let document = decode(fixture.as_bytes()).unwrap();
        document.validate().unwrap();
        let script = motion_script::parse(&document.source).unwrap();
        assert_eq!(script.scenes[0].id, "painted_mask_input");
        assert!(document.assets.is_empty());
        assert_eq!(document.art.layers.len(), 3);
        assert!(document.art.layers.iter().any(|layer| {
            matches!(&layer.clip_shape, Some(motion_art::ClipShape::Painted { strokes, .. })
                if strokes.iter().any(|stroke| !stroke.pressures.is_empty())
                    && strokes.iter().any(|stroke| stroke.hardness < 1.0))
        }));
        let decoded = decode(&encode(&document).unwrap()).unwrap();
        assert_eq!(decoded.source, document.source);
        assert_eq!(decoded.assets, document.assets);
        assert_eq!(decoded.art, document.art);
    }

    #[test]
    fn painted_mask_persists_without_assets_and_invalid_edits_are_atomic() {
        let mut doc = ProjectDocument::new(SOURCE).unwrap();
        let mut item = rectangle();
        item.clip_shape = Some(motion_art::ClipShape::Painted {
            motion: Vec::new(),
            base_visible: true,
            strokes: vec![motion_art::MaskStroke {
                points: vec![motion_art::Point { x: 10.0, y: 12.0 }],
                radius: 4.0,
                erase: true,
                pressures: vec![0.4],
                hardness: 0.25,
            }],
        });
        doc.apply_art(motion_art::Command::Add(item.clone()))
            .unwrap();
        let decoded = decode(&encode(&doc).unwrap()).unwrap();
        assert_eq!(decoded.art, doc.art);
        assert!(decoded.assets.is_empty());
        let before = doc.art.clone();
        let Some(motion_art::ClipShape::Painted { strokes, .. }) = &mut item.clip_shape else {
            unreachable!()
        };
        strokes[0].pressures[0] = 1.1;
        assert!(doc.apply_art(motion_art::Command::Replace(item)).is_err());
        assert_eq!(doc.art, before);
    }
    #[test]
    fn timed_art_roundtrips_and_legacy_v2_defaults_preserve_foreground() {
        let mut doc = ProjectDocument::new(SOURCE).unwrap();
        let mut item = rectangle();
        item.plane = motion_art::Plane::Background;
        item.active = Some(motion_art::TimeRange {
            start: 0.5,
            end: 2.0,
        });
        doc.apply_art(motion_art::Command::Add(item)).unwrap();
        let bytes = encode(&doc).unwrap();
        assert_eq!(decode(&bytes).unwrap().art, doc.art);
        let mut value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(value["art"]["layers"][0]["plane"], "background");
        let layer = value["art"]["layers"][0].as_object_mut().unwrap();
        layer.remove("plane");
        layer.remove("active");
        let legacy = decode(&serde_json::to_vec(&value).unwrap()).unwrap();
        assert_eq!(legacy.art.layers[0].plane, motion_art::Plane::Foreground);
        assert_eq!(legacy.art.layers[0].active, None);
        value["art"]["layers"][0]["active"] = serde_json::json!({"start":0,"end":1,"extra":true});
        assert!(decode(&serde_json::to_vec(&value).unwrap()).is_err());
        value["art"]["layers"][0]["active"] = serde_json::Value::Null;
        value["art"]["layers"][0]["plane"] = serde_json::json!("unknown");
        assert!(decode(&serde_json::to_vec(&value).unwrap()).is_err());
    }
    #[test]
    fn active_art_checks_scene_duration_references_and_atomic_replacement() {
        let mut doc = ProjectDocument::new(SOURCE).unwrap();
        let mut item = rectangle();
        item.active = Some(motion_art::TimeRange {
            start: 0.0,
            end: 2.0,
        });
        doc.apply_art(motion_art::Command::Add(item.clone()))
            .unwrap();
        let before = encode(&doc).unwrap();
        item.active.as_mut().unwrap().end = 2.01;
        assert!(doc
            .apply_art(motion_art::Command::Replace(item.clone()))
            .is_err());
        assert_eq!(encode(&doc).unwrap(), before);
        item.active.as_mut().unwrap().end = 1.0;
        item.scene_id = "missing".into();
        assert!(doc.apply_art(motion_art::Command::Replace(item)).is_err());
        assert_eq!(encode(&doc).unwrap(), before);
        doc.source = SOURCE.replace("duration: 2", "duration: 1");
        assert!(doc.validate().is_err());
    }
    #[test]
    fn explicit_v1_migration_preserves_source_assets_and_resaves_v2() {
        let bytes = serde_json::to_vec(&serde_json::json!({"format_version":1,"source":SOURCE,"assets":[{"id":"room","path":"resources/room.png","kind":"image"}]})).unwrap();
        let mut doc = decode(&bytes).unwrap();
        assert_eq!(doc.format_version, 2);
        assert_eq!(doc.source, SOURCE);
        assert_eq!(doc.assets[0].id, "room");
        assert!(doc.art.layers.is_empty());
        doc.apply_art(motion_art::Command::Add(rectangle()))
            .unwrap();
        let saved = encode(&doc).unwrap();
        let reloaded = decode(&saved).unwrap();
        assert_eq!(reloaded.art, doc.art);
        assert_eq!(reloaded.source, SOURCE);
        let mut value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        value["art"] = serde_json::json!({"layers":[]});
        assert!(decode(&serde_json::to_vec(&value).unwrap()).is_err());
        let mut value: serde_json::Value = serde_json::from_slice(&saved).unwrap();
        value.as_object_mut().unwrap().remove("art");
        assert!(decode(&serde_json::to_vec(&value).unwrap()).is_err());
    }
    #[test]
    fn camera_angles_need_artwork_drawn_for_them() {
        let source = "characters: {}\nscenes: [{id: intro, duration: 2, events: [], composition: {camera: [{at: 0, x: 0, y: 0, zoom: 1}, {at: 1, x: 0, y: 0, zoom: 1, angle: high}]}}]\n";
        // Without artwork nothing would show the wrong side: accepted.
        let mut doc = ProjectDocument::new(source).unwrap();
        doc.art.layers.push(rectangle());
        let error = doc.validate().unwrap_err().to_string();
        assert!(
            error.contains("high angle") && error.contains("intro"),
            "{error}"
        );
        let mut high = rectangle();
        high.id = "shape-high".into();
        high.angle = Some("high".into());
        doc.art.layers.push(high);
        doc.validate().unwrap();
        doc.art.layers[1].angle = Some("dutch".into());
        let error = doc.validate().unwrap_err().to_string();
        assert!(error.contains("dutch") && error.contains("front, reverse, high, low"));
    }
    #[test]
    fn animated_prop_frames_and_lights_are_validated_against_the_project() {
        let rect = motion_art::Rect {
            x: 0.0,
            y: 0.0,
            width: 10.0,
            height: 10.0,
        };
        let mut prop = rectangle();
        prop.content = motion_art::Content::AnimatedImage {
            frames: vec![
                motion_art::ImageFrame {
                    asset_id: "one".into(),
                    duration: 0.5,
                },
                motion_art::ImageFrame {
                    asset_id: "two".into(),
                    duration: 0.5,
                },
            ],
            rect,
            playback: motion_art::Playback::Hold,
        };
        let mut doc = ProjectDocument::new(SOURCE).unwrap();
        let image = |id: &str| AssetReference {
            id: id.into(),
            path: format!("resources/{id}.png"),
            kind: AssetKind::Image,
        };
        doc.assets.push(image("one"));
        // Every frame must resolve, not only the first.
        assert!(doc
            .apply_art(motion_art::Command::Add(prop.clone()))
            .is_err());
        doc.assets.push(image("two"));
        doc.apply_art(motion_art::Command::Add(prop)).unwrap();
        assert!(remove_asset(&mut doc, "two").is_err());
        let lamp = |scene: &str, attachment: Option<&str>, end: f64| motion_art::Light {
            id: "lamp".into(),
            scene_id: scene.into(),
            visible: true,
            active: Some(motion_art::TimeRange { start: 0.0, end }),
            flicker: None,
            behind_actors: false,
            source: motion_art::LightSource::Radial {
                position: motion_art::Point { x: 1.0, y: 1.0 },
                radius: 10.0,
                aspect: 1.0,
                softness: 1.0,
                color: motion_art::Color {
                    r: 255,
                    g: 255,
                    b: 255,
                    a: 255,
                },
                intensity: 1.0,
                blend: motion_art::BlendMode::Screen,
                attachment: attachment.map(Into::into),
                track: Vec::new(),
                screen_glow: None,
            },
        };
        for bad in [
            lamp("nowhere", None, 1.0),
            lamp("intro", Some("GHOST"), 1.0),
            lamp("intro", None, 99.0),
        ] {
            assert!(doc.apply_art(motion_art::Command::AddLight(bad)).is_err());
        }
        assert!(doc.art.lights.is_empty());
        doc.apply_art(motion_art::Command::AddLight(lamp("intro", None, 1.0)))
            .unwrap();
        let reloaded = decode(&encode(&doc).unwrap()).unwrap();
        assert_eq!(reloaded.art, doc.art);
    }
    #[test]
    fn rejects_orphan_art_and_removing_referenced_images_transactionally() {
        let mut doc = ProjectDocument::new(SOURCE).unwrap();
        let mut layer = rectangle();
        layer.scene_id = "missing".into();
        assert!(doc.apply_art(motion_art::Command::Add(layer)).is_err());
        assert!(doc.art.layers.is_empty());
        let mut layer = rectangle();
        layer.attachment = Some("missing".into());
        assert!(doc.apply_art(motion_art::Command::Add(layer)).is_err());
        let mut layer = rectangle();
        layer.content = motion_art::Content::Image {
            asset_id: "room".into(),
            rect: motion_art::Rect {
                x: 0.0,
                y: 0.0,
                width: 10.0,
                height: 10.0,
            },
        };
        assert!(doc
            .apply_art(motion_art::Command::Add(layer.clone()))
            .is_err());
        doc.assets.push(AssetReference {
            id: "room".into(),
            path: "resources/room.png".into(),
            kind: AssetKind::Image,
        });
        doc.apply_art(motion_art::Command::Add(layer)).unwrap();
        assert!(remove_asset(&mut doc, "room").is_err());
        assert_eq!(doc.assets.len(), 1);
        assert_eq!(doc.art.layers.len(), 1);
        doc.source = SOURCE.replace("intro", "outro");
        assert!(doc.validate().is_err());
    }
    #[test]
    fn rejects_nonportable_paths_duplicate_ids_and_budgets() {
        let mut doc = ProjectDocument::new(SOURCE).unwrap();
        for path in [
            "/absolute",
            "../escape",
            "a/../b",
            "a//b",
            "a\\b",
            "C:drive",
            "./a",
            "a/",
            "a\0b",
        ] {
            doc.assets = vec![AssetReference {
                id: "x".into(),
                path: path.into(),
                kind: AssetKind::Other,
            }];
            assert!(doc.validate().is_err(), "{path}");
        }
        let asset = AssetReference {
            id: "x".into(),
            path: "safe".into(),
            kind: AssetKind::Other,
        };
        doc.assets = vec![asset.clone(), asset.clone()];
        assert!(doc.validate().is_err());
        doc.assets = vec![asset; MAX_ASSETS + 1];
        assert!(doc.validate().is_err());
        doc.assets.clear();
        doc.source = " ".repeat(MAX_SOURCE_BYTES + 1);
        assert!(doc.validate().is_err());
    }
    #[test]
    fn atomic_save_validates_before_replacement() {
        let dir = Dir::new();
        let path = dir.0.join("project.kilsat");
        let mut doc = ProjectDocument::new(SOURCE).unwrap();
        save_atomic(&path, &doc).unwrap();
        doc.source = "broken".into();
        assert!(save_atomic(&path, &doc).is_err());
        assert_eq!(load(&path).unwrap().source, SOURCE);
        doc.source = SOURCE.replace("intro", "outro");
        save_atomic(&path, &doc).unwrap();
        assert_eq!(load(&path).unwrap().source, doc.source);
        assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 1);
    }
    #[test]
    fn resolves_files_and_rejects_directories_and_symlink_escape() {
        let dir = Dir::new();
        let outside = Dir::new();
        let project = dir.0.join("a.kilsat");
        fs::write(dir.0.join("safe.wav"), b"audio").unwrap();
        let mut asset = AssetReference {
            id: "x".into(),
            path: "safe.wav".into(),
            kind: AssetKind::Audio,
        };
        assert_eq!(
            resolve_asset(&project, &asset).unwrap(),
            dir.0.join("safe.wav").canonicalize().unwrap()
        );
        fs::create_dir(dir.0.join("folder")).unwrap();
        asset.path = "folder".into();
        assert!(resolve_asset(&project, &asset).is_err());
        #[cfg(unix)]
        {
            fs::write(outside.0.join("secret"), b"secret").unwrap();
            std::os::unix::fs::symlink(&outside.0, dir.0.join("escape")).unwrap();
            asset.path = "escape/secret".into();
            assert!(resolve_asset(&project, &asset).is_err());
        }
    }
}
