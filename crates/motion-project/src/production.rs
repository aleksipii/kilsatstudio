//! Production tracking: the status and note of each shot, and comments tied to
//! a frame of a scene.
//!
//! Shots come from `motion_script::shot_list` and are keyed by their id
//! (`<scene id>/<number>`). A record also keeps the shot's start time when it
//! was last updated, so a record whose shot has moved (a cut added or removed
//! earlier in the scene renumbers the shots) can be shown as needing a check
//! instead of silently attaching to another shot.
//!
//! Approving a shot (status `Done`) also stores the digest of its content, so
//! that a later change to its text, actions or camera is flagged for review.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const MAX_SHOT_RECORDS: usize = 2048;
pub const MAX_SHOT_NOTE_CHARS: usize = 2000;
/// A record's start may differ from its shot's by up to this before the
/// record counts as moved (a little more than one frame at 24 fps).
pub const SHOT_START_TOLERANCE: f64 = 0.05;
pub const MAX_COMMENTS: usize = 2048;
pub const MAX_COMMENT_CHARS: usize = 2000;

/// Where a shot is in production, in pipeline order; `Retake` sends it back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShotStatus {
    Storyboard,
    Animatic,
    Layout,
    Blocking,
    Spline,
    Polish,
    Done,
    Retake,
}
impl ShotStatus {
    pub const ALL: [ShotStatus; 8] = [
        ShotStatus::Storyboard,
        ShotStatus::Animatic,
        ShotStatus::Layout,
        ShotStatus::Blocking,
        ShotStatus::Spline,
        ShotStatus::Polish,
        ShotStatus::Done,
        ShotStatus::Retake,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::Storyboard => "storyboard",
            Self::Animatic => "animatic",
            Self::Layout => "layout",
            Self::Blocking => "blocking",
            Self::Spline => "spline",
            Self::Polish => "polish",
            Self::Done => "done",
            Self::Retake => "retake",
        }
    }
    /// Finnish label for the desktop and the storyboard sheet.
    pub fn label(self) -> &'static str {
        match self {
            Self::Storyboard => "Kuvakäsikirjoitus",
            Self::Animatic => "Animatiikki",
            Self::Layout => "Layout",
            Self::Blocking => "Blokkaus",
            Self::Spline => "Välivaiheet",
            Self::Polish => "Viimeistely",
            Self::Done => "Valmis",
            Self::Retake => "Korjattava",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShotRecord {
    pub status: ShotStatus,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    /// The shot's scene-local start (s) when the record was last updated; for
    /// an approved shot, when it was approved.
    pub start: f64,
    /// `motion_script::ShotInfo::digest` when the shot was approved. Absent for
    /// other statuses and for approvals made before digests existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approved_digest: Option<String>,
}

/// A comment tied to one frame of a scene.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FrameComment {
    /// Stable scene id. The comment is kept if the scene is removed.
    pub scene: String,
    /// Scene-local frame number at `fps`.
    pub frame: u64,
    /// The project frame rate when the comment was written, so that a later
    /// frame rate change keeps the comment at the same moment.
    pub fps: u32,
    pub text: String,
}
impl FrameComment {
    /// Scene-local start of the commented frame in seconds.
    pub fn seconds(&self) -> f64 {
        self.frame as f64 / f64::from(self.fps)
    }
    fn validate(&self) -> Result<(), String> {
        if self.scene.is_empty()
            || self.scene.len() > 256
            || self.scene.chars().any(char::is_control)
        {
            return Err(format!("comment scene id {:?} is not valid", self.scene));
        }
        if !(1..=240).contains(&self.fps) || self.frame > u64::from(u32::MAX) {
            return Err(format!(
                "comment in {}: frame {} at {} fps is out of range",
                self.scene, self.frame, self.fps
            ));
        }
        if self.text.trim().is_empty() || self.text.chars().count() > MAX_COMMENT_CHARS {
            return Err(format!(
                "comment in {}: the text must have 1 to {MAX_COMMENT_CHARS} characters",
                self.scene
            ));
        }
        Ok(())
    }
}

/// Shot records keyed by shot id, and frame comments. Empty documents are never
/// written.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProductionDocument {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub shots: BTreeMap<String, ShotRecord>,
    /// In the order they were written.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub comments: Vec<FrameComment>,
}

/// A shot together with its record, as the desktop and the storyboard show it.
#[derive(Debug, Clone, PartialEq)]
pub struct TrackedShot<'a> {
    pub shot: &'a motion_script::ShotInfo,
    pub record: Option<&'a ShotRecord>,
    /// The record was written for a shot that started elsewhere.
    pub moved: bool,
    /// The shot is approved and its content differs from what was approved.
    pub changed: bool,
}

fn valid_id(id: &str) -> bool {
    let Some((scene, number)) = id.rsplit_once('/') else {
        return false;
    };
    !scene.is_empty()
        && id.len() <= 160
        && !id.chars().any(char::is_control)
        && number.len() == 3
        && number.bytes().all(|b| b.is_ascii_digit())
}

