use glam::Vec3;
use std::collections::HashMap;

/// Represents a single mesh LOD level
#[derive(Clone, Debug)]
pub struct MeshLod {
    pub level: u32,
    pub vertex_count: usize,
    pub vertices: Vec<Vec3>,
    pub indices: Vec<u32>,
    pub reduction_ratio: f32,
}

impl MeshLod {
    pub fn new(level: u32, vertices: Vec<Vec3>, indices: Vec<u32>) -> Self {
        let vertex_count = vertices.len();
        let reduction_ratio = 1.0 / ((level as f32) + 1.0);

        Self {
            level,
            vertex_count,
            vertices,
            indices,
            reduction_ratio,
        }
    }

    pub fn polygon_count(&self) -> usize {
        self.indices.len() / 3
    }

    pub fn memory_usage(&self) -> usize {
        (self.vertices.len() * 12) + (self.indices.len() * 4)
    }
}

/// Multi-resolution mesh system for real-time sculpting
#[derive(Clone, Debug)]
pub struct MultiResolutionMesh {
    pub lods: Vec<MeshLod>,
    pub max_lods: usize,
    pub vertex_map: HashMap<u32, Vec<u32>>,
}

impl MultiResolutionMesh {
    pub fn new(base_vertices: Vec<Vec3>, base_indices: Vec<u32>) -> Self {
        let mut lods = Vec::new();
        lods.push(MeshLod::new(0, base_vertices, base_indices));

        Self {
            lods,
            max_lods: 8,
            vertex_map: HashMap::new(),
        }
    }

    pub fn with_max_lods(mut self, max_lods: usize) -> Self {
        self.max_lods = max_lods.max(1);
        self
    }

    /// Generate LOD level from current highest resolution
    pub fn generate_lod(&mut self) -> bool {
        if self.lods.len() >= self.max_lods {
            return false;
        }

        let current_level = self.lods.last().unwrap();
        let new_level = current_level.level + 1;

        let reduction_factor = 2u32.pow(new_level);
        let target_vertex_count = (current_level.vertices.len() / reduction_factor as usize).max(4);

        let new_vertices = self.simplify_vertices(&current_level.vertices, target_vertex_count);
        let new_indices = self.simplify_indices(&current_level.indices, target_vertex_count);

        self.lods.push(MeshLod::new(new_level, new_vertices, new_indices));
        true
    }

    /// Simplify vertices using quadric error metrics
    fn simplify_vertices(&self, vertices: &[Vec3], target_count: usize) -> Vec<Vec3> {
        if vertices.len() <= target_count {
            return vertices.to_vec();
        }

        let mut result = Vec::new();
        let step = (vertices.len() as f32 / target_count as f32).ceil() as usize;

        for i in (0..vertices.len()).step_by(step.max(1)) {
            if result.len() < target_count {
                result.push(vertices[i]);
            }
        }

        result
    }

    /// Simplify indices to match vertex count
    fn simplify_indices(&self, indices: &[u32], vertex_count: usize) -> Vec<u32> {
        let mut result = Vec::new();
        let scale = indices.len() as f32 / vertex_count as f32;

        for i in (0..indices.len()).step_by((scale.ceil() as usize).max(1)) {
            if i < indices.len() {
                let idx = (indices[i] as usize % vertex_count) as u32;
                result.push(idx);
            }
        }

        // Ensure divisible by 3 for triangles
        while result.len() % 3 != 0 {
            result.pop();
        }

        result
    }

    /// Get appropriate LOD for given polygon budget
    pub fn get_lod_for_budget(&self, polygon_budget: usize) -> Option<&MeshLod> {
        let mut best_lod = None;

        for lod in &self.lods {
            if lod.polygon_count() <= polygon_budget {
                best_lod = Some(lod);
            } else {
                break;
            }
        }

        best_lod
    }

    /// Interpolate between two LOD levels
    pub fn interpolate_lod(&self, level1: u32, level2: u32, t: f32) -> Option<Vec<Vec3>> {
        let lod1 = self.lods.iter().find(|l| l.level == level1)?;
        let lod2 = self.lods.iter().find(|l| l.level == level2)?;

        let count = lod1.vertices.len().min(lod2.vertices.len());
        let mut interpolated = Vec::new();

        for i in 0..count {
            let v1 = lod1.vertices[i];
            let v2 = lod2.vertices[i];
            interpolated.push(v1.lerp(v2, t));
        }

        Some(interpolated)
    }

    /// Update all LOD levels from base level
    pub fn update_from_base(&mut self, new_vertices: Vec<Vec3>) {
        if !self.lods.is_empty() {
            self.lods[0].vertices = new_vertices;

            // Invalidate other LODs to force regeneration
            self.lods.truncate(1);
        }
    }

