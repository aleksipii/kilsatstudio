//! What changed between two saved versions of a screenplay: lines and shots.
//!
//! Scene ids are the only stable identifiers. Speak events have no id, and a
//! shot id (`<scene id>/<number>`) is positional, so lines and shots are paired
//! by content:
//!
//! 1. equal items are aligned in order (same scene, speaker and text for a
//!    line; same events, camera and length for a shot),
//! 2. equal items that changed place are paired next,
//! 3. the rest are paired by similarity, and what remains is inserted or removed.
//!
//! A pair counts as moved when it changed scene or falls outside the in-order
//! run of pairs, so inserting or removing an item does not mark its neighbours.
//! The result is a pure function of the two versions.
//!
//! Limits: a renamed scene id reads as its contents moving. Changes to a shot's
//! scene composition other than the camera (background, layers, tracks, audio)
//! mark every shot of that scene as [`ShotField::Setting`]. State carried in from
//! an earlier shot (a held pose or emotion) does not mark later shots.
use crate::{parse, shot_list, CameraKey, Composition, Error, Event, Scene, Script, ShotInfo};

/// Most dialogue lines compared in one version.
pub const MAX_DIFF_LINES: usize = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeKind {
    Inserted,
    Removed,
    /// Paired in both versions; edited, moved or both.
    Changed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineField {
    Scene,
    Speaker,
    Text,
    Emotion,
    Audio,
    /// Start time within the scene.
    Timing,
}

/// One spoken line as it stands in one version.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub scene_id: String,
    /// 1, 2, 3, … in time order within the scene.
    pub number: usize,
    pub at: f64,
    pub actor: String,
    pub text: String,
    pub emotion: Option<String>,
    pub intensity: Option<f64>,
    pub audio: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LineChange {
    pub kind: ChangeKind,
    pub old: Option<Line>,
    pub new: Option<Line>,
    pub moved: bool,
    /// Empty for insertions, removals and pure reorderings.
    pub fields: Vec<LineField>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShotField {
    Scene,
    /// What is said, by whom, how or when within the shot.
    Dialogue,
    /// Any other event: moves, gestures, poses, held items and so on.
    Actions,
    Camera,
    Duration,
    /// Background, transition, tracks, audio and other scene composition.
    Setting,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ShotChange {
    pub kind: ChangeKind,
    pub old: Option<ShotInfo>,
    pub new: Option<ShotInfo>,
    pub moved: bool,
    /// Empty for insertions, removals and pure reorderings. A new shot number
    /// or start time alone is not a change.
    pub fields: Vec<ShotField>,
}

/// Changes in the order of the newer version; a removal is listed where the
/// item used to be.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VersionDiff {
    pub lines: Vec<LineChange>,
    pub shots: Vec<ShotChange>,
    /// Characters, project settings, rules, clips or pronunciations differ.
    pub outside_scenes_changed: bool,
}
impl VersionDiff {
    /// True when nothing this comparison reports differs.
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty() && self.shots.is_empty() && !self.outside_scenes_changed
    }
}

/// Parse and compare two saved screenplay sources. Comments and YAML layout are
/// not compared.
pub fn compare_versions(old: &str, new: &str) -> Result<VersionDiff, Error> {
    compare_scripts(&parse(old)?, &parse(new)?)
}

/// Compare two validated screenplays.
pub fn compare_scripts(old: &Script, new: &Script) -> Result<VersionDiff, Error> {
    Ok(VersionDiff {
        lines: line_changes(&lines(old)?, &lines(new)?),
        shots: shot_changes(&shots(old)?, &shots(new)?),
        outside_scenes_changed: old.characters != new.characters
            || old.project != new.project
            || old.rules != new.rules
            || old.animation_clips != new.animation_clips
            || old.rig_clips != new.rig_clips
            || old.pronunciations != new.pronunciations,
    })
}

fn lines(script: &Script) -> Result<Vec<Line>, Error> {
    let mut out = Vec::new();
    for scene in &script.scenes {
        let first = out.len();
        for event in &scene.events {
            if let Event::Speak {
                at,
                actor,
                text,
                emotion,
                audio,
                intensity,
            } = event
            {
                out.push(Line {
                    scene_id: scene.id.clone(),
                    number: 0,
                    at: *at,
                    actor: actor.clone(),
                    text: text.clone(),
                    emotion: emotion.clone(),
                    intensity: *intensity,
                    audio: audio.clone(),
                });
            }
        }
        out[first..].sort_by(|a, b| a.at.total_cmp(&b.at));
        for (i, line) in out[first..].iter_mut().enumerate() {
            line.number = i + 1;
        }
        if out.len() > MAX_DIFF_LINES {
            return Err(Error::Validation(format!(
                "the screenplay has more than {MAX_DIFF_LINES} lines to compare"
            )));
        }
    }
    Ok(out)
}

fn line_fields(a: &Line, b: &Line) -> Vec<LineField> {
    [
        (a.scene_id != b.scene_id, LineField::Scene),
        (a.actor != b.actor, LineField::Speaker),
        (a.text != b.text, LineField::Text),
        (
            a.emotion != b.emotion || a.intensity != b.intensity,
            LineField::Emotion,
        ),
        (a.audio != b.audio, LineField::Audio),
        (a.at != b.at, LineField::Timing),
    ]
    .into_iter()
    .filter_map(|(differs, field)| differs.then_some(field))
    .collect()
}

/// The words of a line, ignoring case and punctuation, sorted.
fn words(text: &str) -> Vec<String> {
    let mut words: Vec<String> = text
        .split(|c: char| !c.is_alphanumeric() && c != '\'')
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect();
    words.sort_unstable();
    words
}

/// Shared words as a fraction of all words (0–1).
fn similarity(a: &[String], b: &[String]) -> f64 {
    let total = a.len() + b.len();
    if total == 0 {
        return 0.0;
    }
    let (mut i, mut j, mut same) = (0, 0, 0);
    while i < a.len() && j < b.len() {
        match a[i].cmp(&b[j]) {
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
            std::cmp::Ordering::Equal => (i, j, same) = (i + 1, j + 1, same + 1),
        }
    }
    2.0 * f64::from(same) / total as f64
}

/// Items of `a` that have their own equal item in `b`.
fn shared<T>(a: &[T], b: &[T], equal: impl Fn(&T, &T) -> bool) -> usize {
    let mut used = vec![false; b.len()];
    a.iter()
        .filter(|x| {
            let found = (0..b.len()).find(|&j| !used[j] && equal(x, &b[j]));
            if let Some(j) = found {
                used[j] = true;
            }
            found.is_some()
        })
        .count()
}

fn line_changes(old: &[Line], new: &[Line]) -> Vec<LineChange> {
    let key = |a: &Line, b: &Line| a.actor == b.actor && a.text == b.text;
    let old_words: Vec<_> = old.iter().map(|l| words(&l.text)).collect();
    let new_words: Vec<_> = new.iter().map(|l| words(&l.text)).collect();
    let pairs = pair(
        old.len(),
        new.len(),
        |i, j| {
            let (a, b) = (&old[i], &new[j]);
            (a.scene_id == b.scene_id && key(a, b)).then(|| line_fields(a, b).is_empty())
        },
        |i, j| {
            let (a, b) = (&old[i], &new[j]);
            if key(a, b) {
                return Some(if a.scene_id == b.scene_id { 4.0 } else { 3.0 });
            }
            let same_scene = a.scene_id == b.scene_id;
            let similar = similarity(&old_words[i], &new_words[j]);
            if same_scene && a.text == b.text {
                Some(2.5)
            } else if similar >= 0.5 && (same_scene || a.actor == b.actor) {
                Some(1.0 + similar + if same_scene { 0.5 } else { 0.0 })
            } else {
                // A rewritten line: same speaker at the same moment.
                (same_scene && a.actor == b.actor && a.at == b.at).then_some(1.0)
            }
        },
    );
    assemble(
        old.len(),
        new.len(),
        &pairs,
        |i, j| line_fields(&old[i], &new[j]),
        |fields: &Vec<LineField>| fields.contains(&LineField::Scene),
    )
    .into_iter()
    .map(|c| LineChange {
        kind: c.kind,
        old: c.old.map(|i| old[i].clone()),
        new: c.new.map(|j| new[j].clone()),
        moved: c.moved,
        fields: c.fields,
    })
    .collect()
}

/// A shot with everything that draws it, times counted from the shot's start.
struct Shot {
    info: ShotInfo,
    dialogue: Vec<Event>,
    actions: Vec<Event>,
    camera: Vec<CameraKey>,
    /// Microseconds, so that shifted shots do not differ by rounding.
    duration: i64,
    setting: (Option<String>, Composition),
}

fn micros(seconds: f64) -> i64 {
    (seconds * 1e6).round() as i64
}

fn rebase(at: &mut f64, start: f64) {
    *at = micros(*at - start) as f64 / 1e6;
}

fn event_time(event: &mut Event) -> &mut f64 {
    match event {
        Event::Speak { at, .. }
        | Event::Move { at, .. }
        | Event::Emotion { at, .. }
        | Event::Gesture { at, .. }
        | Event::Face { at, .. }
        | Event::Hold { at, .. }
        | Event::Pose { at, .. }
        | Event::Swap { at, .. } => at,
    }
}

fn setting(scene: &Scene) -> (Option<String>, Composition) {
    let mut composition = scene.composition.clone();
    composition.camera.clear();
    (scene.background.clone(), composition)
}

fn shots(script: &Script) -> Result<Vec<Shot>, Error> {
    let list = shot_list(script)?;
    // The picture includes rule events and camera moves, as in `shot_list`.
    let expanded;
    let script = if script.rules.is_empty() {
        script
    } else {
        expanded = script.expand_rules().map_err(Error::from)?;
        &expanded
    };
    Ok(list
        .into_iter()
        .map(|info| {
            let scene = &script.scenes[info.scene_index];
            let inside = |at: f64| at >= info.start && at < info.end;
            let mut events: Vec<Event> = scene
                .events
                .iter()
                .filter(|e| inside(e.actor_time().0))
                .cloned()
                .collect();
            events.sort_by(|a, b| a.actor_time().0.total_cmp(&b.actor_time().0));
            for event in &mut events {
                rebase(event_time(event), info.start);
            }
            let (dialogue, actions) = events
                .into_iter()
                .partition(|e| matches!(e, Event::Speak { .. }));
            let mut camera: Vec<CameraKey> = scene
                .composition
                .camera
                .iter()
                .filter(|k| inside(k.at))
                .cloned()
                .collect();
            camera.sort_by(|a, b| a.at.total_cmp(&b.at));
            for key in &mut camera {
                rebase(&mut key.at, info.start);
            }
            Shot {
                duration: micros(info.duration()),
                setting: setting(scene),
                dialogue,
                actions,
                camera,
                info,
            }
        })
        .collect())
}

fn shot_fields(a: &Shot, b: &Shot) -> Vec<ShotField> {
    let framing = |s: &Shot| (s.info.zoom, s.info.angle.clone());
    [
        (a.info.scene_id != b.info.scene_id, ShotField::Scene),
        (a.dialogue != b.dialogue, ShotField::Dialogue),
        (a.actions != b.actions, ShotField::Actions),
        (
            a.camera != b.camera || framing(a) != framing(b),
            ShotField::Camera,
        ),
        (a.duration != b.duration, ShotField::Duration),
        (a.setting != b.setting, ShotField::Setting),
    ]
    .into_iter()
    .filter_map(|(differs, field)| differs.then_some(field))
    .collect()
}

/// How alike two unequal shots are, or `None` when they are different shots.
fn shot_similarity(a: &Shot, b: &Shot) -> Option<f64> {
    let same_scene = a.info.scene_id == b.info.scene_id;
    let said = shared(&a.info.lines, &b.info.lines, |x, y| {
        x.actor == y.actor && x.text == y.text
    });
    let done = shared(&a.info.actions, &b.info.actions, |x, y| {
        x.actor == y.actor && x.kind == y.kind && x.value == y.value
    });
    let framed = a.info.angle == b.info.angle && a.info.size == b.info.size;
    let in_place = a.info.number == b.info.number;
    let unchanged_picture = shot_fields(a, b) == [ShotField::Scene];
    // Across scenes only dialogue or an identical picture identifies a shot.
    if !(unchanged_picture || said > 0 || same_scene && (framed && (done > 0 || in_place))) {
        return None;
    }
    let points = |yes: bool, value: f64| if yes { value } else { 0.0 };
    Some(
        points(unchanged_picture, 100.0)
            + 20.0 * said as f64
            + 2.0 * done as f64
            + points(same_scene, 10.0)
            + points(framed, 3.0)
            + points(in_place, 1.0),
    )
}

fn shot_changes(old: &[Shot], new: &[Shot]) -> Vec<ShotChange> {
    let pairs = pair(
        old.len(),
        new.len(),
        |i, j| shot_fields(&old[i], &new[j]).is_empty().then_some(true),
        |i, j| {
            let (a, b) = (&old[i], &new[j]);
            shot_fields(a, b)
                .is_empty()
                .then_some(1000.0)
                .or_else(|| shot_similarity(a, b))
        },
    );
    assemble(
        old.len(),
        new.len(),
        &pairs,
        |i, j| shot_fields(&old[i], &new[j]),
        |fields: &Vec<ShotField>| fields.contains(&ShotField::Scene),
    )
    .into_iter()
    .map(|c| ShotChange {
        kind: c.kind,
        old: c.old.map(|i| old[i].info.clone()),
        new: c.new.map(|j| new[j].info.clone()),
        moved: c.moved,
        fields: c.fields,
    })
    .collect()
}

/// Pair old items with new ones. `aligned` is `Some(identical)` for pairs that
/// may be aligned in order; `similar` scores what is left over.
fn pair(
    n: usize,
    m: usize,
    aligned: impl Fn(usize, usize) -> Option<bool>,
    similar: impl Fn(usize, usize) -> Option<f64>,
) -> Vec<(usize, usize)> {
    // Weighted longest common subsequence: most pairs first, then most
    // identical ones (`STEP` exceeds any possible number of those).
    const STEP: u32 = 1 << 13;
    let weight = |i, j| aligned(i, j).map(|identical| STEP + u32::from(identical));
    let width = m + 1;
    let mut best = vec![0u32; (n + 1) * width];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            let skip = best[(i + 1) * width + j].max(best[i * width + j + 1]);
            let take = weight(i, j).map_or(0, |w| w + best[(i + 1) * width + j + 1]);
            best[i * width + j] = skip.max(take);
        }
    }
    let mut pairs = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < n && j < m {
        let here = best[i * width + j];
        if weight(i, j).is_some_and(|w| here == w + best[(i + 1) * width + j + 1]) {
            pairs.push((i, j));
            i += 1;
            j += 1;
        } else if here == best[(i + 1) * width + j] {
            i += 1;
        } else {
            j += 1;
        }
    }
    drop(best);

    let mut old_used = vec![false; n];
    let mut new_used = vec![false; m];
    for &(i, j) in &pairs {
        old_used[i] = true;
        new_used[j] = true;
    }
    let mut candidates = Vec::new();
    for i in (0..n).filter(|&i| !old_used[i]) {
        for j in (0..m).filter(|&j| !new_used[j]) {
            if let Some(score) = similar(i, j) {
                candidates.push((score, i, j));
            }
        }
    }
    candidates.sort_by(|a, b| {
        b.0.total_cmp(&a.0)
            .then_with(|| a.1.abs_diff(a.2).cmp(&b.1.abs_diff(b.2)))
            .then_with(|| (a.1, a.2).cmp(&(b.1, b.2)))
    });
    for (_, i, j) in candidates {
        if !old_used[i] && !new_used[j] {
            old_used[i] = true;
            new_used[j] = true;
            pairs.push((i, j));
        }
    }
    pairs.sort_unstable_by_key(|&(_, j)| j);
    pairs
}

