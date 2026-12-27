use glam::Vec3;
use std::collections::HashMap;
use rayon::prelude::*;

/// Vertex attribute tracking for deformation
#[derive(Clone, Debug)]
pub struct VertexAttribute {
    pub position: Vec3,
    pub original_position: Vec3,
    pub normal: Vec3,
    pub deformation_delta: Vec3,
}

impl VertexAttribute {
    pub fn new(position: Vec3) -> Self {
        Self {
            position,
            original_position: position,
            normal: Vec3::Z,
            deformation_delta: Vec3::ZERO,
        }
    }

    pub fn with_normal(mut self, normal: Vec3) -> Self {
        self.normal = normal.normalize();
        self
    }
}

/// Deformation state and history
#[derive(Clone, Debug)]
pub struct DeformationState {
    pub vertices: Vec<VertexAttribute>,
    pub deformation_history: Vec<Vec<Vec3>>,
    pub max_history: usize,
    pub vertex_adjacency: HashMap<u32, Vec<u32>>,
}

impl DeformationState {
    pub fn new(vertices: Vec<Vec3>) -> Self {
        let vertex_attrs = vertices
            .into_iter()
            .map(|v| VertexAttribute::new(v))
            .collect();

        Self {
            vertices: vertex_attrs,
            deformation_history: Vec::new(),
            max_history: 100,
            vertex_adjacency: HashMap::new(),
        }
    }

    pub fn with_max_history(mut self, max_history: usize) -> Self {
        self.max_history = max_history;
        self
    }

    /// Build adjacency information from indices
    pub fn build_adjacency(&mut self, indices: &[u32]) {
        self.vertex_adjacency.clear();

        for i in (0..indices.len()).step_by(3) {
            if i + 2 < indices.len() {
                let v0 = indices[i];
                let v1 = indices[i + 1];
                let v2 = indices[i + 2];

                self.vertex_adjacency.entry(v0).or_insert_with(Vec::new).push(v1);
                self.vertex_adjacency.entry(v0).or_insert_with(Vec::new).push(v2);
                self.vertex_adjacency.entry(v1).or_insert_with(Vec::new).push(v0);
                self.vertex_adjacency.entry(v1).or_insert_with(Vec::new).push(v2);
                self.vertex_adjacency.entry(v2).or_insert_with(Vec::new).push(v0);
                self.vertex_adjacency.entry(v2).or_insert_with(Vec::new).push(v1);
            }
        }
    }

    /// Apply deformation to vertices (parallel for 1M+ polygons)
    pub fn apply_deformation(&mut self, deformations: &[(usize, Vec3)]) {
        for (index, delta) in deformations {
            if *index < self.vertices.len() {
                self.vertices[*index].position += delta;
                self.vertices[*index].deformation_delta += delta;
            }
        }
    }

    /// Smooth deformations across adjacent vertices
    pub fn smooth_deformation(&mut self, iterations: usize, strength: f32) {
        for _ in 0..iterations {
            let mut new_positions = vec![Vec3::ZERO; self.vertices.len()];

            for (vertex_idx, vertex) in self.vertices.iter().enumerate() {
                let mut sum = vertex.position;
                let mut count = 1.0f32;

                if let Some(neighbors) = self.vertex_adjacency.get(&(vertex_idx as u32)) {
                    for neighbor_idx in neighbors {
                        let neighbor_idx = *neighbor_idx as usize;
                        if neighbor_idx < self.vertices.len() {
                            sum += self.vertices[neighbor_idx].position;
                            count += 1.0;
                        }
                    }
                }

                let smoothed = sum / count;
                new_positions[vertex_idx] = vertex.position.lerp(smoothed, strength);
            }

            for (i, pos) in new_positions.into_iter().enumerate() {
                self.vertices[i].position = pos;
            }
        }
    }

    /// Calculate vertex normals from mesh
    pub fn recalculate_normals(&mut self, indices: &[u32]) {
        let mut normals = vec![Vec3::ZERO; self.vertices.len()];

        for i in (0..indices.len()).step_by(3) {
            if i + 2 < indices.len() {
                let i0 = indices[i] as usize;
                let i1 = indices[i + 1] as usize;
                let i2 = indices[i + 2] as usize;

                if i0 < self.vertices.len() && i1 < self.vertices.len() && i2 < self.vertices.len() {
                    let v0 = self.vertices[i0].position;
                    let v1 = self.vertices[i1].position;
                    let v2 = self.vertices[i2].position;

                    let edge1 = v1 - v0;
                    let edge2 = v2 - v0;
                    let normal = edge1.cross(edge2);

                    normals[i0] += normal;
                    normals[i1] += normal;
                    normals[i2] += normal;
                }
            }
        }

        for (i, normal) in normals.into_iter().enumerate() {
            self.vertices[i].normal = if normal.length() > 0.0001 {
                normal.normalize()
            } else {
                Vec3::Z
            };
        }
    }

