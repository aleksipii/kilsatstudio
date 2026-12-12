//! Secondary motion (dangles) for rig joints such as hair, ears, scarf ends
//! and hems, as a pure function of the screenplay and scene time.
//!
//! Each dangle's tip (a joint-local point) is followed by a damped spring
//! (`motion_animation::follow_path`) through the tip positions the animation
//! gives it on a fixed scene-time grid of [`DANGLE_RATE`] samples per second.
//! The follower starts [`motion_animation::spring::SpringParams::follow_window`]
//! seconds back (or at the scene start), on the grid, so the result at a time
//! depends only on that time: seeking straight to a frame and playing up to it
//! give bit-identical poses, and preview and export share this one function.
//! The joint then turns so its tip points at the lagging spring position,
//! softly limited to the dangle's `limit`.
//!
//! Grid samples are scene evaluations without dangles and without the reverse
//! camera mirror (so a cut does not fling the hair). They are cached per scene
//! and grid index; the cache only saves work, a cached sample equals a fresh one.
use crate::{Error, EvaluatedScene, PreparedAnimation};
use motion_rig::{Transform2, Vec2};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Grid samples per second of scene time.
pub const DANGLE_RATE: f64 = 60.0;
/// Most cached grid samples before the cache is emptied.
const MAX_CACHED_SAMPLES: usize = 8192;

/// World (pre-reverse) placement of one dangle at one grid sample.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Frame {
    pivot: Vec2,
    tip: Vec2,
    /// `-1` when the joint's parent is mirrored in world space, else `1`.
    mirror: f64,
}
/// Per actor with dangles: one frame per dangle, in the rig's dangle order.
pub(crate) type Sample = BTreeMap<String, Vec<Frame>>;
pub(crate) type Cache = std::sync::Mutex<BTreeMap<(usize, u64), Arc<Sample>>>;

fn sample_from(scene: &EvaluatedScene, prepared: &PreparedAnimation) -> Sample {
    let mut sample = Sample::new();
    for actor in &scene.actors {
        let Some(rig) = prepared.rigs.get(&actor.id) else {
            continue;
        };
        if rig.dangles().is_empty() {
            continue;
        }
        let root = Transform2 {
            translation: Vec2::new(actor.x, actor.y),
            rotation: actor.rotation,
            scale: actor.scale,
        }
        .affine();
        let joints = rig.rig().joints();
        let bone = |index: usize| {
            let name = &joints[index].name;
            actor
                .bones
                .iter()
                .find(|(id, _)| id == name)
                .map(|(_, frame)| root.compose(*frame))
        };
        let frames = rig
            .dangles()
            .iter()
            .filter_map(|d| {
                let world = bone(d.joint)?;
                let parent = joints[d.joint].parent.and_then(bone).unwrap_or(root);
                let det = parent.a * parent.d - parent.b * parent.c;
                Some(Frame {
                    pivot: world.point(Vec2::new(0.0, 0.0)),
                    tip: world.point(d.tip),
                    mirror: if det < 0.0 { -1.0 } else { 1.0 },
                })
            })
            .collect::<Vec<_>>();
        if frames.len() == rig.dangles().len() {
            sample.insert(actor.id.clone(), frames);
        }
    }
    sample
}

impl PreparedAnimation {
    /// The grid sample `index` of scene `scene_index` (cached).
    fn dangle_sample(
        &self,
        script: &motion_script::Script,
        scene_index: usize,
        index: u64,
        duration: f64,
    ) -> Result<Arc<Sample>, Error> {
        let key = (scene_index, index);
        let cache = |c: &Cache| -> Option<Arc<Sample>> {
            c.lock()
                .unwrap_or_else(|e| e.into_inner())
                .get(&key)
                .cloned()
        };
        if let Some(found) = cache(&self.dangle_cache) {
            return Ok(found);
        }
        let time = (index as f64 / DANGLE_RATE).min(duration);
        let scene = crate::evaluate_with(
            script,
            self,
            scene_index,
            time,
            crate::Pass::DangleSample,
            None,
        )?;
        let sample = Arc::new(sample_from(&scene, self));
        let mut cache = self.dangle_cache.lock().unwrap_or_else(|e| e.into_inner());
        if cache.len() >= MAX_CACHED_SAMPLES {
            cache.clear();
        }
        cache.insert(key, sample.clone());
        Ok(sample)
    }
}

