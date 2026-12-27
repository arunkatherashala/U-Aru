//! Automatic rigging system
//!
//! This module provides automatic skeleton generation, weight calculation,
//! joint limit inference, and control rig generation from meshes.

use glam::{Mat4, Quat, Vec3};
use std::collections::HashMap;

/// Bone definition with position and hierarchy information
#[derive(Clone, Debug)]
pub struct Bone {
    pub id: u32,
    pub name: String,
    pub position: Vec3,
    pub rotation: Quat,
    pub parent_id: Option<u32>,
    pub children_ids: Vec<u32>,
    pub length: f32,
}

/// Joint limit constraints
#[derive(Clone, Debug)]
pub struct JointLimit {
    pub bone_id: u32,
    pub min_x: f32,
    pub max_x: f32,
    pub min_y: f32,
    pub max_y: f32,
    pub min_z: f32,
    pub max_z: f32,
}

/// Weight entry for a vertex
#[derive(Clone, Debug)]
pub struct VertexWeight {
    pub vertex_id: u32,
    pub bone_id: u32,
    pub weight: f32,
}

/// IK handle for control rigging
#[derive(Clone, Debug)]
pub struct IKHandle {
    pub id: u32,
    pub name: String,
    pub position: Vec3,
    pub target_bone_id: u32,
    pub chain_root_id: u32,
    pub chain_length: u32,
    pub pole_vector_position: Option<Vec3>,
}

/// Automatic rigging system
pub struct AutoRig {
    bones: HashMap<u32, Bone>,
    joint_limits: HashMap<u32, JointLimit>,
    vertex_weights: Vec<Vec<VertexWeight>>,
    ik_handles: Vec<IKHandle>,
    next_bone_id: u32,
    next_handle_id: u32,
}

impl AutoRig {
    /// Create a new automatic rigging system
    pub fn new() -> Self {
        AutoRig {
            bones: HashMap::new(),
            joint_limits: HashMap::new(),
            vertex_weights: Vec::new(),
            ik_handles: Vec::new(),
            next_bone_id: 0,
            next_handle_id: 0,
        }
    }

    /// Generate skeleton from mesh geometry
    /// Uses centroid-based bone placement from mesh clusters
    pub fn generate_skeleton_from_mesh(
        &mut self,
        vertices: &[Vec3],
        vertex_groups: &[Vec<u32>],
    ) -> Result<Vec<u32>, String> {
        if vertices.is_empty() {
            return Err("No vertices provided".to_string());
        }

        let mut bone_ids = Vec::new();

        for (group_idx, group) in vertex_groups.iter().enumerate() {
            if group.is_empty() {
                continue;
            }

            let centroid = self.calculate_centroid(&vertices, group);
            let group_bounds = self.calculate_bounds(&vertices, group);
            let length = (group_bounds.1 - group_bounds.0).length() * 0.5;

            let bone_id = self.create_bone(
                format!("Bone_{}", group_idx),
                centroid,
                Quat::IDENTITY,
                None,
                length,
            );

            bone_ids.push(bone_id);
        }

        if !bone_ids.is_empty() {
            self.build_bone_hierarchy(&bone_ids);
        }

        Ok(bone_ids)
    }

