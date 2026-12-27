//! Multiresolution mesh hierarchy for sculpting.
//!
//! Implements a 10-level LOD (Level of Detail) hierarchy to support
//! fine-detail sculpting while maintaining interactive performance.
//!
//! **Phase 2+** will implement:
//! - Voxel-based dynamic topology remeshing
//! - Smooth transitions between LOD levels
//! - Displacement map baking from high-res to low-res

use crate::Result;
use glam::Vec3;
use studio_core::asset::MeshData;

/// A single level of detail in the mesh hierarchy.
#[derive(Clone, Debug)]
pub struct LodLevel {
    /// LOD index (0 = high-res, 9 = low-res)
    pub level: u32,
    /// Mesh data at this LOD
    pub mesh: MeshData,
    /// Mapping from this LOD's vertices to parent LOD vertices
    pub parent_mapping: Vec<u32>,
}

impl LodLevel {
    /// Create a new LOD level.
    pub fn new(level: u32, mesh: MeshData) -> Result<Self> {
        mesh.validate().map_err(|e| crate::SculptError::MeshValidation(e.to_string()))?;
        Ok(LodLevel { level, mesh, parent_mapping: Vec::new() })
    }
}

/// Multiresolution mesh hierarchy with 10 LOD levels.
#[derive(Clone, Debug)]
pub struct MultiresolutionMesh {
    /// Levels from high-res (0) to low-res (9)
    pub levels: Vec<LodLevel>,
    /// Current active LOD level for editing
    pub active_level: u32,
}

impl MultiresolutionMesh {
    /// Create a new multiresolution mesh from base geometry.
    pub fn new(base_mesh: MeshData) -> Result<Self> {
        base_mesh.validate().map_err(|e| crate::SculptError::MeshValidation(e.to_string()))?;

        let mut levels = Vec::new();
        levels.push(LodLevel::new(0, base_mesh)?);

        Ok(MultiresolutionMesh { levels, active_level: 0 })
    }

    /// Get the active LOD mesh.
    pub fn active_mesh(&self) -> Option<&MeshData> {
        self.levels.get(self.active_level as usize).map(|l| &l.mesh)
    }

    /// Get the active LOD mesh (mutable).
    pub fn active_mesh_mut(&mut self) -> Option<&mut MeshData> {
        self.levels.get_mut(self.active_level as usize).map(|l| &mut l.mesh)
    }

    /// Set the active LOD level.
    pub fn set_active_level(&mut self, level: u32) -> Result<()> {
        if level >= self.levels.len() as u32 {
            return Err(crate::SculptError::DeformationFailed(format!(
                "LOD level {} out of range (max {})",
                level,
                self.levels.len() - 1
            )));
        }
        self.active_level = level;
        Ok(())
    }

    /// Get vertex count at a specific LOD level.
    pub fn vertex_count(&self, level: u32) -> Option<usize> {
        self.levels
            .get(level as usize)
            .map(|l| l.mesh.positions.len())
    }

    /// Get total vertex count across all levels (memory estimate).
    pub fn total_vertices(&self) -> usize {
        self.levels.iter().map(|l| l.mesh.positions.len()).sum()
    }

    /// Get total triangle count across all levels (memory estimate).
    pub fn total_triangles(&self) -> usize {
        self.levels.iter().map(|l| l.mesh.triangle_count()).sum()
    }
}

/// Voxel-based topology remeshing (Phase 2+).
///
/// This will dynamically adjust mesh topology during sculpting to maintain
/// consistent polygon density and prevent mesh tangling.
#[derive(Clone, Debug)]
pub struct DynamicTopology {
    /// Voxel grid resolution per dimension
    pub voxel_resolution: u32,
    /// Target polygon density (polygons per unit volume)
    pub polygon_density: f32,
}

impl DynamicTopology {
    /// Create a new dynamic topology remesher.
    pub fn new(voxel_resolution: u32, polygon_density: f32) -> Result<Self> {
        if voxel_resolution < 4 || voxel_resolution > 256 {
            return Err(crate::SculptError::InvalidBrush(
                "voxel resolution must be in range [4, 256]".into(),
            ));
        }
        if polygon_density <= 0.0 {
            return Err(crate::SculptError::InvalidBrush(
                "polygon density must be > 0".into(),
            ));
        }
        Ok(DynamicTopology { voxel_resolution, polygon_density })
    }

    /// Remesh geometry in a region (Phase 2+).
    /// Will be implemented in Weeks 2-3.
    pub fn remesh_region(&self, _mesh: &MeshData, _region: &[u32]) -> Result<MeshData> {
        // TODO: Implement voxel-based remeshing
        Err(crate::SculptError::DeformationFailed(
            "Dynamic topology remeshing not yet implemented".into(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_simple_mesh() -> MeshData {
        MeshData {
            positions: vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
            ],
            normals: vec![[0.0, 0.0, 1.0]; 3],
            uvs: vec![[0.0, 0.0]; 3],
            indices: vec![0, 1, 2],
        }
    }

    #[test]
    fn test_lod_level_creation() {
        let mesh = create_simple_mesh();
        let lod = LodLevel::new(0, mesh).unwrap();
        assert_eq!(lod.level, 0);
        assert_eq!(lod.mesh.vertex_count(), 3);
    }

    #[test]
    fn test_multiresolution_mesh_creation() {
        let mesh = create_simple_mesh();
        let mr = MultiresolutionMesh::new(mesh).unwrap();
        assert_eq!(mr.levels.len(), 1);
        assert_eq!(mr.active_level, 0);
        assert_eq!(mr.total_vertices(), 3);
        assert_eq!(mr.total_triangles(), 1);
    }

    #[test]
    fn test_active_lod_access() {
        let mesh = create_simple_mesh();
        let mut mr = MultiresolutionMesh::new(mesh).unwrap();

        let active = mr.active_mesh();
        assert!(active.is_some());
        assert_eq!(active.unwrap().vertex_count(), 3);

        // Cannot set level 1 (doesn't exist)
        assert!(mr.set_active_level(1).is_err());
    }

    #[test]
    fn test_dynamic_topology_validation() {
        // Valid parameters
        assert!(DynamicTopology::new(32, 1.0).is_ok());

        // Invalid resolution
        assert!(DynamicTopology::new(2, 1.0).is_err());
        assert!(DynamicTopology::new(300, 1.0).is_err());

        // Invalid density
        assert!(DynamicTopology::new(32, 0.0).is_err());
        assert!(DynamicTopology::new(32, -1.0).is_err());
    }

    #[test]
    fn test_mesh_validation_in_lod() {
        let invalid_mesh = MeshData {
            positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0]],
            normals: vec![[0.0, 0.0, 1.0]],  // Wrong count!
            uvs: vec![[0.0, 0.0]],
            indices: vec![0, 1],
        };

        assert!(LodLevel::new(0, invalid_mesh).is_err());
    }
}
