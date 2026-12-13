//! Reads the layer tree: assigns each shape its recognised group, resolves
//! transforms and colours, and flattens outlines to polygons.

use crate::diag::{Code, Diagnostic};
use crate::naming::{classify, describe, Role};
use crate::scan::{label, SVG_NS};
use crate::UnknownGroups;
use roxmltree::{Document, Node};
use std::collections::BTreeMap;
use std::str::FromStr;
use svgtypes::{Length, LengthUnit, Paint, PathParser, SimplePathSegment, SimplifyingPathParser};

/// Coordinates beyond this are treated as corrupt, not as drawing.
pub(crate) const MAX_COORDINATE: f64 = 1.0e6;
/// Most vertices one imported polygon may have.
pub const MAX_POINTS: usize = 400;
const CURVE_STEPS: usize = 8;
const ELLIPSE_STEPS: usize = 32;

#[derive(Debug, Clone)]
pub(crate) struct Shape {
    pub points: Vec<[f64; 2]>,
    pub color: [u8; 4],
    pub outline: Option<([u8; 4], f64)>,
}

#[derive(Debug, Clone)]
pub(crate) struct Item {
    pub role: Role,
    pub shape: Shape,
}

#[derive(Clone, Copy)]
struct Matrix([f64; 6]);
impl Matrix {
    const IDENTITY: Matrix = Matrix([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
    fn then(self, t: Matrix) -> Matrix {
        let (p, t) = (self.0, t.0);
        Matrix([
            p[0] * t[0] + p[2] * t[1],
            p[1] * t[0] + p[3] * t[1],
            p[0] * t[2] + p[2] * t[3],
            p[1] * t[2] + p[3] * t[3],
            p[0] * t[4] + p[2] * t[5] + p[4],
            p[1] * t[4] + p[3] * t[5] + p[5],
        ])
    }
    fn apply(self, x: f64, y: f64) -> [f64; 2] {
        let m = self.0;
        [m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]]
    }
    fn scale(self) -> f64 {
        (self.0[0] * self.0[3] - self.0[1] * self.0[2]).abs().sqrt()
    }
}

#[derive(Clone)]
struct Style {
    fill: String,
    fill_opacity: f64,
    stroke: String,
    stroke_opacity: f64,
    stroke_width: f64,
    opacity: f64,
}
impl Default for Style {
    fn default() -> Self {
        Style {
            fill: "black".into(),
            fill_opacity: 1.0,
            stroke: "none".into(),
            stroke_opacity: 1.0,
            stroke_width: 1.0,
            opacity: 1.0,
        }
    }
}

fn property(node: Node, name: &str) -> Option<String> {
    if let Some(style) = node.attribute("style") {
        for declaration in style.split(';') {
            if let Some((key, value)) = declaration.split_once(':') {
                if key.trim() == name {
                    return Some(value.trim().to_string());
                }
            }
        }
    }
    node.attribute(name).map(|v| v.trim().to_string())
}

fn number(text: &str) -> Option<f64> {
    f64::from_str(text.trim()).ok().filter(|v| v.is_finite())
}

fn opacity_of(node: Node, name: &str) -> Option<f64> {
    let text = property(node, name)?;
    let value = match text.strip_suffix('%') {
        Some(percent) => number(percent)? / 100.0,
        None => number(&text)?,
    };
    Some(value.clamp(0.0, 1.0))
}

fn style_of(node: Node, parent: &Style) -> Style {
    let mut style = parent.clone();
    if let Some(fill) = property(node, "fill") {
        if fill != "inherit" {
            style.fill = fill;
        }
    }
    if let Some(stroke) = property(node, "stroke") {
        if stroke != "inherit" {
            style.stroke = stroke;
        }
    }
    if let Some(v) = opacity_of(node, "fill-opacity") {
        style.fill_opacity = v;
    }
    if let Some(v) = opacity_of(node, "stroke-opacity") {
        style.stroke_opacity = v;
    }
    if let Some(v) = property(node, "stroke-width").as_deref().and_then(number) {
        style.stroke_width = v.max(0.0);
    }
    if let Some(v) = opacity_of(node, "opacity") {
        style.opacity *= v;
    }
    style
}

fn matrix_of(node: Node, out: &mut Vec<Diagnostic>) -> Matrix {
    let Some(text) = node.attribute("transform") else {
        return Matrix::IDENTITY;
    };
    match svgtypes::Transform::from_str(text) {
        Ok(t) if [t.a, t.b, t.c, t.d, t.e, t.f].iter().all(|v| v.is_finite()) => {
            Matrix([t.a, t.b, t.c, t.d, t.e, t.f])
        }
        _ => {
            out.push(Diagnostic::error(
                Code::NonFiniteGeometry,
                label(node),
                "Muunnos (transform) on virheellinen tai ei-äärellinen. Korjaa se tai poista muunnos.",
            ));
            Matrix::IDENTITY
        }
    }
}

/// Group name: Inkscape label, then `data-name` (Illustrator, Figma), then id.
fn group_name(node: Node) -> Option<String> {
    node.attributes()
        .find(|a| a.name() == "label" && a.namespace().is_some_and(|n| n.contains("inkscape")))
        .map(|a| a.value().to_string())
        .or_else(|| node.attribute("data-name").map(str::to_string))
        .or_else(|| node.attribute("id").map(str::to_string))
}

pub(crate) struct Collected {
    pub items: Vec<Item>,
    pub roles_seen: BTreeMap<Role, String>,
}

struct Walker<'a, 'i> {
    doc: &'a Document<'i>,
    unknown: UnknownGroups,
    out: &'a mut Vec<Diagnostic>,
    items: Vec<Item>,
    seen: BTreeMap<Role, String>,
}

pub(crate) fn collect(
    doc: &Document,
    unknown: UnknownGroups,
    out: &mut Vec<Diagnostic>,
) -> Collected {
    let root = doc.root_element();
    let mut origin = Matrix::IDENTITY;
    if let Some(vb) = root.attribute("viewBox") {
        let numbers: Vec<f64> = vb
            .split(|c: char| c == ',' || c.is_whitespace())
            .filter(|t| !t.is_empty())
            .filter_map(number)
            .collect();
        if numbers.len() == 4 {
            origin = Matrix([1.0, 0.0, 0.0, 1.0, -numbers[0], -numbers[1]]);
        }
    }
    let mut walker = Walker {
        doc,
        unknown,
        out,
        items: Vec::new(),
        seen: BTreeMap::new(),
    };
    walker.children(root, None, origin, &Style::default());
    Collected {
        items: walker.items,
        roles_seen: walker.seen,
    }
}

impl Walker<'_, '_> {
    fn children(&mut self, parent: Node, role: Option<&Role>, ctm: Matrix, style: &Style) {
        for node in parent.children().filter(Node::is_element) {
            if node.tag_name().namespace() != Some(SVG_NS) {
                continue;
            }
            match node.tag_name().name() {
                "g" | "a" | "switch" => self.group(node, role, ctm, style),
                "path" | "rect" | "circle" | "ellipse" | "polygon" | "polyline" | "line" => {
                    self.shape(node, role, ctm, style)
                }
                _ => {}
            }
        }
    }