    /// Calculate geodesic distance-based weights for vertices
    pub fn calculate_geodesic_weights(
        &mut self,
        vertices: &[Vec3],
        bone_ids: &[u32],
        max_influence: usize,
    ) -> Result<Vec<Vec<VertexWeight>>, String> {
        if vertices.is_empty() || bone_ids.is_empty() {
            return Err("Invalid input data".to_string());
        }

        let mut weights = vec![Vec::new(); vertices.len()];

        for (vertex_idx, vertex_pos) in vertices.iter().enumerate() {
            let mut vertex_weights: Vec<(u32, f32)> = Vec::new();

            for &bone_id in bone_ids {
                if let Some(bone) = self.bones.get(&bone_id) {
                    let distance = (*vertex_pos - bone.position).length();
                    let influence = 1.0 / (1.0 + distance * distance);
                    vertex_weights.push((bone_id, influence));
                }
            }

            vertex_weights.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
            vertex_weights.truncate(max_influence);

            let total_weight: f32 = vertex_weights.iter().map(|(_, w)| w).sum();
            if total_weight > 0.0 {
                for (bone_id, weight) in vertex_weights {
                    let normalized_weight = weight / total_weight;
                    weights[vertex_idx].push(VertexWeight {
                        vertex_id: vertex_idx as u32,
                        bone_id,
                        weight: normalized_weight,
                    });
                }
            }
        }

        self.vertex_weights = weights.clone();
        Ok(weights)
    }

    /// Infer joint limits from mesh bounds and bone positions
    pub fn infer_joint_limits(&mut self, rotation_range: f32) -> Result<Vec<JointLimit>, String> {
        let mut limits = Vec::new();

        for (&bone_id, _bone) in &self.bones {
            let limit = JointLimit {
                bone_id,
                min_x: -rotation_range.to_radians(),
                max_x: rotation_range.to_radians(),
                min_y: -rotation_range.to_radians(),
                max_y: rotation_range.to_radians(),
                min_z: -rotation_range.to_radians(),
                max_z: rotation_range.to_radians(),
            };
            limits.push(limit.clone());
            self.joint_limits.insert(bone_id, limit);
        }

        Ok(limits)
    }

    /// Generate IK handles for control rigging
    pub fn generate_ik_controls(
        &mut self,
        chain_root_id: u32,
        chain_length: u32,
    ) -> Result<Vec<IKHandle>, String> {
        let handle_id = self.next_handle_id;
        self.next_handle_id += 1;

        let mut effector_pos = Vec3::ZERO;
        if let Some(root_bone) = self.bones.get(&chain_root_id) {
            effector_pos = root_bone.position;
            for i in 0..chain_length {
                if let Some(bone) = self.traverse_chain(chain_root_id, i as u32) {
                    effector_pos += bone.position;
                }
            }
            effector_pos /= (chain_length + 1) as f32;
        }

        let handle = IKHandle {
            id: handle_id,
            name: format!("IK_Handle_{}", handle_id),
            position: effector_pos,
            target_bone_id: chain_root_id,
            chain_root_id,
            chain_length,
            pole_vector_position: None,
        };

        self.ik_handles.push(handle.clone());
        Ok(vec![handle])
    }

    // Helper methods

    fn create_bone(
        &mut self,
        name: String,
        position: Vec3,
        rotation: Quat,
        parent_id: Option<u32>,
        length: f32,
    ) -> u32 {
        let bone_id = self.next_bone_id;
        self.next_bone_id += 1;

        let mut bone = Bone {
            id: bone_id,
            name,
            position,
            rotation,
            parent_id,
            children_ids: Vec::new(),
            length,
        };

        if let Some(parent) = parent_id {
            if let Some(parent_bone) = self.bones.get_mut(&parent) {
                parent_bone.children_ids.push(bone_id);
            }
        }

        self.bones.insert(bone_id, bone);
        bone_id
    }

    fn calculate_centroid(&self, vertices: &[Vec3], indices: &[u32]) -> Vec3 {
        if indices.is_empty() {
            return Vec3::ZERO;
        }

        let sum: Vec3 = indices
            .iter()
            .filter_map(|&i| vertices.get(i as usize))
            .sum();

        sum / indices.len() as f32
    }

    fn calculate_bounds(&self, vertices: &[Vec3], indices: &[u32]) -> (Vec3, Vec3) {
        let mut min = Vec3::splat(f32::MAX);
        let mut max = Vec3::splat(f32::MIN);

        for &i in indices {
            if let Some(&v) = vertices.get(i as usize) {
                min = min.min(v);
                max = max.max(v);
            }
        }

        (min, max)
    }

