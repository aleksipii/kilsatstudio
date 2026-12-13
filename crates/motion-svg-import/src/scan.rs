//! Whole-document checks that run before any geometry is read: external
//! references, non-finite numbers and content the importer does not support.

use crate::diag::{Code, Diagnostic};
use roxmltree::{Document, Node};

pub(crate) const SVG_NS: &str = "http://www.w3.org/2000/svg";

/// Attributes whose numbers become geometry.
const GEOMETRY_ATTRIBUTES: [&str; 17] = [
    "d",
    "points",
    "transform",
    "x",
    "y",
    "cx",
    "cy",
    "r",
    "rx",
    "ry",
    "x1",
    "y1",
    "x2",
    "y2",
    "width",
    "height",
    "viewBox",
];

pub(crate) fn label(node: Node) -> String {
    match node.attribute("id") {
        Some(id) => format!("#{id}"),
        None => format!("<{}>", node.tag_name().name()),
    }
}

fn has_non_finite_token(value: &str) -> bool {
    value.split(|c: char| !c.is_ascii_alphanumeric()).any(|t| {
        let t = t.to_ascii_lowercase();
        t == "nan" || t == "inf" || t == "infinity"
    })
}

fn external_url(value: &str) -> bool {
    let mut rest = value;
    while let Some(at) = rest.find("url(") {
        let after = rest[at + 4..].trim_start_matches([' ', '\'', '"']);
        if !after.starts_with('#') {
            return true;
        }
        rest = &rest[at + 4..];
    }
    false
}

pub(crate) fn scan(doc: &Document, out: &mut Vec<Diagnostic>) {
    for node in doc.descendants().filter(Node::is_element) {
        let tag = node.tag_name();
        let here = label(node);
        let in_svg = tag.namespace() == Some(SVG_NS);
        for attribute in node.attributes() {
            let name = attribute.name();
            let value = attribute.value();
            if name == "href" {
                let embedded_image = in_svg && tag.name() == "image" && value.starts_with("data:");
                if !value.starts_with('#') && !embedded_image {
                    out.push(Diagnostic::error(
                        Code::ExternalReference,
                        here.clone(),
                        format!(
                            "Elementti viittaa ulkoiseen resurssiin («{}»). Tuonti ei lataa tiedostoja eikä käytä verkkoa: upota kuva tai muuta se vektoriksi.",
                            shorten(value)
                        ),
                    ));
                }
            } else if external_url(value) {
                out.push(Diagnostic::error(
                    Code::ExternalReference,
                    here.clone(),
                    format!(
                        "Attribuutti «{name}» viittaa ulkoiseen resurssiin. Käytä vain saman tiedoston sisäisiä viittauksia (url(#tunnus))."
                    ),
                ));
            }
            if GEOMETRY_ATTRIBUTES.contains(&name) && has_non_finite_token(value) {
                out.push(Diagnostic::error(
                    Code::NonFiniteGeometry,
                    here.clone(),
                    format!(
                        "Attribuutti «{name}» sisältää ei-äärellisen luvun (NaN tai inf). Korjaa tai poista muoto."
                    ),
                ));
            }
        }
        if !in_svg {
            continue;
        }
        match tag.name() {
            "script" | "foreignObject" => out.push(Diagnostic::error(
                Code::UnsupportedElement,
                here,
                format!(
                    "Elementti <{}> ei ole sallittu: tuonti ei suorita skriptejä eikä upotettua sisältöä. Poista se.",
                    tag.name()
                ),
            )),
            "image" => out.push(Diagnostic::warning(
                Code::UnsupportedElement,
                here,
                "Upotettu rasterikuva ohitetaan: tuonti käsittelee vain vektorimuotoja. Muuta kuva vektoriksi tai lisää se hahmoon myöhemmin tekstuurina.",
            )),
            "text" => out.push(Diagnostic::warning(
                Code::UnsupportedElement,
                here,
                "Teksti ohitetaan. Muuta teksti poluiksi (Inkscape: Polku > Objekti poluksi).",
            )),
            "use" => out.push(Diagnostic::warning(
                Code::UnsupportedElement,
                here,
                "<use>-kloonia ei laajenneta ja se ohitetaan. Pura klooni (Inkscape: Muokkaa > Klooni > Pura klooni).",
            )),
            "filter" | "mask" | "clipPath" | "pattern" => out.push(Diagnostic::warning(
                Code::UnsupportedStyle,
                here,
                format!(
                    "<{}> ei ole tuettu ja sen vaikutus jää pois. Leivo vaikutus poluiksi ennen tuontia.",
                    tag.name()
                ),
            )),
            "style" => out.push(Diagnostic::warning(
                Code::UnsupportedStyle,
                here,
                "CSS-tyylilohkoa ei tulkita. Käytä väreille suoria fill-attribuutteja tai style-attribuuttia.",
            )),
            "animate" | "animateTransform" | "animateMotion" | "set" => {
                out.push(Diagnostic::warning(
                    Code::UnsupportedElement,
                    here,
                    "SVG-animaatio ohitetaan. Animointi tehdään Koetassa.",
                ))
            }
            _ => {}
        }
    }
}

fn shorten(value: &str) -> String {
    let mut text: String = value.chars().take(60).collect();
    if value.chars().count() > 60 {
        text.push('…');
    }
    text
}
