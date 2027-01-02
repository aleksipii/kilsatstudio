//! The words of other common screenplay layouts, as pure line recognisers.
//! [`super::parse_rows`] decides what each line means in its place; nothing
//! here guesses who speaks.
use super::EMOTION_WORDS;
use crate::auto_direction::parser::split_annotation;

/// Other spellings of the five emotions: Finnish case forms and common English
/// words for the same feeling.
const EMOTION_FORMS: [(&str, &[&str]); 5] = [
    ("neutral", &["neutraalisti", "neutraalina"]),
    (
        "happy",
        &[
            "iloisena",
            "iloisesti",
            "happily",
            "cheerful",
            "cheerfully",
            "delighted",
        ],
    ),
    ("sad", &["surullisena", "surullisesti", "sadly"]),
    (
        "surprised",
        &["yllättyneenä", "yllättyneesti", "yllättyneen"],
    ),
    (
        "angry",
        &[
            "vihaisena",
            "vihaisesti",
            "kiukkuinen",
            "kiukkuisena",
            "kiukkuisesti",
            "angrily",
            "furious",
            "furiously",
        ],
    ),
];

/// The emotion id of one word, or `None` if it is not one the rows can hold.
pub(super) fn emotion(word: &str) -> Option<&'static str> {
    let word = word.to_lowercase();
    EMOTION_WORDS
        .iter()
        .find(|(finnish, id)| *finnish == word || *id == word)
        .map(|(_, id)| *id)
        .or_else(|| {
            EMOTION_FORMS
                .iter()
                .find(|(_, forms)| forms.contains(&word.as_str()))
                .map(|(id, _)| *id)
        })
}

/// Other names a scene heading may use for a set id, without dots over letters.
const SET_NAMES: [(&str, &[&str]); 13] = [
    ("kahvila", &["cafe", "café", "coffee shop"]),
    ("toimisto", &["office"]),
    ("pysakki", &["bus stop"]),
    ("hautausmaa", &["cemetery", "graveyard"]),
    (
        "keskusta",
        &["downtown", "city center", "city centre", "town center"],
    ),
    (
        "asuinalue",
        &["residential area", "neighbourhood", "neighborhood"],
    ),
    ("tori", &["market", "market square"]),
    (
        "lahikauppa",
        &["grocery store", "corner shop", "convenience store"],
    ),
    ("huoltoasema", &["gas station", "petrol station"]),
    ("puisto", &["park"]),
    ("katto", &["roof", "rooftop"]),
    ("kuja", &["alley"]),
    ("metroasema", &["metro station", "subway station"]),
];

fn fold(name: &str) -> String {
    name.to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace(['ä', 'å'], "a")
        .replace('ö', "o")
}

/// The set a heading names: its id, the id with Finnish dots, or a common
/// English name. Exact ids (ignoring case) come first.
pub(super) fn set_id<'a>(name: &str, sets: &'a [String]) -> Option<&'a String> {
    if let Some(set) = super::known(name, sets) {
        return Some(set);
    }
    let folded = fold(name);
    let id = SET_NAMES
        .iter()
        .find(|(_, names)| names.iter().any(|n| fold(n) == folded))
        .map_or(folded.as_str(), |(id, _)| *id);
    let mut found = sets.iter().filter(|set| fold(set) == id);
    found.next().filter(|_| found.next().is_none())
}

const DASHES: [char; 3] = ['-', '–', '—'];

const TIMES: [&str; 14] = [
    "day",
    "night",
    "morning",
    "evening",
    "afternoon",
    "later",
    "continuous",
    "päivä",
    "yö",
    "aamu",
    "ilta",
    "iltapäivä",
    "myöhemmin",
    "jatkuu",
];

/// The place without a closing `- DAY`, `– ILTA` and the like.
fn without_time(place: &str) -> &str {
    let place = place.trim().trim_end_matches('.');
    if let Some((at, dash)) = place.char_indices().rfind(|(_, c)| DASHES.contains(c)) {
        let time = place[at + dash.len_utf8()..].trim().to_lowercase();
        if TIMES.contains(&time.as_str()) {
            return place[..at].trim();
        }
    }
    place
}

