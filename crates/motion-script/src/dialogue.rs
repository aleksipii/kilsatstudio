//! Dialogue written as rows (speaker and text) turned into a [`Story`], which
//! the story compiler then makes into an ordinary screenplay. Nothing here adds
//! a parser, clock or evaluator for animation: [`story_text`] is the input of
//! [`crate::story::compile_story`].
//!
//! Every input problem is reported with the row it came from; no row is ever
//! skipped or shortened.
use crate::story::{
    estimate_line_seconds, Beat, CastMember, Story, StoryIssue, StoryScene, EMOTIONS,
    MAX_HOLD_SECONDS, MAX_LINE_CHARS, MAX_SCENE_BEATS, MAX_STORY_BEATS, MAX_STORY_BYTES,
    MAX_STORY_CAST, MAX_STORY_SCENES, MAX_TITLE_CHARS, STORY_VERSION,
};
use crate::{Event, Script};
use std::collections::{BTreeMap, BTreeSet};

mod layouts;

/// Speakers who can stand on stage in one scene, in order of first line.
pub const STAGE_ORDER: [&str; 5] = ["left", "right", "center", "far_left", "far_right"];
/// Shortest pause row.
pub const MIN_PAUSE_SECONDS: f64 = 0.1;

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Row {
    /// Starts a new scene on a set.
    Scene {
        set: String,
    },
    Line {
        speaker: String,
        text: String,
        /// One of [`EMOTIONS`].
        #[serde(default, skip_serializing_if = "Option::is_none")]
        emotion: Option<String>,
    },
    Pause {
        seconds: f64,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum Problem {
    NoLines,
    Title,
    EmptyText,
    TextTooLong(usize),
    UnknownCharacter(String),
    UnknownSet(String),
    UnknownEmotion(String),
    BadPause,
    /// A scene heading followed by no line or pause.
    EmptyScene,
    /// A scene with only pauses.
    SceneWithoutSpeaker,
    TooManyLinesInScene(usize),
    TooManyLines(usize),
    TooManyScenes(usize),
    TooManyCharacters(usize),
    TooManySpeakersInScene(usize),
    /// A pasted line that is in none of the layouts [`parse_rows`] reads.
    Unreadable,
    /// A line in dashes or quotes that does not name its speaker.
    NoSpeaker,
    /// A line after a finished one that may or may not be the same speaker's.
    UnclearSpeaker,
    TooLarge,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RowError {
    /// Zero-based index of the row (or pasted input line); `None` for the whole.
    pub row: Option<usize>,
    pub problem: Problem,
}

fn at(row: usize, problem: Problem) -> RowError {
    RowError {
        row: Some(row),
        problem,
    }
}

fn whole(problem: Problem) -> RowError {
    RowError { row: None, problem }
}

/// A story built from rows, with the row behind every scene and beat.
#[derive(Debug, Clone, PartialEq)]
pub struct Planned {
    pub story: Story,
    /// For each scene: the row that started it and the row of each beat.
    pub rows: Vec<(usize, Vec<usize>)>,
}

impl Planned {
    /// The row a compiler issue points at, from its `scenes[i].beats[j]` path.
    pub fn row_of(&self, issue: &StoryIssue) -> Option<usize> {
        let rest = issue.path.strip_prefix("scenes[")?;
        let (scene, rest) = rest.split_once(']')?;
        let (start, beats) = self.rows.get(scene.parse::<usize>().ok()?)?;
        let beat = rest
            .strip_prefix(".beats[")
            .and_then(|r| r.split_once(']'))
            .and_then(|(beat, _)| beat.parse::<usize>().ok());
        Some(beat.and_then(|b| beats.get(b).copied()).unwrap_or(*start))
    }
}

struct Draft {
    set: String,
    start: usize,
    beats: Vec<(usize, Beat)>,
}

/// Turn rows into a story. Rows before the first [`Row::Scene`] use
/// `default_set`. `characters` and `sets` are the ids the compiler's catalog
/// will offer. All problems are returned together.
pub fn plan(
    rows: &[Row],
    title: &str,
    language: &str,
    default_set: &str,
    characters: &[String],
    sets: &[String],
) -> Result<Planned, Vec<RowError>> {
    let mut errors = Vec::new();
    let title = title.trim();
    if title.is_empty() || title.chars().count() > MAX_TITLE_CHARS {
        errors.push(whole(Problem::Title));
    }
    let mut scenes: Vec<Draft> = Vec::new();
    let mut lines = 0;
    let mut beats = 0;
    for (index, row) in rows.iter().enumerate() {
        if let Row::Scene { set } = row {
            if !sets.contains(set) {
                errors.push(at(index, Problem::UnknownSet(set.clone())));
            }
            scenes.push(Draft {
                set: set.clone(),
                start: index,
                beats: Vec::new(),
            });
            continue;
        }
        if scenes.is_empty() {
            if !sets.iter().any(|s| s == default_set) {
                errors.push(at(index, Problem::UnknownSet(default_set.into())));
            }
            scenes.push(Draft {
                set: default_set.into(),
                start: index,
                beats: Vec::new(),
            });
        }
        let beat = match row {
            Row::Scene { .. } => unreachable!("handled above"),
            Row::Pause { seconds } => {
                if !(MIN_PAUSE_SECONDS..=MAX_HOLD_SECONDS).contains(seconds) {
                    errors.push(at(index, Problem::BadPause));
                }
                Beat {
                    pause: Some(*seconds),
                    ..Beat::default()
                }
            }
            Row::Line {
                speaker,
                text,
                emotion,
            } => {
                lines += 1;
                if !characters.contains(speaker) {
                    errors.push(at(index, Problem::UnknownCharacter(speaker.clone())));
                }
                let text = text.trim();
                let length = text.chars().count();
                if length == 0 {
                    errors.push(at(index, Problem::EmptyText));
                } else if length > MAX_LINE_CHARS {
                    errors.push(at(index, Problem::TextTooLong(length)));
                }
                if let Some(emotion) = emotion {
                    if !EMOTIONS.contains(&emotion.as_str()) {
                        errors.push(at(index, Problem::UnknownEmotion(emotion.clone())));
                    }
                }
                Beat {
                    say: Some(speaker.clone()),
                    line: Some(text.into()),
                    emotion: emotion.clone(),
                    ..Beat::default()
                }
            }
        };
        beats += 1;
        if let Some(scene) = scenes.last_mut() {
            scene.beats.push((index, beat));
            if scene.beats.len() == MAX_SCENE_BEATS + 1 {
                errors.push(at(index, Problem::TooManyLinesInScene(MAX_SCENE_BEATS)));
            }
        }
    }
    if lines == 0 {
        errors.push(whole(Problem::NoLines));
    }
    if beats > MAX_STORY_BEATS {
        errors.push(whole(Problem::TooManyLines(beats)));
    }
    if scenes.len() > MAX_STORY_SCENES {
        errors.push(whole(Problem::TooManyScenes(scenes.len())));
    }
    let mut cast = BTreeMap::new();
    let mut story_scenes = Vec::new();
    let mut map = Vec::new();
    for (number, scene) in scenes.into_iter().enumerate() {
        let mut speakers: Vec<&str> = Vec::new();
        for (row, beat) in &scene.beats {
            let Some(speaker) = beat.say.as_deref() else {
                continue;
            };
            if !speakers.contains(&speaker) {
                speakers.push(speaker);
                if speakers.len() == STAGE_ORDER.len() + 1 {
                    errors.push(at(*row, Problem::TooManySpeakersInScene(STAGE_ORDER.len())));
                }
                let new = cast.insert(speaker.to_string(), None::<CastMember>);
                if new.is_none() && cast.len() == MAX_STORY_CAST + 1 {
                    errors.push(at(*row, Problem::TooManyCharacters(MAX_STORY_CAST)));
                }
            }
        }
        if scene.beats.is_empty() {
            errors.push(at(scene.start, Problem::EmptyScene));
        } else if speakers.is_empty() {
            errors.push(at(scene.start, Problem::SceneWithoutSpeaker));
        }
        let positions = if speakers.len() == 1 {
            BTreeMap::from([(speakers[0].to_string(), "center".to_string())])
        } else {
            speakers
                .iter()
                .zip(STAGE_ORDER)
                .map(|(s, p)| (s.to_string(), p.to_string()))
                .collect()
        };
        let mut id: String = scene.set.chars().take(36).collect();
        id.push_str(&format!("_{}", number + 1));
        map.push((scene.start, scene.beats.iter().map(|(r, _)| *r).collect()));
        story_scenes.push(StoryScene {
            id,
            set: scene.set,
            summary: None,
            time: None,
            positions,
            beats: scene.beats.into_iter().map(|(_, b)| b).collect(),
        });
    }
    if !errors.is_empty() {
        errors.sort_by_key(|e| e.row);
        return Err(errors);
    }
    Ok(Planned {
        story: Story {
            kilsat_story: STORY_VERSION,
            title: title.into(),
            language: language.into(),
            captions: true,
            cast,
            scenes: story_scenes,
        },
        rows: map,
    })
}

/// The story as compiler input. It is never shown to the user.
pub fn story_text(story: &Story) -> Result<String, RowError> {
    serde_yaml::to_string(story)
        .ok()
        .filter(|text| text.len() <= MAX_STORY_BYTES)
        .ok_or_else(|| whole(Problem::TooLarge))
}

/// Estimated length of the dialogue and pauses, without the compiler's gaps.
pub fn estimated_seconds(rows: &[Row]) -> f64 {
    rows.iter()
        .map(|row| match row {
            Row::Scene { .. } => 0.0,
            Row::Line { text, .. } => estimate_line_seconds(text),
            Row::Pause { seconds } if seconds.is_finite() => seconds.max(0.0),
            Row::Pause { .. } => 0.0,
        })
        .sum()
}

const EMOTION_WORDS: [(&str, &str); 5] = [
    ("neutraali", "neutral"),
    ("iloinen", "happy"),
    ("surullinen", "sad"),
    ("yllättynyt", "surprised"),
    ("vihainen", "angry"),
];

/// The Finnish word shown for an emotion id.
pub fn emotion_word(emotion: &str) -> &str {
    EMOTION_WORDS
        .iter()
        .find(|(_, id)| *id == emotion)
        .map_or(emotion, |(word, _)| word)
}

fn known<'a>(name: &str, ids: &'a [String]) -> Option<&'a String> {
    ids.iter()
        .find(|id| id.to_lowercase() == name.to_lowercase())
}

/// A speaker named on a line of their own, whose words follow.
struct Cue {
    line: usize,
    /// `None` when the name was already reported; its words are passed over.
    speaker: Option<String>,
    emotion: Option<String>,
    /// The row its words went to.
    row: Option<usize>,
}

struct Reader<'a> {
    characters: &'a [String],
    sets: &'a [String],
    rows: Vec<Row>,
    errors: Vec<RowError>,
    cue: Option<Cue>,
}

