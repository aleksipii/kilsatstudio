//! Background builder: a place type, layer choices, props, a palette and a time
//! of day become ordinary artwork layers of one scene. All drawing is original
//! flat vector art made of rectangles, ellipses and strokes.
//!
//! The depth of a built layer is part of its id (`bgb<N>_<band>_<i>`), and
//! [`parallax_factor`] reads it back, so the renderer applies multiplane
//! parallax without a new project field. Artwork without such ids is untouched.
//! See `docs/parallax.md`.
use crate::{
    with_time_of_day, ArtUnit, Color, Command, Content, Document, Layer, Plane, Point, Rect,
    TimeOfDay,
};

const PREFIX: &str = "bgb";
pub const MAX_BACKGROUND_ITEMS: usize = 24;
/// Accepted canvas sides in scene pixels.
const CANVAS: std::ops::RangeInclusive<u32> = 16..=8192;
/// The horizon as a fraction of the canvas height.
const HORIZON: f64 = 0.62;

#[derive(Debug, thiserror::Error)]
pub enum BackgroundError {
    #[error("canvas {0} × {1} must be 16..=8192 pixels per side")]
    Canvas(u32, u32),
    #[error("scene id must not be empty")]
    Scene,
    #[error("at most {MAX_BACKGROUND_ITEMS} items per background")]
    TooManyItems,
    #[error("item {index} (`{prop}`): {reason}")]
    Item {
        index: usize,
        prop: String,
        reason: String,
    },
    #[error("palette colour `{0}` must be opaque")]
    Palette(&'static str),
    #[error(transparent)]
    Art(#[from] crate::Error),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Place {
    #[default]
    City,
    Park,
    Forest,
    Beach,
    Indoors,
}
impl Place {
    pub const ALL: [Place; 5] = [
        Place::City,
        Place::Park,
        Place::Forest,
        Place::Beach,
        Place::Indoors,
    ];
    /// Finnish label for editors.
    pub fn label(self) -> &'static str {
        match self {
            Place::City => "Kaupunki",
            Place::Park => "Puisto",
            Place::Forest => "Metsä",
            Place::Beach => "Ranta",
            Place::Indoors => "Sisätila",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    /// Sky, or the wall indoors.
    pub sky: Color,
    /// Sun and clouds.
    pub light: Color,
    pub far: Color,
    pub mid: Color,
    pub ground: Color,
    pub front: Color,
    /// Windows, water and other details.
    pub accent: Color,
}

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color { r, g, b, a: 255 }
}

impl Palette {
    pub const PRESETS: [(&'static str, Palette); 4] = [
        (
            "Kesä",
            Palette {
                sky: rgb(168, 214, 240),
                light: rgb(255, 244, 196),
                far: rgb(148, 178, 192),
                mid: rgb(108, 152, 118),
                ground: rgb(190, 186, 150),
                front: rgb(62, 104, 74),
                accent: rgb(92, 150, 196),
            },
        ),
        (
            "Syksy",
            Palette {
                sky: rgb(222, 208, 190),
                light: rgb(250, 232, 200),
                far: rgb(178, 160, 150),
                mid: rgb(178, 118, 70),
                ground: rgb(172, 148, 108),
                front: rgb(122, 74, 44),
                accent: rgb(150, 92, 76),
            },
        ),
        (
            "Talvi",
            Palette {
                sky: rgb(202, 218, 232),
                light: rgb(248, 250, 252),
                far: rgb(170, 188, 208),
                mid: rgb(124, 148, 168),
                ground: rgb(232, 238, 244),
                front: rgb(78, 102, 124),
                accent: rgb(110, 142, 180),
            },
        ),
        (
            "Pastelli",
            Palette {
                sky: rgb(246, 220, 226),
                light: rgb(255, 248, 224),
                far: rgb(198, 188, 220),
                mid: rgb(158, 196, 188),
                ground: rgb(232, 214, 190),
                front: rgb(134, 122, 164),
                accent: rgb(232, 164, 142),
            },
        ),
    ];

    fn roles(&self) -> [(&'static str, Color); 7] {
        [
            ("sky", self.sky),
            ("light", self.light),
            ("far", self.far),
            ("mid", self.mid),
            ("ground", self.ground),
            ("front", self.front),
            ("accent", self.accent),
        ]
    }
}
impl Default for Palette {
    fn default() -> Self {
        Self::PRESETS[0].1
    }
}

/// Optional planes; the ground is always drawn so actors have a floor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Planes {
    pub sky: bool,
    pub far: bool,
    pub mid: bool,
    pub front: bool,
}
impl Default for Planes {
    fn default() -> Self {
        Self {
            sky: true,
            far: true,
            mid: true,
            front: true,
        }
    }
}

/// A prop standing in the background, on the characters' plane of motion.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    /// Prop id, resolved by the caller of [`build`].
    pub prop: String,
    /// Horizontal position of the prop's feet, 0 (left) ..= 1 (right).
    pub x: f64,
    /// Height as a fraction of the canvas height, 0.02..=1.5.
    pub height: f64,
    /// In front of the characters instead of behind them.
    pub front: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct BackgroundSpec {
    pub place: Place,
    pub planes: Planes,
    pub palette: Palette,
    pub time: TimeOfDay,
    pub items: Vec<Item>,
}

impl BackgroundSpec {
    pub fn validate(&self) -> Result<(), BackgroundError> {
        if let Some((name, _)) = self.palette.roles().iter().find(|(_, c)| c.a != 255) {
            return Err(BackgroundError::Palette(name));
        }
        if self.items.len() > MAX_BACKGROUND_ITEMS {
            return Err(BackgroundError::TooManyItems);
        }
        for (index, item) in self.items.iter().enumerate() {
            let reason = if !(0.0..=1.0).contains(&item.x) {
                "x must be 0..=1"
            } else if !(0.02..=1.5).contains(&item.height) {
                "height must be 0.02..=1.5"
            } else {
                continue;
            };
            return Err(BackgroundError::Item {
                index,
                prop: item.prop.clone(),
                reason: reason.into(),
            });
        }
        Ok(())
    }
}

/// Where the caller must draw an [`Item`], in scene pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ItemPlacement {
    pub foot: Point,
    pub height: f64,
    pub plane: Plane,
}

/// Depth band of a built layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Band {
    Sky,
    Far,
    Mid,
    Ground,
    Item,
    Front,
}
impl Band {
    pub const ALL: [Band; 6] = [
        Band::Sky,
        Band::Far,
        Band::Mid,
        Band::Ground,
        Band::Item,
        Band::Front,
    ];
    fn name(self) -> &'static str {
        match self {
            Band::Sky => "sky",
            Band::Far => "far",
            Band::Mid => "mid",
            Band::Ground => "ground",
            Band::Item => "item",
            Band::Front => "front",
        }
    }
    fn label(self) -> &'static str {
        match self {
            Band::Sky => "Taivas",
            Band::Far => "Kauko",
            Band::Mid => "Keski",
            Band::Ground => "Maa",
            Band::Item => "Esine",
            Band::Front => "Etu",
        }
    }
    /// Camera-motion factor; 1.0 is the character plane.
    pub fn parallax(self) -> f64 {
        match self {
            Band::Sky => 0.0,
            Band::Far => 0.3,
            Band::Mid => 0.6,
            Band::Ground | Band::Item => 1.0,
            Band::Front => 1.25,
        }
    }
}

