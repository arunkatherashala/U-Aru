use glam::{Vec3, Quat};
use std::collections::HashMap;

/// Mesh skeleton analysis for automatic bone extraction
#[derive(Clone, Debug)]
pub struct SkeletonAnalyzer {
    vertices: Vec<Vec3>,
    vertex_adjacency: HashMap<usize, Vec<usize>>,
}

impl SkeletonAnalyzer {
    pub fn new(vertices: Vec<Vec3>) -> Self {
        Self {
            vertices,
            vertex_adjacency: HashMap::new(),
        }
    }

    pub fn build_adjacency(&mut self, edges: &[(usize, usize)]) {
        for &(v1, v2) in edges {
            self.vertex_adjacency.entry(v1).or_insert_with(Vec::new).push(v2);
            self.vertex_adjacency.entry(v2).or_insert_with(Vec::new).push(v1);
        }
    }

    pub fn compute_vertex_weights(&self, bone_positions: &[Vec3]) -> Vec<Vec<f32>> {
        let mut weights = vec![vec![0.0; bone_positions.len()]; self.vertices.len()];

        for (v_idx, vertex) in self.vertices.iter().enumerate() {
            let mut distances = Vec::new();
            let mut min_dist = f32::INFINITY;

            for (b_idx, bone_pos) in bone_positions.iter().enumerate() {
                let dist = (*vertex - *bone_pos).length();
                min_dist = min_dist.min(dist);
                distances.push(dist);
            }

            // Soft weighting based on distance
            let mut total_influence = 0.0;
            for (b_idx, &dist) in distances.iter().enumerate() {
                if dist < f32::INFINITY {
                    let influence = 1.0 / (1.0 + dist * dist);
                    weights[v_idx][b_idx] = influence;
                    total_influence += influence;
                }
            }

            // Normalize weights
            if total_influence > 0.0 {
                for w in &mut weights[v_idx] {
                    *w /= total_influence;
                }
            }
        }

        weights
    }

    pub fn extract_joints(&self, cluster_count: usize) -> Vec<Vec3> {
        let mut centroids = vec![Vec3::ZERO; cluster_count.min(self.vertices.len())];

        // Simple k-means clustering to extract joint positions
        let count = centroids.len();
        if count == 0 {
            return centroids;
        }

        // Initialize centroids from distributed vertices
        for i in 0..count {
            if i < self.vertices.len() {
                let idx = (i * self.vertices.len()) / count;
                centroids[i] = self.vertices[idx];
            }
        }

        // Simplified k-means: 1 iteration
        let mut cluster_vertices = vec![Vec::new(); count];
        for (v_idx, vertex) in self.vertices.iter().enumerate() {
            let mut best_cluster = 0;
            let mut best_dist = f32::INFINITY;

            for (c_idx, centroid) in centroids.iter().enumerate() {
                let dist = (*vertex - *centroid).length_squared();
                if dist < best_dist {
                    best_dist = dist;
                    best_cluster = c_idx;
                }
            }
            cluster_vertices[best_cluster].push(*vertex);
        }

        // Recompute centroids
        for i in 0..count {
            if !cluster_vertices[i].is_empty() {
                let sum: Vec3 = cluster_vertices[i].iter().sum();
                centroids[i] = sum / cluster_vertices[i].len() as f32;
            }
        }

        centroids
    }
}

/// Represents a single bone in the rig
#[derive(Clone, Debug)]
pub struct Bone {
    pub name: String,
    pub parent: Option<usize>,
    pub children: Vec<usize>,
    pub position: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
}

impl Bone {
    pub fn new(name: String, position: Vec3) -> Self {
        Self {
            name,
            parent: None,
            children: Vec::new(),
            position,
            rotation: Quat::IDENTITY,
            scale: Vec3::ONE,
        }
    }

    pub fn with_rotation(mut self, rotation: Quat) -> Self {
        self.rotation = rotation;
        self
    }

    pub fn with_scale(mut self, scale: Vec3) -> Self {
        self.scale = scale;
        self
    }
}