    fn hidden(node: Node) -> bool {
        property(node, "display").as_deref() == Some("none")
    }

    fn group(&mut self, node: Node, role: Option<&Role>, ctm: Matrix, style: &Style) {
        let here = label(node);
        if Self::hidden(node) {
            self.out.push(Diagnostic::warning(
                Code::HiddenGroup,
                here,
                "Piilotettu ryhmä ohitetaan. Näytä ryhmä, jos sen kuuluu olla mukana.",
            ));
            return;
        }
        let ctm = ctm.then(matrix_of(node, self.out));
        let style = style_of(node, style);
        let name = group_name(node);
        let classified = match &name {
            None => Some(Role::Transparent),
            Some(n) => classify(n, role),
        };
        match classified {
            Some(Role::Transparent) => self.children(node, role, ctm, &style),
            Some(found) => {
                let shown = name.unwrap_or_default();
                if let Some(first) = self.seen.get(&found) {
                    self.out.push(Diagnostic::error(
                        Code::DuplicateGroup,
                        format!("«{shown}»"),
                        format!(
                            "Kaksi ryhmää tarkoittaa samaa osaa «{}»: «{first}» ja «{shown}». Nimeä toinen uudelleen tai yhdistä ne.",
                            describe(&found)
                        ),
                    ));
                    return;
                }
                self.seen.insert(found.clone(), shown);
                self.children(node, Some(&found), ctm, &style);
            }
            None => {
                let shown = name.unwrap_or_default();
                let message = format!(
                    "Ryhmän nimi «{shown}» ei kuulu nimeämissääntöihin{}. Nimeä ryhmä säännön mukaan (esim. head, body, arm_l, mouth/a; katso docs/svg-puppet-import.md) tai poista se.",
                    match role {
                        Some(r) => format!(" osassa «{}»", describe(r)),
                        None => String::new(),
                    }
                );
                match self.unknown {
                    UnknownGroups::Reject => self.out.push(Diagnostic::error(
                        Code::UnknownGroup,
                        format!("«{shown}»"),
                        message,
                    )),
                    UnknownGroups::SkipWithWarning => self.out.push(Diagnostic::warning(
                        Code::UnknownGroup,
                        format!("«{shown}»"),
                        format!("{message} Ryhmä ohitettiin."),
                    )),
                }
            }
        }
    }