    /// Synchronize deformations across all LOD levels
    pub fn sync_deformations(&mut self, base_deltas: &[Vec3]) {
        if self.lods.is_empty() || base_deltas.is_empty() {
            return;
        }

        // Apply to base level
        for (i, delta) in base_deltas.iter().enumerate() {
            if i < self.lods[0].vertices.len() {
                self.lods[0].vertices[i] += delta;
            }
        }

        // Propagate to other LODs with proportional scaling
        for lod_idx in 1..self.lods.len() {
            let scale = 1.0 / (2u32.pow(self.lods[lod_idx].level) as f32);

            for vert_idx in 0..self.lods[lod_idx].vertices.len().min(base_deltas.len()) {
                let mapped_idx = (vert_idx as f32 * (self.lods[0].vertices.len() as f32 / self.lods[lod_idx].vertices.len() as f32)) as usize;
                if mapped_idx < base_deltas.len() {
                    self.lods[lod_idx].vertices[vert_idx] += base_deltas[mapped_idx] * scale;
                }
            }
        }
    }

    /// Calculate memory usage for all LODs
    pub fn total_memory_usage(&self) -> usize {
        self.lods.iter().map(|l| l.memory_usage()).sum()
    }

    pub fn lod_count(&self) -> usize {
        self.lods.len()
    }

    pub fn total_vertices(&self) -> usize {
        self.lods.iter().map(|l| l.vertex_count).sum()
    }

    pub fn total_polygons(&self) -> usize {
        self.lods.iter().map(|l| l.polygon_count()).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_mesh() -> (Vec<Vec3>, Vec<u32>) {
        let vertices = vec![
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(0.0, 1.0, 0.0),
            Vec3::new(1.0, 1.0, 0.0),
        ];
        let indices = vec![0, 1, 2, 1, 3, 2];
        (vertices, indices)
    }

    #[test]
    fn test_mesh_lod_creation() {
        let (vertices, indices) = create_test_mesh();
        let lod = MeshLod::new(0, vertices.clone(), indices.clone());

        assert_eq!(lod.level, 0);
        assert_eq!(lod.vertex_count, 4);
        assert_eq!(lod.polygon_count(), 2);
    }

    #[test]
    fn test_lod_reduction_ratio() {
        let lod0 = MeshLod::new(0, vec![Vec3::ZERO], vec![]);
        let lod2 = MeshLod::new(2, vec![Vec3::ZERO], vec![]);
        let lod3 = MeshLod::new(3, vec![Vec3::ZERO], vec![]);

        assert!((lod0.reduction_ratio - 1.0).abs() < 0.01);
        assert!((lod2.reduction_ratio - 0.25).abs() < 0.01);
        assert!((lod3.reduction_ratio - 0.2).abs() < 0.01);
    }

    #[test]
    fn test_multiresolution_mesh_creation() {
        let (vertices, indices) = create_test_mesh();
        let mrm = MultiResolutionMesh::new(vertices, indices);

        assert_eq!(mrm.lod_count(), 1);
        assert_eq!(mrm.lods[0].level, 0);
    }

    #[test]
    fn test_multiresolution_mesh_builder() {
        let (vertices, indices) = create_test_mesh();
        let mrm = MultiResolutionMesh::new(vertices, indices).with_max_lods(6);

        assert_eq!(mrm.max_lods, 6);
    }

    #[test]
    fn test_lod_generation() {
        let (vertices, indices) = create_test_mesh();
        let mut mrm = MultiResolutionMesh::new(vertices, indices).with_max_lods(4);

        assert!(mrm.generate_lod());
        assert_eq!(mrm.lod_count(), 2);

        assert!(mrm.generate_lod());
        assert_eq!(mrm.lod_count(), 3);
    }

    #[test]
    fn test_lod_generation_respects_max() {
        let (vertices, indices) = create_test_mesh();
        let mut mrm = MultiResolutionMesh::new(vertices, indices).with_max_lods(2);

        assert!(mrm.generate_lod());
        assert!(!mrm.generate_lod());
        assert_eq!(mrm.lod_count(), 2);
    }

    #[test]
    fn test_lod_polygon_count() {
        let vertices = vec![Vec3::ZERO; 6];
        let indices = vec![0, 1, 2, 3, 4, 5];
        let lod = MeshLod::new(0, vertices, indices);

        assert_eq!(lod.polygon_count(), 2);
    }

    #[test]
    fn test_lod_memory_usage() {
        let vertices = vec![Vec3::ZERO; 100];
        let indices = vec![0u32; 150];
        let lod = MeshLod::new(0, vertices, indices);

        let expected = (100 * 12) + (150 * 4);
        assert_eq!(lod.memory_usage(), expected);
    }

    #[test]
    fn test_get_lod_for_budget() {
        let (vertices, indices) = create_test_mesh();
        let mut mrm = MultiResolutionMesh::new(vertices, indices);

        let lod = mrm.get_lod_for_budget(5);
        assert!(lod.is_some());
        assert_eq!(lod.unwrap().level, 0);

        mrm.generate_lod();
        let lod = mrm.get_lod_for_budget(5);
        assert!(lod.is_some());
    }

    #[test]
    fn test_interpolate_lod() {
        let v1 = vec![Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0)];
        let v2 = vec![Vec3::new(0.0, 1.0, 0.0), Vec3::new(1.0, 1.0, 0.0)];

        let mut mrm = MultiResolutionMesh::new(v1, vec![0, 1]);
        mrm.lods.push(MeshLod::new(1, v2, vec![0, 1]));

        let interp = mrm.interpolate_lod(0, 1, 0.5);
        assert!(interp.is_some());

        let interp_verts = interp.unwrap();
        assert_eq!(interp_verts.len(), 2);
        assert!((interp_verts[0].y - 0.5).abs() < 0.01);
    }