/// Joint constraints for bone movement
#[derive(Clone, Debug)]
pub struct JointLimit {
    pub axis: Vec3,
    pub min_angle: f32,
    pub max_angle: f32,
}

impl JointLimit {
    pub fn new(axis: Vec3, min_angle: f32, max_angle: f32) -> Self {
        Self {
            axis: axis.normalize(),
            min_angle,
            max_angle,
        }
    }

    pub fn clamp_rotation(&self, rotation: Quat) -> Quat {
        let axis = self.axis;
        let angle = rotation.to_axis_angle();

        if (angle.0 - axis).length() < 0.01 {
            let clamped_angle = angle.1.max(self.min_angle).min(self.max_angle);
            Quat::from_axis_angle(axis, clamped_angle)
        } else {
            rotation
        }
    }
}

/// Vertex weight assignment for skinning
#[derive(Clone, Debug)]
pub struct VertexWeight {
    pub vertex_index: usize,
    pub bone_indices: Vec<usize>,
    pub weights: Vec<f32>,
}

impl VertexWeight {
    pub fn new(vertex_index: usize) -> Self {
        Self {
            vertex_index,
            bone_indices: Vec::new(),
            weights: Vec::new(),
        }
    }

    pub fn add_influence(&mut self, bone_index: usize, weight: f32) {
        if weight > 0.0001 {
            self.bone_indices.push(bone_index);
            self.weights.push(weight);
        }
    }

    pub fn normalize_weights(&mut self) {
        let sum: f32 = self.weights.iter().sum();
        if sum > 0.0 {
            for w in &mut self.weights {
                *w /= sum;
            }
        }
    }
}

/// Inverse Kinematics handle
#[derive(Clone, Debug)]
pub struct IKHandle {
    pub name: String,
    pub target_position: Vec3,
    pub bone_chain: Vec<usize>,
    pub pole_vector: Option<Vec3>,
}

impl IKHandle {
    pub fn new(name: String, bone_chain: Vec<usize>) -> Self {
        Self {
            name,
            target_position: Vec3::ZERO,
            bone_chain,
            pole_vector: None,
        }
    }

    pub fn with_target(mut self, target: Vec3) -> Self {
        self.target_position = target;
        self
    }

    pub fn with_pole_vector(mut self, pole: Vec3) -> Self {
        self.pole_vector = Some(pole);
        self
    }
}

/// Automatic rigging system
pub struct AutoRig {
    bones: Vec<Bone>,
    joint_limits: HashMap<usize, JointLimit>,
    vertex_weights: Vec<VertexWeight>,
    ik_handles: HashMap<String, IKHandle>,
}

impl AutoRig {
    pub fn new() -> Self {
        Self {
            bones: Vec::new(),
            joint_limits: HashMap::new(),
            vertex_weights: Vec::new(),
            ik_handles: HashMap::new(),
        }
    }

    pub fn add_bone(&mut self, bone: Bone) -> usize {
        let index = self.bones.len();
        self.bones.push(bone);
        index
    }

    pub fn set_parent(&mut self, child: usize, parent: usize) -> bool {
        if child < self.bones.len() && parent < self.bones.len() && child != parent {
            self.bones[child].parent = Some(parent);
            self.bones[parent].children.push(child);
            true
        } else {
            false
        }
    }

    pub fn add_joint_limit(&mut self, bone_index: usize, limit: JointLimit) {
        if bone_index < self.bones.len() {
            self.joint_limits.insert(bone_index, limit);
        }
    }

    pub fn add_ik_handle(&mut self, handle: IKHandle) {
        self.ik_handles.insert(handle.name.clone(), handle);
    }

    pub fn get_bone(&self, index: usize) -> Option<&Bone> {
        self.bones.get(index)
    }

    pub fn get_bone_mut(&mut self, index: usize) -> Option<&mut Bone> {
        self.bones.get_mut(index)
    }

    pub fn bone_count(&self) -> usize {
        self.bones.len()
    }

