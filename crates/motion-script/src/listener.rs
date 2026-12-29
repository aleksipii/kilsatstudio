//! Listener acting (K15): small head movements while someone else speaks and
//! during pauses. The compilers write them into the screenplay as ordinary,
//! editable head keys, so preview and export read the same data and a saved
//! project never changes on its own.
//!
//! There is no randomness: every choice is a hash of names and turn counts, and
//! a listener never gets one of the movements it made on its last two turns.

use crate::{ActorEasing, ActorKey};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Move {
    /// Only the eyes follow; not every turn needs a movement.
    Still,
    TiltToward,
    TiltAway,
    Lean,
    ChinUp,
    /// A single small nod, kept rare.
    Dip,
}

const MOVES: [Move; 6] = [
    Move::Still,
    Move::TiltToward,
    Move::TiltAway,
    Move::Lean,
    Move::ChinUp,
    Move::Dip,
];
/// Turns that must pass before a movement, or a nod, may come back.
const RECENT: usize = 2;
const RECENT_DIP: usize = 4;

/// Stable 64-bit FNV-1a of a name and a count, with the bits mixed.
pub(crate) fn seed(name: &str, count: usize) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for byte in name.bytes().chain((count as u64).to_le_bytes()) {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
    }
    hash ^ (hash >> 32)
}

/// A value in `0..1` from the given byte of `seed`.
pub(crate) fn unit(seed: u64, byte: u32) -> f64 {
    f64::from((seed >> (8 * byte)) as u8) / 256.0
}

/// The movement for this turn, added to `history`. `visible` excludes
/// [`Move::Still`] where a reaction was asked for (pauses, reaction cuts).
pub(crate) fn pick(history: &mut Vec<Move>, seed: u64, visible: bool) -> Move {
    let back = |count: usize| &history[history.len().saturating_sub(count)..];
    let open: Vec<Move> = MOVES
        .into_iter()
        .filter(|m| !(visible && *m == Move::Still))
        .filter(|m| !back(RECENT).contains(m))
        .filter(|m| *m != Move::Dip || !back(RECENT_DIP).contains(m))
        .collect();
    // At most four moves are excluded, so `open` is never empty.
    let chosen = open[(seed % open.len() as u64) as usize];
    history.push(chosen);
    chosen
}

/// Head keys from rest to `movement` and back within `start..start + length`.
/// `toward` is 1 when the speaker is to the right, -1 to the left. Empty for
/// [`Move::Still`].
pub(crate) fn keys(
    movement: Move,
    seed: u64,
    toward: f64,
    start: f64,
    length: f64,
) -> Vec<ActorKey> {
    let size = 0.8 + 0.4 * unit(seed, 3);
    let (x, y, rotation) = match movement {
        Move::Still => return Vec::new(),
        Move::TiltToward => (0.0, 0.0, 0.065 * toward),
        Move::TiltAway => (0.0, 0.0, -0.05 * toward),
        Move::Lean => (3.5 * toward, 0.5, 0.02 * toward),
        Move::ChinUp => (0.0, -3.0, -0.025 * toward),
        Move::Dip => (0.0, 3.0, 0.0),
    };
    let key = |at: f64, amount: f64| ActorKey {
        at,
        x: x * amount,
        y: y * amount,
        rotation: rotation * amount,
        easing: ActorEasing::Smoothstep,
        ..ActorKey::default()
    };
    let rise = length * (0.25 + 0.15 * unit(seed, 4));
    let fall = length * (0.3 + 0.15 * unit(seed, 5));
    let mut keys = vec![key(start, 0.0), key(start + rise, size)];
    // A nod comes straight back up; the other movements are held for a moment.
    if movement != Move::Dip {
        keys.push(key(start + length - fall, size * 0.8));
    }
    keys.push(key(start + length, 0.0));
    keys
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_runs_never_repeat_recent_moves_and_keep_nods_rare() {
        for name in ["A", "VEIKKO", "SISU", "PASMA"] {
            let mut history = Vec::new();
            for turn in 0..400 {
                pick(&mut history, seed(name, turn), turn % 3 == 0);
            }
            assert!(history
                .windows(3)
                .all(|w| w[0] != w[1] && w[0] != w[2] && w[1] != w[2]));
            assert!(history
                .windows(5)
                .all(|w| !w[..4].contains(&w[4]) || w[4] != Move::Dip));
            for movement in MOVES {
                assert!(history.contains(&movement), "{name} never {movement:?}");
            }
            let dips = history.iter().filter(|m| **m == Move::Dip).count();
            assert!(dips <= 400 / 5 + 1, "{name}: {dips} nods");
        }
    }

    #[test]
    fn keys_start_and_end_at_rest_in_order() {
        for movement in MOVES {
            let keys = keys(movement, seed("A", 7), -1.0, 2.0, 0.6);
            if movement == Move::Still {
                assert!(keys.is_empty());
                continue;
            }
            assert!(keys.windows(2).all(|w| w[1].at > w[0].at));
            for end in [keys.first().unwrap(), keys.last().unwrap()] {
                assert_eq!((end.x, end.y, end.rotation), (0.0, 0.0, 0.0));
            }
            assert!(keys
                .iter()
                .any(|k| k.x != 0.0 || k.y != 0.0 || k.rotation != 0.0));
        }
    }
}
