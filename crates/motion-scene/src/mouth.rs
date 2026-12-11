//! Derived mouths for rigs whose drawn mouth set lacks a viseme, or that have no
//! mouth part at all. Both follow `motion_lipsync::MouthPose`, the proportions
//! the procedural stick figure draws, and work in the joint frame of the part,
//! so a turned or tilted head keeps its mouth on the face.
use motion_lipsync::{MouthPose, Viseme};
use motion_rig::{Affine2, EvaluatedPart, FaceView, Vec2};

/// Id of the mouth drawn on a head part for rigs without a mouth part.
pub const SPEECH_MOUTH_ID: &str = "speech_mouth";
/// Fill of a derived head mouth (the stick figure's mouth colour).
const MOUTH_INK: [u8; 4] = [125, 45, 57, 255];
/// Rest mouth width as a fraction of the head part's width.
const HEAD_MOUTH_WIDTH: f64 = 0.3;
/// Mouth height on the head part, from its top (0) to its bottom (1).
const HEAD_MOUTH_HEIGHT: f64 = 0.72;
/// Flatter mouths than this (height over width) are lines; a scale cannot
/// open them, so the derived shape is an ellipse instead.
const FLAT: f64 = 0.02;
const SEGMENTS: usize = motion_rig::ELLIPSE_SEGMENTS;

/// Bounds `[x0, y0, x1, y1]` of `points` in the frame, or `None` when empty,
/// non-finite or without width.
fn local_bounds(points: &[Vec2], inverse: Affine2) -> Option<[f64; 4]> {
    let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for p in points {
        let q = inverse.point(*p);
        b = [b[0].min(q.x), b[1].min(q.y), b[2].max(q.x), b[3].max(q.y)];
    }
    (b.iter().all(|v| v.is_finite()) && b[2] - b[0] > 1e-9).then_some(b)
}

fn invertible(frame: Affine2) -> Option<Affine2> {
    let det = frame.a * frame.d - frame.b * frame.c;
    (det.is_finite() && det.abs() > 1e-12).then(|| frame.inverse())
}

fn ellipse(frame: Affine2, center: Vec2, rx: f64, ry: f64) -> Vec<Vec2> {
    (0..SEGMENTS)
        .map(|i| {
            let t = std::f64::consts::TAU * i as f64 / SEGMENTS as f64;
            frame.point(Vec2::new(center.x + rx * t.cos(), center.y + ry * t.sin()))
        })
        .collect()
}

/// `base` reshaped to `viseme`'s proportions, keeping its centre, colour,
/// outline and (moved with it) texture. A line-thin base becomes an ellipse.
/// Returns the base unchanged when the frame or the shape is degenerate.
pub(crate) fn deform(base: &EvaluatedPart, frame: Affine2, viseme: Viseme) -> EvaluatedPart {
    let Some(inverse) = invertible(frame) else {
        return base.clone();
    };
    let Some([x0, y0, x1, y1]) = local_bounds(&base.points, inverse) else {
        return base.clone();
    };
    let (w, h) = (x1 - x0, y1 - y0);
    let (target_w, target_h) = MouthPose::of(viseme).size(w);
    let center = Vec2::new((x0 + x1) * 0.5, (y0 + y1) * 0.5);
    let mut part = base.clone();
    if h < FLAT * w {
        part.points = ellipse(frame, center, target_w * 0.5, target_h * 0.5);
        part.texture = None;
        part.skinned = false;
        return part;
    }
    let (sx, sy) = (target_w / w, target_h / h);
    // frame · (scale about the centre) · frame⁻¹, all in actor space.
    let local = Affine2 {
        a: sx,
        b: 0.0,
        c: 0.0,
        d: sy,
        tx: center.x * (1.0 - sx),
        ty: center.y * (1.0 - sy),
    };
    let deform = frame.compose(local).compose(inverse);
    for p in &mut part.points {
        *p = deform.point(*p);
    }
    if let Some(texture) = &mut part.texture {
        texture.transform = deform.compose(texture.transform);
    }
    part
}

