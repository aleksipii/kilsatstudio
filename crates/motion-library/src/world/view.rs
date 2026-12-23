//! Derived view: the world model as existing art-layer, anchor and light types.
use super::model::*;
use super::validate::WorldError;
use crate::manifest::Anchor;
use motion_art::{
    BlendMode, Content, Document, Layer, Light, LightSource, Plane, Point, Rect, MAX_COORDINATE,
};

/// Everything the existing renderer and assembler already understand, derived
/// from a [`WorldModel`]. Order is deterministic: zones, openings, then
/// entities by depth, each sorted by id.
#[derive(Debug, Clone, PartialEq)]
pub struct DerivedView {
    pub document: Document,
    pub anchors: Vec<Anchor>,
    /// Window glass rectangles in id order (windows get no anchor).
    pub windows: Vec<Rect>,
}

fn layer(id: &str, scene_id: &str, plane: Plane, rect: Rect, color: motion_art::Color) -> Layer {
    Layer {
        id: id.to_owned(),
        scene_id: scene_id.to_owned(),
        name: id.to_owned(),
        visible: true,
        plane,
        active: None,
        opacity: 1.0,
        attachment: None,
        bone: None,
        clip: None,
        clip_shape: None,
        blend: BlendMode::default(),
        angle: None,
        content: Content::Rectangle { rect, color },
    }
}

impl WorldModel {
    /// A copy with every length multiplied by `factor` (world units to output
    /// units, e.g. metres to pixels): extent, zone, opening and entity
    /// rectangles and light radii. Ids, relations, colours and the
    /// environment are unchanged. The renderer works in pixels, so scale the
    /// model before [`derive`](Self::derive) when it is authored in metres.
    pub fn scaled(&self, factor: f64) -> Result<WorldModel, WorldError> {
        if !factor.is_finite() || factor <= 0.0 || factor > MAX_COORDINATE {
            return Err(WorldError::InvalidNumber {
                id: "scale".into(),
                field: "factor",
            });
        }
        let rect = |r: Rect| Rect {
            x: r.x * factor,
            y: r.y * factor,
            width: r.width * factor,
            height: r.height * factor,
        };
        let mut out = self.clone();
        out.width *= factor;
        out.height *= factor;
        for z in &mut out.zones {
            z.rect = rect(z.rect);
        }
        for o in &mut out.openings {
            o.rect = rect(o.rect);
        }
        for e in &mut out.entities {
            e.rect = rect(e.rect);
            if let Some(l) = &mut e.light {
                l.radius *= factor;
            }
        }
        out.validate()?;
        Ok(out)
    }

    /// Validate, then derive layers, anchors and lights for `scene_id`.
    pub fn derive(&self, scene_id: &str) -> Result<DerivedView, WorldError> {
        self.validate()?;
        let mut zones: Vec<&Zone> = self.zones.iter().collect();
        zones.sort_by(|a, b| a.id.cmp(&b.id));
        let mut openings: Vec<&Opening> = self.openings.iter().collect();
        openings.sort_by(|a, b| a.id.cmp(&b.id));
        let mut entities: Vec<&Entity> = self.entities.iter().collect();
        entities.sort_by(|a, b| (a.depth, &a.id).cmp(&(b.depth, &b.id)));

        let mut document = Document::default();
        let mut anchors = Vec::new();
        let mut windows = Vec::new();
        let bg = Plane::Background;
        for z in zones {
            if let Some(c) = z.fill {
                document.layers.push(layer(&z.id, scene_id, bg, z.rect, c));
            }
            if z.kind == ZoneKind::Floor {
                // Same contact line as `RoomSpec::ground_y`: half-way into the band.
                anchors.push(Anchor::Ground {
                    id: format!("ground/{}", z.id),
                    at: Point {
                        x: z.rect.x,
                        y: z.rect.y + 0.5 * z.rect.height,
                    },
                    width: z.rect.width,
                });
            }
        }
        for o in openings {
            if let Some(c) = o.fill {
                document.layers.push(layer(&o.id, scene_id, bg, o.rect, c));
            }
            match o.kind {
                OpeningKind::Door => anchors.push(Anchor::Doorway {
                    id: format!("doorway/{}", o.id),
                    rect: o.rect,
                }),
                OpeningKind::Window => windows.push(o.rect),
            }
        }
        for e in entities {
            if let Some(c) = e.fill {
                document
                    .layers
                    .push(layer(&e.id, scene_id, e.depth.plane(), e.rect, c));
            }
        }
        let light = |id: String, source| Light {
            id,
            scene_id: scene_id.to_owned(),
            visible: true,
            active: None,
            flicker: None,
            behind_actors: false,
            source,
        };
        if let Some((color, strength)) = self.environment.ambient {
            document.lights.push(light(
                "world/ambient".into(),
                LightSource::Ambient { color, strength },
            ));
        }
        let mut lamps: Vec<(&Entity, &EntityLight)> = self
            .entities
            .iter()
            .filter_map(|e| e.light.as_ref().map(|l| (e, l)))
            .collect();
        lamps.sort_by(|a, b| a.0.id.cmp(&b.0.id));
        for (e, l) in lamps {
            document.lights.push(light(
                format!("world/{}", e.id),
                LightSource::Radial {
                    position: Point {
                        x: e.rect.x + 0.5 * e.rect.width,
                        y: e.rect.y + 0.5 * e.rect.height,
                    },
                    radius: l.radius,
                    aspect: 1.0,
                    softness: 1.0,
                    color: l.color,
                    intensity: l.intensity,
                    blend: BlendMode::Screen,
                    attachment: None,
                    track: Vec::new(),
                    screen_glow: None,
                },
            ));
        }
        document
            .validate()
            .map_err(|e| WorldError::Artwork(e.to_string()))?;
        Ok(DerivedView {
            document,
            anchors,
            windows,
        })
    }
}
