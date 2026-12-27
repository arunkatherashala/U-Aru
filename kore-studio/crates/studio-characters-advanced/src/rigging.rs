use glam::{Vec3, Quat, Mat4};
use std::collections::HashMap;

/// Bone transform with position, rotation, and scale
#[derive(Clone, Debug)]
pub struct BoneTransform {
    pub name: String,
    pub position: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
    pub parent: Option<usize>,
}

impl BoneTransform {
    pub fn new(name: String) -> Self {
        Self {
            name,
            position: Vec3::ZERO,
            rotation: Quat::IDENTITY,
            scale: Vec3::ONE,
        }
    }

    pub fn with_position(mut self, pos: Vec3) -> Self {
        self.position = pos;
        self
    }

    pub fn with_rotation(mut self, rot: Quat) -> Self {
        self.rotation = rot;
        self
    }

    pub fn with_scale(mut self, scale: Vec3) -> Self {
        self.scale = scale;
        self
    }

    pub fn to_matrix(&self) -> Mat4 {
        Mat4::from_translation(self.position)
            * Mat4::from_quat(self.rotation)
            * Mat4::from_scale(self.scale)
    }
}

/// Weight assignment for a single vertex
#[derive(Clone, Debug)]
pub struct VertexWeight {
    pub bone_indices: Vec<usize>,
    pub weights: Vec<f32>,
}

