//! Core mesh deformation infrastructure for sculpting.
//!
//! Handles vertex position updates, normal recalculation, and state management
//! for real-time mesh manipulation.

use crate::Result;
use glam::Vec3;
use std::sync::Arc;
use studio_core::asset::MeshData;

/// Represents the deformation state of a mesh during sculpting.
#[derive(Clone, Debug)]
pub struct DeformationState {
    /// Original mesh positions (for undo/redo and LOD transitions)
    pub original_positions: Vec<[f32; 3]>,
    /// Current deformed positions
    pub current_positions: Vec<[f32; 3]>,
    /// Recomputed normals after deformation
    pub normals: Vec<[f32; 3]>,
    /// Triangle indices (unchanged during sculpting)
    pub indices: Vec<u32>,
    /// UV coordinates (unchanged during sculpting)
    pub uvs: Vec<[f32; 2]>,
    /// Track which vertices were modified in this stroke
    pub modified_vertices: Vec<bool>,
    /// Frame number for timing purposes
    pub frame: u32,
}

impl DeformationState {
    /// Create a new deformation state from mesh data.
    pub fn from_mesh(mesh: &MeshData) -> crate::Result<Self> {
        mesh.validate().map_err(|e| crate::SculptError::MeshValidation(e.to_string()))?;

        Ok(DeformationState {
            original_positions: mesh.positions.clone(),
            current_positions: mesh.positions.clone(),
            normals: mesh.normals.clone(),
            indices: mesh.indices.clone(),
            uvs: mesh.uvs.clone(),
            modified_vertices: vec![false; mesh.positions.len()],
            frame: 0,
        })
    }

    /// Get vertex count.
    pub fn vertex_count(&self) -> usize {
        self.current_positions.len()
    }

    /// Mark a vertex as modified.
    pub fn mark_modified(&mut self, vertex_id: u32) {
        if (vertex_id as usize) < self.modified_vertices.len() {
            self.modified_vertices[vertex_id as usize] = true;
        }
    }

    /// Mark multiple vertices as modified.
    pub fn mark_modified_batch(&mut self, vertices: &[u32]) {
        for &v in vertices {
            if (v as usize) < self.modified_vertices.len() {
                self.modified_vertices[v as usize] = true;
            }
        }
    }

    /// Reset modification tracking for next frame.
    pub fn reset_modifications(&mut self) {
        self.modified_vertices.fill(false);
        self.frame = self.frame.wrapping_add(1);
    }

    /// Get all modified vertices this frame.
    pub fn get_modified(&self) -> Vec<u32> {
        self.modified_vertices
            .iter()
            .enumerate()
            .filter_map(|(i, &modified)| if modified { Some(i as u32) } else { None })
            .collect()
    }
}

/// Main mesh deformation engine.
#[derive(Clone, Debug)]
pub struct MeshDeformer {
    state: DeformationState,
}

impl MeshDeformer {
    /// Create a new deformer from mesh data.
    pub fn new(mesh: &MeshData) -> Result<Self> {
        let state = DeformationState::from_mesh(mesh)?;
        Ok(MeshDeformer { state })
    }

    /// Get current deformation state.
    pub fn state(&self) -> &DeformationState {
        &self.state
    }

    /// Get mutable deformation state.
    pub fn state_mut(&mut self) -> &mut DeformationState {
        &mut self.state
    }

    /// Update a single vertex position.
    pub fn set_vertex_position(&mut self, vertex_id: u32, pos: Vec3) -> Result<()> {
        let idx = vertex_id as usize;
        if idx >= self.state.current_positions.len() {
            return Err(crate::SculptError::DeformationFailed(format!(
                "vertex index {} out of range",
                vertex_id
            )));
        }
        self.state.current_positions[idx] = pos.to_array();
        self.state.mark_modified(vertex_id);
        Ok(())
    }

    /// Move a vertex by a delta.
    pub fn move_vertex(&mut self, vertex_id: u32, delta: Vec3) -> Result<()> {
        let idx = vertex_id as usize;
        if idx >= self.state.current_positions.len() {
            return Err(crate::SculptError::DeformationFailed(format!(
                "vertex index {} out of range",
                vertex_id
            )));
        }
        let pos = Vec3::from(self.state.current_positions[idx]);
        self.set_vertex_position(vertex_id, pos + delta)
    }

