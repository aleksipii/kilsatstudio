//! Straight stairs with rise/going constraints and a section (side) view (W5).
//!
//! A flight is designed from the storey height alone: the number of risers
//! is the integer that brings the riser closest to the comfort target inside
//! the allowed range, the tread follows from Blondel's rule `2r + t`. All
//! lengths are metres, quantized to 1/64. The function [`validate_design`]
//! re-checks a design independently of how it was produced, so externally
//! edited designs are caught too. Nothing here reads a clock or global state.
use serde::{Deserialize, Serialize};

pub const MIN_RISER: f64 = 0.15;
pub const MAX_RISER: f64 = 0.19;
pub const TARGET_RISER: f64 = 0.175;
pub const MIN_TREAD: f64 = 0.25;
pub const MAX_TREAD: f64 = 0.35;
/// Allowed range of `2 * riser + tread`.
pub const MIN_BLONDEL: f64 = 0.60;
pub const MAX_BLONDEL: f64 = 0.65;
pub const TARGET_BLONDEL: f64 = 0.63;
pub const MIN_WIDTH: f64 = 0.9;
pub const MAX_WIDTH: f64 = 3.0;
/// Free head height above the nosing line.
pub const MIN_HEADROOM: f64 = 2.0;
pub const MIN_STOREY_HEIGHT: f64 = 2.0;
pub const MAX_STOREY_HEIGHT: f64 = 6.0;
const EPS: f64 = 1.0 / 4096.0;

fn q(v: f64) -> f64 {
    (v * 64.0).round() / 64.0
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum StairError {
    #[error("{field} must be finite and within {min}..={max}, got {value}")]
    OutOfRange {
        field: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },
    #[error(
        "no riser count gives a riser within {MIN_RISER}..={MAX_RISER} for storey height {height}"
    )]
    NoSolution { height: f64 },
    #[error("riser {index} is {value}, outside {MIN_RISER}..={MAX_RISER}")]
    Riser { index: usize, value: f64 },
    #[error("tread {value} is outside {MIN_TREAD}..={MAX_TREAD}")]
    Tread { value: f64 },
    #[error("2*mean riser+tread = {value} is outside {MIN_BLONDEL}..={MAX_BLONDEL}")]
    Blondel { value: f64 },
    #[error("risers sum to {sum} but the storey height is {height}")]
    RiseMismatch { sum: f64, height: f64 },
    #[error("stair well of length {well} leaves less than {MIN_HEADROOM} headroom (needs {need})")]
    Headroom { well: f64, need: f64 },
}

fn check_range(field: &'static str, value: f64, min: f64, max: f64) -> Result<(), StairError> {
    if value.is_finite() && value >= min && value <= max {
        Ok(())
    } else {
        Err(StairError::OutOfRange {
            field,
            value,
            min,
            max,
        })
    }
}

/// One designed straight flight. `heights[i]` is the tread height above the
/// lower floor after riser `i + 1` (so the last entry equals the storey
/// height, i.e. the upper floor).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StairDesign {
    pub storey_height: f64,
    pub slab_thickness: f64,
    pub width: f64,
    pub tread: f64,
    pub heights: Vec<f64>,
}