    fn shape(&mut self, node: Node, role: Option<&Role>, ctm: Matrix, style: &Style) {
        let here = label(node);
        if Self::hidden(node) {
            self.out.push(Diagnostic::warning(
                Code::HiddenGroup,
                here,
                "Piilotettu muoto ohitetaan.",
            ));
            return;
        }
        let Some(role) = role else {
            let message = "Muoto ei kuulu mihinkään nimettyyn ryhmään. Siirrä se ryhmään, jonka nimi on esim. head, body tai arm_l.";
            let diagnostic = match self.unknown {
                UnknownGroups::Reject => Diagnostic::error(Code::UngroupedShape, here, message),
                UnknownGroups::SkipWithWarning => Diagnostic::warning(
                    Code::UngroupedShape,
                    here,
                    format!("{message} Muoto ohitettiin."),
                ),
            };
            self.out.push(diagnostic);
            return;
        };
        let ctm = ctm.then(matrix_of(node, self.out));
        let style = style_of(node, &style.clone());
        let Some(subpaths) = self.outline(node, ctm) else {
            return;
        };
        let Some(first) = subpaths.first() else {
            self.out.push(Diagnostic::error(
                Code::EmptyGroup,
                here,
                "Muodossa ei ole pisteitä. Poista tyhjä muoto.",
            ));
            return;
        };
        if subpaths.len() > 1 {
            self.out.push(Diagnostic::warning(
                Code::BadShape,
                here.clone(),
                "Polussa on useita osapolkuja tai reikiä; vain ensimmäinen käytetään. Erota osat omiksi poluikseen.",
            ));
        }
        let points = match clean_polygon(first) {
            Ok(points) => points,
            Err(message) => {
                self.out.push(Diagnostic::error(
                    if message.contains("liian monta") {
                        Code::TooManyPoints
                    } else {
                        Code::BadShape
                    },
                    here,
                    message,
                ));
                return;
            }
        };
        let fill = self.paint(node, &style.fill, style.fill_opacity * style.opacity, &here);
        let stroke = self.paint(
            node,
            &style.stroke,
            style.stroke_opacity * style.opacity,
            &here,
        );
        let width = (style.stroke_width * ctm.scale()).min(motion_rig::MAX_OUTLINE_WIDTH);
        let (color, outline) = match (fill, stroke) {
            (Some(fill), Some(stroke)) if width > 0.0 => (fill, Some((stroke, width))),
            (Some(fill), _) => (fill, None),
            (None, Some(stroke)) => {
                self.out.push(Diagnostic::warning(
                    Code::UnsupportedStyle,
                    here.clone(),
                    "Muodolla on vain viiva, ei täyttöä: viivan väriä käytetään täyttönä.",
                ));
                (stroke, None)
            }
            (None, None) => {
                self.out.push(Diagnostic::warning(
                    Code::UnsupportedStyle,
                    here.clone(),
                    "Muodolla ei ole täyttöä eikä viivaa, joten se ohitettiin.",
                ));
                return;
            }
        };
        self.items.push(Item {
            role: role.clone(),
            shape: Shape {
                points,
                color,
                outline: outline.map(|(c, w)| (c, (w * 1000.0).round() / 1000.0)),
            },
        });
    }

