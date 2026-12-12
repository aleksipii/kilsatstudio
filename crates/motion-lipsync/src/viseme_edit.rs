//! Hand-edited viseme bars per dialogue line (the desktop viseme lane).
//!
//! A line's bars are half-open intervals `[start, end)` in whole samples of the
//! 24 kHz dialogue clock (`motion_audio::clock::DIALOGUE_SAMPLE_RATE`), relative to
//! the first *audible* sample of the line's clip (after its offset and trim). Gaps
//! evaluate to [`Viseme::Rest`], exactly like every other mouth track. Applying an
//! edit replaces the line's mouth track and marks it [`crate::AlignmentSource::Manual`];
//! the timing it was derived from is kept in [`LineVisemeEdit::derived_from`]. An
//! edit is never described as forced alignment and never measured against audio.
//!
//! The editing operations here are pure functions over a bar list so preview,
//! export and tests share one implementation. See docs/viseme-lane.md.
use crate::{AlignmentSource, Viseme};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fmt;

pub const VISEME_EDITS_VERSION: u32 = 1;
/// Bars per line; the same budget as the manual mouth-timing table.
pub const MAX_LINE_BARS: usize = crate::manual::MAX_EDIT_CUES;
/// Edited lines per project.
pub const MAX_EDITED_LINES: usize = 4096;
/// One hour on the dialogue clock, the scene audio limit.
pub const MAX_LINE_SAMPLES: u64 = 3600 * motion_audio::clock::DIALOGUE_SAMPLE_RATE as u64;
/// Shortest bar an edit operation creates (10 ms). Stored bars may be shorter,
/// e.g. when they came from an estimate; moving them keeps their length.
pub const MIN_BAR_SAMPLES: u64 = 240;
const MAX_ID_BYTES: usize = 256;

/// One mouth shape held over clip-relative samples `[start, end)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VisemeBar {
    pub start: u64,
    pub end: u64,
    pub viseme: Viseme,
}
impl VisemeBar {
    pub fn len(&self) -> u64 {
        self.end.saturating_sub(self.start)
    }
    pub fn is_empty(&self) -> bool {
        self.end <= self.start
    }
}

/// The edited mouth track of one spoken line. The identity fields make a stale
/// edit (different actor, text or audio length) detectable instead of applying it
/// to the wrong line.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LineVisemeEdit {
    /// Scene id.
    pub scene: String,
    /// Index among the scene's spoken lines, in screenplay order.
    pub line: u32,
    pub actor: String,
    /// [`text_fingerprint`] of the spoken text.
    pub text_sha256: String,
    /// Audible clip length in samples when the edit was made.
    pub duration_samples: u64,
    /// Provenance of the timing the first edit started from (`None`: no timing).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub derived_from: Option<AlignmentSource>,
    pub bars: Vec<VisemeBar>,
}