struct Change<F> {
    kind: ChangeKind,
    old: Option<usize>,
    new: Option<usize>,
    moved: bool,
    fields: Vec<F>,
}

/// The pairs that keep their relative order: the heaviest increasing run of old
/// indices, preferring to keep untouched pairs in place. `pairs` is sorted by
/// new index.
fn in_order(pairs: &[(usize, usize)], untouched: &[bool]) -> Vec<bool> {
    const STEP: u32 = 1 << 13;
    let mut total = vec![0u32; pairs.len()];
    let mut previous = vec![None; pairs.len()];
    for k in 0..pairs.len() {
        let before = (0..k)
            .filter(|&p| pairs[p].0 < pairs[k].0)
            .max_by_key(|&p| total[p]);
        total[k] = STEP + u32::from(untouched[k]) + before.map_or(0, |p| total[p]);
        previous[k] = before;
    }
    let mut keep = vec![false; pairs.len()];
    let mut at = (0..pairs.len()).max_by_key(|&k| total[k]);
    while let Some(k) = at {
        keep[k] = true;
        at = previous[k];
    }
    keep
}

fn assemble<F>(
    n: usize,
    m: usize,
    pairs: &[(usize, usize)],
    fields: impl Fn(usize, usize) -> Vec<F>,
    changed_scene: impl Fn(&Vec<F>) -> bool,
) -> Vec<Change<F>> {
    let all: Vec<Vec<F>> = pairs.iter().map(|&(i, j)| fields(i, j)).collect();
    let untouched: Vec<bool> = all.iter().map(Vec::is_empty).collect();
    let keep = in_order(pairs, &untouched);
    let mut partner_of_old = vec![None; n];
    let mut partner_of_new = vec![false; m];
    for &(i, j) in pairs {
        partner_of_old[i] = Some(j);
        partner_of_new[j] = true;
    }
    // (position in the new version, removals first, change)
    let mut out: Vec<((usize, u8), Change<F>)> = Vec::new();
    // A removed item goes after the nearest earlier item that stayed in order.
    let mut stayed = vec![false; n];
    for (k, &(i, _)) in pairs.iter().enumerate() {
        stayed[i] = keep[k];
    }
    let mut position = 0;
    for i in 0..n {
        match partner_of_old[i] {
            Some(j) if stayed[i] => position = j + 1,
            Some(_) => {}
            None => out.push((
                (position, 0),
                Change {
                    kind: ChangeKind::Removed,
                    old: Some(i),
                    new: None,
                    moved: false,
                    fields: Vec::new(),
                },
            )),
        }
    }
    for j in (0..m).filter(|&j| !partner_of_new[j]) {
        out.push((
            (j, 1),
            Change {
                kind: ChangeKind::Inserted,
                old: None,
                new: Some(j),
                moved: false,
                fields: Vec::new(),
            },
        ));
    }
    for ((&(i, j), fields), keep) in pairs.iter().zip(all).zip(keep) {
        let moved = !keep || changed_scene(&fields);
        if moved || !fields.is_empty() {
            out.push((
                (j, 1),
                Change {
                    kind: ChangeKind::Changed,
                    old: Some(i),
                    new: Some(j),
                    moved,
                    fields,
                },
            ));
        }
    }
    out.sort_by_key(|(at, _)| *at);
    out.into_iter().map(|(_, change)| change).collect()
}