impl Reader<'_> {
    /// End the open cue; one without words is an error.
    fn close(&mut self) {
        if let Some(Cue {
            line,
            speaker: Some(_),
            row: None,
            ..
        }) = self.cue.take()
        {
            self.errors.push(at(line, Problem::EmptyText));
        }
    }

    fn problem(&mut self, index: usize, problem: Problem) {
        self.errors.push(at(index, problem));
    }

    fn open(&mut self, line: usize, speaker: Option<String>, emotion: Option<String>) {
        self.close();
        self.cue = Some(Cue {
            line,
            speaker,
            emotion,
            row: None,
        });
    }

    fn awaiting_words(&self) -> bool {
        self.cue.as_ref().is_some_and(|c| c.row.is_none())
    }

    fn emotion(&mut self, index: usize, tag: &str) -> Option<String> {
        let id = layouts::emotion(tag);
        if id.is_none() {
            self.problem(index, Problem::UnknownEmotion(tag.to_lowercase()));
        }
        id.map(str::to_string)
    }

    fn heading(&mut self, index: usize, name: &str) {
        self.close();
        match layouts::set_id(name, self.sets) {
            Some(set) => self.rows.push(Row::Scene { set: set.clone() }),
            None => self.problem(index, Problem::UnknownSet(name.into())),
        }
    }

    /// A pause goes before the words a cue still waits for.
    fn pause(&mut self, index: usize, seconds: Option<f64>) {
        if !self.awaiting_words() {
            self.close();
        }
        match seconds {
            Some(seconds) if (MIN_PAUSE_SECONDS..=MAX_HOLD_SECONDS).contains(&seconds) => {
                self.rows.push(Row::Pause { seconds })
            }
            _ => self.problem(index, Problem::BadPause),
        }
    }

    /// A whole line of one speaker, named on the line itself.
    fn line(&mut self, name: &str, said: &str, emotion: Option<String>, index: usize) {
        self.close();
        match known(name, self.characters) {
            Some(speaker) => self.rows.push(Row::Line {
                speaker: speaker.clone(),
                text: said.into(),
                emotion,
            }),
            None => self.problem(index, Problem::UnknownCharacter(name.into())),
        }
    }

    fn attributed(&mut self, index: usize, words: &str, who: layouts::Said) {
        let pronoun =
            ["hän", "he", "she", "they", "it"].contains(&who.name.to_lowercase().as_str());
        if pronoun {
            self.close();
            return self.problem(index, Problem::NoSpeaker);
        }
        let emotion = who.adverb.and_then(|word| self.emotion(index, word));
        self.line(who.name, words, emotion, index);
        if words.is_empty() {
            self.problem(index, Problem::EmptyText);
        }
    }

    /// Words under a cue: the first line, or a wrapped line of it.
    fn words(&mut self, index: usize, words: &str) {
        let Some(cue) = self.cue.as_mut() else {
            return self.problem(index, Problem::Unreadable);
        };
        let Some(speaker) = cue.speaker.clone() else {
            return;
        };
        match cue.row {
            None => {
                cue.row = Some(self.rows.len());
                let emotion = cue.emotion.take();
                self.rows.push(Row::Line {
                    speaker,
                    text: words.into(),
                    emotion,
                });
            }
            Some(row) => match self.rows.get_mut(row) {
                Some(Row::Line { text, .. }) if layouts::continues(text, words) => {
                    text.push(' ');
                    text.push_str(words);
                }
                _ => self.problem(index, Problem::UnclearSpeaker),
            },
        }
    }

    /// `header: said`. `false` when the line is not a speaker or place line.
    fn colon_line(&mut self, index: usize, line: &str) -> bool {
        let Some((header, said)) = line.split_once(':') else {
            return false;
        };
        let (header, said) = (header.trim(), said.trim());
        let annotated = layouts::name_and_tag(header);
        let name = annotated.map_or(header, |(name, _)| name);
        let speaker = known(name, self.characters).cloned();
        if speaker.is_none() {
            if layouts::is_place_header(header) && !said.is_empty() {
                self.heading(index, said);
                return true;
            }
            // A colon inside the words under a cue.
            if self.cue.is_some() && !layouts::looks_like_name(header) {
                return false;
            }
        }
        let Some((name, tag)) = annotated else {
            self.close();
            self.problem(index, Problem::Unreadable);
            return true;
        };
        let emotion = tag
            .filter(|tag| !layouts::is_continued(tag))
            .and_then(|tag| self.emotion(index, tag));
        if said.is_empty() {
            if speaker.is_none() {
                self.problem(index, Problem::UnknownCharacter(name.into()));
            }
            self.open(index, speaker, emotion);
        } else {
            self.line(name, said, emotion, index);
        }
        true
    }

    /// A character's name alone on its line, perhaps with a tag.
    fn cue_line(&mut self, index: usize, line: &str) -> bool {
        let Some((name, tag)) = layouts::name_and_tag(line) else {
            return false;
        };
        let Some(speaker) = known(name, self.characters).cloned() else {
            return false;
        };
        let emotion = tag
            .filter(|tag| !layouts::is_continued(tag))
            .and_then(|tag| self.emotion(index, tag));
        self.open(index, Some(speaker), emotion);
        true
    }

    /// Whether the line is `NAME: ...` with a character of the cast.
    fn names_a_speaker(&self, line: &str) -> bool {
        line.split_once(':').is_some_and(|(header, _)| {
            let header = header.trim();
            let name = layouts::name_and_tag(header).map_or(header, |(name, _)| name);
            known(name, self.characters).is_some()
        })
    }

    fn read(&mut self, index: usize, line: &str) {
        if line.is_empty() {
            return self.close();
        }
        if let Some(name) = line
            .strip_prefix("==")
            .and_then(|l| l.strip_suffix("=="))
            .map(str::trim)
        {
            return self.heading(index, name);
        }
        // `NAME: words` is read the same wherever it stands.
        if self.names_a_speaker(line) {
            self.colon_line(index, line);
            return;
        }
        if let Some(place) = layouts::scene_heading(line) {
            return self.heading(index, place);
        }
        if let Some(pause) = line
            .strip_prefix("(tauko")
            .and_then(|l| l.strip_suffix(')'))
        {
            let seconds = pause.trim().replace(',', ".").parse::<f64>().ok();
            let seconds =
                seconds.or_else(|| layouts::pause_seconds(layouts::parenthetical(line)?, false));
            return self.pause(index, seconds);
        }
        if let Some(inside) = layouts::parenthetical(line) {
            if let Some(seconds) = layouts::pause_seconds(inside, false) {
                return self.pause(index, Some(seconds));
            }
            let lower = inside.to_lowercase();
            if ["tauko", "pause", "hiljaisuus", "silence"]
                .iter()
                .any(|word| lower.contains(word))
            {
                return self.pause(index, None);
            }
            let waiting = self.awaiting_words();
            if let Some(cue) = self.cue.as_ref().filter(|_| waiting) {
                if cue.speaker.is_some() {
                    let emotion = self.emotion(index, inside);
                    if let Some(cue) = self.cue.as_mut() {
                        cue.emotion = emotion;
                    }
                }
                return;
            }
            return match &self.cue {
                Some(Cue { speaker: None, .. }) => {}
                Some(_) => self.problem(index, Problem::UnclearSpeaker),
                None => self.problem(index, Problem::Unreadable),
            };
        }
        if self.cue.is_none() {
            if let Some(seconds) = layouts::pause_seconds(line, true) {
                return self.pause(index, Some(seconds));
            }
        }
        let dashed = layouts::after_dash(line);
        if let Some(rest) = dashed.filter(|rest| self.names_a_speaker(rest)) {
            self.colon_line(index, rest);
            return;
        }
        let attributed = match dashed {
            Some(rest) => layouts::dash_attribution(rest),
            None => layouts::quote_attribution(line),
        };
        if let Some((words, who)) = attributed {
            // `Kiire says, "..."`: under a cue it may be what the cued speaker
            // reports, and with an unknown name it is some other line.
            let reports = dashed.is_none() && !layouts::starts_quote(line);
            if !reports || (self.cue.is_none() && known(who.name, self.characters).is_some()) {
                return self.attributed(index, &words, who);
            }
        }
        if dashed.is_some() || layouts::starts_quote(line) {
            if self.awaiting_words() {
                return self.words(index, dashed.unwrap_or(line));
            }
            self.close();
            return self.problem(index, Problem::NoSpeaker);
        }
        if self.colon_line(index, line) || self.cue_line(index, line) {
            return;
        }
        if let Some((name, said)) = layouts::dash_separated(line) {
            let annotated = layouts::name_and_tag(name);
            if let Some((name, tag)) =
                annotated.filter(|(n, _)| known(n, self.characters).is_some())
            {
                if self.cue.is_some() && name.chars().any(char::is_lowercase) {
                    // It may as well be the cued speaker calling someone.
                    return self.problem(index, Problem::UnclearSpeaker);
                }
                let emotion = tag.and_then(|tag| self.emotion(index, tag));
                return self.line(name, said, emotion, index);
            }
        }
        if layouts::looks_like_cue(line) {
            let name = layouts::name_and_tag(line).map_or(line, |(name, _)| name);
            self.problem(index, Problem::UnknownCharacter(name.into()));
            return self.open(index, None, None);
        }
        self.words(index, line);
    }
}