/// All hand-edited lines of a project. Absent from older projects.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VisemeEdits {
    pub version: u32,
    #[serde(default)]
    pub lines: Vec<LineVisemeEdit>,
}
impl Default for VisemeEdits {
    fn default() -> Self {
        Self {
            version: VISEME_EDITS_VERSION,
            lines: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VisemeEditError(pub String);
impl fmt::Display for VisemeEditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for VisemeEditError {}
fn error<T>(message: impl Into<String>) -> Result<T, VisemeEditError> {
    Err(VisemeEditError(message.into()))
}

/// Lowercase SHA-256 hex of the spoken text, the line identity stored in edits.
pub fn text_fingerprint(text: &str) -> String {
    format!("{:x}", Sha256::digest(text.as_bytes()))
}

/// Ordered, non-overlapping, non-empty bars inside `[0, duration)`.
pub fn validate_bars(bars: &[VisemeBar], duration: u64) -> Result<(), VisemeEditError> {
    if duration == 0 || duration > MAX_LINE_SAMPLES {
        return error("viseme line length must be 1 sample to one hour");
    }
    if bars.len() > MAX_LINE_BARS {
        return error(format!("a line holds at most {MAX_LINE_BARS} viseme bars"));
    }
    let mut previous = 0;
    for (index, bar) in bars.iter().enumerate() {
        if bar.start < previous || bar.end <= bar.start || bar.end > duration {
            return error(format!(
                "viseme bar {} [{}, {}) must be non-empty, ordered, non-overlapping and inside the line's {duration} samples",
                index + 1,
                bar.start,
                bar.end
            ));
        }
        previous = bar.end;
    }
    Ok(())
}

impl LineVisemeEdit {
    pub fn validate(&self) -> Result<(), VisemeEditError> {
        if self.scene.trim().is_empty() || self.scene.len() > MAX_ID_BYTES {
            return error("viseme edit scene id must be 1–256 bytes");
        }
        if self.actor.trim().is_empty() || self.actor.len() > MAX_ID_BYTES {
            return error("viseme edit actor must be 1–256 bytes");
        }
        if self.text_sha256.len() != 64
            || !self
                .text_sha256
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return error("viseme edit text fingerprint must be lowercase SHA-256 hex");
        }
        validate_bars(&self.bars, self.duration_samples).map_err(|e| {
            VisemeEditError(format!("scene {} line {}: {e}", self.scene, self.line + 1))
        })
    }
    /// True when this edit belongs to the given line as it is now.
    pub fn matches(&self, actor: &str, text: &str, duration_samples: u64) -> bool {
        self.actor == actor
            && self.duration_samples == duration_samples
            && self.text_sha256 == text_fingerprint(text)
    }
}

impl VisemeEdits {
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }
    pub fn validate(&self) -> Result<(), VisemeEditError> {
        if self.version != VISEME_EDITS_VERSION {
            return error(format!(
                "unsupported viseme edit version {}; supported version is {VISEME_EDITS_VERSION}",
                self.version
            ));
        }
        if self.lines.len() > MAX_EDITED_LINES {
            return error(format!(
                "a project holds at most {MAX_EDITED_LINES} edited lines"
            ));
        }
        let mut seen = std::collections::BTreeSet::new();
        for line in &self.lines {
            line.validate()?;
            if !seen.insert((line.scene.as_str(), line.line)) {
                return error(format!(
                    "scene {} line {} has two viseme edits",
                    line.scene,
                    line.line + 1
                ));
            }
        }
        Ok(())
    }
    pub fn get(&self, scene: &str, line: u32) -> Option<&LineVisemeEdit> {
        self.lines
            .iter()
            .find(|edit| edit.scene == scene && edit.line == line)
    }
    /// Insert or replace the edit for its scene and line, keeping a stable
    /// (scene, line) order so saved projects diff cleanly.
    pub fn put(&mut self, edit: LineVisemeEdit) {
        self.remove(&edit.scene.clone(), edit.line);
        let at = self
            .lines
            .partition_point(|e| (e.scene.as_str(), e.line) < (edit.scene.as_str(), edit.line));
        self.lines.insert(at, edit);
    }
    pub fn remove(&mut self, scene: &str, line: u32) -> Option<LineVisemeEdit> {
        let at = self
            .lines
            .iter()
            .position(|edit| edit.scene == scene && edit.line == line)?;
        Some(self.lines.remove(at))
    }
}

/// Which edge of a bar a resize moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Start,
    End,
}

fn bar_at(bars: &[VisemeBar], index: usize) -> Result<VisemeBar, VisemeEditError> {
    bars.get(index)
        .copied()
        .ok_or_else(|| VisemeEditError(format!("viseme bar {} does not exist", index + 1)))
}
fn previous_end(bars: &[VisemeBar], index: usize) -> u64 {
    index.checked_sub(1).map_or(0, |i| bars[i].end)
}
fn next_start(bars: &[VisemeBar], index: usize, duration: u64) -> u64 {
    bars.get(index + 1).map_or(duration, |bar| bar.start)
}

/// Move bar `index` so it starts at `start`, keeping its length. The bar stops at
/// its neighbours and the line ends instead of overlapping them.
pub fn move_bar(
    bars: &[VisemeBar],
    index: usize,
    start: u64,
    duration: u64,
) -> Result<Vec<VisemeBar>, VisemeEditError> {
    validate_bars(bars, duration)?;
    let bar = bar_at(bars, index)?;
    let lowest = previous_end(bars, index);
    let highest = next_start(bars, index, duration) - bar.len();
    let start = start.clamp(lowest, highest);
    let mut out = bars.to_vec();
    out[index] = VisemeBar {
        start,
        end: start + bar.len(),
        ..bar
    };
    Ok(out)
}