    fn paint(&mut self, node: Node, text: &str, opacity: f64, here: &str) -> Option<[u8; 4]> {
        let alpha = |a: u8| {
            (f64::from(a) / 255.0 * opacity * 255.0)
                .round()
                .clamp(0.0, 255.0) as u8
        };
        match Paint::from_str(text) {
            Ok(Paint::None) => None,
            Ok(Paint::Color(c)) => Some([c.red, c.green, c.blue, alpha(c.alpha)]),
            Ok(Paint::CurrentColor) => {
                self.out.push(Diagnostic::warning(
                    Code::UnsupportedStyle,
                    here,
                    "currentColor ei ole tuettu, käytetään mustaa. Aseta väri suoraan.",
                ));
                Some([0, 0, 0, alpha(255)])
            }
            Ok(Paint::FuncIRI(id, _)) => {
                let stop = self
                    .doc
                    .descendants()
                    .find(|n| n.attribute("id") == Some(id))
                    .and_then(|g| g.children().find(|c| c.has_tag_name("stop")));
                let color = stop
                    .and_then(|s| property(s, "stop-color"))
                    .and_then(|c| svgtypes::Color::from_str(&c).ok())
                    .map(|c| [c.red, c.green, c.blue, alpha(255)]);
                self.out.push(Diagnostic::warning(
                    Code::UnsupportedStyle,
                    here,
                    "Liukuväri tai kuvio ei ole tuettu; käytetään liukuvärin ensimmäistä väriä (tai harmaata). Aseta tasaväri.",
                ));
                Some(color.unwrap_or([128, 128, 128, alpha(255)]))
            }
            _ => {
                self.out.push(Diagnostic::warning(
                    Code::UnsupportedStyle,
                    here,
                    format!("Täyttöä «{text}» ei tunnistettu; käytetään harmaata."),
                ));
                let _ = node;
                Some([128, 128, 128, alpha(255)])
            }
        }
    }