/// Read pasted dialogue. Either every line that says something becomes part of
/// a row or nothing is returned; `row` in an error is the input line.
///
/// - One line each: `NAME: text`, `NAME (tag): text`, `NAME - text`.
/// - A name on its own line, then the words on the lines after it, with an
///   optional `(tag)` line between. A blank line ends the words.
/// - `- text, NAME says.` and `"text," NAME says.` (Finnish verbs too).
/// - Places: `== set ==`, `INT. PARK - DAY`, `KOHTAUS 1 – PUISTO`,
///   `Paikka: puisto`.
/// - Pauses: `(tauko 1,5)`, `(pause 2 s)`, `Two seconds of silence.`
///
/// Names and sets match ignoring case. A line whose speaker is not plain is an
/// error, never a guess.
pub fn parse_rows(
    text: &str,
    characters: &[String],
    sets: &[String],
) -> Result<Vec<Row>, Vec<RowError>> {
    if text.len() > MAX_STORY_BYTES {
        return Err(vec![whole(Problem::TooLarge)]);
    }
    let mut reader = Reader {
        characters,
        sets,
        rows: Vec::new(),
        errors: Vec::new(),
        cue: None,
    };
    for (index, raw) in text.lines().enumerate() {
        reader.read(
            index,
            raw.trim().trim_start_matches('\u{feff}').trim_start(),
        );
    }
    reader.close();
    let Reader {
        rows, mut errors, ..
    } = reader;
    if errors.is_empty() {
        Ok(rows)
    } else {
        errors.sort_by_key(|e| e.row);
        Err(errors)
    }
}

