//! Versioned semantic world model (workstream W1).
//!
//! * [`model`] — [`WorldModel`]: entities, arcs (relations), semantic zones,
//!   openings (doors and windows) and a minimal environment. Pure data;
//!   geometry is kept apart from its visual representation.
//! * [`validate`] — typed [`WorldError`]s and the bounded structural checks.
//! * [`program`], [`placement`], [`nav`] — room programs, furniture placement,
//!   conflict reports, walkable area, visibility graph and A* (W2).
//! * [`view`] — [`DerivedView`]: the existing `motion_art::Document` layers,
//!   [`Anchor`](crate::Anchor)s and lights derived from a model.
//!
//! The model is deterministic: collections are plain vectors validated for
//! unique ids, and every derived output is produced in sorted id order. No
//! clock, no global state. [`WorldModel::try_from`]`(&RoomSpec)` expresses a
//! parametric room as zones and openings of the same model.
pub mod checks;
pub mod envelope;
pub mod flora;
pub mod model;
pub mod nav;
pub mod placement;
pub mod plan;
pub mod program;
pub mod repair;
pub mod stairs;
pub mod terrain;
pub mod validate;
pub mod view;
pub mod water;
pub mod wear;

pub use model::{
    Arc, ArcKind, Entity, EntityKind, EntityLight, Environment, GeoPoint, Opening, OpeningKind,
    WorldModel, Zone, ZoneKind, MAX_ARCS, MAX_ENTITIES, MAX_ID_LEN, MAX_OPENINGS, MAX_ZONES,
    WORLD_SCHEMA_VERSION,
};
pub use nav::{NavGrid, VisibilityGraph};
pub use placement::{audit, Conflict, ConflictCode, Severity};
pub use program::{generate_room, GeneratedRoom, InteriorError, RoomProgram};
pub use validate::WorldError;
pub use view::DerivedView;

#[cfg(test)]
mod nature_tests;
#[cfg(test)]
mod tests;
