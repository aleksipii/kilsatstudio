//! Series continuity (K29): does this episode's cast still look and sound like
//! the saved cast (K27)? Like the shot checks in [`crate::ContinuityNote`],
//! this only reports; nothing in the episode is changed by checking.
//!
//! Characters are matched by id. Appearance is the character's `asset` and
//! `rig`, voice its `voice` block. Characters that only one side has are not
//! differences.
//!
//! An intentional difference is remembered in the screenplay as a comment line
//! of its own at column 0:
//!
//! ```yaml
//! # koeta-poikkeus asu AINO 3f9a0c1d2e4b5a69
//! ```
//!
//! A comment needs no new project format: builds without this check open the
//! file unchanged. The last field fingerprints both values, so the warning
//! returns if either the episode or the cast changes again. The formatter keeps
//! column-0 comments; [`keep_cast_exceptions`] carries the lines over an edit
//! that re-encodes the screenplay without its comments.

use crate::{Character, ContinuitySeverity, Script, VoiceConfig};
use sha2::{Digest, Sha256};

const MARK: &str = "# koeta-poikkeus ";

/// What differs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CastAspect {
    Appearance,
    Voice,
}

impl CastAspect {
    /// The word used in the exception line.
    fn key(self) -> &'static str {
        match self {
            Self::Appearance => "asu",
            Self::Voice => "ääni",
        }
    }
    /// Finnish name shown in the editor.
    pub fn label(self) -> &'static str {
        match self {
            Self::Appearance => "Ulkoasu",
            Self::Voice => "Ääni",
        }
    }
}

/// One character whose appearance or voice differs from the cast.
#[derive(Debug, Clone, PartialEq)]
pub struct CastDifference {
    pub actor: String,
    pub aspect: CastAspect,
    /// A [`ContinuitySeverity::Warning`], or a hint once marked intentional.
    pub severity: ContinuitySeverity,
    /// Finnish description.
    pub message: String,
    /// Identifies this exact pair of values.
    pub fingerprint: String,
}

impl CastDifference {
    pub fn intentional(&self) -> bool {
        self.severity == ContinuitySeverity::Hint
    }

    fn line(&self) -> String {
        format!(
            "{MARK}{} {} {}",
            self.aspect.key(),
            self.actor,
            self.fingerprint
        )
    }
}