fn lerp(a: Vec2, b: Vec2, u: f64) -> Vec2 {
    Vec2::new(a.x + (b.x - a.x) * u, a.y + (b.y - a.y) * u)
}

/// Add the dangle angles of `actor` at its (exposed) time `time` to `offsets`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn apply(
    script: &motion_script::Script,
    prepared: &PreparedAnimation,
    scene_index: usize,
    actor: &str,
    rig: &motion_rig::PreparedRig,
    time: f64,
    duration: f64,
    offsets: &mut Vec<(usize, Transform2)>,
) -> Result<(), Error> {
    let dangles = rig.dangles();
    if dangles.is_empty() {
        return Ok(());
    }
    let invalid = |m: String| Error::InvalidAnimation(format!("dangle for {actor}: {m}"));
    let params = dangles
        .iter()
        .map(|d| motion_animation::SpringParams::new(d.mass, d.stiffness, d.damping))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| invalid(e.to_string()))?;
    let mut last = (time * DANGLE_RATE).floor().max(0.0) as u64;
    while last > 0 && last as f64 / DANGLE_RATE > time {
        last -= 1;
    }
    let window = params.iter().map(|p| p.follow_window()).fold(0.0, f64::max);
    let first = last.saturating_sub((window * DANGLE_RATE).ceil() as u64);
    let at = |k: u64| (k as f64 / DANGLE_RATE).min(duration);
    let mut samples = Vec::with_capacity((last - first + 2) as usize);
    for k in first..=last {
        samples.push((
            at(k),
            prepared.dangle_sample(script, scene_index, k, duration)?,
        ));
    }
    // The current tip lies between the last grid sample and the next one.
    let between = if time > at(last) {
        let next = prepared.dangle_sample(script, scene_index, last + 1, duration)?;
        let span = at(last + 1) - at(last);
        let u = if span > 0.0 {
            ((time - at(last)) / span).clamp(0.0, 1.0)
        } else {
            1.0
        };
        Some((next, u))
    } else {
        None
    };
    let frames_of = |sample: &Sample| sample.get(actor).cloned();
    for (index, (dangle, params)) in dangles.iter().zip(&params).enumerate() {
        let start = last.saturating_sub((params.follow_window() * DANGLE_RATE).ceil() as u64);
        let mut path = Vec::new();
        let mut current = None;
        for (t, sample) in &samples[(start - first) as usize..] {
            let Some(frame) = frames_of(sample).and_then(|f| f.get(index).copied()) else {
                return Ok(());
            };
            path.push((*t, [frame.tip.x, frame.tip.y]));
            current = Some(frame);
        }
        let Some(mut current) = current else {
            return Ok(());
        };
        if let Some((next, u)) = &between {
            let Some(frame) = frames_of(next).and_then(|f| f.get(index).copied()) else {
                return Ok(());
            };
            current = Frame {
                pivot: lerp(current.pivot, frame.pivot, *u),
                tip: lerp(current.tip, frame.tip, *u),
                mirror: current.mirror,
            };
            path.push((time, [current.tip.x, current.tip.y]));
        }
        let follower =
            motion_animation::follow_path(params, &path).map_err(|e| invalid(e.to_string()))?;
        let (tx, ty) = (
            current.tip.x - current.pivot.x,
            current.tip.y - current.pivot.y,
        );
        let (fx, fy) = (follower[0] - current.pivot.x, follower[1] - current.pivot.y);
        let cross = tx * fy - ty * fx;
        let dot = tx * fx + ty * fy;
        if cross == 0.0 && dot >= 0.0 {
            // Exactly at rest (or exactly in line): no secondary motion.
            continue;
        }
        let angle = cross.atan2(dot) * current.mirror;
        let angle = dangle.limit * (angle / dangle.limit).tanh();
        match offsets.iter_mut().find(|(j, _)| *j == dangle.joint) {
            Some((_, offset)) => {
                *offset = motion_animation::apply_dangle(*offset, angle)
                    .map_err(|e| invalid(e.to_string()))?;
            }
            None => offsets.push((
                dangle.joint,
                motion_animation::apply_dangle(Transform2::default(), angle)
                    .map_err(|e| invalid(e.to_string()))?,
            )),
        }
    }
    Ok(())
}
