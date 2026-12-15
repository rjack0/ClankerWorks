//! Revisioned machine programs and their engineering execution.
#![forbid(unsafe_code)]
pub mod machine_synthesis;
pub mod state;
pub mod native;

/// Original SolidCraft BOM quantity aggregation, shared with the document crate.
pub use solidcraft_machines_doc as document_quantity;

/// SolidCore exact predicates and sketch-plane constructions.
pub use cad_planar as planar_geometry;

/// Shared SolidCraft mechanical screens.
pub use solidcraft_machines_mechanics as mechanics;

/// SolidCore planar profiles, curves, containment and sketch operations.
pub use cad_profile as profile_geometry;

/// Shared neutral CAD profile and vector values.
pub use cad_values as geometry_values;

/// Shared native SolidCraft script sequencing.
pub use solidcraft_machines_script as command_script;

/// Stable topology identifiers and arenas shared with the SolidCore kernel.
pub use solidcore_topology_base as topology;
