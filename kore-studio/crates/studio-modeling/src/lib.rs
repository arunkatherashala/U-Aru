//! 3D Modeling operations for KORE Studio - Polygon, NURBS, UV, Boolean operations.
//!
//! **Week 2-6 Implementation:** Extrude, inset, bevel, Boolean ops, UV editor, UDIM workflows

pub mod extrude;
pub mod inset;
pub mod bevel;
pub mod utils;

pub use extrude::{extrude_faces, extrude_individual};
pub use inset::inset_faces;
pub use bevel::{bevel_edges, weighted_bevel};
pub use utils::{TopologyChecker, MeshStats, mesh_stats};

use studio_core::MeshData;

/// Face selection as triangle indices.
#[derive(Clone, Debug)]
pub struct FaceSelection {
    pub triangle_indices: Vec<usize>,
}

impl FaceSelection {
    pub fn new(indices: Vec<usize>) -> Self {
        FaceSelection { triangle_indices: indices }
    }
    pub fn is_empty(&self) -> bool {
        self.triangle_indices.is_empty()
    }
}

/// Edge selection as (v0, v1) vertex pairs.
#[derive(Clone, Debug)]
pub struct EdgeSelection {
    pub edges: Vec<(u32, u32)>,
}

impl EdgeSelection {
    pub fn new(edges: Vec<(u32, u32)>) -> Self {
        EdgeSelection { edges }
    }
    pub fn is_empty(&self) -> bool {
        self.edges.is_empty()
    }
}

/// Modeling operation configuration.
#[derive(Clone, Debug)]
pub struct ModelingConfig {
    pub tolerance: f32,
    pub auto_smooth: bool,
    pub validate_after: bool,
}

impl Default for ModelingConfig {
    fn default() -> Self {
        ModelingConfig {
            tolerance: 1e-6,
            auto_smooth: true,
            validate_after: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_face_selection() {
        let sel = FaceSelection::new(vec![0, 3, 6]);
        assert!(!sel.is_empty());
    }

    #[test]
    fn test_edge_selection() {
        let sel = EdgeSelection::new(vec![(0, 1), (1, 2)]);
        assert!(!sel.is_empty());
    }

    #[test]
    fn test_modeling_config() {
        let cfg = ModelingConfig::default();
        assert!(cfg.auto_smooth);
    }
}
