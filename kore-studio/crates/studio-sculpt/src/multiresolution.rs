//! Multiresolution mesh hierarchy (Phase 2+).
use crate::Result;
use glam::Vec3;
use studio_core::asset::MeshData;

/// Single LOD level.
#[derive(Clone, Debug)]
pub struct LodLevel {
    pub level: u32,
    pub mesh: MeshData,
    pub parent_mapping: Vec<u32>,
}

impl LodLevel {
    pub fn new(level: u32, mesh: MeshData) -> Result<Self> {
        mesh.validate().map_err(|e| crate::SculptError::MeshValidation(e.to_string()))?;
        Ok(LodLevel { level, mesh, parent_mapping: Vec::new() })
    }
}

/// 10-level multiresolution hierarchy.
#[derive(Clone, Debug)]
pub struct MultiresolutionMesh {
    pub levels: Vec<LodLevel>,
    pub active_level: u32,
}

impl MultiresolutionMesh {
    pub fn new(base_mesh: MeshData) -> Result<Self> {
        base_mesh.validate().map_err(|e| crate::SculptError::MeshValidation(e.to_string()))?;
        let mut levels = Vec::new();
        levels.push(LodLevel::new(0, base_mesh)?);
        Ok(MultiresolutionMesh { levels, active_level: 0 })
    }

    pub fn active_mesh(&self) -> Option<&MeshData> {
        self.levels.get(self.active_level as usize).map(|l| &l.mesh)
    }

    pub fn active_mesh_mut(&mut self) -> Option<&mut MeshData> {
        self.levels.get_mut(self.active_level as usize).map(|l| &mut l.mesh)
    }

    pub fn set_active_level(&mut self, level: u32) -> Result<()> {
        if level >= self.levels.len() as u32 {
            return Err(crate::SculptError::DeformationFailed(
                format!("LOD {} out of range", level),
            ));
        }
        self.active_level = level;
        Ok(())
    }

    pub fn total_vertices(&self) -> usize {
        self.levels.iter().map(|l| l.mesh.positions.len()).sum()
    }

    pub fn total_triangles(&self) -> usize {
        self.levels.iter().map(|l| l.mesh.triangle_count()).sum()
    }
}

/// Dynamic topology remeshing (Phase 2+).
#[derive(Clone, Debug)]
pub struct DynamicTopology {
    pub voxel_resolution: u32,
    pub polygon_density: f32,
}

impl DynamicTopology {
    pub fn new(voxel_resolution: u32, polygon_density: f32) -> Result<Self> {
        if voxel_resolution < 4 || voxel_resolution > 256 {
            return Err(crate::SculptError::InvalidBrush("voxel resolution in [4, 256]".into()));
        }
        if polygon_density <= 0.0 {
            return Err(crate::SculptError::InvalidBrush("polygon density > 0".into()));
        }
        Ok(DynamicTopology { voxel_resolution, polygon_density })
    }

    pub fn remesh_region(&self, _mesh: &MeshData, _region: &[u32]) -> Result<MeshData> {
        Err(crate::SculptError::DeformationFailed(
            "Dynamic topology remeshing not yet implemented".into(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn simple_mesh() -> MeshData {
        MeshData {
            positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            normals: vec![[0.0, 0.0, 1.0]; 3],
            uvs: vec![[0.0, 0.0]; 3],
            indices: vec![0, 1, 2],
        }
    }

    #[test] fn test_lod_level() {
        let lod = LodLevel::new(0, simple_mesh()).unwrap();
        assert_eq!(lod.level, 0);
        assert_eq!(lod.mesh.vertex_count(), 3);
    }

    #[test] fn test_multiresolution() {
        let mr = MultiresolutionMesh::new(simple_mesh()).unwrap();
        assert_eq!(mr.levels.len(), 1);
        assert_eq!(mr.active_level, 0);
        assert_eq!(mr.total_vertices(), 3);
        assert_eq!(mr.total_triangles(), 1);
    }

    #[test] fn test_active_mesh() {
        let mr = MultiresolutionMesh::new(simple_mesh()).unwrap();
        assert!(mr.active_mesh().is_some());
        assert_eq!(mr.active_mesh().unwrap().vertex_count(), 3);
    }

    #[test] fn test_dynamic_topology() {
        assert!(DynamicTopology::new(32, 1.0).is_ok());
        assert!(DynamicTopology::new(2, 1.0).is_err());
        assert!(DynamicTopology::new(32, 0.0).is_err());
    }
}