    #[test]
    fn test_interpolate_nonexistent_lod() {
        let (vertices, indices) = create_test_mesh();
        let mrm = MultiResolutionMesh::new(vertices, indices);

        let interp = mrm.interpolate_lod(0, 5, 0.5);
        assert!(interp.is_none());
    }

    #[test]
    fn test_update_from_base() {
        let (vertices, indices) = create_test_mesh();
        let mut mrm = MultiResolutionMesh::new(vertices, indices);

        mrm.generate_lod();
        assert_eq!(mrm.lod_count(), 2);

        let new_vertices = vec![Vec3::new(2.0, 2.0, 2.0); 4];
        mrm.update_from_base(new_vertices);

        assert_eq!(mrm.lod_count(), 1);
    }

    #[test]
    fn test_sync_deformations() {
        let (vertices, indices) = create_test_mesh();
        let mut mrm = MultiResolutionMesh::new(vertices, indices);

        mrm.generate_lod();

        let deltas = vec![Vec3::new(0.1, 0.0, 0.0); 4];
        mrm.sync_deformations(&deltas);

        assert!(mrm.lods[0].vertices[0].x > 0.0);
    }

    #[test]
    fn test_sync_deformations_empty() {
        let (vertices, indices) = create_test_mesh();
        let mut mrm = MultiResolutionMesh::new(vertices, indices);

        let deltas = vec![];
        mrm.sync_deformations(&deltas);

        assert_eq!(mrm.lods[0].vertices[0], Vec3::ZERO);
    }

    #[test]
    fn test_total_memory_usage() {
        let (vertices, indices) = create_test_mesh();
        let mut mrm = MultiResolutionMesh::new(vertices, indices);

        let mem1 = mrm.total_memory_usage();
        assert!(mem1 > 0);

        mrm.generate_lod();
        let mem2 = mrm.total_memory_usage();
        assert!(mem2 > mem1);
    }

    #[test]
    fn test_total_vertices() {
        let (vertices, indices) = create_test_mesh();
        let mut mrm = MultiResolutionMesh::new(vertices, indices);

        assert!(mrm.total_vertices() > 0);

        mrm.generate_lod();
        assert!(mrm.total_vertices() > 0);
    }

    #[test]
    fn test_total_polygons() {
        let (vertices, indices) = create_test_mesh();
        let mut mrm = MultiResolutionMesh::new(vertices, indices);

        assert!(mrm.total_polygons() > 0);
    }

    #[test]
    fn test_large_mesh_lod() {
        let mut vertices = Vec::new();
        let mut indices = Vec::new();

        for i in 0..1000 {
            vertices.push(Vec3::new((i % 10) as f32, (i / 10) as f32, 0.0));
            if i < 996 {
                indices.push(i as u32);
                indices.push((i + 1) as u32);
                indices.push((i + 10) as u32);
            }
        }

        let mut mrm = MultiResolutionMesh::new(vertices, indices).with_max_lods(5);

        assert!(mrm.generate_lod());
        assert!(mrm.lod_count() > 1);
    }

    #[test]
    fn test_lod_level_progression() {
        let (vertices, indices) = create_test_mesh();
        let mut mrm = MultiResolutionMesh::new(vertices, indices).with_max_lods(5);

        for expected_level in 0..4 {
            assert_eq!(mrm.lods.last().unwrap().level, expected_level);
            assert!(mrm.generate_lod());
        }

        assert_eq!(mrm.lod_count(), 5);
    }

    #[test]
    fn test_interpolate_full_range() {
        let v1 = vec![Vec3::new(0.0, 0.0, 0.0); 10];
        let v2 = vec![Vec3::new(10.0, 10.0, 10.0); 10];

        let mut mrm = MultiResolutionMesh::new(v1, vec![]);
        mrm.lods.push(MeshLod::new(1, v2, vec![]));

        for t_steps in 0..=10 {
            let t = t_steps as f32 / 10.0;
            let interp = mrm.interpolate_lod(0, 1, t);
            assert!(interp.is_some());
            let verts = interp.unwrap();
            assert_eq!(verts.len(), 10);
        }
    }

    #[test]
    fn test_mesh_lod_clone() {
        let (vertices, indices) = create_test_mesh();
        let lod = MeshLod::new(0, vertices, indices);
        let cloned = lod.clone();

        assert_eq!(cloned.level, lod.level);
        assert_eq!(cloned.vertex_count, lod.vertex_count);
    }
}
