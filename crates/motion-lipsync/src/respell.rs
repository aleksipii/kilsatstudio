//! Respellings: `pronunciations:` entries written as `say: <text>`. The text is
//! sent to the speech voice in place of the word, so any text-to-speech provider
//! can honor them. Every other entry is an ARPAbet override, which only the
//! text-estimated English mouth uses.
use std::collections::BTreeMap;

/// Marks a `pronunciations:` value as a respelling.
pub const SAY_PREFIX: &str = "say:";
/// Longest word and respelling, in characters.
pub const MAX_RESPELL_CHARS: usize = 64;

/// The respelling of a map value; `None` for an ARPAbet value.
pub fn respelling(value: &str) -> Option<&str> {
    value.strip_prefix(SAY_PREFIX).map(str::trim)
}

fn inner(c: char) -> bool {
    matches!(c, '\'' | '’' | '-')
}

/// A key a respelling can use: one lowercase word, with inner apostrophes or hyphens.
pub fn valid_word(word: &str) -> bool {
    let n = word.chars().count();
    (1..=MAX_RESPELL_CHARS).contains(&n)
        && word.chars().all(|c| c.is_alphabetic() || inner(c))
        && word.to_lowercase() == word
        && !word.starts_with(inner)
        && !word.ends_with(inner)
}

/// Letters, spaces, apostrophes and hyphens only: no digits or markup that a
/// voice could read as a command.
pub fn valid_spoken(spoken: &str) -> bool {
    spoken.chars().count() <= MAX_RESPELL_CHARS
        && spoken.chars().any(char::is_alphabetic)
        && spoken
            .chars()
            .all(|c| c.is_alphabetic() || inner(c) || c == ' ')
}

/// `text` as the voice should read it: every whole word with a respelling is
/// replaced, ignoring case. A compound or possessive without its own entry
/// (`Aino's`, `Aino-täti`) replaces the listed parts. Inflections are other words.
pub fn respell(map: &BTreeMap<String, String>, text: &str) -> String {
    let lookup = |word: &str| map.get(&word.to_lowercase()).and_then(|v| respelling(v));
    let mut out = String::with_capacity(text.len());
    let mut word = String::new();
    let flush = |word: &mut String, out: &mut String| {
        // Quotes around a word are not part of it.
        let start = word.len() - word.trim_start_matches(inner).len();
        let end = word.trim_end_matches(inner).len().max(start);
        let core = &word[start..end];
        out.push_str(&word[..start]);
        match lookup(core) {
            Some(spoken) => out.push_str(spoken),
            None => {
                for part in core.split_inclusive(inner) {
                    let stem = part.trim_end_matches(inner);
                    out.push_str(lookup(stem).unwrap_or(stem));
                    out.push_str(&part[stem.len()..]);
                }
            }
        }
        out.push_str(&word[end..]);
        word.clear();
    };
    for c in text.chars() {
        if c.is_alphanumeric() || inner(c) {
            word.push(c);
        } else {
            flush(&mut word, &mut out);
            out.push(c);
        }
    }
    flush(&mut word, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_words_are_replaced_and_everything_else_kept() {
        let map = BTreeMap::from([
            ("väinö".to_string(), "say: Vai nö".to_string()),
            ("aino".to_string(), "say: Eye no".to_string()),
            ("rizz".to_string(), "R IH Z".to_string()),
        ]);
        assert_eq!(
            respell(&map, "VÄINÖ, 'Aino'! Aino's aino-täti – rizz."),
            "Vai nö, 'Eye no'! Eye no's Eye no-täti – rizz."
        );
        // Inflected and longer words are other words.
        assert_eq!(respell(&map, "Ainon Ainola aino2"), "Ainon Ainola aino2");
        assert_eq!(respell(&map, "- ' -"), "- ' -");
    }

    #[test]
    fn respellings_are_checked_and_skipped_by_the_phoneme_overrides() {
        use crate::english::Pronunciations;
        let one = |k: &str, v: &str| BTreeMap::from([(k.to_string(), v.to_string())]);
        assert!(Pronunciations::from_map(&one("väinö", "say: Vai nö"))
            .unwrap()
            .is_empty());
        for (key, value) in [
            ("Aino", "say: Eye no"),
            ("two words", "say: x"),
            ("aino", "say: "),
            ("aino", "say: [[x]]"),
            ("aino", "Eye no"),
        ] {
            assert!(
                Pronunciations::from_map(&one(key, value)).is_err(),
                "{key}: {value}"
            );
        }
    }
}
