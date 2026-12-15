//! Placement maths shared by kernels and the applications on them: affine maps, points and
//! directions on plain numbers (`[f64; 3]`, the row-vector `[[f64; 4]; 4]` map), with no kernel's
//! types. It belongs to no kernel. solidcore's math (`Transform`, `Vec3`) calls it and re-exports
//! nothing of its own for these, so the kernel and an application that places things without a
//! kernel (the stub build, `docs/design/kernel-layer.md` §3) run one implementation.
//!
//! Every function keeps the arithmetic of the kernel code it came from, operation for operation
//! and in the same order, so its results are bit-identical; solidcore's tests pin that.
//!
//! It also thins a triangle mesh for drawing ([`simplify`], display levels of detail), which an
//! application with no kernel needs as much as one with a kernel.
#![forbid(unsafe_code)]

pub use cad_profile::aabb2;
pub use cad_planar::affine;
pub mod arc_fit;
pub mod bezier;
pub use cad_profile::box2;
pub mod chain;
pub mod constraint;
pub use cad_planar::cylinder;
pub use cad_planar::det;
pub mod drawing_break;
pub mod eigen;
pub use cad_planar::exact;
pub mod forms;
pub mod frame;
pub mod hash;
pub mod interval;
pub mod lean_geom;
pub use cad_planar::mass;
pub mod mesh_qualification;
pub mod numbered;
pub mod path;
pub use cad_planar::planar;
pub use cad_profile::plane_geom;
pub mod plate_samples;
pub use cad_profile::profile;
pub mod ray_frame;
pub mod retained_triangle;
pub mod rigid;
pub use cad_profile::ring;
pub mod run;
pub mod simplify;
pub use cad_profile::sketch;
pub mod surf;
pub mod symmetry;
pub use cad_profile::values;
pub use cad_profile::vec_geom;
pub use cad_planar::vector;
pub mod view_orientation;

#[cfg(test)]
mod unit_vec3_tests;

/// The vector maths traits ([`vec_geom`]), for a glob import.
pub mod prelude {
    pub use crate::plane_geom::PlaneGeom as _;
    pub use crate::profile::{Loop2Geom as _, Region2Geom as _, Seg2Geom as _};
    pub use crate::vec_geom::Vec2Geom as _;
    pub use crate::vec_geom::Vec3Geom as _;
}

pub use aabb2::Aabb2;
pub use box2::Box2;
pub use values::{Aabb3, UnitVec3};

pub use cad_planar::Refused;