    pub fn calculate_bone_transform(&self, bone_index: usize) -> (Vec3, Quat) {
        if let Some(bone) = self.get_bone(bone_index) {
            if let Some(parent_idx) = bone.parent {
                let (parent_pos, parent_rot) = self.calculate_bone_transform(parent_idx);
                let rotated_pos = parent_rot.mul_vec3(bone.position);
                (parent_pos + rotated_pos, parent_rot * bone.rotation)
            } else {
                (bone.position, bone.rotation)
            }
        } else {
            (Vec3::ZERO, Quat::IDENTITY)
        }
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
    fn test_bone_creation() {
        let bone = Bone::new("root".to_string(), Vec3::ZERO);
        assert_eq!(bone.name, "root");
        assert_eq!(bone.position, Vec3::ZERO);
        assert_eq!(bone.rotation, Quat::IDENTITY);
        assert_eq!(bone.scale, Vec3::ONE);
    }

    #[test]
    fn test_bone_with_rotation() {
        let rot = Quat::from_axis_angle(Vec3::Y, std::f32::consts::PI / 4.0);
        let bone = Bone::new("test".to_string(), Vec3::ZERO).with_rotation(rot);
        assert_eq!(bone.rotation, rot);
    }

    #[test]
    fn test_bone_with_scale() {
        let bone = Bone::new("test".to_string(), Vec3::ZERO).with_scale(Vec3::splat(2.0));
        assert_eq!(bone.scale, Vec3::splat(2.0));
    }

    #[test]
    fn test_joint_limit_creation() {
        let limit = JointLimit::new(Vec3::Y, -90.0, 90.0);
        assert_eq!(limit.axis, Vec3::Y);
        assert_eq!(limit.min_angle, -90.0);
        assert_eq!(limit.max_angle, 90.0);
    }

    #[test]
    fn test_joint_limit_normalization() {
        let limit = JointLimit::new(Vec3::new(1.0, 0.0, 0.0), 0.0, 180.0);
        assert!((limit.axis - Vec3::X).length() < 0.0001);
    }

    #[test]
    fn test_vertex_weight_creation() {
        let vw = VertexWeight::new(0);
        assert_eq!(vw.vertex_index, 0);
        assert!(vw.bone_indices.is_empty());
        assert!(vw.weights.is_empty());
    }

    #[test]
    fn test_vertex_weight_add_influence() {
        let mut vw = VertexWeight::new(0);
        vw.add_influence(0, 0.5);
        vw.add_influence(1, 0.5);
        assert_eq!(vw.bone_indices.len(), 2);
        assert_eq!(vw.weights.len(), 2);
    }

    #[test]
    fn test_vertex_weight_normalize() {
        let mut vw = VertexWeight::new(0);
        vw.add_influence(0, 2.0);
        vw.add_influence(1, 2.0);
        vw.normalize_weights();
        assert!((vw.weights[0] - 0.5).abs() < 0.0001);
        assert!((vw.weights[1] - 0.5).abs() < 0.0001);
    }

    #[test]
    fn test_vertex_weight_zero_weight() {
        let mut vw = VertexWeight::new(0);
        vw.add_influence(0, 0.00001);
        assert!(vw.bone_indices.is_empty());
    }

    #[test]
    fn test_ik_handle_creation() {
        let handle = IKHandle::new("arm_ik".to_string(), vec![0, 1, 2]);
        assert_eq!(handle.name, "arm_ik");
        assert_eq!(handle.bone_chain.len(), 3);
        assert_eq!(handle.target_position, Vec3::ZERO);
        assert!(handle.pole_vector.is_none());
    }

    #[test]
    fn test_ik_handle_with_target() {
        let target = Vec3::new(1.0, 2.0, 3.0);
        let handle = IKHandle::new("test".to_string(), vec![0]).with_target(target);
        assert_eq!(handle.target_position, target);
    }

    #[test]
    fn test_ik_handle_with_pole_vector() {
        let pole = Vec3::new(0.0, 1.0, 0.0);
        let handle = IKHandle::new("test".to_string(), vec![0]).with_pole_vector(pole);
        assert_eq!(handle.pole_vector, Some(pole));
    }

    #[test]
    fn test_auto_rig_creation() {
        let rig = AutoRig::new();
        assert_eq!(rig.bone_count(), 0);
    }

    #[test]
    fn test_auto_rig_add_bone() {
        let mut rig = AutoRig::new();
        let bone = Bone::new("root".to_string(), Vec3::ZERO);
        let idx = rig.add_bone(bone);
        assert_eq!(idx, 0);
        assert_eq!(rig.bone_count(), 1);
    }

    #[test]
    fn test_auto_rig_set_parent() {
        let mut rig = AutoRig::new();
        let root = rig.add_bone(Bone::new("root".to_string(), Vec3::ZERO));
        let child = rig.add_bone(Bone::new("child".to_string(), Vec3::new(1.0, 0.0, 0.0)));

        assert!(rig.set_parent(child, root));
        assert_eq!(rig.get_bone(child).unwrap().parent, Some(root));
        assert!(rig.get_bone(root).unwrap().children.contains(&child));
    }

    #[test]
    fn test_auto_rig_set_parent_invalid() {
        let mut rig = AutoRig::new();
        let root = rig.add_bone(Bone::new("root".to_string(), Vec3::ZERO));

        assert!(!rig.set_parent(root, 999));
        assert!(!rig.set_parent(999, root));
        assert!(!rig.set_parent(root, root));
    }

    #[test]
    fn test_auto_rig_add_joint_limit() {
        let mut rig = AutoRig::new();
        let idx = rig.add_bone(Bone::new("test".to_string(), Vec3::ZERO));
        let limit = JointLimit::new(Vec3::Y, -90.0, 90.0);

        rig.add_joint_limit(idx, limit);
        assert!(rig.joint_limits.contains_key(&idx));
    }

    #[test]
    fn test_auto_rig_add_ik_handle() {
        let mut rig = AutoRig::new();
        let _idx = rig.add_bone(Bone::new("test".to_string(), Vec3::ZERO));

        let handle = IKHandle::new("handle".to_string(), vec![0]);
        rig.add_ik_handle(handle);

        assert!(rig.ik_handles.contains_key("handle"));
    }

    #[test]
    fn test_calculate_bone_transform_root() {
        let mut rig = AutoRig::new();
        let root = rig.add_bone(Bone::new("root".to_string(), Vec3::new(1.0, 2.0, 3.0)));

        let (pos, rot) = rig.calculate_bone_transform(root);
        assert_eq!(pos, Vec3::new(1.0, 2.0, 3.0));
        assert_eq!(rot, Quat::IDENTITY);
    }

    #[test]
    fn test_calculate_bone_transform_child() {
        let mut rig = AutoRig::new();
        let root = rig.add_bone(Bone::new("root".to_string(), Vec3::ZERO));
        let child = rig.add_bone(Bone::new("child".to_string(), Vec3::new(1.0, 0.0, 0.0)));

        rig.set_parent(child, root);
        let (pos, rot) = rig.calculate_bone_transform(child);

        assert_eq!(pos, Vec3::new(1.0, 0.0, 0.0));
        assert_eq!(rot, Quat::IDENTITY);
    }

    #[test]
    fn test_calculate_bone_transform_with_rotation() {
        let mut rig = AutoRig::new();
        let rot = Quat::from_axis_angle(Vec3::Z, std::f32::consts::PI / 2.0);
        let root = rig.add_bone(Bone::new("root".to_string(), Vec3::ZERO).with_rotation(rot));
        let child = rig.add_bone(Bone::new("child".to_string(), Vec3::new(1.0, 0.0, 0.0)));

        rig.set_parent(child, root);
        let (pos, _) = rig.calculate_bone_transform(child);

        assert!((pos.x).abs() < 0.0001);
        assert!((pos.y - 1.0).abs() < 0.0001);
    }

    #[test]
    fn test_bone_hierarchy_chain() {
        let mut rig = AutoRig::new();
        let b0 = rig.add_bone(Bone::new("b0".to_string(), Vec3::ZERO));
        let b1 = rig.add_bone(Bone::new("b1".to_string(), Vec3::new(1.0, 0.0, 0.0)));
        let b2 = rig.add_bone(Bone::new("b2".to_string(), Vec3::new(1.0, 0.0, 0.0)));

        rig.set_parent(b1, b0);
        rig.set_parent(b2, b1);

        let (pos, _) = rig.calculate_bone_transform(b2);
        assert!((pos.x - 2.0).abs() < 0.0001);
    }

    #[test]
    fn test_default_auto_rig() {
        let rig = AutoRig::default();
        assert_eq!(rig.bone_count(), 0);
    }

    #[test]
    fn test_skeleton_analyzer_creation() {
        let vertices = vec![Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0)];
        let analyzer = SkeletonAnalyzer::new(vertices.clone());
        assert_eq!(analyzer.vertices.len(), 2);
    }