    /// Recompute normals for all faces using area-weighted averaging.
    pub fn recompute_normals(&mut self) {
        let n_verts = self.state.current_positions.len();
        let mut normal_acc = vec![Vec3::ZERO; n_verts];

        // Accumulate area-weighted normals per vertex
        for t in self.state.indices.chunks_exact(3) {
            let p0 = Vec3::from(self.state.current_positions[t[0] as usize]);
            let p1 = Vec3::from(self.state.current_positions[t[1] as usize]);
            let p2 = Vec3::from(self.state.current_positions[t[2] as usize]);

            // Face normal (unnormalized, its magnitude is twice the triangle area)
            let edge1 = p1 - p0;
            let edge2 = p2 - p0;
            let face_normal = edge1.cross(edge2);

            // Add to each vertex
            for &i in &t[..] {
                normal_acc[i as usize] += face_normal;
            }
        }

        // Normalize all normals
        for (i, norm) in normal_acc.into_iter().enumerate() {
            self.state.normals[i] = norm.try_normalize().unwrap_or(Vec3::Y).to_array();
        }
    }

    /// Recompute normals only for modified vertices and neighboring vertices.
    pub fn recompute_normals_local(&mut self) {
        let modified = self.state.get_modified();
        if modified.is_empty() {
            return;
        }

        let mut vertices_to_update = modified.clone();

        // Add neighbors of modified vertices
        for &v in &modified {
            for chunk in self.state.indices.chunks_exact(3) {
                for &idx in chunk {
                    if idx == v {
                        vertices_to_update.extend(chunk);
                        break;
                    }
                }
            }
        }

        vertices_to_update.sort_unstable();
        vertices_to_update.dedup();

        // Reset normals for affected vertices
        for &v in &vertices_to_update {
            self.state.normals[v as usize] = [0.0, 0.0, 0.0];
        }

        // Accumulate face normals
        for t in self.state.indices.chunks_exact(3) {
            let any_modified = t.iter().any(|i| vertices_to_update.binary_search(i).is_ok());
            if !any_modified {
                continue;
            }

            let p0 = Vec3::from(self.state.current_positions[t[0] as usize]);
            let p1 = Vec3::from(self.state.current_positions[t[1] as usize]);
            let p2 = Vec3::from(self.state.current_positions[t[2] as usize]);

            let edge1 = p1 - p0;
            let edge2 = p2 - p0;
            let face_normal = edge1.cross(edge2);

            for &i in t {
                if vertices_to_update.binary_search(&i).is_ok() {
                    let norm = Vec3::from(self.state.normals[i as usize]);
                    self.state.normals[i as usize] = (norm + face_normal).to_array();
                }
            }
        }

        // Normalize
        for &v in &vertices_to_update {
            let norm = Vec3::from(self.state.normals[v as usize]);
            self.state.normals[v as usize] = norm.try_normalize().unwrap_or(Vec3::Y).to_array();
        }
    }

    /// Export deformed mesh as MeshData.
    pub fn export_mesh(&self) -> MeshData {
        MeshData {
            positions: self.state.current_positions.clone(),
            normals: self.state.normals.clone(),
            uvs: self.state.uvs.clone(),
            indices: self.state.indices.clone(),
        }
    }

    /// Reset to original mesh.
    pub fn reset(&mut self) {
        self.state.current_positions = self.state.original_positions.clone();
        self.state.modified_vertices.fill(false);
        // Recompute normals to match original
        self.recompute_normals();
    }

    /// Get vertices within a sphere at world position.
    pub fn find_vertices_in_radius(&self, center: Vec3, radius: f32) -> Vec<u32> {
        let radius_sq = radius * radius;
        self.state
            .current_positions
            .iter()
            .enumerate()
            .filter_map(|(i, pos)| {
                let v_pos = Vec3::from(*pos);
                let dist_sq = (v_pos - center).length_squared();
                if dist_sq <= radius_sq {
                    Some(i as u32)
                } else {
                    None
                }
            })
            .collect()
    }

