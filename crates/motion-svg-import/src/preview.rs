//! Static rest-pose picture of a draft.

use motion_rig::RigDefinition;
use std::fmt::Write;

pub(crate) fn preview_svg(rig: &RigDefinition) -> Result<String, motion_rig::Error> {
    let parts = rig.evaluate_parts()?;
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for p in parts.iter().flat_map(|p| p.points.iter()) {
        x0 = x0.min(p.x);
        y0 = y0.min(p.y);
        x1 = x1.max(p.x);
        y1 = y1.max(p.y);
    }
    if x0 > x1 {
        (x0, y0, x1, y1) = (0.0, 0.0, 1.0, 1.0);
    }
    let pad = 10.0;
    let mut svg = String::new();
    let _ = write!(
        svg,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{:.3} {:.3} {:.3} {:.3}\">",
        x0 - pad,
        y0 - pad,
        x1 - x0 + 2.0 * pad,
        y1 - y0 + 2.0 * pad
    );
    for part in &parts {
        let points: Vec<String> = part
            .points
            .iter()
            .map(|p| format!("{:.3},{:.3}", p.x, p.y))
            .collect();
        let [r, g, b, a] = part.color;
        let _ = write!(
            svg,
            "<polygon id=\"{}\" points=\"{}\" fill=\"rgb({r},{g},{b})\" fill-opacity=\"{:.3}\"",
            part.id,
            points.join(" "),
            f64::from(a) / 255.0
        );
        if let Some(o) = part.outline {
            let [r, g, b, a] = o.color;
            let _ = write!(
                svg,
                " stroke=\"rgb({r},{g},{b})\" stroke-opacity=\"{:.3}\" stroke-width=\"{:.3}\"",
                f64::from(a) / 255.0,
                o.width
            );
        }
        svg.push_str("/>");
    }
    svg.push_str("</svg>\n");
    Ok(svg)
}