fn parts(id: &str) -> Option<(u64, Band)> {
    let mut pieces = id.strip_prefix(PREFIX)?.split('_');
    let (unit, band, index) = (pieces.next()?, pieces.next()?, pieces.next()?);
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if !digits(unit) || !digits(index) || pieces.next().is_some() {
        return None;
    }
    let band = Band::ALL.into_iter().find(|b| b.name() == band)?;
    Some((unit.parse().ok()?, band))
}

/// The depth band of a built layer; `None` for any other artwork.
pub fn band_of(layer_id: &str) -> Option<Band> {
    parts(layer_id).map(|(_, band)| band)
}

/// Parallax factor of a built layer that does not move with the characters.
pub fn parallax_factor(layer_id: &str) -> Option<f64> {
    band_of(layer_id)
        .map(Band::parallax)
        .filter(|&factor| factor != 1.0)
}

/// Whether the scene has a built background.
pub fn has_background(document: &Document, scene_id: &str) -> bool {
    document
        .layers
        .iter()
        .any(|l| l.scene_id == scene_id && band_of(&l.id).is_some())
}

/// `document` without the scene's built background layers. Lights stay.
pub fn remove(document: &Document, scene_id: &str) -> Result<Document, BackgroundError> {
    let mut next = document.clone();
    let ids: Vec<String> = next
        .layers
        .iter()
        .filter(|l| l.scene_id == scene_id && band_of(&l.id).is_some())
        .map(|l| l.id.clone())
        .collect();
    for id in ids {
        next.apply(Command::Remove { id })?;
    }
    Ok(next)
}

