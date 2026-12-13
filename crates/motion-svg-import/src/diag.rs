//! Typed diagnostics with Finnish, actionable messages.

use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    /// The import continues; the draft may be incomplete or approximate.
    Warning,
    /// The import is rejected.
    Error,
}

/// What went wrong. Stable for tests and for UI to branch on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Code {
    ExternalReference,
    UnsupportedElement,
    UnsupportedStyle,
    NonFiniteGeometry,
    BadShape,
    TooManyPoints,
    TooManyParts,
    UnknownGroup,
    UngroupedShape,
    DuplicateGroup,
    MissingPart,
    MissingLimb,
    MissingMouth,
    EmptyGroup,
    HiddenGroup,
    MultipleMouthShapes,
    OrphanVariant,
    RigRejected,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub severity: Severity,
    pub code: Code,
    /// Group or element the message is about; empty for the whole file.
    pub location: String,
    /// Finnish message that says what to change in the SVG.
    pub message: String,
}

impl Diagnostic {
    pub(crate) fn new(
        severity: Severity,
        code: Code,
        location: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            severity,
            code,
            location: location.into(),
            message: message.into(),
        }
    }
    pub(crate) fn error(
        code: Code,
        location: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self::new(Severity::Error, code, location, message)
    }
    pub(crate) fn warning(
        code: Code,
        location: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self::new(Severity::Warning, code, location, message)
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let kind = match self.severity {
            Severity::Warning => "varoitus",
            Severity::Error => "virhe",
        };
        if self.location.is_empty() {
            write!(f, "{kind}: {}", self.message)
        } else {
            write!(f, "{kind} ({}): {}", self.location, self.message)
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    #[error("SVG-tiedosto on liian suuri ({bytes} tavua, enintään {max} sallittu). Yksinkertaista kuvitusta tai poista upotetut kuvat.")]
    TooLarge { bytes: usize, max: usize },
    #[error("SVG-tiedostoa ei voitu lukea: {0}")]
    Io(String),
    #[error("SVG-tiedosto ei ole kelvollista UTF-8-tekstiä.")]
    NotUtf8,
    #[error("SVG-tiedosto ei ole kelvollista XML:ää: {0}")]
    Xml(String),
    #[error("Tiedoston juurielementti ei ole <svg>. Tallenna kuvitus tavallisena SVG-tiedostona.")]
    NotSvg,
    #[error("Hahmon tunnus «{0}» ei kelpaa. Käytä kirjaimia, numeroita, alaviivaa ja väliviivaa (enintään 48 merkkiä).")]
    InvalidId(String),
    #[error("{}", rejected_message(.0))]
    Rejected(Vec<Diagnostic>),
}

fn rejected_message(list: &[Diagnostic]) -> String {
    let errors = list
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .count();
    let mut text = format!("SVG-tuonti hylättiin ({errors} virhettä):");
    for d in list {
        text.push_str("\n  - ");
        text.push_str(&d.to_string());
    }
    text
}

impl ImportError {
    /// The diagnostics of a rejected import; empty for other failures.
    pub fn diagnostics(&self) -> &[Diagnostic] {
        match self {
            ImportError::Rejected(list) => list,
            _ => &[],
        }
    }
}