/// The place of a screenplay scene heading: `INT. PARK - DAY`, `ULKO. PUISTO`,
/// `KOHTAUS 1 – PUISTO`, `Scene 2: Park`. Empty when the heading names none.
pub(super) fn scene_heading(line: &str) -> Option<&str> {
    for prefix in ["INT./EXT.", "INT.", "EXT.", "SISÄ.", "ULKO."] {
        if let Some(place) = line.strip_prefix(prefix) {
            return Some(without_time(place));
        }
    }
    let (word, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
    if !matches!(word.to_lowercase().as_str(), "kohtaus" | "scene") {
        return None;
    }
    let rest = rest.trim_start();
    let after_number = rest.trim_start_matches(|c: char| c.is_ascii_digit());
    let numbered = after_number.len() < rest.len();
    let after_number = after_number.trim_start();
    let place = after_number.trim_start_matches(|c| DASHES.contains(&c) || c == ':' || c == '.');
    let separated = place.len() < after_number.len();
    (separated || (numbered && place.is_empty())).then(|| without_time(place))
}

/// `Paikka: Puisto` and the like; only for headers that are not a character.
pub(super) fn is_place_header(header: &str) -> bool {
    matches!(
        header.to_lowercase().as_str(),
        "kohtaus" | "scene" | "paikka" | "set" | "location"
    )
}

const NUMBERS: [(&str, f64); 31] = [
    ("yksi", 1.0),
    ("yhden", 1.0),
    ("one", 1.0),
    ("puolitoista", 1.5),
    ("puolentoista", 1.5),
    ("kaksi", 2.0),
    ("kahden", 2.0),
    ("two", 2.0),
    ("kolme", 3.0),
    ("kolmen", 3.0),
    ("three", 3.0),
    ("neljä", 4.0),
    ("neljän", 4.0),
    ("four", 4.0),
    ("viisi", 5.0),
    ("viiden", 5.0),
    ("five", 5.0),
    ("kuusi", 6.0),
    ("kuuden", 6.0),
    ("six", 6.0),
    ("seitsemän", 7.0),
    ("seven", 7.0),
    ("kahdeksan", 8.0),
    ("eight", 8.0),
    ("yhdeksän", 9.0),
    ("nine", 9.0),
    ("kymmenen", 10.0),
    ("ten", 10.0),
    ("viidentoista", 15.0),
    ("viisitoista", 15.0),
    ("fifteen", 15.0),
];

const PAUSE_WORDS: [&str; 6] = [
    "tauko",
    "tauon",
    "hiljaisuus",
    "hiljaisuutta",
    "pause",
    "silence",
];
const UNITS: [&str; 8] = [
    "s", "sek", "sec", "sekunti", "sekuntia", "sekunnin", "second", "seconds",
];
const FILLERS: [&str; 10] = [
    "pitkä", "lyhyt", "noin", "about", "long", "short", "a", "of", "the", "for",
];

/// The length of a pause written out in words, such as `pause 2 s` or
/// `Kahden sekunnin hiljaisuus`. Every word must be understood.
pub(super) fn pause_seconds(phrase: &str, needs_unit: bool) -> Option<f64> {
    let phrase = phrase.to_lowercase();
    let (mut pause, mut unit, mut seconds) = (false, false, None);
    for token in phrase.split_whitespace() {
        let token = token.trim_matches([',', '.']);
        if token.is_empty() {
            continue;
        }
        if PAUSE_WORDS.contains(&token) {
            pause = true;
        } else if UNITS.contains(&token) {
            unit = true;
        } else if !FILLERS.contains(&token) {
            let digits = token.strip_suffix('s').unwrap_or(token);
            let number = NUMBERS
                .iter()
                .find(|(word, _)| *word == token)
                .map(|(_, n)| *n)
                .or_else(|| {
                    digits
                        .starts_with(|c: char| c.is_ascii_digit())
                        .then(|| digits.replace(',', ".").parse().ok())?
                });
            unit |= digits.len() < token.len() && number.is_some();
            if seconds.replace(number?).is_some() {
                return None;
            }
        }
    }
    seconds.filter(|_| pause && (unit || !needs_unit))
}

/// The inside of a line that is one pair of parentheses and nothing else.
pub(super) fn parenthetical(line: &str) -> Option<&str> {
    line.strip_prefix('(')?
        .strip_suffix(')')
        .filter(|inside| !inside.contains(['(', ')']))
        .map(str::trim)
}

/// `NAME`, `NAME (tag)` or `NAME [tag]`. `None` when the brackets are broken.
pub(super) fn name_and_tag(header: &str) -> Option<(&str, Option<&str>)> {
    let (open, close) = if header.contains('(') {
        ('(', ')')
    } else if header.contains('[') {
        ('[', ']')
    } else {
        return Some((header, None));
    };
    split_annotation(header, open, close)
        .ok()
        .map(|(name, tag)| (name, Some(tag)))
}

/// A cue tag that only says the speech goes on.
pub(super) fn is_continued(tag: &str) -> bool {
    matches!(
        tag.to_lowercase().as_str(),
        "cont'd" | "cont’d" | "contd" | "jatk." | "jatkuu"
    )
}

fn name_words(text: &str) -> bool {
    text.split_whitespace().count() <= 3
        && text
            .chars()
            .all(|c| c.is_alphanumeric() || " -_.'’".contains(c))
}

/// A short capitalised header, as a speaker's name is written before a colon.
pub(super) fn looks_like_name(header: &str) -> bool {
    let name = name_and_tag(header).map_or(header, |(name, _)| name);
    name_words(name)
        && name
            .split_whitespace()
            .all(|word| word.starts_with(|c: char| !c.is_lowercase()))
}

/// A line that reads as a screenplay cue: a short name all in capitals.
pub(super) fn looks_like_cue(line: &str) -> bool {
    let name = name_and_tag(line).map_or(line, |(name, _)| name);
    name_words(name)
        && !name.ends_with('.')
        && name.chars().any(char::is_alphabetic)
        && !name.chars().any(char::is_lowercase)
}

/// Whether a wrapped line plainly goes on from `said`: it follows a comma, or
/// starts in lower case in the middle of a sentence.
pub(super) fn continues(said: &str, next: &str) -> bool {
    said.ends_with([',', ';'])
        || (next.starts_with(char::is_lowercase)
            && !said.ends_with(['.', '!', '?', '…', '"', '”', '»']))
}

/// The dialogue after a leading dash.
pub(super) fn after_dash(line: &str) -> Option<&str> {
    line.strip_prefix(DASHES).map(str::trim_start)
}

/// `NAME - words`, with spaces around the dash.
pub(super) fn dash_separated(line: &str) -> Option<(&str, &str)> {
    [" - ", " – ", " — "]
        .iter()
        .filter_map(|dash| line.split_once(dash))
        .min_by_key(|(name, _)| name.len())
        .map(|(name, said)| (name.trim(), said.trim()))
}

const SPEECH_VERBS: [&str; 20] = [
    "sanoo", "sanoi", "vastaa", "vastasi", "kysyy", "kysyi", "huutaa", "huusi", "kuiskaa",
    "kuiskasi", "says", "said", "asks", "asked", "replies", "replied", "answers", "answered",
    "shouts", "shouted",
];

/// `Kiire sanoo`, `says Kiire` or `Noutaja vastaa iloisesti`.
pub(super) struct Said<'a> {
    pub name: &'a str,
    pub adverb: Option<&'a str>,
}

