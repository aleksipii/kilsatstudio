//! Reuse of the expanded script behind [`crate::evaluate`].
//!
//! The entry is keyed by the whole authored script, compared by value, so an
//! edit of any field is a miss and a stale frame cannot be returned. Errors are
//! not cached.
use crate::{Error, ValidatedScript};
use motion_script::Script;
use std::cell::RefCell;
use std::sync::Arc;

/// An editor draws the authored script and at most one live-drag variant of it.
const ENTRIES: usize = 2;

thread_local! {
    static RECENT: RefCell<Vec<(Arc<Script>, ValidatedScript)>> = const { RefCell::new(Vec::new()) };
}
#[cfg(test)]
thread_local! {
    static EXPANSIONS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

pub(crate) fn validated(script: &Script) -> Result<ValidatedScript, Error> {
    RECENT.with_borrow_mut(|recent| {
        if let Some(found) = recent.iter().position(|(source, _)| **source == *script) {
            recent[..=found].rotate_right(1);
        } else {
            let source = Arc::new(script.clone());
            let validated = ValidatedScript::new(source.clone())?;
            #[cfg(test)]
            EXPANSIONS.set(EXPANSIONS.get() + 1);
            recent.truncate(ENTRIES - 1);
            recent.insert(0, (source, validated));
        }
        Ok(recent[0].1.clone())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCE: &str = "characters: {A: {asset: a, voice: {provider: kokoro, preset: af_heart, language: en-us, speed: 1.0}}}
scenes: [{id: s, duration: 6, events: [{type: speak, at: 1, actor: A, text: Hi}]}]
rules: {cam: {on: speak, then: {type: camera, preset: push_in, duration: 2}}}
";

    fn expansions() -> usize {
        EXPANSIONS.get()
    }

    #[test]
    fn playhead_moves_reuse_the_expansion_until_the_script_changes() {
        let script = motion_script::parse(SOURCE).unwrap();
        let start = expansions();
        for frame in 0..48 {
            crate::evaluate(&script, 0, f64::from(frame) / 24.0).unwrap();
        }
        // An equal script, such as a clone or a reparse, is the same source.
        crate::evaluate(&motion_script::parse(SOURCE).unwrap(), 0, 1.0).unwrap();
        assert_eq!(expansions() - start, 1);

        let mut edited = script.clone();
        edited.rules.get_mut("cam").unwrap().set_enabled(false);
        let on = crate::evaluate(&script, 0, 2.0).unwrap();
        let off = crate::evaluate(&edited, 0, 2.0).unwrap();
        assert_ne!(on.camera, off.camera, "the edit is not served stale");
        assert_eq!(expansions() - start, 2);
        // Alternating between the two keeps both.
        assert_eq!(crate::evaluate(&script, 0, 2.0).unwrap(), on);
        assert_eq!(crate::evaluate(&edited, 0, 2.0).unwrap(), off);
        assert_eq!(expansions() - start, 2);
    }

    #[test]
    fn cached_frames_equal_a_fresh_evaluation_and_errors_stay_errors() {
        let script = motion_script::parse(SOURCE).unwrap();
        let fresh = ValidatedScript::new(Arc::new(script.clone())).unwrap();
        for time in [0.0, 1.5, 2.0, 6.0] {
            assert_eq!(
                crate::evaluate(&script, 0, time).unwrap(),
                fresh.evaluate(0, time).unwrap()
            );
        }
        let mut broken = script.clone();
        broken.scenes[0].duration = f64::NAN;
        assert!(crate::evaluate(&broken, 0, 0.0).is_err());
        assert!(crate::evaluate(&broken, 0, 0.0).is_err());
        assert!(crate::evaluate(&script, 9, 0.0).is_err());
    }
}