/// Replace the scene's background with the one described by `spec`, below all
/// other artwork of the scene, and set its time of day. `draw_item` returns the
/// layers of one prop; only their content, clip and opacity are kept.
pub fn build(
    document: &Document,
    scene_id: &str,
    (width, height): (u32, u32),
    spec: &BackgroundSpec,
    mut draw_item: impl FnMut(&Item, ItemPlacement) -> Result<Vec<Layer>, String>,
) -> Result<Document, BackgroundError> {
    if !CANVAS.contains(&width) || !CANVAS.contains(&height) {
        return Err(BackgroundError::Canvas(width, height));
    }
    if scene_id.is_empty() {
        return Err(BackgroundError::Scene);
    }
    spec.validate()?;
    let unit = 1 + document
        .layers
        .iter()
        .filter_map(|l| parts(&l.id))
        .map(|(unit, _)| unit)
        .max()
        .unwrap_or(0);
    let mut next = remove(document, scene_id)?;

    let mut pen = Pen {
        w: f64::from(width),
        h: f64::from(height),
        out: Vec::new(),
    };
    scenery(&mut pen, spec);
    let mut drawn = pen.out;
    for (index, item) in spec.items.iter().enumerate() {
        let plane = if item.front {
            Plane::Foreground
        } else {
            Plane::Background
        };
        let placement = ItemPlacement {
            foot: Point {
                x: item.x * f64::from(width),
                y: f64::from(height) * if item.front { 0.96 } else { 0.78 },
            },
            height: item.height * f64::from(height),
            plane,
        };
        let layers = draw_item(item, placement).map_err(|reason| BackgroundError::Item {
            index,
            prop: item.prop.clone(),
            reason,
        })?;
        drawn.extend(
            layers
                .into_iter()
                .map(|l| (Band::Item, Some(l), None, plane)),
        );
    }
    // Back-to-front: front scenery goes above the front items' feet.
    drawn.sort_by_key(|(band, ..)| *band == Band::Front);

    // Number layers within each band so the layer list tells them apart.
    let mut per_band = std::collections::HashMap::<Band, usize>::new();
    let layers: Vec<Layer> = drawn
        .into_iter()
        .enumerate()
        .map(|(index, (band, source, content, plane))| {
            let ordinal = per_band.entry(band).or_insert(0);
            *ordinal += 1;
            let own_name = source
                .as_ref()
                .map(|l| l.name.trim().to_owned())
                .filter(|n| !n.is_empty());
            let mut layer = source.unwrap_or_else(|| Layer {
                id: String::new(),
                scene_id: String::new(),
                name: String::new(),
                visible: true,
                plane,
                active: None,
                opacity: 1.0,
                attachment: None,
                bone: None,
                clip: None,
                clip_shape: None,
                blend: Default::default(),
                content: content.expect("scenery layers carry content"),
                angle: None,
            });
            layer.id = format!("{PREFIX}{unit}_{}_{index}", band.name());
            layer.scene_id = scene_id.to_owned();
            layer.name = match own_name {
                Some(name) => format!("Tausta: {name}"),
                None => format!("Tausta: {} {ordinal}", band.label()),
            };
            layer.plane = plane;
            layer.attachment = None;
            layer.active = None;
            layer.angle = None;
            layer
        })
        .collect();

    if !next.order.is_empty() || !next.groups.is_empty() {
        next.order
            .splice(0..0, layers.iter().map(|l| ArtUnit::Layer(l.id.clone())));
    }
    next.layers.splice(0..0, layers);
    // Validates the whole document.
    Ok(with_time_of_day(&next, scene_id, spec.time)?)
}

type Drawn = (Band, Option<Layer>, Option<Content>, Plane);

