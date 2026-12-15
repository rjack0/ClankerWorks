//! Shared numerical, placement and analytic geometry primitives from SolidCore.
#![forbid(unsafe_code)]
pub mod det;
pub mod exact;
pub mod planar;

pub mod affine;
pub mod cylinder;
pub mod mass;
pub mod vector;

/// A computation refused for its input (numbers that are not finite, a map that cannot be
/// formed). Its words are the kernel's for the same refusal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Refused;

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("invalid argument")
    }
}

impl std::error::Error for Refused {}