fn said(clause: &str) -> Option<Said<'_>> {
    let clause = clause.trim().trim_end_matches(['.', '!', ',', ':']);
    let words: Vec<&str> = clause.split_whitespace().collect();
    let (first, second, adverb) = match words[..] {
        [a, b] => (a, b, None),
        [a, b, c] => (a, b, Some(c)),
        _ => return None,
    };
    let verb = |word: &str| SPEECH_VERBS.contains(&word.to_lowercase().as_str());
    let name = if verb(second) {
        first
    } else if verb(first) {
        second
    } else {
        return None;
    };
    (name.starts_with(char::is_uppercase)).then_some(Said { name, adverb })
}

/// The words as their own sentence: the comma before the attribution goes.
fn sentence(words: &str) -> String {
    let words = words.trim();
    match words.strip_suffix(',') {
        Some(head) => format!("{}.", head.trim_end()),
        None => words.to_string(),
    }
}

/// `Words, Kiire sanoo.` after a leading dash.
pub(super) fn dash_attribution(line: &str) -> Option<(String, Said<'_>)> {
    line.char_indices()
        .rev()
        .filter(|(_, c)| matches!(c, ',' | '.' | '!' | '?' | '…'))
        .find_map(|(at, mark)| {
            let (head, tail) = line.split_at(at + mark.len_utf8());
            if !tail.starts_with(char::is_whitespace) {
                return None;
            }
            said(tail).map(|who| (sentence(head), who))
        })
}

const QUOTES: [(char, char); 4] = [('"', '"'), ('”', '”'), ('“', '”'), ('»', '»')];

/// `"Words," Kiire sanoo.` or `Kiire says, "Words."` with one quotation.
pub(super) fn quote_attribution(line: &str) -> Option<(String, Said<'_>)> {
    let (at, open) = line
        .char_indices()
        .find(|(_, c)| QUOTES.iter().any(|(open, _)| open == c))?;
    let close = QUOTES.iter().find(|(o, _)| *o == open)?.1;
    let (before, quoted) = line.split_at(at);
    let (words, after) = quoted[open.len_utf8()..].split_once(close)?;
    if after.contains([open, close]) {
        return None;
    }
    let after = after.trim().trim_start_matches(',');
    let who = if before.is_empty() {
        said(after)?
    } else if after.is_empty() && before.trim_end().ends_with([',', ':']) {
        said(before)?
    } else {
        return None;
    };
    Some((sentence(words), who))
}

pub(super) fn starts_quote(line: &str) -> bool {
    line.starts_with(|c| QUOTES.iter().any(|(open, _)| *open == c))
}