/// Collects scenery in fractions of the canvas (`x` of width, `y` of height).
struct Pen {
    w: f64,
    h: f64,
    out: Vec<Drawn>,
}
impl Pen {
    fn push(&mut self, band: Band, content: Content) {
        let plane = if band == Band::Front {
            Plane::Foreground
        } else {
            Plane::Background
        };
        self.out.push((band, None, Some(content), plane));
    }
    fn area(&self, x: f64, y: f64, w: f64, h: f64) -> Rect {
        Rect {
            x: x * self.w,
            y: y * self.h,
            width: w * self.w,
            height: h * self.h,
        }
    }
    fn rect(&mut self, band: Band, x: f64, y: f64, w: f64, h: f64, color: Color) {
        let rect = self.area(x, y, w, h);
        self.push(band, Content::Rectangle { rect, color });
    }
    fn oval(&mut self, band: Band, x: f64, y: f64, w: f64, h: f64, color: Color) {
        let rect = self.area(x, y, w, h);
        self.push(band, Content::Ellipse { rect, color });
    }
    /// A polyline; `width` is a fraction of the canvas height.
    fn line(&mut self, band: Band, points: &[(f64, f64)], width: f64, color: Color) {
        let points = points
            .iter()
            .map(|&(x, y)| Point {
                x: x * self.w,
                y: y * self.h,
            })
            .collect();
        self.push(
            band,
            Content::Stroke {
                points,
                color,
                width: width * self.h,
            },
        );
    }
}

/// Draw the planes of `spec`. Moving planes overscan the canvas by half a
/// width on each side and reach below the horizon so camera moves stay covered.
fn scenery(pen: &mut Pen, spec: &BackgroundSpec) {
    let p = spec.palette;
    let planes = spec.planes;
    let indoors = spec.place == Place::Indoors;
    if planes.sky {
        pen.rect(Band::Sky, -0.5, -0.5, 2.0, 2.0, p.sky);
        if !indoors {
            pen.oval(Band::Sky, 0.78, 0.08, 0.08, 0.142, p.light);
            for (x, y) in [(0.12, 0.12), (0.46, 0.2)] {
                pen.oval(Band::Sky, x, y, 0.14, 0.07, p.light);
                pen.oval(Band::Sky, x + 0.04, y - 0.03, 0.09, 0.09, p.light);
            }
        }
    }
    if planes.far {
        far(pen, spec.place, p);
    }
    if planes.mid {
        mid(pen, spec.place, p);
    }
    pen.rect(Band::Ground, -0.5, HORIZON, 2.0, 1.5 - HORIZON, p.ground);
    match spec.place {
        Place::City => pen.rect(Band::Ground, -0.5, 0.88, 2.0, 0.025, p.far),
        Place::Park => pen.oval(Band::Ground, 0.25, 0.76, 0.5, 0.2, p.accent),
        Place::Forest => pen.oval(Band::Ground, 0.1, 0.7, 0.8, 0.12, p.mid),
        Place::Beach => pen.rect(Band::Ground, -0.5, HORIZON, 2.0, 0.07, p.accent),
        Place::Indoors => pen.rect(Band::Ground, -0.5, HORIZON, 2.0, 0.025, p.front),
    }
    if planes.front {
        front(pen, spec.place, p);
    }
}

fn far(pen: &mut Pen, place: Place, p: Palette) {
    let band = Band::Far;
    match place {
        Place::City => {
            for i in 0..14 {
                let x = -0.5 + f64::from(i) * 0.145;
                let top = [0.3, 0.22, 0.38, 0.27][i as usize % 4];
                pen.rect(band, x, top, 0.12, 0.8 - top, p.far);
            }
        }
        Place::Park | Place::Forest => {
            for i in 0..7 {
                let x = -0.6 + f64::from(i) * 0.32;
                let top = if i % 2 == 0 { 0.42 } else { 0.48 };
                pen.oval(band, x, top, 0.46, 0.5, p.far);
            }
        }
        Place::Beach => {
            pen.rect(band, -0.5, 0.52, 2.0, 0.25, p.accent);
            pen.oval(band, 0.08, 0.47, 0.22, 0.1, p.far);
            pen.line(band, &[(0.62, 0.55), (0.7, 0.55)], 0.012, p.front);
            pen.line(
                band,
                &[(0.66, 0.55), (0.66, 0.45), (0.69, 0.53)],
                0.008,
                p.light,
            );
        }
        // A window with a view.
        Place::Indoors => {
            pen.rect(band, 0.34, 0.14, 0.32, 0.3, p.light);
            pen.rect(band, 0.35, 0.155, 0.3, 0.27, p.accent);
            pen.line(band, &[(0.5, 0.15), (0.5, 0.43)], 0.012, p.light);
            pen.line(band, &[(0.35, 0.29), (0.65, 0.29)], 0.012, p.light);
        }
    }
}