/// A mouth for `viseme` on the lower face of `head`, or `None` from behind or
/// for a degenerate head. Turned views squash it and shift it toward +x like
/// rig facial features.
pub(crate) fn on_head(
    head: &EvaluatedPart,
    frame: Affine2,
    viseme: Viseme,
    view: FaceView,
) -> Option<EvaluatedPart> {
    let squash = view.feature_squash()?;
    let inverse = invertible(frame)?;
    let [x0, y0, x1, y1] = local_bounds(&head.points, inverse)?;
    let w = x1 - x0;
    let (mouth_w, mouth_h) = MouthPose::of(viseme).size(w * HEAD_MOUTH_WIDTH);
    let shift = (1.0 - squash) * w * 0.5;
    let center = Vec2::new((x0 + x1) * 0.5 + shift, y0 + (y1 - y0) * HEAD_MOUTH_HEIGHT);
    Some(EvaluatedPart {
        id: SPEECH_MOUTH_ID.into(),
        points: ellipse(frame, center, mouth_w * squash * 0.5, mouth_h * 0.5),
        color: MOUTH_INK,
        texture: None,
        skinned: false,
        outline: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(points: &[[f64; 2]]) -> EvaluatedPart {
        EvaluatedPart {
            id: "mouth".into(),
            points: points.iter().map(|p| Vec2::new(p[0], p[1])).collect(),
            color: [1, 2, 3, 255],
            texture: None,
            skinned: false,
            outline: None,
        }
    }
    fn identity() -> Affine2 {
        Affine2 {
            a: 1.0,
            b: 0.0,
            c: 0.0,
            d: 1.0,
            tx: 0.0,
            ty: 0.0,
        }
    }
    fn size(part: &EvaluatedPart) -> (f64, f64) {
        let b = local_bounds(&part.points, identity()).unwrap();
        (b[2] - b[0], b[3] - b[1])
    }

    #[test]
    fn deform_follows_the_shared_pose_and_keeps_the_centre() {
        let base = part(&[[-10.0, -2.0], [10.0, -2.0], [10.0, 2.0], [-10.0, 2.0]]);
        let open = deform(&base, identity(), Viseme::A);
        let (w, h) = size(&open);
        let (ew, eh) = MouthPose::of(Viseme::A).size(20.0);
        assert!((w - ew).abs() < 1e-9 && (h - eh).abs() < 1e-9, "{w} {h}");
        let b = local_bounds(&open.points, identity()).unwrap();
        assert!((b[0] + b[2]).abs() < 1e-9 && (b[1] + b[3]).abs() < 1e-9);
        assert_eq!(open.color, base.color);
        assert_eq!(deform(&base, identity(), Viseme::A), open, "pure");
    }

    #[test]
    fn a_line_mouth_opens_as_an_ellipse_and_rotated_frames_stay_local() {
        let line = part(&[[-10.0, 0.0], [10.0, 0.0], [0.0, 0.0]]);
        let o = deform(&line, identity(), Viseme::O);
        assert_eq!(o.points.len(), SEGMENTS);
        let (w, h) = size(&o);
        assert!(h > 0.5 * w, "{w} {h}");
        // A head turned a quarter: the derived mouth turns with it.
        let quarter = Affine2 {
            a: 0.0,
            b: 1.0,
            c: -1.0,
            d: 0.0,
            tx: 5.0,
            ty: 7.0,
        };
        let turned = part(
            &line
                .points
                .iter()
                .map(|p| {
                    let q = quarter.point(*p);
                    [q.x, q.y]
                })
                .collect::<Vec<_>>(),
        );
        let e = deform(&turned, quarter, Viseme::E);
        let (w, h) = size(&e);
        assert!(h > w, "turned mouth is tall in actor space: {w} {h}");
    }

    #[test]
    fn head_mouth_sits_low_on_the_face_and_hides_from_behind() {
        let head = part(&[[-20.0, -50.0], [20.0, -50.0], [20.0, 0.0], [-20.0, 0.0]]);
        let m = on_head(&head, identity(), Viseme::A, FaceView::Front).unwrap();
        let b = local_bounds(&m.points, identity()).unwrap();
        assert!(((b[1] + b[3]) * 0.5 + 14.0).abs() < 1e-9);
        assert!(((b[0] + b[2]) * 0.5).abs() < 1e-9);
        let side = on_head(&head, identity(), Viseme::A, FaceView::Side).unwrap();
        assert!(size(&side).0 < size(&m).0);
        assert!(local_bounds(&side.points, identity()).unwrap()[0] > b[0]);
        assert!(on_head(&head, identity(), Viseme::A, FaceView::Back).is_none());
    }
}