impl VertexWeight {
    pub fn new() -> Self {
        Self {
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

    pub fn normalize(&mut self) {
        let sum: f32 = self.weights.iter().sum();
        if sum > 0.0 {
            for w in &mut self.weights {
                *w /= sum;
            }
        }
    }

    pub fn total_weight(&self) -> f32 {
        self.weights.iter().sum()
    }
}

impl Default for VertexWeight {
    fn default() -> Self {
        Self::new()
    }
}

/// Weight painting and modification system
pub struct WeightPainter {
    brush_size: f32,
    brush_strength: f32,
}

impl WeightPainter {
    pub fn new(size: f32, strength: f32) -> Self {
        Self {
            brush_size: size,
            brush_strength: strength,
        }
    }

    pub fn paint_weight(
        &self,
        center: Vec3,
        vertex_positions: &[Vec3],
        target_bone: usize,
    ) -> Vec<f32> {
        vertex_positions
            .iter()
            .map(|pos| {
                let distance = (pos - center).length();
                if distance < self.brush_size {
                    let falloff = (1.0 - (distance / self.brush_size)).max(0.0);
                    falloff * self.brush_strength
                } else {
                    0.0
                }
            })
            .collect()
    }

    pub fn set_brush_size(&mut self, size: f32) {
        self.brush_size = size.max(0.01);
    }

    pub fn set_brush_strength(&mut self, strength: f32) {
        self.brush_strength = strength.clamp(0.0, 1.0);
    }
}

impl Default for WeightPainter {
    fn default() -> Self {
        Self::new(0.5, 0.8)
    }
}

/// Complete weight table for all vertices
#[derive(Clone, Debug)]
pub struct WeightTable {
    pub weights: Vec<VertexWeight>,
    pub vertex_count: usize,
}

impl WeightTable {
    pub fn new(vertex_count: usize) -> Self {
        let weights = (0..vertex_count)
            .map(|_| VertexWeight::new())
            .collect();
        Self {
            weights,
            vertex_count,
        }
    }

    pub fn set_weight(&mut self, vertex_id: usize, bone_id: usize, weight: f32) {
        if vertex_id < self.weights.len() {
            self.weights[vertex_id].add_influence(bone_id, weight);
        }
    }

    pub fn normalize_all(&mut self) {
        for weight in &mut self.weights {
            weight.normalize();
        }
    }

    pub fn get_weight(&self, vertex_id: usize) -> Option<&VertexWeight> {
        self.weights.get(vertex_id)
    }

    pub fn get_weight_mut(&mut self, vertex_id: usize) -> Option<&mut VertexWeight> {
        self.weights.get_mut(vertex_id)
    }

    pub fn validate_weights(&self) -> bool {
        for weight in &self.weights {
            let sum = weight.total_weight();
            if (sum - 1.0).abs() > 0.01 && weight.bone_indices.len() > 0 {
                return false;
            }
        }
        true
    }
}

/// Automatic rigging control system
pub struct RigController {
    bone_transforms: Vec<BoneTransform>,
    bone_lookup: HashMap<String, usize>,
}

impl RigController {
    pub fn new() -> Self {
        Self {
            bone_transforms: Vec::new(),
            bone_lookup: HashMap::new(),
        }
    }

    pub fn add_bone(&mut self, transform: BoneTransform) -> usize {
        let index = self.bone_transforms.len();
        self.bone_lookup.insert(transform.name.clone(), index);
        self.bone_transforms.push(transform);
        index
    }

    pub fn get_bone(&self, index: usize) -> Option<&BoneTransform> {
        self.bone_transforms.get(index)
    }

    pub fn get_bone_mut(&mut self, index: usize) -> Option<&mut BoneTransform> {
        self.bone_transforms.get_mut(index)
    }

    pub fn get_bone_by_name(&self, name: &str) -> Option<usize> {
        self.bone_lookup.get(name).copied()
    }

    pub fn bone_count(&self) -> usize {
        self.bone_transforms.len()
    }

    pub fn set_pose(&mut self, bone_index: usize, position: Vec3, rotation: Quat) {
        if let Some(bone) = self.get_bone_mut(bone_index) {
            bone.position = position;
            bone.rotation = rotation;
        }
    }

    pub fn get_local_matrix(&self, bone_index: usize) -> Option<Mat4> {
        self.get_bone(bone_index).map(|b| b.to_matrix())
    }

    pub fn get_world_matrix(&self, bone_index: usize) -> Option<Mat4> {
        let mut matrix = self.get_local_matrix(bone_index)?;
        let mut current = self.get_bone(bone_index)?;

        while let Some(parent_idx) = current.parent {
            if let Some(parent_matrix) = self.get_local_matrix(parent_idx) {
                matrix = parent_matrix * matrix;
                current = self.get_bone(parent_idx)?;
            } else {
                break;
            }
        }

        Some(matrix)
    }
}

impl Default for RigController {
    fn default() -> Self {
        Self::new()
    }
}

/// Advanced rigging system
pub struct RiggingSystem {
    controller: RigController,
    weight_table: WeightTable,
    painter: WeightPainter,
}

impl RiggingSystem {
    pub fn new(vertex_count: usize) -> Self {
        Self {
            controller: RigController::new(),
            weight_table: WeightTable::new(vertex_count),
            painter: WeightPainter::default(),
        }
    }

    pub fn add_bone(&mut self, transform: BoneTransform) -> usize {
        self.controller.add_bone(transform)
    }

    pub fn set_weight(&mut self, vertex_id: usize, bone_id: usize, weight: f32) {
        self.weight_table.set_weight(vertex_id, bone_id, weight);
    }

    pub fn normalize_weights(&mut self) {
        self.weight_table.normalize_all();
    }

    pub fn paint_weights(&mut self, center: Vec3, vertex_positions: &[Vec3], bone_id: usize) {
        let weights = self.painter.paint_weight(center, vertex_positions, bone_id);
        for (i, w) in weights.iter().enumerate() {
            if *w > 0.0 {
                self.set_weight(i, bone_id, *w);
            }
        }
    }

    pub fn validate(&self) -> bool {
        self.controller.bone_count() > 0 && self.weight_table.validate_weights()
    }

    pub fn get_controller(&self) -> &RigController {
        &self.controller
    }

    pub fn get_controller_mut(&mut self) -> &mut RigController {
        &mut self.controller
    }

    pub fn get_weight_table(&self) -> &WeightTable {
        &self.weight_table
    }

    pub fn get_painter_mut(&mut self) -> &mut WeightPainter {
        &mut self.painter
    }
}

impl Default for RiggingSystem {
    fn default() -> Self {
        Self::new(0)
    }
}

/// Apply automatic rigging to character
pub fn apply_auto_rigging(vertex_count: usize) -> RiggingSystem {
    RiggingSystem::new(vertex_count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bone_transform_new() {
        let bt = BoneTransform::new("root".to_string());
        assert_eq!(bt.name, "root");
        assert_eq!(bt.position, Vec3::ZERO);
        assert_eq!(bt.rotation, Quat::IDENTITY);
        assert_eq!(bt.scale, Vec3::ONE);
    }

    #[test]
    fn test_bone_transform_with_position() {
        let pos = Vec3::new(1.0, 2.0, 3.0);
        let bt = BoneTransform::new("test".to_string()).with_position(pos);
        assert_eq!(bt.position, pos);
    }

    #[test]
    fn test_bone_transform_with_rotation() {
        let rot = Quat::from_axis_angle(Vec3::Y, std::f32::consts::PI / 4.0);
        let bt = BoneTransform::new("test".to_string()).with_rotation(rot);
        assert_eq!(bt.rotation, rot);
    }

    #[test]
    fn test_bone_transform_with_scale() {
        let scale = Vec3::splat(2.0);
        let bt = BoneTransform::new("test".to_string()).with_scale(scale);
        assert_eq!(bt.scale, scale);
    }

    #[test]
    fn test_bone_transform_to_matrix() {
        let bt = BoneTransform::new("test".to_string())
            .with_position(Vec3::new(1.0, 2.0, 3.0));
        let mat = bt.to_matrix();
        assert_eq!(mat.translation(), Vec3::new(1.0, 2.0, 3.0));
    }

    #[test]
    fn test_vertex_weight_new() {
        let vw = VertexWeight::new();
        assert!(vw.bone_indices.is_empty());
        assert!(vw.weights.is_empty());
    }

    #[test]
    fn test_vertex_weight_add_influence() {
        let mut vw = VertexWeight::new();
        vw.add_influence(0, 0.5);
        assert_eq!(vw.bone_indices.len(), 1);
        assert_eq!(vw.weights.len(), 1);
    }

    #[test]
    fn test_vertex_weight_add_influence_filtered() {
        let mut vw = VertexWeight::new();
        vw.add_influence(0, 0.00001);
        assert!(vw.bone_indices.is_empty());
    }

    #[test]
    fn test_vertex_weight_normalize() {
        let mut vw = VertexWeight::new();
        vw.add_influence(0, 2.0);
        vw.add_influence(1, 2.0);
        vw.normalize();
        assert!((vw.weights[0] - 0.5).abs() < 0.0001);
        assert!((vw.weights[1] - 0.5).abs() < 0.0001);
    }

    #[test]
    fn test_vertex_weight_total_weight() {
        let mut vw = VertexWeight::new();
        vw.add_influence(0, 0.3);
        vw.add_influence(1, 0.7);
        assert!((vw.total_weight() - 1.0).abs() < 0.0001);
    }

    #[test]
    fn test_weight_painter_new() {
        let wp = WeightPainter::new(0.5, 0.8);
        assert_eq!(wp.brush_size, 0.5);
        assert_eq!(wp.brush_strength, 0.8);
    }

    #[test]
    fn test_weight_painter_paint_weight() {
        let wp = WeightPainter::new(1.0, 1.0);
        let positions = vec![Vec3::ZERO, Vec3::new(0.5, 0.0, 0.0), Vec3::new(2.0, 0.0, 0.0)];
        let weights = wp.paint_weight(Vec3::ZERO, &positions, 0);
        assert_eq!(weights.len(), 3);
        assert!(weights[0] > weights[1]);
        assert!(weights[1] > weights[2]);
    }

    #[test]
    fn test_weight_painter_set_brush_size() {
        let mut wp = WeightPainter::new(0.5, 0.8);
        wp.set_brush_size(1.5);
        assert_eq!(wp.brush_size, 1.5);
    }

    #[test]
    fn test_weight_painter_set_brush_strength() {
        let mut wp = WeightPainter::new(0.5, 0.8);
        wp.set_brush_strength(0.5);
        assert_eq!(wp.brush_strength, 0.5);
    }

    #[test]
    fn test_weight_table_new() {
        let wt = WeightTable::new(10);
        assert_eq!(wt.vertex_count, 10);
        assert_eq!(wt.weights.len(), 10);
    }

    #[test]
    fn test_weight_table_set_weight() {
        let mut wt = WeightTable::new(10);
        wt.set_weight(0, 0, 0.5);
        assert_eq!(wt.weights[0].bone_indices.len(), 1);
    }

    #[test]
    fn test_weight_table_normalize_all() {
        let mut wt = WeightTable::new(2);
        wt.set_weight(0, 0, 2.0);
        wt.set_weight(0, 1, 2.0);
        wt.normalize_all();
        assert!((wt.weights[0].weights[0] - 0.5).abs() < 0.0001);
    }

    #[test]
    fn test_weight_table_get_weight() {
        let wt = WeightTable::new(5);
        let w = wt.get_weight(0);
        assert!(w.is_some());
    }

    #[test]
    fn test_weight_table_validate_weights() {
        let mut wt = WeightTable::new(2);
        wt.set_weight(0, 0, 1.0);
        wt.normalize_all();
        assert!(wt.validate_weights());
    }

    #[test]
    fn test_rig_controller_new() {
        let rc = RigController::new();
        assert_eq!(rc.bone_count(), 0);
    }

    #[test]
    fn test_rig_controller_add_bone() {
        let mut rc = RigController::new();
        let bt = BoneTransform::new("root".to_string());
        let idx = rc.add_bone(bt);
        assert_eq!(idx, 0);
        assert_eq!(rc.bone_count(), 1);
    }

    #[test]
    fn test_rig_controller_get_bone() {
        let mut rc = RigController::new();
        let bt = BoneTransform::new("root".to_string());
        rc.add_bone(bt);
        let retrieved = rc.get_bone(0);
        assert!(retrieved.is_some());
    }

    #[test]
    fn test_rig_controller_get_bone_by_name() {
        let mut rc = RigController::new();
        let bt = BoneTransform::new("my_bone".to_string());
        rc.add_bone(bt);
        let idx = rc.get_bone_by_name("my_bone");
        assert_eq!(idx, Some(0));
    }

    #[test]
    fn test_rig_controller_set_pose() {
        let mut rc = RigController::new();
        let bt = BoneTransform::new("test".to_string());
        rc.add_bone(bt);
        let pos = Vec3::new(1.0, 2.0, 3.0);
        let rot = Quat::IDENTITY;
        rc.set_pose(0, pos, rot);
        assert_eq!(rc.get_bone(0).unwrap().position, pos);
    }

    #[test]
    fn test_rig_controller_get_local_matrix() {
        let mut rc = RigController::new();
        let bt = BoneTransform::new("test".to_string())
            .with_position(Vec3::new(1.0, 2.0, 3.0));
        rc.add_bone(bt);
        let mat = rc.get_local_matrix(0);
        assert!(mat.is_some());
    }

    #[test]
    fn test_rigging_system_new() {
        let rs = RiggingSystem::new(100);
        assert_eq!(rs.weight_table.vertex_count, 100);
    }

    #[test]
    fn test_rigging_system_add_bone() {
        let mut rs = RiggingSystem::new(100);
        let bt = BoneTransform::new("root".to_string());
        let idx = rs.add_bone(bt);
        assert_eq!(idx, 0);
    }

    #[test]
    fn test_rigging_system_set_weight() {
        let mut rs = RiggingSystem::new(100);
        rs.set_weight(0, 0, 1.0);
        let w = rs.weight_table.get_weight(0);
        assert!(w.is_some());
    }

    #[test]
    fn test_rigging_system_normalize_weights() {
        let mut rs = RiggingSystem::new(10);
        rs.set_weight(0, 0, 2.0);
        rs.set_weight(0, 1, 2.0);
        rs.normalize_weights();
        assert!((rs.weight_table.weights[0].weights[0] - 0.5).abs() < 0.0001);
    }

    #[test]
    fn test_rigging_system_paint_weights() {
        let mut rs = RiggingSystem::new(10);
        let positions = vec![Vec3::ZERO; 10];
        rs.paint_weights(Vec3::ZERO, &positions, 0);
    }

    #[test]
    fn test_apply_auto_rigging() {
        let rig = apply_auto_rigging(100);
        assert_eq!(rig.weight_table.vertex_count, 100);
    }
}
