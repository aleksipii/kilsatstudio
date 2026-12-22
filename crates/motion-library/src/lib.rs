//! Anchored asset library for Koeta Studio (contract ORK-LIB-01).
//!
//! * [`manifest`] — manifest schema v1 and per-file validation.
//! * [`library`] — loading a pack's `library/` tree, cross-references, licence
//!   gates and deterministic search.
//! * [`store`] — content-addressed store (CAS) for large blobs kept outside Git.
//! * [`assemble`] — kit-bash assembly of locations and sets into a
//!   [`motion_art::Document`] plus world-space anchors, cameras and marks.
//! * [`character_builder`] — a custom rig from body, head, hair, clothes and
//!   colours.
//! * [`room`] — deterministic parametric room generator and its standard variants.
//!
//! See `docs/asset-library.md` for the format and its limitations.
pub mod assemble;
pub mod character_builder;
pub mod library;
pub mod manifest;
pub mod room;
pub mod store;
pub mod world;

pub use assemble::{
    assemble_location, assemble_set, AssembleError, Assembled, WorldAnchor, WorldMark,
};
pub use library::{Library, LibraryError, Policy, Query, Warning};
pub use manifest::{
    AgeGroup, Anchor, ArtLayer, AssetId, Atmosphere, Build, CameraSpec, CharacterInfo, Depth,
    Geometry, Kind, License, Manifest, ManifestError, Mark, MarkKind, Origin, Part, PropState,
    Redistribution, Variant, MAX_PROP_STATES, SCHEMA_VERSION,
};
pub use room::{DoorSide, RoomArt, RoomSpec, TimeOfDay};
pub use store::{ContentStore, Digest, StoreError};
