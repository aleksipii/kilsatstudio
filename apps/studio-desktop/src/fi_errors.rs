//! Finnish presentation of library error text.
//!
//! The crates keep their typed `#[error]` messages in English (their tests pin
//! them). The desktop shows errors through this table: known phrases are
//! translated, and a message that still reads as English afterwards is marked
//! as a technical message so the user knows it is not a Finnish instruction.
//! The table is not complete; unknown text is never hidden or rewritten.

/// (English phrase, Finnish replacement), matched case-sensitively in order.
const PHRASES: &[(&str, &str)] = &[
    ("must be finite", "täytyy olla äärellinen luku"),
    ("must be positive", "täytyy olla positiivinen"),
    ("must not be empty", "ei saa olla tyhjä"),
    ("is empty", "on tyhjä"),
    ("already exists", "on jo olemassa"),
    ("does not exist", "ei ole olemassa"),
    ("not found", "ei löytynyt"),
    ("permission denied", "ei oikeutta tiedostoon"),
    (
        "No such file or directory",
        "tiedostoa tai kansiota ei löydy",
    ),
    ("unsupported command", "komentoa ei tueta"),
    ("unknown field", "tuntematon kenttä"),
    ("invalid reference", "virheellinen viittaus"),
    ("syntax error", "kielioppivirhe"),
    ("cancelled", "peruttu"),
    ("timed out", "aikaraja ylittyi"),
    ("failed", "epäonnistui"),
    ("invalid", "virheellinen"),
    ("missing", "puuttuu"),
];

/// Words whose presence marks text as still English after translation.
const ENGLISH_MARKERS: &[&str] = &[
    "the", "is", "are", "was", "not", "must", "cannot", "expected", "requires", "unable", "could",
    "with", "from", "of", "at", "in", "for", "to", "and", "an", "a",
];

fn still_english(text: &str) -> bool {
    text.split(|c: char| !c.is_alphabetic())
        .filter(|w| !w.is_empty())
        .filter(|w| w.is_ascii())
        .any(|w| ENGLISH_MARKERS.contains(&w))
}

/// Finnish presentation of `text`. Finnish text passes through unchanged.
pub fn localize(text: &str) -> String {
    let mut out = text.to_owned();
    for (english, finnish) in PHRASES {
        out = out.replace(english, finnish);
    }
    if still_english(&out) {
        format!("{out} [tekninen viesti englanniksi]")
    } else {
        out
    }
}

#[cfg(test)]
mod tests {
    use super::localize;

    #[test]
    fn finnish_messages_are_untouched() {
        for text in [
            "Tallennus epäonnistui: levy on täynnä",
            "Projekti tallennettu: demo",
            "Vienti peruttu",
        ] {
            assert_eq!(localize(text), text);
        }
    }

    #[test]
    fn known_phrases_are_translated_inside_the_wrapped_message() {
        assert_eq!(
            localize("Palikkaa ei voitu lisätä: output already exists"),
            "Palikkaa ei voitu lisätä: output on jo olemassa"
        );
        assert!(localize("duration must be finite").contains("äärellinen"));
    }

    #[test]
    fn unknown_english_is_marked_not_hidden() {
        let out = localize("The renderer could not allocate a frame");
        assert!(out.starts_with("The renderer could not allocate a frame"));
        assert!(out.ends_with("[tekninen viesti englanniksi]"));
    }

    #[test]
    fn identifiers_and_numbers_do_not_trigger_the_marker() {
        assert_eq!(
            localize("Kohtaus scene_2: 24 fps"),
            "Kohtaus scene_2: 24 fps"
        );
    }
}