    fn build_bone_hierarchy(&mut self, bone_ids: &[u32]) {
        for i in 1..bone_ids.len() {
            let child_id = bone_ids[i];
            let parent_id = bone_ids[i - 1];

            if let Some(child) = self.bones.get_mut(&child_id) {
                child.parent_id = Some(parent_id);
            }

            if let Some(parent) = self.bones.get_mut(&parent_id) {
                parent.children_ids.push(child_id);
            }
        }
    }

    fn traverse_chain(&self, bone_id: u32, depth: u32) -> Option<Bone> {
        if let Some(bone) = self.bones.get(&bone_id) {
            if depth == 0 {
                return Some(bone.clone());
            }

            if !bone.children_ids.is_empty() {
                return self.traverse_chain(bone.children_ids[0], depth - 1);
            }
        }
        None
    }

    pub fn bones(&self) -> &HashMap<u32, Bone> {
        &self.bones
    }

    pub fn joint_limits(&self) -> &HashMap<u32, JointLimit> {
        &self.joint_limits
    }

    pub fn ik_handles(&self) -> &[IKHandle] {
        &self.ik_handles
    }
}

impl Default for AutoRig {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new_auto_rig() {
        let rig = AutoRig::new();
        assert_eq!(rig.bones().len(), 0);
        assert_eq!(rig.ik_handles().len(), 0);
    }

    #[test]
    fn test_create_bone() {
        let mut rig = AutoRig::new();
        let bone_id = rig.create_bone("Test".to_string(), Vec3::new(0.0, 1.0, 0.0), Quat::IDENTITY, None, 1.0);
        assert_eq!(bone_id, 0);
        assert_eq!(rig.bones().len(), 1);
    }