fn fingerprint<T: serde::Serialize>(episode: &T, cast: &T) -> String {
    // Through `Value`, whose maps are ordered, so the text is stable.
    let text = serde_json::to_value((episode, cast))
        .map(|value| value.to_string())
        .unwrap_or_default();
    Sha256::digest(text.as_bytes())[..8]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn voice_text(voice: Option<&VoiceConfig>) -> String {
    match voice {
        None => "ei puheääntä".into(),
        Some(v) => format!(
            "{} ({}, nopeus {})",
            v.preset,
            v.language,
            v.speed.to_string().replace('.', ",")
        ),
    }
}

fn differences(actor: &str, own: &Character, cast: &Character) -> Vec<CastDifference> {
    let difference = |aspect, message, fingerprint| CastDifference {
        actor: actor.into(),
        aspect,
        severity: ContinuitySeverity::Warning,
        message,
        fingerprint,
    };
    let mut out = Vec::new();
    if own.asset != cast.asset || own.rig != cast.rig {
        out.push(difference(
            CastAspect::Appearance,
            format!("{actor}: ulkoasu tai asu on eri kuin näyttelijätiedostossa."),
            fingerprint(&(&own.asset, &own.rig), &(&cast.asset, &cast.rig)),
        ));
    }
    if own.voice != cast.voice {
        out.push(difference(
            CastAspect::Voice,
            format!(
                "{actor}: ääni on eri. Jaksossa {}, näyttelijätiedostossa {}.",
                voice_text(own.voice.as_ref()),
                voice_text(cast.voice.as_ref())
            ),
            fingerprint(&own.voice, &cast.voice),
        ));
    }
    out
}

/// Differences between `episode` and `cast`, ordered by character then aspect.
/// `source` is the episode's screenplay text, which holds the exceptions.
pub fn compare_cast(episode: &Script, cast: &Script, source: &str) -> Vec<CastDifference> {
    let allowed: Vec<&str> = exception_lines(source).collect();
    let mut out: Vec<CastDifference> = episode
        .characters
        .iter()
        .filter_map(|(id, own)| Some((id, own, cast.characters.get(id)?)))
        .flat_map(|(id, own, cast)| differences(id, own, cast))
        .collect();
    for difference in &mut out {
        if allowed.contains(&difference.line().as_str()) {
            difference.severity = ContinuitySeverity::Hint;
        }
    }
    out
}

fn exception_lines(source: &str) -> impl Iterator<Item = &str> {
    source
        .lines()
        .map(str::trim_end)
        .filter(|line| line.starts_with(MARK))
}

/// Whether `line` is an exception for this character and aspect.
fn is_for(line: &str, actor: &str, aspect: CastAspect) -> bool {
    line.trim_end()
        .strip_prefix(MARK)
        .and_then(|rest| rest.strip_prefix(aspect.key()))
        .and_then(|rest| rest.strip_prefix(' '))
        .and_then(|rest| rest.rsplit_once(' '))
        .is_some_and(|(of, _)| of == actor)
}

/// `source` without the exception for this character and aspect.
pub fn withdraw_cast_exception(source: &str, actor: &str, aspect: CastAspect) -> String {
    source
        .split_inclusive('\n')
        .filter(|line| !is_for(line, actor, aspect))
        .collect()
}

fn append(source: &mut String, line: &str) {
    if !source.is_empty() && !source.ends_with('\n') {
        source.push('\n');
    }
    // A blank line sets the block of exceptions apart from the screenplay.
    if source
        .lines()
        .next_back()
        .is_some_and(|last| !last.trim().is_empty() && !last.starts_with(MARK))
    {
        source.push('\n');
    }
    source.push_str(line);
    source.push('\n');
}

/// `source` with `difference` marked as intentional.
pub fn allow_cast_difference(source: &str, difference: &CastDifference) -> String {
    let mut out = withdraw_cast_exception(source, &difference.actor, difference.aspect);
    append(&mut out, &difference.line());
    out
}

/// `edited` with the exception lines of `original` that it lost, for edits that
/// re-encode the screenplay without comments.
pub fn keep_cast_exceptions(original: &str, mut edited: String) -> String {
    for line in exception_lines(original) {
        if !exception_lines(&edited).any(|kept| kept == line) {
            append(&mut edited, line);
        }
    }
    edited
}

#[cfg(test)]
mod tests {
    use super::*;

    const EPISODE: &str = "\
project: {title: t, fps: 24, width: 640, height: 360}
characters:
  AINO: {asset: a, voice: {provider: kokoro, preset: af_sky, language: en-us, speed: 1.0}}
  RANE: {asset: r2}
  UUSI: {asset: u}
scenes: []
";
    const CAST: &str = "\
characters:
  AINO: {asset: a, voice: {provider: kokoro, preset: af_bella, language: en-us, speed: 1.0}}
  RANE: {asset: r}
  MUU: {asset: m}
scenes: []
project: {title: c, fps: 24, width: 640, height: 360}
";

    fn compare(source: &str) -> Vec<CastDifference> {
        let cast = crate::parse(CAST).unwrap();
        compare_cast(&crate::parse(source).unwrap(), &cast, source)
    }

    fn found(source: &str) -> Vec<(String, CastAspect, bool)> {
        compare(source)
            .into_iter()
            .map(|d| (d.actor.clone(), d.aspect, d.intentional()))
            .collect()
    }

    #[test]
    fn changed_voice_and_appearance_are_reported_in_finnish() {
        let all = compare(EPISODE);
        assert_eq!(
            found(EPISODE),
            vec![
                ("AINO".into(), CastAspect::Voice, false),
                ("RANE".into(), CastAspect::Appearance, false),
            ]
        );
        assert!(all[0].message.contains("ääni on eri"), "{}", all[0].message);
        assert!(all[0].message.contains("af_sky"));
        assert!(all[0].message.contains("af_bella"));
        assert!(all[1].message.contains("asu on eri"), "{}", all[1].message);
        let cast = crate::parse(CAST).unwrap();
        assert!(compare_cast(&cast, &cast, CAST).is_empty());
    }

    #[test]
    fn one_exception_leaves_the_other_warning_and_can_be_withdrawn() {
        let marked = allow_cast_difference(EPISODE, &compare(EPISODE)[0]);
        crate::parse(&marked).unwrap();
        assert_eq!(
            found(&marked),
            vec![
                ("AINO".into(), CastAspect::Voice, true),
                ("RANE".into(), CastAspect::Appearance, false),
            ]
        );
        assert_eq!(allow_cast_difference(&marked, &compare(&marked)[0]), marked);
        let both = allow_cast_difference(&marked, &compare(&marked)[1]);
        assert!(compare(&both).iter().all(CastDifference::intentional));
        let back = withdraw_cast_exception(&both, "AINO", CastAspect::Voice);
        assert_eq!(
            found(&back),
            vec![
                ("AINO".into(), CastAspect::Voice, false),
                ("RANE".into(), CastAspect::Appearance, true),
            ]
        );
    }

    #[test]
    fn a_further_change_warns_again() {
        let marked = allow_cast_difference(EPISODE, &compare(EPISODE)[0]);
        let changed = marked.replace("af_sky", "am_michael");
        assert!(!compare(&changed)[0].intentional());
    }

    #[test]
    fn exceptions_survive_formatting_edits_and_re_encoding() {
        let marked = allow_cast_difference(EPISODE, &compare(EPISODE)[0]);
        let formatted = crate::format::format_source(&marked).unwrap().text;
        let script = crate::parse(&marked).unwrap();
        let preserved = crate::to_source_preserving(&script, &marked).unwrap();
        let rewritten = keep_cast_exceptions(&marked, crate::to_source(&script).unwrap());
        for text in [formatted, preserved, rewritten] {
            assert!(compare(&text)[0].intentional(), "{text}");
            assert_eq!(exception_lines(&text).count(), 1, "{text}");
        }
    }
}
