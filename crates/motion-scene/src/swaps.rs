//! Part swaps chosen by `swap` events (see `motion_script::swaps`).
//!
//! A pure function of the sorted scene events and the time, so preview,
//! seeking and export show the same variant on every frame.
use crate::Error;
use motion_script::{Character, Event};

/// `(part, variant)` picks for `actor` at `time`, resolved against the
/// prepared rig. Empty when the character has no swap sets.
pub(crate) fn picks(
    character: Option<&Character>,
    rig: &motion_rig::PreparedRig,
    events: &[&Event],
    actor: &str,
    time: f64,
) -> Result<Vec<(usize, Option<usize>)>, Error> {
    let Some(character) = character else {
        return Ok(Vec::new());
    };
    let (Some(swaps), Some(definition)) = (&character.swaps, &character.rig) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for (set_name, variant) in
        motion_script::swaps::active_swaps(events.iter().copied(), actor, time)
    {
        // Validation guarantees the set, the variant and their parts exist.
        let invalid = || {
            Error::InvalidAnimation(format!(
                "swap {set_name} {variant} for {actor} does not match the rig"
            ))
        };
        let set = swaps.sets.get(set_name).ok_or_else(invalid)?;
        let parts =
            motion_script::swaps::variant_parts(set, variant, definition).ok_or_else(invalid)?;
        for (part, drawn) in parts {
            out.push(rig.part_variant(part, drawn).ok_or_else(invalid)?);
        }
    }
    Ok(out)
}