/// The rows of a screenplay's spoken lines, for editing and rebuilding.
/// A scene becomes a heading when its id starts with a set in `sets` (the ids
/// [`plan`] writes). Pauses and everything other than dialogue are not carried
/// over.
pub fn rows_from_script(script: &Script, sets: &[String]) -> Vec<Row> {
    let mut rows = Vec::new();
    for scene in &script.scenes {
        let mut lines: Vec<(f64, Row)> = scene
            .events
            .iter()
            .filter_map(|event| match event {
                Event::Speak {
                    at,
                    actor,
                    text,
                    emotion,
                    ..
                } => Some((
                    *at,
                    Row::Line {
                        speaker: actor.clone(),
                        text: text.clone(),
                        emotion: emotion.clone(),
                    },
                )),
                _ => None,
            })
            .collect();
        if lines.is_empty() {
            continue;
        }
        lines.sort_by(|a, b| a.0.total_cmp(&b.0));
        let set = sets
            .iter()
            .filter(|set| {
                scene
                    .id
                    .strip_prefix(set.as_str())
                    .is_some_and(|rest| rest.is_empty() || rest.starts_with('_'))
            })
            .max_by_key(|set| set.len());
        if let Some(set) = set {
            rows.push(Row::Scene { set: set.clone() });
        }
        rows.extend(lines.into_iter().map(|(_, row)| row));
    }
    rows
}

