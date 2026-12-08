//! Planted feet for `composition.foot_lock` walks.
//!
//! The move is split into equal steps by distance. In each step one foot
//! swings to its next spot while the other stays at one fixed scene position,
//! and two-bone IK keeps the leg on it. Both feet start and end under the
//! body, so the move begins and ends without a jump. Everything is a pure
//! function of the resolved move span and the time, so seeking is exact.
use crate::tracks::ResolvedSpan;
use motion_animation::{Gait, Transform2, Vec2, HIP, LEFT_FOOT, RIGHT_FOOT};
use motion_rig::{BendDirection, LimbJoints, PreparedRig};

/// Longest distance the body covers in one step, as a fraction of hip height.
const STEP_PER_HIP_HEIGHT: f64 = 0.4;
/// Height of a swinging foot, as a fraction of hip height.
const LIFT_PER_HIP_HEIGHT: f64 = 0.12;
/// Largest accepted distance between a foot and its spot, in rig units.
const TOLERANCE: f64 = 0.5;

/// One instant of a locked walk.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Walk {
    /// Total horizontal travel in scene pixels.
    travel: f64,
    /// Fraction of that distance the body has covered.
    progress: f64,
    /// `1` or `-1`: the actor's horizontal scale.
    mirror: f64,
}

/// Where one foot is, relative to the body's current position.
#[derive(Debug, Clone, Copy)]
struct Foot {
    /// Scene pixels from beside the body to the foot's spot.
    ahead: f64,
    /// Lift above the floor as a fraction of the full swing height.
    lift: f64,
}

impl Walk {
    pub(crate) fn new(span: &ResolvedSpan, time: f64, mirror: f64) -> Self {
        Self {
            travel: span.to.x - span.from.x,
            progress: span.distance_progress(time),
            mirror: mirror.signum(),
        }
    }

    fn steps(&self, hip_height: f64) -> f64 {
        (self.travel.abs() / (STEP_PER_HIP_HEIGHT * hip_height))
            .ceil()
            .max(2.0)
    }

    /// Foot `0` (left) or `1` (right) for legs `hip_height` long.
    fn foot(&self, foot: usize, hip_height: f64) -> Foot {
        let steps = self.steps(hip_height);
        let count = steps as u64;
        let phase = self.progress * steps;
        let step = (phase.floor() as u64).min(count - 1);
        // Progress at which the foot swinging in step `k` comes down.
        let landing = |k: u64| {
            if k + 2 >= count {
                1.0
            } else {
                (k as f64 + 1.5) / steps
            }
        };
        let swinging = step % 2 == foot as u64;
        // The last step before this one in which this foot swung.
        let previous = step.checked_sub(if swinging { 2 } else { 1 });
        let mut spot = previous.map_or(0.0, landing);
        let mut lift = 0.0;
        if swinging {
            let u = (phase - step as f64).clamp(0.0, 1.0);
            spot += (landing(step) - spot) * u * u * (3.0 - 2.0 * u);
            lift = (std::f64::consts::PI * u).sin();
        }
        Foot {
            ahead: (spot - self.progress) * self.travel,
            lift,
        }
    }

    /// Gait-cycle time that swings the arms with the feet.
    pub(crate) fn gait_seconds(&self, gait: Gait, rig: Option<&PreparedRig>) -> f64 {
        let height = rig
            .and_then(|rig| leg(rig, "l").ok())
            .map_or_else(skeleton_hip_height, |leg| leg.hip_height);
        let cycle = gait.cycle_seconds();
        (self.progress * self.steps(height) * cycle / 2.0 - cycle / 4.0).max(0.0)
    }

    /// Plant the built-in figure's feet.
    pub(crate) fn plant_skeleton(&self, skeleton: &mut [Vec2; 7]) {
        let rest = motion_animation::humanoid(None, 0.0);
        let height = skeleton_hip_height();
        for (index, joint) in [LEFT_FOOT, RIGHT_FOOT].into_iter().enumerate() {
            let foot = self.foot(index, height);
            skeleton[joint] = Vec2::new(
                rest[joint].x + foot.ahead * self.mirror,
                rest[joint].y - foot.lift * LIFT_PER_HIP_HEIGHT * height,
            );
        }
    }

