//! Core mesh deformation engine for sculpting.
//!
//! Vertex position updates, normal recalculation, and state management.

use crate::Result;
use glam::Vec3;
use studio_core::asset::MeshData;

/// Deformation state tracking vertex changes.
#[derive(Clone, Debug)]
pub struct DeformationState {
    pub original_positions: Vec<[f32; 3]>,
    pub current_positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub indices: Vec<u32>,
    pub uvs: Vec<[f32; 2]>,
    pub modified_vertices: Vec<bool>,
    pub frame: u32,
}

impl DeformationState {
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

    pub fn vertex_count(&self) -> usize {
        self.current_positions.len()
    }

    pub fn mark_modified(&mut self, v: u32) {
        if (v as usize) < self.modified_vertices.len() {
            self.modified_vertices[v as usize] = true;
        }
    }

    pub fn get_modified(&self) -> Vec<u32> {
        self.modified_vertices
            .iter()
            .enumerate()
            .filter_map(|(i, &m)| if m { Some(i as u32) } else { None })
            .collect()
    }
}

/// Main mesh deformer.
#[derive(Clone, Debug)]
pub struct MeshDeformer {
    state: DeformationState,
}

impl MeshDeformer {
    pub fn new(mesh: &MeshData) -> Result<Self> {
        let state = DeformationState::from_mesh(mesh)?;
        Ok(MeshDeformer { state })
    }

    pub fn state(&self) -> &DeformationState {
        &self.state
    }

    pub fn state_mut(&mut self) -> &mut DeformationState {
        &mut self.state
    }

    pub fn set_vertex_position(&mut self, v: u32, pos: Vec3) -> Result<()> {
        let idx = v as usize;
        if idx >= self.state.current_positions.len() {
            return Err(crate::SculptError::DeformationFailed(format!("vertex {} out of range", v)));
        }
        self.state.current_positions[idx] = pos.to_array();
        self.state.mark_modified(v);
        Ok(())
    }

    pub fn move_vertex(&mut self, v: u32, delta: Vec3) -> Result<()> {
        let idx = v as usize;
        if idx >= self.state.current_positions.len() {
            return Err(crate::SculptError::DeformationFailed(format!("vertex {} out of range", v)));
        }
        let pos = Vec3::from(self.state.current_positions[idx]);
        self.set_vertex_position(v, pos + delta)
    }

    pub fn recompute_normals(&mut self) {
        let n_verts = self.state.current_positions.len();
        let mut normal_acc = vec![Vec3::ZERO; n_verts];
        for t in self.state.indices.chunks_exact(3) {
            let p0 = Vec3::from(self.state.current_positions[t[0] as usize]);
            let p1 = Vec3::from(self.state.current_positions[t[1] as usize]);
            let p2 = Vec3::from(self.state.current_positions[t[2] as usize]);
            let face_normal = (p1 - p0).cross(p2 - p0);
            for &i in &t[..] {
                normal_acc[i as usize] += face_normal;
            }
        }
        for (i, norm) in normal_acc.into_iter().enumerate() {
            self.state.normals[i] = norm.try_normalize().unwrap_or(Vec3::Y).to_array();
        }
    }

    pub fn find_vertices_in_radius(&self, center: Vec3, radius: f32) -> Vec<u32> {
        let radius_sq = radius * radius;
        self.state
            .current_positions
            .iter()
            .enumerate()
            .filter_map(|(i, pos)| {
                let v_pos = Vec3::from(*pos);
                if (v_pos - center).length_squared() <= radius_sq {
                    Some(i as u32)
                } else {
                    None
                }
            })
            .collect()
    }

    pub fn export_mesh(&self) -> MeshData {
        MeshData {
            positions: self.state.current_positions.clone(),
            normals: self.state.normals.clone(),
            uvs: self.state.uvs.clone(),
            indices: self.state.indices.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_deformation_state() {
        let mesh = MeshData {
            positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            normals: vec![[0.0, 0.0, 1.0]; 3],
            uvs: vec![[0.0, 0.0]; 3],
            indices: vec![0, 1, 2],
        };
        let state = DeformationState::from_mesh(&mesh).unwrap();
        assert_eq!(state.vertex_count(), 3);
    }

    #[test]
    fn test_vertex_movement() {
        let mesh = MeshData {
            positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            normals: vec![[0.0, 0.0, 1.0]; 3],
            uvs: vec![[0.0, 0.0]; 3],
            indices: vec![0, 1, 2],
        };
        let mut deformer = MeshDeformer::new(&mesh).unwrap();
        deformer.move_vertex(0, Vec3::new(0.5, 0.0, 0.0)).unwrap();
        let pos = Vec3::from(deformer.state().current_positions[0]);
        assert!((pos - Vec3::new(0.5, 0.0, 0.0)).length() < 0.001);
    }

    #[test]
    fn test_find_vertices_in_radius() {
        let mesh = MeshData {
            positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [2.0, 0.0, 0.0], [5.0, 0.0, 0.0]],
            normals: vec![[0.0, 0.0, 1.0]; 4],
            uvs: vec![[0.0, 0.0]; 4],
            indices: vec![0, 1, 2],
        };
        let deformer = MeshDeformer::new(&mesh).unwrap();
        let nearby = deformer.find_vertices_in_radius(Vec3::new(0.5, 0.0, 0.0), 1.5);
        assert!(nearby.contains(&0));
        assert!(nearby.contains(&1));
        assert!(nearby.contains(&2));
        assert!(!nearby.contains(&3));
    }
}