    #[test]
    fn test_skeleton_analyzer_build_adjacency() {
        let vertices = vec![Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0), Vec3::new(2.0, 0.0, 0.0)];
        let mut analyzer = SkeletonAnalyzer::new(vertices);
        analyzer.build_adjacency(&[(0, 1), (1, 2)]);

        assert_eq!(analyzer.vertex_adjacency.len(), 3);
        assert!(analyzer.vertex_adjacency[&0].contains(&1));
    }

    #[test]
    fn test_skeleton_analyzer_compute_vertex_weights() {
        let vertices = vec![
            Vec3::ZERO,
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(2.0, 0.0, 0.0),
        ];
        let analyzer = SkeletonAnalyzer::new(vertices);
        let bone_positions = vec![Vec3::ZERO, Vec3::new(2.0, 0.0, 0.0)];

        let weights = analyzer.compute_vertex_weights(&bone_positions);
        assert_eq!(weights.len(), 3);
        assert_eq!(weights[0].len(), 2);

        for weight_set in weights {
            let sum: f32 = weight_set.iter().sum();
            assert!((sum - 1.0).abs() < 0.0001 || sum == 0.0);
        }
    }

    #[test]
    fn test_skeleton_analyzer_extract_joints_single() {
        let vertices = vec![
            Vec3::ZERO,
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(2.0, 0.0, 0.0),
        ];
        let analyzer = SkeletonAnalyzer::new(vertices);
        let joints = analyzer.extract_joints(1);

        assert_eq!(joints.len(), 1);
    }

    #[test]
    fn test_skeleton_analyzer_extract_joints_multiple() {
        let vertices = vec![
            Vec3::ZERO,
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(2.0, 0.0, 0.0),
            Vec3::new(3.0, 0.0, 0.0),
        ];
        let analyzer = SkeletonAnalyzer::new(vertices);
        let joints = analyzer.extract_joints(2);

        assert_eq!(joints.len(), 2);
    }

    #[test]
    fn test_skeleton_analyzer_extract_joints_zero() {
        let vertices = vec![Vec3::ZERO];
        let analyzer = SkeletonAnalyzer::new(vertices);
        let joints = analyzer.extract_joints(0);

        assert_eq!(joints.len(), 0);
    }

    #[test]
    fn test_skeleton_analyzer_compute_weights_normalized() {
        let vertices = vec![Vec3::new(0.5, 0.5, 0.5); 10];
        let analyzer = SkeletonAnalyzer::new(vertices);
        let bone_positions = vec![Vec3::ZERO, Vec3::ONE];

        let weights = analyzer.compute_vertex_weights(&bone_positions);

        for weight_set in weights {
            let sum: f32 = weight_set.iter().sum();
            assert!((sum - 1.0).abs() < 0.0001);
        }
    }

    #[test]
    fn test_skeleton_analyzer_extract_joints_bound() {
        let vertices = vec![Vec3::ZERO; 5];
        let analyzer = SkeletonAnalyzer::new(vertices);
        let joints = analyzer.extract_joints(100); // Request more than available

        assert_eq!(joints.len(), 5);
    }
}