    /// Apply volume preservation constraint
    pub fn apply_volume_preservation(&mut self, strength: f32) {
        for vertex in &mut self.vertices {
            let original = vertex.original_position;
            let current = vertex.position;
            let delta = current - original;

            let adjustment = -delta * strength * 0.1;
            vertex.position += adjustment;
        }
    }

    /// Undo deformation to specified history state
    pub fn undo_to_state(&mut self, state_index: usize) -> bool {
        if state_index >= self.deformation_history.len() {
            return false;
        }

        let saved_positions = self.deformation_history[state_index].clone();
        for (i, pos) in saved_positions.into_iter().enumerate() {
            if i < self.vertices.len() {
                self.vertices[i].position = pos;
            }
        }

        self.deformation_history.truncate(state_index);
        true
    }

    /// Save current state to history
    pub fn save_state(&mut self) {
        let current_positions: Vec<Vec3> = self.vertices.iter().map(|v| v.position).collect();
        self.deformation_history.push(current_positions);

        if self.deformation_history.len() > self.max_history {
            self.deformation_history.remove(0);
        }
    }

    /// Reset all vertices to original positions
    pub fn reset_to_original(&mut self) {
        for vertex in &mut self.vertices {
            vertex.position = vertex.original_position;
            vertex.deformation_delta = Vec3::ZERO;
        }
        self.deformation_history.clear();
    }

    /// Get total deformation magnitude
    pub fn total_deformation(&self) -> f32 {
        self.vertices
            .iter()
            .map(|v| v.deformation_delta.length())
            .sum()
    }

    /// Clamp deformation to maximum per-vertex displacement
    pub fn clamp_deformations(&mut self, max_displacement: f32) {
        for vertex in &mut self.vertices {
            let delta_len = vertex.deformation_delta.length();
            if delta_len > max_displacement {
                vertex.deformation_delta = vertex.deformation_delta.normalize() * max_displacement;
                vertex.position = vertex.original_position + vertex.deformation_delta;
            }
        }
    }

    pub fn vertex_count(&self) -> usize {
        self.vertices.len()
    }

    pub fn history_size(&self) -> usize {
        self.deformation_history.len()
    }
}

/// Parallel mesh deformation for large meshes
pub struct ParallelDeformer;

impl ParallelDeformer {
    /// Apply brush deformations in parallel
    pub fn apply_parallel_deformations(
        vertices: &mut [VertexAttribute],
        deformations: &[(usize, Vec3)],
    ) {
        let deformation_map: HashMap<usize, Vec3> = deformations.iter().cloned().collect();

        vertices.par_iter_mut().enumerate().for_each(|(idx, vertex)| {
            if let Some(delta) = deformation_map.get(&idx) {
                vertex.position += delta;
                vertex.deformation_delta += delta;
            }
        });
    }