/// Move one edge of bar `index` to `to`, clamped between its neighbours and a
/// minimum length of [`MIN_BAR_SAMPLES`] (or its current length when shorter).
pub fn resize_bar(
    bars: &[VisemeBar],
    index: usize,
    edge: Edge,
    to: u64,
    duration: u64,
) -> Result<Vec<VisemeBar>, VisemeEditError> {
    validate_bars(bars, duration)?;
    let bar = bar_at(bars, index)?;
    let min = MIN_BAR_SAMPLES.min(bar.len());
    let mut out = bars.to_vec();
    match edge {
        Edge::Start => out[index].start = to.clamp(previous_end(bars, index), bar.end - min),
        Edge::End => {
            out[index].end = to.clamp(bar.start + min, next_start(bars, index, duration))
        }
    }
    Ok(out)
}

/// Change the mouth shape of bar `index`.
pub fn set_viseme(
    bars: &[VisemeBar],
    index: usize,
    viseme: Viseme,
    duration: u64,
) -> Result<Vec<VisemeBar>, VisemeEditError> {
    validate_bars(bars, duration)?;
    bar_at(bars, index)?;
    let mut out = bars.to_vec();
    out[index].viseme = viseme;
    Ok(out)
}

/// Insert a bar starting at `at` in the rest gap that contains it, up to `length`
/// samples long and ending at the next bar or the line end. Returns the new bars
/// and the inserted bar's index. A covered sample is refused: split instead.
pub fn insert_bar(
    bars: &[VisemeBar],
    at: u64,
    viseme: Viseme,
    length: u64,
    duration: u64,
) -> Result<(Vec<VisemeBar>, usize), VisemeEditError> {
    validate_bars(bars, duration)?;
    if bars.len() >= MAX_LINE_BARS {
        return error(format!("a line holds at most {MAX_LINE_BARS} viseme bars"));
    }
    if at >= duration {
        return error("insert position is after the end of the line");
    }
    if bars.iter().any(|bar| bar.start <= at && at < bar.end) {
        return error("a viseme bar already covers this sample; split it instead");
    }
    // The first bar ending after `at` starts after it, because `at` is uncovered.
    let index = bars.partition_point(|bar| bar.end <= at);
    let end = bars
        .get(index)
        .map_or(duration, |bar| bar.start)
        .min(at.saturating_add(length.max(1)));
    let mut out = bars.to_vec();
    out.insert(
        index,
        VisemeBar {
            start: at,
            end,
            viseme,
        },
    );
    validate_bars(&out, duration)?;
    Ok((out, index))
}

/// Delete bar `index`; its samples become rest.
pub fn delete_bar(
    bars: &[VisemeBar],
    index: usize,
    duration: u64,
) -> Result<Vec<VisemeBar>, VisemeEditError> {
    validate_bars(bars, duration)?;
    bar_at(bars, index)?;
    let mut out = bars.to_vec();
    out.remove(index);
    Ok(out)
}

/// Split bar `index` at sample `at` into two bars with the same shape. Both halves
/// must be at least one sample long.
pub fn split_bar(
    bars: &[VisemeBar],
    index: usize,
    at: u64,
    duration: u64,
) -> Result<Vec<VisemeBar>, VisemeEditError> {
    validate_bars(bars, duration)?;
    let bar = bar_at(bars, index)?;
    if bars.len() >= MAX_LINE_BARS {
        return error(format!("a line holds at most {MAX_LINE_BARS} viseme bars"));
    }
    if at <= bar.start || at >= bar.end {
        return error("split position must be strictly inside the bar");
    }
    let mut out = bars.to_vec();
    out[index].end = at;
    out.insert(
        index + 1,
        VisemeBar {
            start: at,
            end: bar.end,
            viseme: bar.viseme,
        },
    );
    Ok(out)
}

/// The shape held at clip-relative `sample`; gaps and the outside are rest.
pub fn viseme_at(bars: &[VisemeBar], sample: u64) -> Viseme {
    let index = bars.partition_point(|bar| bar.end <= sample);
    bars.get(index)
        .filter(|bar| bar.start <= sample)
        .map_or(Viseme::Rest, |bar| bar.viseme)
}

#[cfg(test)]
mod tests {
    use super::*;
    use Viseme::*;

    fn bar(start: u64, end: u64, viseme: Viseme) -> VisemeBar {
        VisemeBar { start, end, viseme }
    }
    fn line(bars: Vec<VisemeBar>) -> LineVisemeEdit {
        LineVisemeEdit {
            scene: "s".into(),
            line: 0,
            actor: "EMMA".into(),
            text_sha256: text_fingerprint("Hello"),
            duration_samples: 24_000,
            derived_from: Some(AlignmentSource::Estimated {
                tool: "t".into(),
                version: "1".into(),
            }),
            bars,
        }
    }
    const D: u64 = 24_000;