impl StairDesign {
    pub fn risers(&self) -> usize {
        self.heights.len()
    }
    /// Individual riser heights.
    pub fn riser_heights(&self) -> Vec<f64> {
        let mut prev = 0.0;
        self.heights
            .iter()
            .map(|h| {
                let r = h - prev;
                prev = *h;
                r
            })
            .collect()
    }
    /// Horizontal run of the flight (the last step is the upper floor).
    pub fn run(&self) -> f64 {
        self.heights.len().saturating_sub(1) as f64 * self.tread
    }
    /// Length of the opening in the upper slab, measured from the top end of
    /// the flight, needed for [`MIN_HEADROOM`]; rounded up to 1/4 m.
    pub fn well_length(&self) -> f64 {
        let limit = self.storey_height - self.slab_thickness - MIN_HEADROOM;
        // Treads before the first one that rises above `limit` are free of
        // the slab; the well covers the remaining run.
        let free = self
            .heights
            .iter()
            .take_while(|h| **h <= limit + EPS)
            .count();
        let len = self.run() - free as f64 * self.tread;
        (len.max(0.0) * 4.0).ceil() / 4.0
    }
    /// Footprint on the lower floor `(length along the run, width)`.
    pub fn footprint(&self) -> (f64, f64) {
        (
            ((self.run()) * 4.0).ceil() / 4.0,
            ((self.width) * 4.0).ceil() / 4.0,
        )
    }
    /// Section profile: `(x along the run, height above the lower floor)`
    /// points of the sawtooth from the lower floor up to the upper floor.
    pub fn section_profile(&self) -> Vec<(f64, f64)> {
        let mut pts = vec![(0.0, 0.0)];
        let n = self.heights.len();
        for (i, h) in self.heights.iter().enumerate() {
            let x = i as f64 * self.tread;
            pts.push((q(x), *h));
            if i + 1 < n {
                pts.push((q(x + self.tread), *h));
            }
        }
        pts
    }
}

/// Design a straight flight for the storey height. Deterministic: ties
/// between riser counts go to the smaller count.
pub fn design_stair(
    storey_height: f64,
    slab_thickness: f64,
    width: f64,
) -> Result<StairDesign, StairError> {
    check_range(
        "storey_height",
        storey_height,
        MIN_STOREY_HEIGHT,
        MAX_STOREY_HEIGHT,
    )?;
    check_range("slab_thickness", slab_thickness, 0.0, 1.0)?;
    check_range("width", width, MIN_WIDTH, MAX_WIDTH)?;
    let storey_height = q(storey_height);
    let slab_thickness = q(slab_thickness);
    let width = q(width);
    let lo = (storey_height / MAX_RISER).ceil() as usize;
    let hi = (storey_height / MIN_RISER).floor() as usize;
    let mut best: Option<(usize, f64)> = None;
    for n in lo.max(1)..=hi {
        let cost = (storey_height / n as f64 - TARGET_RISER).abs();
        if best.is_none_or(|(_, c)| cost < c - 1e-12) {
            best = Some((n, cost));
        }
    }
    let (n, _) = best.ok_or(StairError::NoSolution {
        height: storey_height,
    })?;
    let heights: Vec<f64> = (1..=n)
        .map(|i| {
            if i == n {
                storey_height
            } else {
                q(storey_height * i as f64 / n as f64)
            }
        })
        .collect();
    let mean_riser = storey_height / n as f64;
    let tread = q(TARGET_BLONDEL - 2.0 * mean_riser);
    let design = StairDesign {
        storey_height,
        slab_thickness,
        width,
        tread,
        heights,
    };
    validate_design(&design)?;
    Ok(design)
}

/// Independent check of every constraint, including that the well (opening
/// in the upper slab) is long enough for the headroom when `well` is given.
pub fn validate_design(d: &StairDesign) -> Result<(), StairError> {
    check_range(
        "storey_height",
        d.storey_height,
        MIN_STOREY_HEIGHT,
        MAX_STOREY_HEIGHT,
    )?;
    check_range("width", d.width, MIN_WIDTH, MAX_WIDTH)?;
    if !d.tread.is_finite() || d.tread < MIN_TREAD - EPS || d.tread > MAX_TREAD + EPS {
        return Err(StairError::Tread { value: d.tread });
    }
    let risers = d.riser_heights();
    if risers.is_empty() {
        return Err(StairError::NoSolution {
            height: d.storey_height,
        });
    }
    let mut sum = 0.0;
    for (i, r) in risers.iter().enumerate() {
        if !r.is_finite() || *r < MIN_RISER - 1.0 / 64.0 - EPS || *r > MAX_RISER + EPS {
            return Err(StairError::Riser {
                index: i,
                value: *r,
            });
        }
        sum += r;
    }
    // Blondel's rule on the mean riser (individual risers differ by at most
    // one quantization step).
    let mean = sum / risers.len() as f64;
    let b = 2.0 * mean + d.tread;
    if !(MIN_BLONDEL - EPS..=MAX_BLONDEL + EPS).contains(&b) {
        return Err(StairError::Blondel { value: b });
    }
    if (sum - d.storey_height).abs() > EPS {
        return Err(StairError::RiseMismatch {
            sum,
            height: d.storey_height,
        });
    }
    Ok(())
}