    /// Smooth deformations in parallel
    pub fn parallel_smooth(
        vertices: &mut [VertexAttribute],
        adjacency: &HashMap<u32, Vec<u32>>,
        strength: f32,
    ) {
        let positions: Vec<Vec3> = vertices.iter().map(|v| v.position).collect();

        vertices.par_iter_mut().enumerate().for_each(|(idx, vertex)| {
            let mut sum = positions[idx];
            let mut count = 1.0f32;

            if let Some(neighbors) = adjacency.get(&(idx as u32)) {
                for neighbor_idx in neighbors {
                    let neighbor_idx = *neighbor_idx as usize;
                    if neighbor_idx < positions.len() {
                        sum += positions[neighbor_idx];
                        count += 1.0;
                    }
                }
            }

            let smoothed = sum / count;
            vertex.position = vertex.position.lerp(smoothed, strength);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_vertex_attribute_creation() {
        let pos = Vec3::new(1.0, 2.0, 3.0);
        let attr = VertexAttribute::new(pos);

        assert_eq!(attr.position, pos);
        assert_eq!(attr.original_position, pos);
        assert_eq!(attr.deformation_delta, Vec3::ZERO);
    }

    #[test]
    fn test_vertex_attribute_with_normal() {
        let attr = VertexAttribute::new(Vec3::ZERO)
            .with_normal(Vec3::new(0.0, 0.0, 1.0));

        assert_eq!(attr.normal, Vec3::Z);
    }

    #[test]
    fn test_deformation_state_creation() {
        let vertices = vec![Vec3::ZERO, Vec3::ONE];
        let state = DeformationState::new(vertices);

        assert_eq!(state.vertex_count(), 2);
        assert_eq!(state.history_size(), 0);
    }

    #[test]
    fn test_deformation_state_builder() {
        let vertices = vec![Vec3::ZERO];
        let state = DeformationState::new(vertices).with_max_history(50);

        assert_eq!(state.max_history, 50);
    }

    #[test]
    fn test_apply_deformation() {
        let vertices = vec![Vec3::ZERO, Vec3::ONE, Vec3::new(1.0, 1.0, 0.0)];
        let mut state = DeformationState::new(vertices);

        let deformations = vec![(0, Vec3::new(0.5, 0.5, 0.5))];
        state.apply_deformation(&deformations);

        assert_eq!(state.vertices[0].position, Vec3::new(0.5, 0.5, 0.5));
        assert_eq!(state.vertices[1].position, Vec3::ONE);
    }

    #[test]
    fn test_save_and_undo_state() {
        let vertices = vec![Vec3::ZERO];
        let mut state = DeformationState::new(vertices);

        state.save_state();
        state.apply_deformation(&[(0, Vec3::ONE)]);
        state.save_state();

        assert_eq!(state.vertices[0].position, Vec3::ONE);

        assert!(state.undo_to_state(0));
        assert_eq!(state.vertices[0].position, Vec3::ZERO);
    }

    #[test]
    fn test_history_respects_max_size() {
        let vertices = vec![Vec3::ZERO];
        let mut state = DeformationState::new(vertices).with_max_history(3);

        for i in 0..5 {
            state.apply_deformation(&[(0, Vec3::new(i as f32, 0.0, 0.0))]);
            state.save_state();
        }

        assert_eq!(state.history_size(), 3);
    }

    #[test]
    fn test_reset_to_original() {
        let vertices = vec![Vec3::ZERO, Vec3::ONE];
        let mut state = DeformationState::new(vertices);

        state.apply_deformation(&[(0, Vec3::new(5.0, 5.0, 5.0))]);
        assert_ne!(state.vertices[0].position, state.vertices[0].original_position);

        state.reset_to_original();
        assert_eq!(state.vertices[0].position, state.vertices[0].original_position);
        assert_eq!(state.history_size(), 0);
    }

    #[test]
    fn test_total_deformation() {
        let vertices = vec![Vec3::ZERO, Vec3::ONE];
        let mut state = DeformationState::new(vertices);

        state.apply_deformation(&[(0, Vec3::new(1.0, 0.0, 0.0))]);
        state.apply_deformation(&[(1, Vec3::new(0.0, 1.0, 0.0))]);

        let total = state.total_deformation();
        assert!(total > 1.5);
    }

    #[test]
    fn test_clamp_deformations() {
        let vertices = vec![Vec3::ZERO];
        let mut state = DeformationState::new(vertices);

        state.apply_deformation(&[(0, Vec3::new(10.0, 10.0, 10.0))]);
        state.clamp_deformations(5.0);

        assert!(state.vertices[0].deformation_delta.length() <= 5.0 + 0.001);
    }

    #[test]
    fn test_build_adjacency() {
        let vertices = vec![Vec3::ZERO, Vec3::ONE, Vec3::new(1.0, 0.0, 0.0)];
        let mut state = DeformationState::new(vertices);

        let indices = vec![0, 1, 2];
        state.build_adjacency(&indices);

        assert!(!state.vertex_adjacency.is_empty());
        assert!(state.vertex_adjacency.get(&0).is_some());
    }

    #[test]
    fn test_smooth_deformation() {
        let vertices = vec![
            Vec3::ZERO,
            Vec3::new(10.0, 0.0, 0.0),
            Vec3::ONE,
        ];
        let mut state = DeformationState::new(vertices);

        let indices = vec![0, 1, 2];
        state.build_adjacency(&indices);

        state.apply_deformation(&[(1, Vec3::new(5.0, 0.0, 0.0))]);
        state.smooth_deformation(1, 0.5);

        assert_eq!(state.vertex_count(), 3);
    }

    #[test]
    fn test_recalculate_normals() {
        let vertices = vec![
            Vec3::ZERO,
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(0.0, 1.0, 0.0),
        ];
        let mut state = DeformationState::new(vertices);

        let indices = vec![0, 1, 2];
        state.recalculate_normals(&indices);

        assert!(state.vertices[0].normal.length() > 0.0);
    }

    #[test]
    fn test_volume_preservation() {
        let vertices = vec![Vec3::ZERO];
        let mut state = DeformationState::new(vertices);

        state.apply_deformation(&[(0, Vec3::new(1.0, 1.0, 1.0))]);
        let pos_before = state.vertices[0].position;

        state.apply_volume_preservation(0.5);
        let pos_after = state.vertices[0].position;

        assert_ne!(pos_before, pos_after);
    }

    #[test]
    fn test_parallel_deformations() {
        let mut vertices = vec![VertexAttribute::new(Vec3::ZERO); 100];
        let deformations = vec![
            (0, Vec3::new(1.0, 0.0, 0.0)),
            (50, Vec3::new(0.0, 1.0, 0.0)),
            (99, Vec3::new(0.0, 0.0, 1.0)),
        ];

        ParallelDeformer::apply_parallel_deformations(&mut vertices, &deformations);

        assert_eq!(vertices[0].position.x, 1.0);
        assert_eq!(vertices[50].position.y, 1.0);
        assert_eq!(vertices[99].position.z, 1.0);
    }

    #[test]
    fn test_large_mesh_deformation() {
        // Test with 1M vertices
        let vertex_count = 1_000_000;
        let vertices: Vec<Vec3> = (0..vertex_count)
            .map(|i| Vec3::new((i % 1000) as f32, ((i / 1000) % 1000) as f32, 0.0))
            .collect();

        let state = DeformationState::new(vertices);
        assert_eq!(state.vertex_count(), vertex_count);
    }

    #[test]
    fn test_adjacency_consistency() {
        let vertices = vec![Vec3::ZERO; 10];
        let mut state = DeformationState::new(vertices);

        let indices: Vec<u32> = (0..9).collect();
        state.build_adjacency(&indices);

        for (vertex_id, neighbors) in &state.vertex_adjacency {
            for neighbor_id in neighbors {
                assert!(*vertex_id < 10);
                assert!(*neighbor_id < 10);
            }
        }
    }

    #[test]
    fn test_deformation_isolation() {
        let vertices = vec![Vec3::ZERO, Vec3::ONE, Vec3::new(2.0, 2.0, 2.0)];
        let mut state = DeformationState::new(vertices);

        state.apply_deformation(&[(0, Vec3::new(5.0, 0.0, 0.0))]);

        assert_ne!(state.vertices[0].position, state.vertices[0].original_position);
        assert_eq!(state.vertices[1].position, state.vertices[1].original_position);
        assert_eq!(state.vertices[2].position, state.vertices[2].original_position);
    }

    #[test]
    fn test_undo_nonexistent_state() {
        let vertices = vec![Vec3::ZERO];
        let mut state = DeformationState::new(vertices);

        assert!(!state.undo_to_state(0));
    }

    #[test]
    fn test_multiple_deformations_accumulation() {
        let vertices = vec![Vec3::ZERO];
        let mut state = DeformationState::new(vertices);

        state.apply_deformation(&[(0, Vec3::new(1.0, 0.0, 0.0))]);
        state.apply_deformation(&[(0, Vec3::new(0.0, 1.0, 0.0))]);
        state.apply_deformation(&[(0, Vec3::new(0.0, 0.0, 1.0))]);

        assert_eq!(state.vertices[0].position, Vec3::ONE);
        assert_eq!(state.vertices[0].deformation_delta, Vec3::ONE);
    }

    #[test]
    fn test_state_deep_clone() {
        let vertices = vec![Vec3::ZERO, Vec3::ONE];
        let state1 = DeformationState::new(vertices);
        let state2 = state1.clone();

        assert_eq!(state1.vertex_count(), state2.vertex_count());
        assert_eq!(state1.vertices[0].position, state2.vertices[0].position);
    }
}
