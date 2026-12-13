//! Documented Finnish and English group naming rules (see
//! `docs/svg-puppet-import.md`). Names are lower-cased, `ä`/`ö`/`å` are folded to
//! `a`/`o`/`a`, and spaces, `-` and `.` become `_`.

use motion_rig::VISEME_NAMES;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Side {
    Left,
    Right,
}
impl Side {
    pub fn letter(self) -> char {
        match self {
            Side::Left => 'l',
            Side::Right => 'r',
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Simple {
    Head,
    Body,
    Hair,
    Neck,
    Nose,
    Hat,
    Glasses,
}
impl Simple {
    pub fn id(self) -> &'static str {
        match self {
            Simple::Head => "head",
            Simple::Body => "body",
            Simple::Hair => "hair",
            Simple::Neck => "neck",
            Simple::Nose => "nose",
            Simple::Hat => "hat",
            Simple::Glasses => "glasses",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LimbKind {
    Arm,
    Leg,
}

/// Segment of a limb chain: upper, lower, end (hand or foot).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Segment {
    Upper,
    Lower,
    End,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Role {
    Simple(Simple),
    Brow(Side),
    Eye(Side),
    Pupil(Side),
    Limb(LimbKind, Side),
    LimbSegment(LimbKind, Side, Segment),
    Mouth,
    MouthShape(&'static str),
    EyeClosed(Side),
    /// A wrapper with an editor-generated name (`g123`, `Layer 1`, `nukke`).
    Transparent,
}

pub fn normalize(name: &str) -> String {
    let mut out = String::new();
    for c in name.trim().chars().flat_map(char::to_lowercase) {
        out.push(match c {
            'ä' | 'å' => 'a',
            'ö' => 'o',
            ' ' | '-' | '.' => '_',
            c => c,
        });
    }
    out
}

/// Splits a trailing or leading side token (`_l`, `_vasen`, `left_`).
fn split_side(name: &str) -> (String, Option<Side>) {
    const LEFT: [&str; 4] = ["l", "left", "vasen", "v"];
    const RIGHT: [&str; 4] = ["r", "right", "oikea", "o"];
    let tokens: Vec<&str> = name.split('_').filter(|t| !t.is_empty()).collect();
    let side_of = |t: &str| {
        if LEFT.contains(&t) {
            Some(Side::Left)
        } else if RIGHT.contains(&t) {
            Some(Side::Right)
        } else {
            None
        }
    };
    if tokens.len() >= 2 {
        if let Some(side) = side_of(tokens[tokens.len() - 1]) {
            return (tokens[..tokens.len() - 1].join("_"), Some(side));
        }
        if let Some(side) = side_of(tokens[0]) {
            return (tokens[1..].join("_"), Some(side));
        }
    }
    (tokens.join("_"), None)
}

fn is_generated(name: &str) -> bool {
    let digits = name.trim_start_matches(|c: char| c.is_ascii_alphabetic() || c == '_');
    let stem = &name[..name.len() - digits.len()];
    let stem = stem.trim_end_matches('_');
    matches!(
        stem,
        "g" | "layer"
            | "svg"
            | "taso"
            | "kerros"
            | "group"
            | "ryhma"
            | "path"
            | "rect"
            | "circle"
            | "ellipse"
            | "polygon"
            | "polyline"
            | "line"
            | "shape"
            | "muoto"
    ) && digits.bytes().all(|b| b.is_ascii_digit() || b == b'_')
        || matches!(
            name,
            "puppet" | "character" | "nukke" | "hahmo" | "root" | "juuri"
        )
}

/// Viseme name for a mouth shape alias, or `None`.
pub fn viseme_alias(name: &str) -> Option<&'static str> {
    let direct = VISEME_NAMES.iter().find(|v| **v == name).copied();
    if direct.is_some() {
        return direct;
    }
    Some(match name {
        "lepo" | "neutral" | "neutraali" | "default" | "oletus" => "rest",
        "kiinni" | "closed" | "close" | "mbp" | "m" | "b" | "p" => "closed",
        "fv" | "f" | "v" | "hammas_huuli" | "hammashuuli" => "teeth_lip",
        "th" | "kieli_hampaat" | "kielihampaat" => "tongue_teeth",
        "l" | "kieli" | "kieli_ylos" => "tongue_up",
        "s" | "z" | "ss" => "sibilant",
        "ch" | "j" | "sj" => "sh",
        _ => return None,
    })
}

fn simple_alias(name: &str) -> Option<Simple> {
    Some(match name {
        "head" | "paa" => Simple::Head,
        "body" | "torso" | "vartalo" | "keho" | "runko" => Simple::Body,
        "hair" | "hiukset" | "tukka" => Simple::Hair,
        "neck" | "kaula" => Simple::Neck,
        "nose" | "nena" => Simple::Nose,
        "hat" | "hattu" | "lakki" => Simple::Hat,
        "glasses" | "silmalasit" | "lasit" => Simple::Glasses,
        _ => return None,
    })
}

fn limb_alias(name: &str) -> Option<LimbKind> {
    match name {
        "arm" | "kasi" | "kasivarsi" => Some(LimbKind::Arm),
        "leg" | "jalka" => Some(LimbKind::Leg),
        _ => None,
    }
}

fn segment_alias(kind: LimbKind, name: &str) -> Option<Segment> {
    Some(match (kind, name) {
        (_, "upper" | "yla" | "ylaosa") | (LimbKind::Arm, "upper_arm" | "olkavarsi" | "olka") => {
            Segment::Upper
        }
        (LimbKind::Leg, "thigh" | "reisi") => Segment::Upper,
        (_, "lower" | "ala" | "alaosa") | (LimbKind::Arm, "forearm" | "kyynarvarsi") => {
            Segment::Lower
        }
        (LimbKind::Leg, "shin" | "saari") => Segment::Lower,
        (LimbKind::Arm, "hand" | "kammen") | (LimbKind::Leg, "foot" | "jalkatera") => Segment::End,
        _ => return None,
    })
}

/// Classifies one group name. `parent` is the role of the nearest recognised
/// ancestor, which scopes the sub-names (`closed`, `a`, `upper`). A name with a
/// `/` (`mouth/a`) is read as the parent role followed by the sub-name.
/// `None` means the name is not part of the rules.
pub fn classify(raw: &str, parent: Option<&Role>) -> Option<Role> {
    let name = normalize(raw);
    if name.is_empty() {
        return Some(Role::Transparent);
    }
    if let Some((head, tail)) = name.split_once('/') {
        let outer = classify(head, parent)?;
        return classify(tail, Some(&outer));
    }
    // Scoped sub-names first.
    match parent {
        Some(Role::Mouth) => {
            if let Some(v) = viseme_alias(&name) {
                return Some(Role::MouthShape(v));
            }
        }
        Some(Role::Eye(side)) => {
            if matches!(
                name.as_str(),
                "closed" | "kiinni" | "blink" | "sulje" | "suljettu"
            ) {
                return Some(Role::EyeClosed(*side));
            }
        }
        Some(Role::Limb(kind, side)) => {
            if let Some(seg) = segment_alias(*kind, &name) {
                return Some(Role::LimbSegment(*kind, *side, seg));
            }
        }
        _ => {}
    }
    if is_generated(&name) {
        return Some(Role::Transparent);
    }
    // `mouth_a`, `suu_kiinni`: prefix form of the nested mouth shapes.
    for prefix in ["mouth_", "suu_"] {
        if let Some(rest) = name.strip_prefix(prefix) {
            if let Some(v) = viseme_alias(rest) {
                return Some(Role::MouthShape(v));
            }
        }
    }
    if matches!(name.as_str(), "mouth" | "suu") {
        return Some(Role::Mouth);
    }
    if let Some(simple) = simple_alias(&name) {
        return Some(Role::Simple(simple));
    }
    let (base, side) = split_side(&name);
    let side = side?;
    Some(match base.as_str() {
        "eye" | "silma" => Role::Eye(side),
        "pupil" | "pupilli" => Role::Pupil(side),
        "brow" | "eyebrow" | "kulma" | "kulmakarva" => Role::Brow(side),
        other => {
            if let Some(kind) = limb_alias(other) {
                Role::Limb(kind, side)
            } else {
                // `upper_arm_l`, `forearm_l`, `thigh_r`, `foot_r` ...
                for kind in [LimbKind::Arm, LimbKind::Leg] {
                    if let Some(seg) = segment_alias(kind, other) {
                        return Some(Role::LimbSegment(kind, side, seg));
                    }
                }
                return None;
            }
        }
    })
}

/// Human readable names for diagnostics.
pub fn describe(role: &Role) -> String {
    match role {
        Role::Simple(s) => s.id().to_string(),
        Role::Brow(s) => format!("brow_{}", s.letter()),
        Role::Eye(s) => format!("eye_{}", s.letter()),
        Role::Pupil(s) => format!("pupil_{}", s.letter()),
        Role::Limb(LimbKind::Arm, s) => format!("arm_{}", s.letter()),
        Role::Limb(LimbKind::Leg, s) => format!("leg_{}", s.letter()),
        Role::LimbSegment(k, s, seg) => {
            let name = match (k, seg) {
                (LimbKind::Arm, Segment::Upper) => "upper_arm",
                (LimbKind::Arm, Segment::Lower) => "forearm",
                (LimbKind::Arm, Segment::End) => "hand",
                (LimbKind::Leg, Segment::Upper) => "thigh",
                (LimbKind::Leg, Segment::Lower) => "shin",
                (LimbKind::Leg, Segment::End) => "foot",
            };
            format!("{name}_{}", s.letter())
        }
        Role::Mouth => "mouth".into(),
        Role::MouthShape(v) => format!("mouth/{v}"),
        Role::EyeClosed(s) => format!("eye_{}/closed", s.letter()),
        Role::Transparent => "(kääre)".into(),
    }
}
