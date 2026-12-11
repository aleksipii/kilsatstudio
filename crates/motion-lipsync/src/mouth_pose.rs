//! One mouth evaluation for every puppet.
//!
//! The 13 visemes reach very different puppets: the procedural stick figure,
//! Character Builder rigs, cut-out and library rigs with drawn replacement
//! mouths, and custom rigs that map only some visemes or none. Instead of a
//! per-puppet copy of "how open is `A`", every consumer reads [`MouthPose`]:
//!
//! - the procedural stick figure draws [`MouthPose::stick_size`] directly;
//! - rigs with a drawn mouth for the viseme use that drawing;
//! - rigs whose set lacks it first borrow a drawing from the same classic chart
//!   shape ([`resolve_mapped`]), then deform their own mouth part to the pose's
//!   proportions; rigs with no mouth part get a small mouth on the head part.
//!
//! Every value here is a pure function of the viseme, so preview and export,
//! which evaluate the same viseme at the same dialogue sample, draw the same mouth.
use crate::mouth_chart::{MouthChart, ALL_VISEMES};
use crate::Viseme;

/// Rest mouth width, in the procedural stick figure's head units. The other
/// widths and heights are relative to it.
pub const REST_WIDTH: f64 = 13.0;

/// Mouth proportions for one viseme.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MouthPose {
    /// Jaw opening in `0..=1` (speech head motion); rest and closed are zero.
    pub open: f64,
    /// Mouth width as a fraction of the rest width.
    pub width: f64,
    /// Lip-to-lip height as a fraction of the rest width.
    pub height: f64,
}

/// `(open, width, height)` per viseme, with width and height in units of a
/// 13-wide rest mouth. Groups that share a classic chart shape still differ, so
/// a fully procedural mouth shows all 13 visemes:
/// closed is narrower and flatter than rest, `U` more puckered than `O`, `I`
/// wider and flatter than `E`, and the consonants each get their own size.
const fn table(viseme: Viseme) -> (f64, f64, f64) {
    match viseme {
        Viseme::Rest => (0.0, 13.0, 2.0),
        Viseme::Closed => (0.0, 12.0, 1.0),
        Viseme::TeethLip => (0.3, 12.0, 4.0),
        Viseme::TongueTeeth => (0.3, 12.0, 6.0),
        Viseme::TongueUp => (0.3, 13.0, 7.0),
        Viseme::Sibilant => (0.3, 15.0, 3.0),
        Viseme::Sh => (0.3, 10.0, 7.0),
        Viseme::R => (0.3, 9.0, 6.0),
        Viseme::A => (1.0, 14.0, 14.0),
        Viseme::E => (0.4, 18.0, 6.0),
        Viseme::I => (0.4, 20.0, 4.0),
        Viseme::O => (0.7, 8.0, 11.0),
        Viseme::U => (0.7, 6.0, 8.0),
    }
}

impl MouthPose {
    pub const fn of(viseme: Viseme) -> Self {
        let (open, width, height) = table(viseme);
        Self {
            open,
            width: width / REST_WIDTH,
            height: height / REST_WIDTH,
        }
    }

    /// `(width, height)` of the procedural stick-figure mouth, in head units.
    pub const fn stick_size(viseme: Viseme) -> (f64, f64) {
        let (_, width, height) = table(viseme);
        (width, height)
    }

    /// `(width, height)` for a mouth whose rest width is `rest_width`.
    pub fn size(self, rest_width: f64) -> (f64, f64) {
        (self.width * rest_width, self.height * rest_width)
    }
}

/// The drawn mouth to show for `viseme` when a puppet draws only some visemes:
/// the viseme itself, else another viseme of the same classic chart shape
/// (in [`ALL_VISEMES`] order, so the choice is stable). `None` means no drawing
/// fits and the caller derives the shape from [`MouthPose`].
pub fn resolve_mapped(viseme: Viseme, drawn: impl Fn(Viseme) -> bool) -> Option<Viseme> {
    if drawn(viseme) {
        return Some(viseme);
    }
    let chart = MouthChart::from_viseme(viseme);
    ALL_VISEMES
        .into_iter()
        .find(|v| *v != viseme && MouthChart::from_viseme(*v) == chart && drawn(*v))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_viseme_has_a_distinct_finite_pose() {
        for (i, a) in ALL_VISEMES.iter().enumerate() {
            let p = MouthPose::of(*a);
            assert!(p.open.is_finite() && (0.0..=1.0).contains(&p.open), "{a:?}");
            assert!(p.width > 0.0 && p.height > 0.0, "{a:?}");
            for b in &ALL_VISEMES[i + 1..] {
                assert_ne!(
                    MouthPose::stick_size(*a),
                    MouthPose::stick_size(*b),
                    "{a:?} and {b:?} draw the same procedural mouth"
                );
            }
        }
    }

    #[test]
    fn open_vowels_are_taller_than_closed_and_rest() {
        let h = |v| MouthPose::of(v).height;
        assert!(h(Viseme::A) > h(Viseme::O));
        assert!(h(Viseme::O) > h(Viseme::E));
        assert!(h(Viseme::Rest) > h(Viseme::Closed));
        assert!(MouthPose::of(Viseme::Rest).width == 1.0);
        assert_eq!(MouthPose::of(Viseme::Closed).open, 0.0);
        assert_eq!(MouthPose::of(Viseme::A).open, 1.0);
        assert_eq!(MouthPose::of(Viseme::A).size(26.0), (28.0, 28.0));
    }

    #[test]
    fn partial_sets_borrow_the_same_chart_shape_only() {
        use Viseme::*;
        let drawn = |set: &'static [Viseme]| move |v: Viseme| set.contains(&v);
        // E, Sibilant, Sh and R share chart shape C.
        assert_eq!(resolve_mapped(Sh, drawn(&[E])), Some(E));
        assert_eq!(resolve_mapped(E, drawn(&[R, Sibilant])), Some(Sibilant));
        assert_eq!(
            resolve_mapped(TongueTeeth, drawn(&[TongueUp])),
            Some(TongueUp)
        );
        assert_eq!(resolve_mapped(A, drawn(&[A, O])), Some(A));
        // No shared shape: derive instead of guessing a far shape.
        assert_eq!(resolve_mapped(U, drawn(&[O, A])), None);
        assert_eq!(resolve_mapped(Closed, drawn(&[Rest])), None);
        assert_eq!(resolve_mapped(Rest, drawn(&[])), None);
    }
}