fn mid(pen: &mut Pen, place: Place, p: Palette) {
    let band = Band::Mid;
    match place {
        Place::City => {
            for (x, top, w) in [
                (-0.35, 0.34, 0.2),
                (0.03, 0.4, 0.17),
                (0.7, 0.3, 0.19),
                (1.1, 0.38, 0.22),
            ] {
                pen.rect(band, x, top, w, 0.75 - top, p.mid);
                for row in 0..3 {
                    for column in 0..3 {
                        pen.rect(
                            band,
                            x + w * (0.12 + 0.3 * f64::from(column)),
                            top + 0.04 + 0.075 * f64::from(row),
                            w * 0.16,
                            0.04,
                            p.accent,
                        );
                    }
                }
            }
        }
        Place::Park => {
            for x in [-0.3, 0.08, 0.82, 1.2] {
                pen.line(band, &[(x, 0.7), (x, 0.47)], 0.025, p.front);
                pen.oval(band, x - 0.08, 0.27, 0.16, 0.26, p.mid);
            }
        }
        Place::Forest => {
            for i in 0..16 {
                let x = -0.45 + f64::from(i) * 0.128;
                let top = [0.24, 0.34, 0.3][i as usize % 3];
                pen.line(band, &[(x, 0.7), (x, top)], 0.02, p.front);
                for tier in 0..3 {
                    let t = f64::from(tier);
                    let w = 0.06 + 0.025 * t;
                    pen.oval(band, x - w / 2.0, top + 0.09 * t, w, 0.13, p.mid);
                }
            }
        }
        Place::Beach => {
            for x in [-0.2, 0.9] {
                pen.line(
                    band,
                    &[(x, 0.72), (x + 0.02, 0.52), (x + 0.015, 0.34)],
                    0.022,
                    p.front,
                );
                for (dx, dy) in [(-0.1, 0.06), (-0.05, -0.07), (0.06, -0.06), (0.1, 0.07)] {
                    pen.line(
                        band,
                        &[(x + 0.015, 0.34), (x + 0.015 + dx, 0.34 + dy)],
                        0.03,
                        p.mid,
                    );
                }
            }
        }
        Place::Indoors => {
            pen.rect(band, 0.05, 0.28, 0.18, 0.4, p.mid);
            for y in [0.37, 0.49] {
                pen.rect(band, 0.065, y, 0.15, 0.015, p.front);
                for i in 0..5 {
                    let x = 0.075 + 0.025 * f64::from(i);
                    let color = if i % 2 == 0 { p.accent } else { p.far };
                    pen.rect(band, x, y - 0.07, 0.018, 0.07, color);
                }
            }
            pen.rect(band, 0.74, 0.5, 0.22, 0.16, p.mid);
            pen.oval(band, 0.81, 0.3, 0.08, 0.09, p.light);
            pen.line(band, &[(0.85, 0.38), (0.85, 0.5)], 0.01, p.front);
        }
    }
}

/// Framing details kept to the edges and the bottom, clear of the actors.
fn front(pen: &mut Pen, place: Place, p: Palette) {
    let band = Band::Front;
    match place {
        Place::City => {
            pen.line(
                band,
                &[(0.04, 1.1), (0.04, 0.2), (0.09, 0.18)],
                0.018,
                p.front,
            );
            pen.oval(band, 0.075, 0.165, 0.035, 0.045, p.light);
            for x in [0.9, 0.97] {
                pen.line(band, &[(x, 1.1), (x, 0.88)], 0.025, p.front);
            }
        }
        Place::Park | Place::Forest | Place::Beach => {
            for x in [-0.1, 0.88] {
                pen.oval(band, x, 0.9, 0.22, 0.22, p.front);
                pen.oval(band, x + 0.08, 0.86, 0.12, 0.18, p.front);
            }
        }
        Place::Indoors => {
            pen.rect(band, -0.08, 0.88, 0.2, 0.3, p.front);
            pen.oval(band, 0.9, 0.74, 0.07, 0.2, p.mid);
            pen.oval(band, 0.94, 0.72, 0.07, 0.22, p.mid);
            pen.rect(band, 0.915, 0.9, 0.08, 0.2, p.front);
        }
    }
}

#[cfg(test)]
#[path = "background_tests.rs"]
mod tests;