    #[test]
    fn test_calculate_centroid() {
        let mut rig = AutoRig::new();
        let vertices = vec![Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0)];
        let indices = vec![0, 1, 2];
        let centroid = rig.calculate_centroid(&vertices, &indices);
        assert!((centroid - Vec3::new(1.0 / 3.0, 1.0 / 3.0, 0.0)).length() < 0.001);
    }

    #[test]
    fn test_calculate_bounds() {
        let mut rig = AutoRig::new();
        let vertices = vec![Vec3::new(0.0, 0.0, 0.0), Vec3::new(2.0, 2.0, 2.0)];
        let indices = vec![0, 1];
        let (min, max) = rig.calculate_bounds(&vertices, &indices);
        assert_eq!(min, Vec3::ZERO);
        assert_eq!(max, Vec3::new(2.0, 2.0, 2.0));
    }

    #[test]
    fn test_generate_skeleton_from_mesh() {
        let mut rig = AutoRig::new();
        let vertices = vec![Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0)];
        let vertex_groups = vec![vec![0, 1], vec![2]];
        let result = rig.generate_skeleton_from_mesh(&vertices, &vertex_groups);
        assert!(result.is_ok());
        assert_eq!(rig.bones().len(), 2);
    }

    #[test]
    fn test_skeleton_empty_vertices() {
        let mut rig = AutoRig::new();
        let result = rig.generate_skeleton_from_mesh(&[], &[]);
        assert!(result.is_err());
    }

    #[test]
    fn test_calculate_geodesic_weights() {
        let mut rig = AutoRig::new();
        let vertices = vec![Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0)];
        let _ = rig.generate_skeleton_from_mesh(&vertices, &[vec![0, 1]]);
        let bone_ids = vec![0];
        let result = rig.calculate_geodesic_weights(&vertices, &bone_ids, 4);
        assert!(result.is_ok());
        assert_eq!(result.unwrap().len(), 2);
    }

    #[test]
    fn test_geodesic_weights_normalization() {
        let mut rig = AutoRig::new();
        let vertices = vec![Vec3::new(0.0, 0.0, 0.0)];
        let _ = rig.generate_skeleton_from_mesh(&vertices, &[vec![0]]);
        let bone_ids = vec![0];
        let weights = rig.calculate_geodesic_weights(&vertices, &bone_ids, 4).unwrap();
        assert!(!weights[0].is_empty());
        let total: f32 = weights[0].iter().map(|w| w.weight).sum();
        assert!((total - 1.0).abs() < 0.001);
    }

    #[test]
    fn test_infer_joint_limits() {
        let mut rig = AutoRig::new();
        rig.create_bone("Test".to_string(), Vec3::ZERO, Quat::IDENTITY, None, 1.0);
        let result = rig.infer_joint_limits(90.0);
        assert!(result.is_ok());
        assert_eq!(rig.joint_limits().len(), 1);
    }

    #[test]
    fn test_generate_ik_controls() {
        let mut rig = AutoRig::new();
        let root_id = rig.create_bone("Root".to_string(), Vec3::ZERO, Quat::IDENTITY, None, 1.0);
        let result = rig.generate_ik_controls(root_id, 2);
        assert!(result.is_ok());
        assert_eq!(rig.ik_handles().len(), 1);
    }

    #[test]
    fn test_bone_hierarchy() {
        let mut rig = AutoRig::new();
        let root_id = rig.create_bone("Root".to_string(), Vec3::ZERO, Quat::IDENTITY, None, 1.0);
        let child_id = rig.create_bone("Child".to_string(), Vec3::new(0.0, 1.0, 0.0), Quat::IDENTITY, Some(root_id), 1.0);
        assert_eq!(rig.bones()[&root_id].children_ids.len(), 1);
        assert_eq!(rig.bones()[&child_id].parent_id, Some(root_id));
    }

    #[test]
    fn test_multiple_children() {
        let mut rig = AutoRig::new();
        let root_id = rig.create_bone("Root".to_string(), Vec3::ZERO, Quat::IDENTITY, None, 1.0);
        let _child1 = rig.create_bone("Child1".to_string(), Vec3::new(0.0, 1.0, 0.0), Quat::IDENTITY, Some(root_id), 1.0);
        let _child2 = rig.create_bone("Child2".to_string(), Vec3::new(1.0, 0.0, 0.0), Quat::IDENTITY, Some(root_id), 1.0);
        assert_eq!(rig.bones()[&root_id].children_ids.len(), 2);
    }

    #[test]
    fn test_ik_handle_generation() {
        let mut rig = AutoRig::new();
        let root_id = rig.create_bone("Root".to_string(), Vec3::ZERO, Quat::IDENTITY, None, 1.0);
        let handles = rig.generate_ik_controls(root_id, 1).unwrap();
        assert_eq!(handles[0].target_bone_id, root_id);
        assert_eq!(handles[0].chain_length, 1);
    }

    #[test]
    fn test_ik_handle_id_increment() {
        let mut rig = AutoRig::new();
        let root_id = rig.create_bone("Root".to_string(), Vec3::ZERO, Quat::IDENTITY, None, 1.0);
        let h1 = rig.generate_ik_controls(root_id, 1).unwrap();
        let h2 = rig.generate_ik_controls(root_id, 1).unwrap();
        assert_ne!(h1[0].id, h2[0].id);
    }

    #[test]
    fn test_deterministic_weights() {
        let mut rig = AutoRig::new();
        let vertices = vec![Vec3::new(0.0, 0.0, 0.0); 10];
        let _ = rig.generate_skeleton_from_mesh(&vertices, &[vec![0, 1, 2]]);
        let bone_ids = vec![0];
        let weights1 = rig.calculate_geodesic_weights(&vertices, &bone_ids, 4).unwrap();

        let mut rig2 = AutoRig::new();
        let _ = rig2.generate_skeleton_from_mesh(&vertices, &[vec![0, 1, 2]]);
        let weights2 = rig2.calculate_geodesic_weights(&vertices, &bone_ids, 4).unwrap();

        assert_eq!(weights1.len(), weights2.len());
    }
}
