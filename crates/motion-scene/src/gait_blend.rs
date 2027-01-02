//! Brings the gait layer to rest at the ends of a move.
//!
//! A gait cycle rarely ends on the rest pose, and the layer disappears when the
//! move is done, so its weight has to reach zero by then. The factors are pure
//! functions of the move span and the time, so seeking is exact, and they are
//! exactly one away from the ends.
use crate::tracks::ResolvedSpan;
use motion_animation::Gait;

/// Shortest blend, so that a quick gait still settles over several frames.
const MIN_SECONDS: f64 = 0.25;

/// Multipliers for the walk weight during an active move.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct GaitBlend {
    /// For the built-in figure.
    pub skeleton: f64,
    /// For custom rigs, whose gait already eases in by itself.
    pub rig: f64,
}

impl GaitBlend {
    pub(crate) const FULL: Self = Self {
        skeleton: 1.0,
        rig: 1.0,
    };

    pub(crate) fn new(gait: Gait, span: &ResolvedSpan, time: f64) -> Self {
        // A leap follows move progress and is at rest at both ends.
        if gait.is_leap() {
            return Self::FULL;
        }
        // Both blends fit inside even a very short move.
        let seconds = (gait.cycle_seconds() / 2.0)
            .max(MIN_SECONDS)
            .min(span.duration / 2.0);
        let ease = |elapsed: f64| {
            let u = (elapsed / seconds).clamp(0.0, 1.0);
            u * u * (3.0 - 2.0 * u)
        };
        let out = ease(span.at + span.duration - time);
        // The built-in walk starts on the rest pose; leaving it alone keeps
        // its output. Other gaits start crouched, leaning or arms raised.
        let start = if gait == Gait::Walk {
            1.0
        } else {
            ease(time - span.at)
        };
        Self {
            skeleton: start * out,
            rig: out,
        }
    }
}