    /// Flattened subpaths in document space, or `None` after reporting.
    fn outline(&mut self, node: Node, ctm: Matrix) -> Option<Vec<Vec<[f64; 2]>>> {
        let here = label(node);
        let length = |name: &str| -> Result<f64, ()> {
            let Some(text) = node.attribute(name) else {
                return Ok(0.0);
            };
            match Length::from_str(text) {
                Ok(Length {
                    number,
                    unit: LengthUnit::None | LengthUnit::Px,
                }) if number.is_finite() => Ok(number),
                _ => Err(()),
            }
        };
        let bad_unit = |out: &mut Vec<Diagnostic>| {
            out.push(Diagnostic::error(
                Code::BadShape,
                here.clone(),
                "Mitta on virheellinen tai käyttää yksikköä, jota ei tueta (vain px/yksikötön). Muunna mitat käyttäjäyksiköiksi.",
            ));
        };
        let result: Result<Vec<Vec<[f64; 2]>>, ()> = (|| match node.tag_name().name() {
            "path" => {
                let d = node.attribute("d").unwrap_or("");
                // A syntax error anywhere rejects the whole shape.
                if PathParser::from(d).any(|s| s.is_err()) {
                    return Err(());
                }
                Ok(flatten_path(d, ctm))
            }
            "rect" => {
                let (x, y, w, h) = (
                    length("x")?,
                    length("y")?,
                    length("width")?,
                    length("height")?,
                );
                Ok(vec![[(x, y), (x + w, y), (x + w, y + h), (x, y + h)]
                    .iter()
                    .map(|&(px, py)| ctm.apply(px, py))
                    .collect()])
            }
            "circle" | "ellipse" => {
                let (cx, cy) = (length("cx")?, length("cy")?);
                let (rx, ry) = if node.tag_name().name() == "circle" {
                    let r = length("r")?;
                    (r, r)
                } else {
                    (length("rx")?, length("ry")?)
                };
                Ok(vec![(0..ELLIPSE_STEPS)
                    .map(|i| {
                        let a = std::f64::consts::TAU * i as f64 / ELLIPSE_STEPS as f64;
                        ctm.apply(cx + rx * a.cos(), cy + ry * a.sin())
                    })
                    .collect()])
            }
            "polygon" | "polyline" => {
                let list = node.attribute("points").unwrap_or("");
                let mut points = Vec::new();
                for (x, y) in svgtypes::PointsParser::from(list) {
                    points.push(ctm.apply(x, y));
                }
                Ok(vec![points])
            }
            _ => Err(()),
        })();
        match result {
            Ok(paths) => Some(paths),
            Err(()) if node.tag_name().name() == "line" => {
                self.out.push(Diagnostic::warning(
                    Code::UnsupportedElement,
                    here,
                    "Viiva (<line>) ei muodosta pintaa ja ohitetaan.",
                ));
                None
            }
            Err(()) if node.tag_name().name() == "path" => {
                self.out.push(Diagnostic::error(
                    Code::BadShape,
                    here,
                    "Polun data (d) on virheellinen. Korjaa polku tai piirrä se uudelleen.",
                ));
                None
            }
            Err(()) => {
                bad_unit(self.out);
                None
            }
        }
    }
}

fn flatten_path(d: &str, ctm: Matrix) -> Vec<Vec<[f64; 2]>> {
    let mut paths: Vec<Vec<[f64; 2]>> = Vec::new();
    let mut current: Vec<[f64; 2]> = Vec::new();
    let mut last = (0.0, 0.0);
    for segment in SimplifyingPathParser::from(d).flatten() {
        match segment {
            SimplePathSegment::MoveTo { x, y } => {
                if current.len() > 1 {
                    paths.push(std::mem::take(&mut current));
                }
                current.clear();
                current.push(ctm.apply(x, y));
                last = (x, y);
            }
            SimplePathSegment::LineTo { x, y } => {
                current.push(ctm.apply(x, y));
                last = (x, y);
            }
            SimplePathSegment::Quadratic { x1, y1, x, y } => {
                for i in 1..=CURVE_STEPS {
                    let t = i as f64 / CURVE_STEPS as f64;
                    let u = 1.0 - t;
                    current.push(ctm.apply(
                        u * u * last.0 + 2.0 * u * t * x1 + t * t * x,
                        u * u * last.1 + 2.0 * u * t * y1 + t * t * y,
                    ));
                }
                last = (x, y);
            }
            SimplePathSegment::CurveTo {
                x1,
                y1,
                x2,
                y2,
                x,
                y,
            } => {
                for i in 1..=CURVE_STEPS {
                    let t = i as f64 / CURVE_STEPS as f64;
                    let u = 1.0 - t;
                    let (a, b, c, e) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
                    current.push(ctm.apply(
                        a * last.0 + b * x1 + c * x2 + e * x,
                        a * last.1 + b * y1 + c * y2 + e * y,
                    ));
                }
                last = (x, y);
            }
            SimplePathSegment::ClosePath => {}
        }
    }
    if current.len() > 1 {
        paths.push(current);
    }
    paths
}

/// Drops repeated and closing vertices and rejects unusable polygons.
fn clean_polygon(raw: &[[f64; 2]]) -> Result<Vec<[f64; 2]>, String> {
    if raw.iter().any(|p| {
        !p[0].is_finite()
            || !p[1].is_finite()
            || p[0].abs() > MAX_COORDINATE
            || p[1].abs() > MAX_COORDINATE
    }) {
        return Err("Muodon koordinaatit ovat ei-äärellisiä tai kohtuuttoman suuria. Korjaa tai poista muoto.".into());
    }
    let mut points: Vec<[f64; 2]> = Vec::with_capacity(raw.len());
    for p in raw {
        let p = [
            (p[0] * 1000.0).round() / 1000.0,
            (p[1] * 1000.0).round() / 1000.0,
        ];
        if points.last() != Some(&p) {
            points.push(p);
        }
    }
    while points.len() > 1 && points.first() == points.last() {
        points.pop();
    }
    if points.len() < 3 {
        return Err("Muodossa on alle kolme erillistä pistettä, joten siitä ei synny pintaa. Poista se tai korjaa polku.".into());
    }
    if points.len() > MAX_POINTS {
        return Err(format!(
            "Muodossa on liian monta pistettä ({}, enintään {MAX_POINTS}). Yksinkertaista polkua (Inkscape: Polku > Yksinkertaista).",
            points.len()
        ));
    }
    let area: f64 = points
        .iter()
        .zip(points.iter().cycle().skip(1))
        .map(|(a, b)| a[0] * b[1] - b[0] * a[1])
        .sum::<f64>()
        / 2.0;
    if area.abs() < 1e-6 {
        return Err("Muodon pinta-ala on nolla (pisteet ovat samalla suoralla). Poista se tai korjaa polku.".into());
    }
    Ok(points)
}
