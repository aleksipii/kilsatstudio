//! Typed errors and bounded structural validation for [`WorldModel`].
use super::model::*;
use motion_art::{Color, Rect, MAX_COORDINATE};
use std::collections::BTreeMap;

/// Directional lights share the 16-per-scene limit with the ambient light.
pub const MAX_LAMPS: usize = 15;

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum WorldError {
    #[error("unsupported world schema version {found}; expected {WORLD_SCHEMA_VERSION}")]
    UnsupportedVersion { found: u32 },
    #[error("invalid id {id:?}: use 1-128 ASCII letters, digits, '_', '-', '.', '/'")]
    InvalidId { id: String },
    #[error("duplicate id {id:?}")]
    DuplicateId { id: String },
    #[error("{what} count {count} exceeds the limit {max}")]
    TooMany {
        what: &'static str,
        count: usize,
        max: usize,
    },
    #[error("{id:?}: {field} must be finite and within bounds")]
    InvalidNumber { id: String, field: &'static str },
    #[error("{id:?}: rectangle must have positive size inside the world")]
    InvalidRect { id: String },
    #[error("{from:?} refers to unknown id {to:?}")]
    UnknownReference { from: String, to: String },
    #[error("{id:?} must lie inside its host zone {host:?}")]
    OutsideHost { id: String, host: String },
    #[error("{id:?}: host {host:?} is not a wall zone")]
    HostNotWall { id: String, host: String },
    #[error("arc {id:?} connects an id to itself")]
    SelfArc { id: String },
    #[error("room specification: {0}")]
    InvalidRoom(String),
    #[error("derived artwork: {0}")]
    Artwork(String),
    #[error("serialization: {0}")]
    Serde(String),
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_ID_LEN
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b'/'))
}

fn coord(v: f64) -> bool {
    v.is_finite() && v.abs() <= MAX_COORDINATE
}

fn rect_ok(r: &Rect, w: f64, h: f64) -> bool {
    [r.x, r.y, r.width, r.height].into_iter().all(coord)
        && r.width > 0.0
        && r.height > 0.0
        && r.x >= 0.0
        && r.y >= 0.0
        && r.x + r.width <= w
        && r.y + r.height <= h
}

fn inside(inner: &Rect, outer: &Rect) -> bool {
    inner.x >= outer.x
        && inner.y >= outer.y
        && inner.x + inner.width <= outer.x + outer.width
        && inner.y + inner.height <= outer.y + outer.height
}

fn opaque(c: &Color) -> bool {
    c.a == 255
}

impl WorldModel {
    /// Check version, ids, finiteness, bounds, references and counts.
    pub fn validate(&self) -> Result<(), WorldError> {
        if self.schema_version != WORLD_SCHEMA_VERSION {
            return Err(WorldError::UnsupportedVersion {
                found: self.schema_version,
            });
        }
        for (what, count, max) in [
            ("zone", self.zones.len(), MAX_ZONES),
            ("opening", self.openings.len(), MAX_OPENINGS),
            ("entity", self.entities.len(), MAX_ENTITIES),
            ("arc", self.arcs.len(), MAX_ARCS),
        ] {
            if count > max {
                return Err(WorldError::TooMany { what, count, max });
            }
        }
        for (field, v) in [("width", self.width), ("height", self.height)] {
            if !coord(v) || v <= 0.0 {
                return Err(WorldError::InvalidNumber {
                    id: self.id.clone(),
                    field,
                });
            }
        }
        let mut ids: BTreeMap<&str, ()> = BTreeMap::new();
        let all_ids = std::iter::once(self.id.as_str())
            .chain(self.zones.iter().map(|z| z.id.as_str()))
            .chain(self.openings.iter().map(|o| o.id.as_str()))
            .chain(self.entities.iter().map(|e| e.id.as_str()))
            .chain(self.arcs.iter().map(|a| a.id.as_str()));
        for id in all_ids {
            if !valid_id(id) {
                return Err(WorldError::InvalidId { id: id.to_owned() });
            }
            if ids.insert(id, ()).is_some() {
                return Err(WorldError::DuplicateId { id: id.to_owned() });
            }
        }
        self.environment.validate(&self.id)?;
        let (w, h) = (self.width, self.height);
        for z in &self.zones {
            if !rect_ok(&z.rect, w, h) {
                return Err(WorldError::InvalidRect { id: z.id.clone() });
            }
        }
        for o in &self.openings {
            if !rect_ok(&o.rect, w, h) {
                return Err(WorldError::InvalidRect { id: o.id.clone() });
            }
            let host = self.zones.iter().find(|z| z.id == o.host).ok_or_else(|| {
                WorldError::UnknownReference {
                    from: o.id.clone(),
                    to: o.host.clone(),
                }
            })?;
            if host.kind != ZoneKind::Wall {
                return Err(WorldError::HostNotWall {
                    id: o.id.clone(),
                    host: o.host.clone(),
                });
            }
            if !inside(&o.rect, &host.rect) {
                return Err(WorldError::OutsideHost {
                    id: o.id.clone(),
                    host: o.host.clone(),
                });
            }
        }
        let mut lamps = 0;
        for e in &self.entities {
            if !rect_ok(&e.rect, w, h) {
                return Err(WorldError::InvalidRect { id: e.id.clone() });
            }
            if let Some(l) = &e.light {
                lamps += 1;
                if !opaque(&l.color)
                    || !l.radius.is_finite()
                    || !(0.5..=20_000.0).contains(&l.radius)
                    || !l.intensity.is_finite()
                    || !(0.0..=1.0).contains(&l.intensity)
                {
                    return Err(WorldError::InvalidNumber {
                        id: e.id.clone(),
                        field: "light",
                    });
                }
            }
        }
        if lamps > MAX_LAMPS {
            return Err(WorldError::TooMany {
                what: "light",
                count: lamps,
                max: MAX_LAMPS,
            });
        }
        for a in &self.arcs {
            if a.from == a.to {
                return Err(WorldError::SelfArc { id: a.id.clone() });
            }
            for end in [&a.from, &a.to] {
                if !ids.contains_key(end.as_str()) {
                    return Err(WorldError::UnknownReference {
                        from: a.id.clone(),
                        to: end.clone(),
                    });
                }
            }
        }
        Ok(())
    }
}

impl Environment {
    fn validate(&self, id: &str) -> Result<(), WorldError> {
        let bad = |field| WorldError::InvalidNumber {
            id: id.to_owned(),
            field,
        };
        if let Some(g) = &self.location {
            if !g.latitude.is_finite() || !(-90.0..=90.0).contains(&g.latitude) {
                return Err(bad("latitude"));
            }
            if !g.longitude.is_finite() || !(-180.0..=180.0).contains(&g.longitude) {
                return Err(bad("longitude"));
            }
        }
        if let Some((c, s)) = &self.ambient {
            if !opaque(c) || !s.is_finite() || !(0.0..=1.0).contains(s) {
                return Err(bad("ambient"));
            }
        }
        Ok(())
    }
}