/// Speakers named by the rows, in order of first line.
pub fn speakers(rows: &[Row]) -> Vec<&str> {
    let mut seen = BTreeSet::new();
    rows.iter()
        .filter_map(|row| match row {
            Row::Line { speaker, .. } => Some(speaker.as_str()),
            _ => None,
        })
        .filter(|s| seen.insert(*s))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(values: &[&str]) -> Vec<String> {
        values.iter().map(|v| v.to_string()).collect()
    }
    fn cast() -> Vec<String> {
        ids(&["A", "B", "C", "D", "E", "F", "G"])
    }
    fn sets() -> Vec<String> {
        ids(&["kahvila", "toimisto"])
    }
    fn line(speaker: &str, text: &str) -> Row {
        Row::Line {
            speaker: speaker.into(),
            text: text.into(),
            emotion: None,
        }
    }
    fn planned(rows: &[Row]) -> Result<Planned, Vec<RowError>> {
        plan(rows, "T", "fi", "kahvila", &cast(), &sets())
    }

    #[test]
    fn keeps_every_line_once_in_order_across_scenes() {
        let rows = [
            line("A", "Kuka söi: viimeisen palan?"),
            Row::Pause { seconds: 1.5 },
            line("B", "  En minä!  "),
            Row::Scene {
                set: "toimisto".into(),
            },
            line("C", "Se oli hyvä pala."),
        ];
        let planned = planned(&rows).unwrap();
        let story = &planned.story;
        assert_eq!(story.scenes.len(), 2);
        assert_eq!(story.scenes[0].id, "kahvila_1");
        assert_eq!(story.scenes[1].id, "toimisto_2");
        assert_eq!(story.scenes[0].positions["A"], "left");
        assert_eq!(story.scenes[0].positions["B"], "right");
        assert_eq!(story.scenes[1].positions["C"], "center");
        let said: Vec<_> = story
            .scenes
            .iter()
            .flat_map(|s| &s.beats)
            .filter_map(|b| b.line.as_deref())
            .collect();
        assert_eq!(
            said,
            [
                "Kuka söi: viimeisen palan?",
                "En minä!",
                "Se oli hyvä pala."
            ]
        );
        assert_eq!(planned.rows[0], (0, vec![0, 1, 2]));
        assert_eq!(planned.rows[1], (3, vec![4]));
        let text = story_text(story).unwrap();
        let again: Story = serde_yaml::from_str(&text).unwrap();
        assert_eq!(&again, story);
    }

    #[test]
    fn reports_each_problem_at_its_row() {
        let rows = [
            line("A", "ok"),
            line("A", "  "),
            line("X", "hei"),
            line("B", &"a".repeat(MAX_LINE_CHARS + 1)),
            Row::Pause { seconds: f64::NAN },
            Row::Scene { set: "kuu".into() },
        ];
        let errors = planned(&rows).unwrap_err();
        let found: Vec<_> = errors.iter().map(|e| (e.row, &e.problem)).collect();
        assert_eq!(
            found,
            [
                (Some(1), &Problem::EmptyText),
                (Some(2), &Problem::UnknownCharacter("X".into())),
                (Some(3), &Problem::TextTooLong(MAX_LINE_CHARS + 1)),
                (Some(4), &Problem::BadPause),
                (Some(5), &Problem::UnknownSet("kuu".into())),
                (Some(5), &Problem::EmptyScene),
            ]
        );
        assert_eq!(planned(&[]).unwrap_err()[0].problem, Problem::NoLines);
    }

    #[test]
    fn enforces_the_story_limits() {
        let has = |rows: &[Row], problem: Problem| {
            planned(rows)
                .unwrap_err()
                .iter()
                .any(|e| e.problem == problem)
        };
        let six_speakers: Vec<_> = cast()[..6].iter().map(|c| line(c, "hei")).collect();
        assert!(has(&six_speakers, Problem::TooManySpeakersInScene(5)));
        let seven: Vec<_> = cast()
            .iter()
            .flat_map(|c| {
                [
                    Row::Scene {
                        set: "kahvila".into(),
                    },
                    line(c, "hei"),
                ]
            })
            .collect();
        assert!(has(&seven, Problem::TooManyCharacters(MAX_STORY_CAST)));
        let long = vec![line("A", "hei"); MAX_SCENE_BEATS + 1];
        assert!(has(&long, Problem::TooManyLinesInScene(MAX_SCENE_BEATS)));
        assert!(planned(&long[1..]).is_ok());
    }

    #[test]
    fn pasting_takes_all_lines_or_none() {
        let text = "== Kahvila ==\na: Kuka söi: palan?\nB (vihainen): En minä!\n(tauko 1,5)\nC[happy]: ...Hyvä.\n";
        let rows = parse_rows(text, &cast(), &sets()).unwrap();
        assert_eq!(rows.len(), 5);
        assert_eq!(rows[1], line("A", "Kuka söi: palan?"));
        assert!(matches!(&rows[2], Row::Line { emotion: Some(e), .. } if e == "angry"));
        assert_eq!(rows[3], Row::Pause { seconds: 1.5 });
        let errors = parse_rows(
            "A: ok\n\nBob: hei\nihan vain tekstiä\nB (ironinen): no\n== Olohuone ==",
            &cast(),
            &sets(),
        )
        .unwrap_err();
        assert_eq!(
            errors.iter().map(|e| e.row.unwrap()).collect::<Vec<_>>(),
            [2, 3, 4, 5]
        );
    }

    #[test]
    fn compiler_issue_paths_map_back_to_rows() {
        let planned = planned(&[
            line("A", "yksi"),
            Row::Scene {
                set: "toimisto".into(),
            },
            line("B", "kaksi"),
        ])
        .unwrap();
        let issue = |path: &str| StoryIssue {
            kind: crate::story::IssueKind::Invalid,
            path: path.into(),
            message: String::new(),
            line: None,
            column: None,
        };
        assert_eq!(planned.row_of(&issue("scenes[1].beats[0].line")), Some(2));
        assert_eq!(planned.row_of(&issue("scenes[1]")), Some(1));
        assert_eq!(planned.row_of(&issue("title")), None);
    }
}