    /// Smooth vertices: average vertex position with neighbors.
    pub fn smooth_vertices(&mut self, vertices: &[u32], strength: f32) -> Result<()> {
        if strength <= 0.0 || strength > 1.0 {
            return Err(crate::SculptError::InvalidBrush(
                "smooth strength must be in range (0, 1]".into(),
            ));
        }

        // Build vertex adjacency
        let mut neighbors: Vec<Vec<usize>> = vec![Vec::new(); self.state.vertex_count()];

        for chunk in self.state.indices.chunks_exact(3) {
            for i in 0..3 {
                for j in 0..3 {
                    if i != j {
                        neighbors[chunk[i] as usize].push(chunk[j] as usize);
                    }
                }
            }
        }

        // Deduplicate and sort neighbors
        for n in &mut neighbors {
            n.sort_unstable();
            n.dedup();
        }

        // Apply smoothing
        let mut new_positions = self.state.current_positions.clone();
        for &v in vertices {
            let v_idx = v as usize;
            if v_idx >= self.state.vertex_count() {
                continue;
            }

            let neighbors_of_v = &neighbors[v_idx];
            if neighbors_of_v.is_empty() {
                continue;
            }

            let mut avg = Vec3::ZERO;
            for &n_idx in neighbors_of_v {
                avg += Vec3::from(self.state.current_positions[n_idx]);
            }
            avg /= neighbors_of_v.len() as f32;

            let old_pos = Vec3::from(self.state.current_positions[v_idx]);
            let smoothed = old_pos.lerp(avg, strength);
            new_positions[v_idx] = smoothed.to_array();
            self.state.mark_modified(v);
        }

        self.state.current_positions = new_positions;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_deformation_state_creation() {
        let mesh = MeshData {
            positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            normals: vec![[0.0, 0.0, 1.0], [0.0, 0.0, 1.0], [0.0, 0.0, 1.0]],
            uvs: vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]],
            indices: vec![0, 1, 2],
        };

        let state = DeformationState::from_mesh(&mesh).unwrap();
        assert_eq!(state.vertex_count(), 3);
        assert_eq!(state.modified_vertices.len(), 3);
    }

    #[test]
    fn test_vertex_modification_tracking() {
        let mesh = MeshData {
            positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            normals: vec![[0.0, 0.0, 1.0], [0.0, 0.0, 1.0], [0.0, 0.0, 1.0]],
            uvs: vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]],
            indices: vec![0, 1, 2],
        };

        let mut state = DeformationState::from_mesh(&mesh).unwrap();
        assert_eq!(state.get_modified().len(), 0);

        state.mark_modified(0);
        assert_eq!(state.get_modified(), vec![0]);

        state.mark_modified(2);
        assert_eq!(state.get_modified().len(), 2);
    }

    #[test]
    fn test_mesh_deformer_basic() {
        let mesh = MeshData {
            positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            normals: vec![[0.0, 0.0, 1.0], [0.0, 0.0, 1.0], [0.0, 0.0, 1.0]],
            uvs: vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]],
            indices: vec![0, 1, 2],
        };

        let mut deformer = MeshDeformer::new(&mesh).unwrap();

        // Test vertex movement
        deformer.move_vertex(0, Vec3::new(0.5, 0.0, 0.0)).unwrap();
        let pos = Vec3::from(deformer.state().current_positions[0]);
        assert!((pos - Vec3::new(0.5, 0.0, 0.0)).length() < 0.001);
    }

    #[test]
    fn test_find_vertices_in_radius() {
        let mesh = MeshData {
            positions: vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [2.0, 0.0, 0.0],
                [5.0, 0.0, 0.0],
            ],
            normals: vec![[0.0, 0.0, 1.0]; 4],
            uvs: vec![[0.0, 0.0]; 4],
            indices: vec![0, 1, 2],
        };

        let deformer = MeshDeformer::new(&mesh).unwrap();
        let nearby = deformer.find_vertices_in_radius(Vec3::new(0.5, 0.0, 0.0), 1.5);

        // Should find vertices 0, 1, 2 but not 3
        assert!(nearby.contains(&0));
        assert!(nearby.contains(&1));
        assert!(nearby.contains(&2));
        assert!(!nearby.contains(&3));
    }
}