    #[test]
    fn validation_rejects_overlap_empty_order_and_bounds() {
        assert!(validate_bars(&[bar(0, 10, A), bar(10, 20, O)], 20).is_ok());
        assert!(validate_bars(&[], 1).is_ok());
        assert!(validate_bars(&[], 0).is_err());
        assert!(validate_bars(&[bar(0, 11, A), bar(10, 20, O)], 20).is_err());
        assert!(validate_bars(&[bar(5, 5, A)], 20).is_err());
        assert!(validate_bars(&[bar(10, 20, A), bar(0, 5, O)], 20).is_err());
        assert!(validate_bars(&[bar(10, 21, A)], 20).is_err());
        assert!(validate_bars(&[], MAX_LINE_SAMPLES + 1).is_err());
        let many = vec![bar(0, 1, A); MAX_LINE_BARS + 1];
        assert!(validate_bars(&many, D).is_err());
    }

    #[test]
    fn document_validation_and_identity() {
        let mut doc = VisemeEdits::default();
        assert!(doc.is_empty());
        doc.put(line(vec![bar(0, 100, A)]));
        doc.validate().unwrap();
        let mut copy = line(vec![]);
        copy.line = 0;
        doc.lines.push(copy);
        assert!(doc.validate().is_err(), "duplicate line");
        doc.lines.pop();
        let mut bad = doc.clone();
        bad.version = 2;
        assert!(bad.validate().is_err());
        let mut bad = doc.clone();
        bad.lines[0].text_sha256 = "ABC".into();
        assert!(bad.validate().is_err());
        let edit = doc.get("s", 0).unwrap();
        assert!(edit.matches("EMMA", "Hello", D));
        assert!(!edit.matches("EMMA", "Hello!", D));
        assert!(!edit.matches("AAVA", "Hello", D));
        assert!(!edit.matches("EMMA", "Hello", D + 1));
    }

    #[test]
    fn put_keeps_scene_line_order_and_replaces() {
        let mut doc = VisemeEdits::default();
        for (scene, index) in [("b", 0), ("a", 2), ("a", 1)] {
            let mut edit = line(vec![]);
            edit.scene = scene.into();
            edit.line = index;
            doc.put(edit);
        }
        let order: Vec<_> = doc
            .lines
            .iter()
            .map(|e| (e.scene.as_str(), e.line))
            .collect();
        assert_eq!(order, [("a", 1), ("a", 2), ("b", 0)]);
        let mut replaced = line(vec![bar(0, 5, U)]);
        replaced.scene = "a".into();
        replaced.line = 2;
        doc.put(replaced.clone());
        assert_eq!(doc.lines.len(), 3);
        assert_eq!(doc.get("a", 2), Some(&replaced));
        assert!(doc.remove("a", 2).is_some());
        assert!(doc.get("a", 2).is_none());
    }

    #[test]
    fn json_roundtrip_is_strict_and_versioned() {
        let mut doc = VisemeEdits::default();
        doc.put(line(vec![bar(0, 100, TeethLip)]));
        let json = serde_json::to_string(&doc).unwrap();
        assert!(json.contains("\"teeth_lip\""));
        assert!(json.contains("\"estimated\""));
        let back: VisemeEdits = serde_json::from_str(&json).unwrap();
        assert_eq!(back, doc);
        let unknown = json.replacen("\"version\"", "\"surprise\":1,\"version\"", 1);
        assert!(serde_json::from_str::<VisemeEdits>(&unknown).is_err());
    }

    #[test]
    fn move_keeps_length_and_stops_at_neighbours() {
        let bars = [bar(100, 200, A), bar(300, 400, O), bar(600, 700, U)];
        let moved = move_bar(&bars, 1, 350, D).unwrap();
        assert_eq!(moved[1], bar(350, 450, O));
        assert_eq!(move_bar(&bars, 1, 0, D).unwrap()[1], bar(200, 300, O));
        assert_eq!(move_bar(&bars, 1, 9_999, D).unwrap()[1], bar(500, 600, O));
        assert_eq!(move_bar(&bars, 2, D, D).unwrap()[2], bar(D - 100, D, U));
        assert_eq!(move_bar(&bars, 0, 0, D).unwrap()[0], bar(0, 100, A));
        assert!(move_bar(&bars, 3, 0, D).is_err());
    }