impl ProductionDocument {
    pub fn is_empty(&self) -> bool {
        self.shots.is_empty() && self.comments.is_empty()
    }
    /// Add a comment, leaving the document unchanged when it is not valid.
    pub fn add_comment(&mut self, comment: FrameComment) -> Result<(), crate::Error> {
        let mut next = self.clone();
        next.comments.push(comment);
        next.validate()?;
        *self = next;
        Ok(())
    }
    pub fn validate(&self) -> Result<(), crate::Error> {
        let fail = |m: String| Err(crate::Error::Validation(format!("production: {m}")));
        if self.shots.len() > MAX_SHOT_RECORDS {
            return fail(format!("more than {MAX_SHOT_RECORDS} shot records"));
        }
        if self.comments.len() > MAX_COMMENTS {
            return fail(format!("more than {MAX_COMMENTS} comments"));
        }
        for comment in &self.comments {
            if let Err(message) = comment.validate() {
                return fail(message);
            }
        }
        for (id, record) in &self.shots {
            if !valid_id(id) {
                return fail(format!(
                    "shot id {id:?} must be <scene id>/<three digits>, as in kahvila/020"
                ));
            }
            if record.note.chars().count() > MAX_SHOT_NOTE_CHARS {
                return fail(format!(
                    "shot {id}: the note is longer than {MAX_SHOT_NOTE_CHARS} characters"
                ));
            }
            if record
                .approved_digest
                .as_ref()
                .is_some_and(|d| d.is_empty() || d.len() > 128)
            {
                return fail(format!("shot {id}: the approval digest is not valid"));
            }
            if !record.start.is_finite() || record.start < 0.0 {
                return fail(format!("shot {id}: start must be a finite time ≥ 0"));
            }
        }
        Ok(())
    }
    /// Set a shot's status and note. The record remembers where the shot
    /// starts and, when it becomes `Done`, what was approved. Editing the note
    /// of an approved shot keeps the old approval; see [`Self::approve`].
    pub fn set(
        &mut self,
        shot: &motion_script::ShotInfo,
        status: ShotStatus,
        note: &str,
    ) -> Result<(), crate::Error> {
        let done = status == ShotStatus::Done;
        let kept = self
            .shots
            .get(&shot.id)
            .filter(|r| done && r.status == ShotStatus::Done);
        let record = ShotRecord {
            status,
            note: note.to_string(),
            start: kept.map_or(shot.start, |r| r.start),
            approved_digest: match kept {
                Some(r) => r.approved_digest.clone(),
                None => done.then(|| shot.digest.clone()),
            },
        };
        let mut next = self.clone();
        next.shots.insert(shot.id.clone(), record);
        next.validate()?;
        *self = next;
        Ok(())
    }
    /// Approve a shot as it is now, replacing any earlier approval.
    pub fn approve(
        &mut self,
        shot: &motion_script::ShotInfo,
        note: &str,
    ) -> Result<(), crate::Error> {
        let mut next = self.clone();
        next.shots.remove(&shot.id);
        next.set(shot, ShotStatus::Done, note)?;
        *self = next;
        Ok(())
    }
    /// Whether any record stores an approval digest.
    pub(crate) fn has_approval_digests(&self) -> bool {
        self.shots.values().any(|r| r.approved_digest.is_some())
    }
    /// Every shot with its record, in shot order.
    pub fn track<'a>(&'a self, shots: &'a [motion_script::ShotInfo]) -> Vec<TrackedShot<'a>> {
        shots
            .iter()
            .map(|shot| {
                let record = self.shots.get(&shot.id);
                TrackedShot {
                    shot,
                    record,
                    moved: record
                        .is_some_and(|r| (r.start - shot.start).abs() > SHOT_START_TOLERANCE),
                    changed: record
                        .filter(|r| r.status == ShotStatus::Done)
                        .and_then(|r| r.approved_digest.as_ref())
                        // A digest of another version says nothing about a change.
                        .is_some_and(|d| {
                            d.starts_with(motion_script::SHOT_DIGEST_PREFIX) && *d != shot.digest
                        }),
                }
            })
            .collect()
    }
    /// Records whose shot no longer exists.
    pub fn orphans<'a>(&'a self, shots: &[motion_script::ShotInfo]) -> Vec<&'a str> {
        self.shots
            .keys()
            .filter(|id| !shots.iter().any(|s| &s.id == *id))
            .map(String::as_str)
            .collect()
    }
    /// How many shots are at each status; shots without a record count as storyboard.
    pub fn summary(&self, shots: &[motion_script::ShotInfo]) -> BTreeMap<ShotStatus, usize> {
        let mut counts = BTreeMap::new();
        for tracked in self.track(shots) {
            let status = tracked.record.map_or(ShotStatus::Storyboard, |r| r.status);
            *counts.entry(status).or_insert(0) += 1;
        }
        counts
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shots() -> Vec<motion_script::ShotInfo> {
        let script = motion_script::parse(
            "characters: {}\nscenes: [{id: kahvila, duration: 6, events: [], composition: {camera: [{at: 0, x: 0, y: 0, zoom: 1}, {at: 2.999, x: 0, y: 0, zoom: 1}, {at: 3, x: 0, y: 0, zoom: 2}]}}]\n",
        )
        .unwrap();
        motion_script::shot_list(&script).unwrap()
    }

    #[test]
    fn records_round_trip_and_empty_documents_are_not_written() {
        let shots = shots();
        let mut doc = ProductionDocument::default();
        assert_eq!(serde_json::to_string(&doc).unwrap(), "{}");
        doc.set(&shots[1], ShotStatus::Blocking, "Kädet liian aikaisin")
            .unwrap();
        let json = serde_json::to_string(&doc).unwrap();
        assert_eq!(
            json,
            r#"{"shots":{"kahvila/020":{"status":"blocking","note":"Kädet liian aikaisin","start":3.0}}}"#
        );
        assert_eq!(
            serde_json::from_str::<ProductionDocument>(&json).unwrap(),
            doc
        );
        let summary = doc.summary(&shots);
        assert_eq!(summary[&ShotStatus::Blocking], 1);
        assert_eq!(summary[&ShotStatus::Storyboard], 1);
    }

    #[test]
    fn moved_and_orphaned_records_are_reported() {
        let shots = shots();
        let mut doc = ProductionDocument::default();
        doc.set(&shots[1], ShotStatus::Done, "").unwrap();
        doc.shots.get_mut("kahvila/020").unwrap().start = 4.0;
        doc.shots.insert(
            "kahvila/090".into(),
            ShotRecord {
                status: ShotStatus::Layout,
                note: String::new(),
                start: 9.0,
                approved_digest: None,
            },
        );
        let tracked = doc.track(&shots);
        assert!(!tracked[0].moved && tracked[0].record.is_none());
        assert!(tracked[1].moved);
        assert_eq!(doc.orphans(&shots), ["kahvila/090"]);
    }

    #[test]
    fn a_changed_approved_shot_is_flagged_until_approved_again() {
        let mut shots = shots();
        let mut doc = ProductionDocument::default();
        doc.set(&shots[0], ShotStatus::Blocking, "").unwrap();
        doc.set(&shots[1], ShotStatus::Done, "").unwrap();
        assert!(doc.track(&shots).iter().all(|t| !t.changed));
        shots[0].digest.push('0');
        shots[1].digest.push('0');
        let tracked = doc.track(&shots);
        assert!(!tracked[0].changed && tracked[1].changed);
        // Editing the note does not approve the new content.
        doc.set(&shots[1], ShotStatus::Done, "Tarkista").unwrap();
        assert!(doc.track(&shots)[1].changed);
        doc.approve(&shots[1], "Tarkista").unwrap();
        assert!(!doc.track(&shots)[1].changed);
        // Leaving `Done` drops the approval.
        doc.set(&shots[1], ShotStatus::Retake, "").unwrap();
        assert_eq!(doc.shots["kahvila/020"].approved_digest, None);
    }

    #[test]
    fn approvals_without_a_comparable_digest_are_not_flagged() {
        let shots = shots();
        let mut doc: ProductionDocument =
            serde_json::from_str(r#"{"shots":{"kahvila/020":{"status":"done","start":3.0}}}"#)
                .unwrap();
        assert!(!doc.track(&shots)[1].changed);
        doc.set(&shots[1], ShotStatus::Done, "ok").unwrap();
        assert_eq!(doc.shots["kahvila/020"].approved_digest, None);
        doc.shots.get_mut("kahvila/020").unwrap().approved_digest = Some("999:abc".into());
        assert!(!doc.track(&shots)[1].changed);
    }

    #[test]
    fn bad_records_are_rejected_without_changing_the_document() {
        let shots = shots();
        let mut doc = ProductionDocument::default();
        let long = "x".repeat(MAX_SHOT_NOTE_CHARS + 1);
        assert!(doc.set(&shots[0], ShotStatus::Layout, &long).is_err());
        assert!(doc.is_empty());
        for id in ["kahvila", "kahvila/20", "/010", "kahvila/0a0"] {
            let mut bad = ProductionDocument::default();
            bad.shots.insert(
                id.into(),
                ShotRecord {
                    status: ShotStatus::Layout,
                    note: String::new(),
                    start: 0.0,
                    approved_digest: None,
                },
            );
            assert!(bad.validate().is_err(), "{id}");
        }
        assert!(serde_json::from_str::<ProductionDocument>(
            r#"{"shots":{"a/010":{"status":"wip","start":0}}}"#
        )
        .is_err());
    }
}
