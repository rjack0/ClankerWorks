//! Shared SolidCore planar profiles, sketch curves and value geometry.
#![forbid(unsafe_code)]
pub use cad_planar::{det, vector};
pub mod aabb2;
pub mod box2;
pub mod plane_geom;
pub mod profile;
pub mod ring;
pub mod sketch;
pub mod values;
pub mod vec_geom;
pub use aabb2::Aabb2;
pub use box2::Box2;
pub use values::{Aabb3, UnitVec3};
/// Profile and vector geometry traits for convenient imports.
pub mod prelude {
    pub use crate::plane_geom::PlaneGeom as _;
    pub use crate::profile::{Loop2Geom as _, Region2Geom as _, Seg2Geom as _};
    pub use crate::vec_geom::{Vec2Geom as _, Vec3Geom as _};
}