    #[test]
    fn resize_clamps_to_neighbours_and_minimum() {
        let bars = [bar(0, 1000, A), bar(2000, 3000, O)];
        assert_eq!(
            resize_bar(&bars, 0, Edge::End, 1500, D).unwrap()[0],
            bar(0, 1500, A)
        );
        assert_eq!(
            resize_bar(&bars, 0, Edge::End, 2500, D).unwrap()[0],
            bar(0, 2000, A)
        );
        assert_eq!(
            resize_bar(&bars, 0, Edge::End, 0, D).unwrap()[0],
            bar(0, MIN_BAR_SAMPLES, A)
        );
        assert_eq!(
            resize_bar(&bars, 1, Edge::Start, 500, D).unwrap()[1],
            bar(1000, 3000, O)
        );
        assert_eq!(
            resize_bar(&bars, 1, Edge::Start, 3000, D).unwrap()[1],
            bar(3000 - MIN_BAR_SAMPLES, 3000, O)
        );
        assert_eq!(
            resize_bar(&bars, 1, Edge::End, D + 5, D).unwrap()[1],
            bar(2000, D, O)
        );
        // A bar already shorter than the minimum may not grow by shrinking.
        let short = [bar(10, 20, E)];
        assert_eq!(
            resize_bar(&short, 0, Edge::End, 0, D).unwrap()[0],
            bar(10, 20, E)
        );
    }

    #[test]
    fn insert_fills_rest_gaps_only() {
        let bars = [bar(1000, 2000, A)];
        let (out, index) = insert_bar(&bars, 0, Closed, 500, D).unwrap();
        assert_eq!((index, out[0]), (0, bar(0, 500, Closed)));
        let (out, index) = insert_bar(&bars, 800, Closed, 500, D).unwrap();
        assert_eq!((index, out[0]), (0, bar(800, 1000, Closed)));
        let (out, index) = insert_bar(&bars, 2000, U, 500, D).unwrap();
        assert_eq!((index, out[1]), (1, bar(2000, 2500, U)));
        let (out, _) = insert_bar(&bars, D - 10, U, 500, D).unwrap();
        assert_eq!(out[1], bar(D - 10, D, U));
        assert!(insert_bar(&bars, 1500, U, 500, D).is_err());
        assert!(insert_bar(&bars, D, U, 500, D).is_err());
        let (out, _) = insert_bar(&[], 5, A, 0, D).unwrap();
        assert_eq!(out, [bar(5, 6, A)]);
        // Between two bars.
        let two = [bar(0, 100, A), bar(300, 400, O)];
        let (out, index) = insert_bar(&two, 100, E, 1000, D).unwrap();
        assert_eq!((index, out[1]), (1, bar(100, 300, E)));
        validate_bars(&out, D).unwrap();
    }

    #[test]
    fn split_delete_and_set_viseme() {
        let bars = [bar(0, 1000, A)];
        let split = split_bar(&bars, 0, 400, D).unwrap();
        assert_eq!(split, [bar(0, 400, A), bar(400, 1000, A)]);
        assert!(split_bar(&bars, 0, 0, D).is_err());
        assert!(split_bar(&bars, 0, 1000, D).is_err());
        let changed = set_viseme(&split, 1, Sh, D).unwrap();
        assert_eq!(changed[1].viseme, Sh);
        assert_eq!(delete_bar(&changed, 0, D).unwrap(), [bar(400, 1000, Sh)]);
        assert!(delete_bar(&changed, 2, D).is_err());
        assert!(set_viseme(&changed, 5, A, D).is_err());
    }

    #[test]
    fn evaluation_uses_half_open_intervals_and_rest_gaps() {
        let bars = [bar(10, 20, A), bar(30, 40, O)];
        assert_eq!(viseme_at(&bars, 9), Rest);
        assert_eq!(viseme_at(&bars, 10), A);
        assert_eq!(viseme_at(&bars, 19), A);
        assert_eq!(viseme_at(&bars, 20), Rest);
        assert_eq!(viseme_at(&bars, 30), O);
        assert_eq!(viseme_at(&bars, 40), Rest);
    }

    #[test]
    fn operations_refuse_invalid_input() {
        let overlapping = [bar(0, 10, A), bar(5, 20, O)];
        assert!(move_bar(&overlapping, 0, 1, D).is_err());
        assert!(insert_bar(&overlapping, 30, A, 10, D).is_err());
    }
}