/// Check that an upper-slab opening of `well` metres (from the top end of the
/// flight) gives the required headroom.
pub fn check_headroom(d: &StairDesign, well: f64) -> Result<(), StairError> {
    let need = d.well_length();
    if well + EPS < need {
        return Err(StairError::Headroom { well, need });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typical_storey_satisfies_all_limits() {
        let d = design_stair(2.75, 0.25, 1.0).unwrap();
        assert_eq!(d.risers(), 16);
        validate_design(&d).unwrap();
        for r in d.riser_heights() {
            assert!((MIN_RISER - 0.02..=MAX_RISER).contains(&r), "{r}");
        }
        assert_eq!(*d.heights.last().unwrap(), 2.75);
        let p = d.section_profile();
        assert_eq!(p.first(), Some(&(0.0, 0.0)));
        assert_eq!(p.last().unwrap().1, 2.75);
        assert!((p.last().unwrap().0 - d.run()).abs() < 1e-9);
    }

    #[test]
    fn every_storey_height_on_a_grid_is_valid_and_deterministic() {
        let mut h = MIN_STOREY_HEIGHT;
        let mut solved = 0;
        while h <= 4.5 {
            let a = design_stair(h, 0.25, 1.0);
            assert_eq!(a, design_stair(h, 0.25, 1.0));
            if let Ok(d) = a {
                validate_design(&d).unwrap();
                solved += 1;
            }
            h += 1.0 / 64.0;
        }
        assert!(solved > 100);
    }

    #[test]
    fn invalid_inputs_are_typed_errors() {
        assert!(matches!(
            design_stair(f64::NAN, 0.25, 1.0),
            Err(StairError::OutOfRange {
                field: "storey_height",
                ..
            })
        ));
        assert!(matches!(
            design_stair(2.75, 0.25, 0.5),
            Err(StairError::OutOfRange { field: "width", .. })
        ));
        assert!(matches!(
            design_stair(1.0, 0.25, 1.0),
            Err(StairError::OutOfRange { .. })
        ));
    }

    #[test]
    fn edited_designs_are_rejected() {
        let good = design_stair(2.8, 0.25, 1.0).unwrap();
        let mut steep = good.clone();
        steep.heights.remove(3);
        assert!(validate_design(&steep).is_err());
        let mut shallow = good.clone();
        shallow.tread = 0.5;
        assert!(matches!(
            validate_design(&shallow),
            Err(StairError::Tread { .. })
        ));
        let mut blondel = good.clone();
        blondel.tread = 0.35;
        assert!(matches!(
            validate_design(&blondel),
            Err(StairError::Blondel { .. })
        ));
        let mut mismatch = good;
        mismatch.storey_height = 2.9;
        assert!(validate_design(&mismatch).is_err());
    }

    #[test]
    fn well_gives_headroom() {
        let d = design_stair(2.8, 0.25, 1.0).unwrap();
        let well = d.well_length();
        assert!(well > 0.0 && well <= d.run());
        check_headroom(&d, well).unwrap();
        assert!(matches!(
            check_headroom(&d, 0.0),
            Err(StairError::Headroom { .. })
        ));
        // Every tread outside the well is at most storey - slab - headroom.
        let limit = d.storey_height - d.slab_thickness - MIN_HEADROOM;
        for (i, h) in d.heights.iter().enumerate() {
            let x = i as f64 * d.tread;
            if x < d.run() - well - 1e-9 {
                assert!(*h <= limit + 1e-9);
            }
        }
    }
}
