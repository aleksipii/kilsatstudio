//! Imports a layered SVG illustration as a puppet draft.
//!
//! Group names (Finnish and English, see `docs/svg-puppet-import.md`) tell the
//! importer which group is the head, body, arms, legs, eyes, mouth shapes and so
//! on. The result is an ordinary `motion_rig::RigDefinition`, the same format
//! the character builder produces, plus diagnostics. Nothing is read except the
//! one SVG file; no network, no external files. Output is deterministic.
//!
//! The SVG is read with `roxmltree` and `svgtypes` (the parsers `usvg` is built
//! on) instead of `usvg` itself because `usvg` discards group names while it
//! simplifies the tree, and the names are the whole input here.

mod build;
mod diag;
pub mod naming;
mod preview;
mod scan;
mod shapes;

pub use build::MAX_PARTS;
pub use diag::{Code, Diagnostic, ImportError, Severity};
use motion_rig::RigDefinition;
pub use shapes::MAX_POINTS;
use std::io::Read;
use std::path::Path;

/// Largest SVG file accepted by default.
pub const DEFAULT_MAX_BYTES: usize = 2_000_000;
/// Longest accepted puppet id.
pub const MAX_ID: usize = 48;

/// What to do with groups whose names are not in the rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum UnknownGroups {
    /// Reject the import and name the group (default).
    #[default]
    Reject,
    /// Leave the group out and report a warning.
    SkipWithWarning,
}

#[derive(Debug, Clone)]
pub struct ImportOptions {
    /// Id of the produced rig definition.
    pub id: String,
    pub max_bytes: usize,
    pub unknown_groups: UnknownGroups,
}
impl Default for ImportOptions {
    fn default() -> Self {
        Self {
            id: "svg_puppet".into(),
            max_bytes: DEFAULT_MAX_BYTES,
            unknown_groups: UnknownGroups::Reject,
        }
    }
}

/// A previewable puppet draft.
#[derive(Debug, Clone, PartialEq)]
pub struct PuppetDraft {
    pub rig: RigDefinition,
    /// Warnings only; errors reject the import.
    pub diagnostics: Vec<Diagnostic>,
    /// SVG group role (as understood) and the rig part ids it became.
    pub recognised: Vec<(String, Vec<String>)>,
}

impl PuppetDraft {
    /// The draft in the project's rig YAML format.
    pub fn to_yaml(&self) -> String {
        serde_yaml::to_string(&self.rig).unwrap_or_default()
    }
    /// A static SVG picture of the rest pose, for a quick look at the draft.
    pub fn preview_svg(&self) -> Result<String, motion_rig::Error> {
        preview::preview_svg(&self.rig)
    }
}

/// Reads and imports a file. The size is checked before the whole file is read.
pub fn import_svg_file(path: &Path, options: &ImportOptions) -> Result<PuppetDraft, ImportError> {
    let file = std::fs::File::open(path).map_err(|e| ImportError::Io(e.to_string()))?;
    let mut data = Vec::new();
    file.take(options.max_bytes as u64 + 1)
        .read_to_end(&mut data)
        .map_err(|e| ImportError::Io(e.to_string()))?;
    import_svg(&data, options)
}

pub fn import_svg(data: &[u8], options: &ImportOptions) -> Result<PuppetDraft, ImportError> {
    if data.len() > options.max_bytes {
        return Err(ImportError::TooLarge {
            bytes: data.len(),
            max: options.max_bytes,
        });
    }
    let valid_id = !options.id.is_empty()
        && options.id.len() <= MAX_ID
        && options
            .id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    if !valid_id {
        return Err(ImportError::InvalidId(options.id.clone()));
    }
    let text = std::str::from_utf8(data).map_err(|_| ImportError::NotUtf8)?;
    let doc = roxmltree::Document::parse(text).map_err(|e| ImportError::Xml(e.to_string()))?;
    let root = doc.root_element();
    if root.tag_name().name() != "svg" || root.tag_name().namespace() != Some(scan::SVG_NS) {
        return Err(ImportError::NotSvg);
    }
    let mut diagnostics = Vec::new();
    scan::scan(&doc, &mut diagnostics);
    let collected = shapes::collect(&doc, options.unknown_groups, &mut diagnostics);
    let built = build::build(&options.id, &collected, &mut diagnostics);
    let Some(built) = built.filter(|_| !has_errors(&diagnostics)) else {
        return Err(ImportError::Rejected(sorted(diagnostics)));
    };
    if built.rig.validate().is_err() {
        diagnostics.push(Diagnostic::error(
            Code::RigRejected,
            "",
            "Rigi hylkäsi luonnoksen. Yleisin syy on itseään leikkaava muoto: korjaa muotojen reunat niin, etteivät ne risteä.",
        ));
        return Err(ImportError::Rejected(sorted(diagnostics)));
    }
    Ok(PuppetDraft {
        rig: built.rig,
        diagnostics: sorted(diagnostics),
        recognised: built.parts_by_group,
    })
}

fn has_errors(list: &[Diagnostic]) -> bool {
    list.iter().any(|d| d.severity == Severity::Error)
}

/// Errors first, then warnings, each in document order; fully deterministic.
fn sorted(mut list: Vec<Diagnostic>) -> Vec<Diagnostic> {
    list.sort_by_key(|d| std::cmp::Reverse(d.severity));
    list.dedup();
    list
}
