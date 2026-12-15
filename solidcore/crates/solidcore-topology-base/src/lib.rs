//! Stable typed entities and arena storage shared by the SolidCore kernel.
#![forbid(unsafe_code)]
pub mod ids;
/// Typed, stable-slot arena storage.
pub mod arena;
pub use arena::{Arena, ArenaError};
use ids::{BrepId, EdgeId, EdgeuseId, FaceId, FaceuseId, LoopId, LoopuseId, RegionId, ShellId, VertexId, VertexuseId};

/// A reference to one topological entity, used as error context.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EntityRef {
    /// A whole B-rep.
    Brep(BrepId),
    /// A shell.
    Shell(ShellId),
    /// A face.
    Face(FaceId),
    /// A loop (face boundary).
    Loop(LoopId),
    /// An edge.
    Edge(EdgeId),
    /// A vertex.
    Vertex(VertexId),
    /// A region.
    Region(RegionId),
    /// A face use.
    Faceuse(FaceuseId),
    /// A loop use.
    Loopuse(LoopuseId),
    /// An edge use.
    Edgeuse(EdgeuseId),
    /// A vertex use.
    Vertexuse(VertexuseId),
}

impl core::fmt::Display for EntityRef {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Brep(id) => write!(f, "brep {}", id.index()),
            Self::Shell(id) => write!(f, "shell {}", id.index()),
            Self::Face(id) => write!(f, "face {}", id.index()),
            Self::Loop(id) => write!(f, "loop {}", id.index()),
            Self::Edge(id) => write!(f, "edge {}", id.index()),
            Self::Vertex(id) => write!(f, "vertex {}", id.index()),
            Self::Region(id) => write!(f, "region {}", id.index()),
            Self::Faceuse(id) => write!(f, "faceuse {}", id.index()),
            Self::Loopuse(id) => write!(f, "loopuse {}", id.index()),
            Self::Edgeuse(id) => write!(f, "edgeuse {}", id.index()),
            Self::Vertexuse(id) => write!(f, "vertexuse {}", id.index()),
        }
    }
}


#[cfg(test)]
mod tests {
    use super::{Arena, EntityRef};
    use super::ids::{ArenaId, FaceId};
    #[test]
    fn stable_slots_and_entity_ids_survive_removal() {
        let mut arena = Arena::<FaceId, &str>::default();
        let a = arena.insert("first").unwrap();
        let b = arena.insert("second").unwrap();
        assert_eq!(a.entity(), EntityRef::Face(a));
        assert_eq!(arena.remove(a), Some("first"));
        let c = arena.insert("third").unwrap();
        assert_eq!((b.index(), c.index(), arena.slot_count()), (1, 2, 3));
        assert_eq!(arena.iter().map(|(_, v)| *v).collect::<Vec<_>>(), ["second", "third"]);
        assert_eq!(arena.iter().rev().map(|(_, v)| *v).collect::<Vec<_>>(), ["third", "second"]);
        assert_eq!(arena.iter().len(), 2);
    }
}
