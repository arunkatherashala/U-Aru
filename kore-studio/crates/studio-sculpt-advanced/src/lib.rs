//! Studio Sculpt Advanced: Real-time advanced sculpting system for KORE Studio
//! 
//! Supports 1M+ polygon meshes with real-time deformation, LOD management, and 10+ brush types.

pub mod brushes;
pub mod multiresolution;
pub mod deformation;

pub use brushes::{Brush, BrushType, Falloff};
pub use multiresolution::{MeshLod, MultiResolutionMesh};
pub use deformation::{VertexAttribute, DeformationState, ParallelDeformer};
