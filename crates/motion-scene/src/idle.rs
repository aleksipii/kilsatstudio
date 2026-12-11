//! When a rig's idle layer (`idle:` in the rig) plays, and how strongly.
//!
//! The breath pauses only for moves (a gait has its own bounce); the weight
//! shift also pauses for gestures and pose changes and while the character is
//! not standing. Each part fades over `IDLE_FADE_SECONDS` toward and away from
//! the actions that pause it, so the layer never pops in or out. Everything is
//! a pure function of the screenplay and scene time.
use motion_animation::{BodyPose, RigMotion, IDLE_FADE_SECONDS};
use motion_script::Event;

fn smoothstep(u: f64) -> f64 {
    let u = u.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

/// Fade weight: 0 inside any interval, 1 at least the fade time away.
fn clear_of(intervals: &[(f64, f64)], time: f64) -> f64 {
    intervals
        .iter()
        .map(|&(start, end)| {
            let distance = if time < start {
                start - time
            } else {
                (time - end).max(0.0)
            };
            smoothstep(distance / IDLE_FADE_SECONDS)
        })
        .fold(1.0, f64::min)
}

/// Stable per-actor phase in `0..1` (FNV-1a of the id), so a cast does not
/// breathe in unison and the same actor always breathes the same way.
fn phase(actor: &str) -> f64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in actor.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    (hash % 10_000) as f64 / 10_000.0
}

/// Idle offsets of `actor` at `time` for a rig whose idle layer is `idle`.
pub(crate) fn motion(
    events: &[&Event],
    actor: &str,
    time: f64,
    idle: motion_rig::IdleDefinition,
) -> RigMotion {
    let (mut moves, mut actions) = (Vec::new(), Vec::new());
    let mut pose = BodyPose::Stand;
    for event in events {
        match event {
            Event::Move {
                at,
                actor: a,
                duration,
                ..
            } if a == actor => {
                moves.push((*at, at + duration));
                actions.push((*at, at + duration));
            }
            Event::Gesture {
                at,
                actor: a,
                duration,
                ..
            } if a == actor => actions.push((*at, at + duration)),
            Event::Pose {
                at,
                actor: a,
                value,
            } if a == actor => {
                // Validation guarantees a known pose.
                let next = BodyPose::parse(value).unwrap_or_default();
                actions.push((*at, at + next.seconds()));
                if *at <= time {
                    pose = next;
                }
            }
            _ => {}
        }
    }
    let breath = idle.breath * clear_of(&moves, time);
    let sway = if pose == BodyPose::Stand {
        idle.sway * clear_of(&actions, time)
    } else {
        0.0
    };
    motion_animation::rig_idle(time, phase(actor), breath, sway)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fades_around_actions_and_differs_per_actor() {
        let events: Vec<Event> = serde_yaml::from_str(
            "[{type: move, actor: A, at: 2, x: 10, y: 0, duration: 1},
              {type: gesture, actor: A, at: 5, value: wave, duration: 1},
              {type: pose, actor: A, at: 8, value: sit}]",
        )
        .unwrap();
        let events: Vec<&Event> = events.iter().collect();
        let idle = motion_rig::IdleDefinition::default();
        let at = |t: f64| motion(&events, "A", t, idle);
        let still = motion_animation::rig_idle(2.5, phase("A"), 0.0, 0.0);
        assert_eq!(at(2.5), still, "nothing while walking");
        // The breath goes on during a gesture; the sway waits.
        assert_eq!(
            at(5.5),
            motion_animation::rig_idle(5.5, phase("A"), 1.0, 0.0)
        );
        assert_eq!(
            at(9.5),
            motion_animation::rig_idle(9.5, phase("A"), 1.0, 0.0)
        );
        assert_eq!(
            at(1.0),
            motion_animation::rig_idle(1.0, phase("A"), 1.0, 1.0)
        );
        // Continuous through every fade.
        for i in 0..1200 {
            let (a, b) = (at(i as f64 / 100.0), at((i + 1) as f64 / 100.0));
            for (x, y) in a.iter().zip(&b) {
                assert!((x.translation.x - y.translation.x).abs() < 0.1, "{i}");
                assert!((x.translation.y - y.translation.y).abs() < 0.1, "{i}");
                assert!((x.rotation - y.rotation).abs() < 0.005, "{i}");
            }
        }
        assert_ne!(phase("A"), phase("B"));
        assert_eq!(phase("A"), phase("A"));
    }
}