    /// Append offsets that put a custom rig's feet on their spots, lowering
    /// the hips as far as the longer reach needs.
    pub(crate) fn plant_rig(
        &self,
        rig: &PreparedRig,
        offsets: &mut Vec<(usize, Transform2)>,
    ) -> Result<(), String> {
        let legs = [leg(rig, "l")?, leg(rig, "r")?];
        let height = legs[0].hip_height;
        let targets: [Vec2; 2] = std::array::from_fn(|i| {
            let foot = self.foot(i, height);
            Vec2::new(
                legs[i].rest.x + foot.ahead * self.mirror,
                legs[i].rest.y - foot.lift * LIFT_PER_HIP_HEIGHT * height,
            )
        });
        let world = rig.world_transforms(offsets).map_err(|e| e.to_string())?;
        let mut drop: f64 = 0.0;
        for (leg, target) in legs.iter().zip(targets) {
            let hip = world[leg.limb.upper].point(Vec2::default());
            let reach = leg.length * 0.999;
            let across = target.x - hip.x;
            if across.abs() >= reach {
                return Err("the legs cannot reach the planted foot".into());
            }
            let highest_hip = target.y - (reach * reach - across * across).sqrt();
            drop = drop.max(highest_hip - hip.y);
        }
        let root = rig
            .joint_index("root")
            .ok_or("the rig needs a joint named root")?;
        let mut lowered = current(offsets, root);
        lowered.translation.y += drop;
        offsets.push((root, lowered));
        // Knees bend toward the way the body faces its travel.
        let bend = if self.travel * self.mirror >= 0.0 {
            BendDirection::Negative
        } else {
            BendDirection::Positive
        };
        for (leg, target) in legs.iter().zip(targets) {
            let solved = rig
                .solve_limb_ik(leg.limb, target, bend, offsets)
                .map_err(|e| e.to_string())?;
            offsets.extend(solved.offsets);
            let miss = (solved.end.x - target.x).hypot(solved.end.y - target.y);
            if miss > TOLERANCE {
                return Err(format!(
                    "the foot misses its spot by {miss:.1} units; check the leg joint limits"
                ));
            }
            // Keep the sole at its rest angle, so the whole foot stays put.
            let world = rig.world_transforms(offsets).map_err(|e| e.to_string())?;
            let foot = world[leg.limb.end];
            let mut level = current(offsets, leg.limb.end);
            level.rotation += wrap(leg.angle - foot.b.atan2(foot.a));
            offsets.push((leg.limb.end, level));
        }
        Ok(())
    }
}

fn wrap(angle: f64) -> f64 {
    let turn = std::f64::consts::TAU;
    angle - turn * (angle / turn).round()
}

/// The offset in effect for `joint`: later entries replace earlier ones.
fn current(offsets: &[(usize, Transform2)], joint: usize) -> Transform2 {
    offsets
        .iter()
        .rev()
        .find(|(j, _)| *j == joint)
        .map_or_else(Transform2::default, |(_, offset)| *offset)
}

fn skeleton_hip_height() -> f64 {
    let rest = motion_animation::humanoid(None, 0.0);
    rest[LEFT_FOOT].y - rest[HIP].y
}

struct Leg {
    limb: LimbJoints,
    /// Foot position and angle in the rest pose.
    rest: Vec2,
    angle: f64,
    length: f64,
    hip_height: f64,
}

fn leg(rig: &PreparedRig, side: &str) -> Result<Leg, String> {
    let joint = |name: &str| {
        let id = format!("{name}_{side}");
        rig.joint_index(&id)
            .ok_or_else(|| format!("the rig needs a joint named {id}"))
    };
    let limb = LimbJoints {
        anchor: rig
            .joint_index("root")
            .ok_or("the rig needs a joint named root")?,
        upper: joint("thigh")?,
        lower: joint("shin")?,
        end: joint("foot")?,
    };
    let world = rig.world_transforms(&[]).map_err(|e| e.to_string())?;
    let [hip, knee, foot] =
        [limb.upper, limb.lower, limb.end].map(|j| world[j].point(Vec2::default()));
    let length = (knee.x - hip.x).hypot(knee.y - hip.y) + (foot.x - knee.x).hypot(foot.y - knee.y);
    let hip_height = foot.y - hip.y;
    if !(hip_height > 1.0 && length >= hip_height) {
        return Err(format!(
            "leg {side} must hang below its hip in the rest pose"
        ));
    }
    Ok(Leg {
        limb,
        rest: foot,
        angle: world[limb.end].b.atan2(world[limb.end].a),
        length,
        hip_height,
    })
}
