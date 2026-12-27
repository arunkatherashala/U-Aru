//! Forward kinematics evaluation.

use glam::{Vec3, Quat};

#[derive(Debug, Clone)]
pub struct FKBone {
    pub local_position: Vec3,
    pub world_position: Vec3,
    pub local_rotation: Quat,
    pub world_rotation: Quat,
    pub length: f32,
    pub children: Vec<usize>,
}

impl FKBone {
    pub fn new(local_position: Vec3, length: f32) -> Self {
        Self {
            local_position,
            world_position: local_position,
            local_rotation: Quat::IDENTITY,
            world_rotation: Quat::IDENTITY,
            length,
            children: Vec::new(),
        }
    }

    pub fn with_rotation(mut self, rotation: Quat) -> Self {
        self.local_rotation = rotation;
        self
    }

    pub fn add_child(&mut self, child_idx: usize) {
        self.children.push(child_idx);
    }
}

#[derive(Debug, Clone)]
pub struct FKChain {
    pub bones: Vec<FKBone>,
    pub root_idx: usize,
}

impl FKChain {
    pub fn new(bones: Vec<FKBone>, root_idx: usize) -> Self {
        Self { bones, root_idx }
    }

    pub fn get_bone(&self, idx: usize) -> Option<&FKBone> {
        self.bones.get(idx)
    }

    pub fn get_bone_mut(&mut self, idx: usize) -> Option<&mut FKBone> {
        self.bones.get_mut(idx)
    }

    pub fn effector_position(&self) -> Vec3 {
        self.bones.last().map(|b| b.world_position).unwrap_or(Vec3::ZERO)
    }

    pub fn evaluate(&mut self) {
        self.evaluate_recursive(self.root_idx, Vec3::ZERO, Quat::IDENTITY);
    }

    fn evaluate_recursive(&mut self, bone_idx: usize, parent_world_pos: Vec3, parent_world_rot: Quat) {
        if bone_idx >= self.bones.len() {
            return;
        }

        let local_pos = self.bones[bone_idx].local_position;
        let local_rot = self.bones[bone_idx].local_rotation;

        let world_pos = parent_world_pos + parent_world_rot * local_pos;
        let world_rot = parent_world_rot * local_rot;

        self.bones[bone_idx].world_position = world_pos;
        self.bones[bone_idx].world_rotation = world_rot;

        let children = self.bones[bone_idx].children.clone();
        for child_idx in children {
            self.evaluate_recursive(child_idx, world_pos, world_rot);
        }
    }

    pub fn chain_length(&self) -> f32 {
        self.bones.iter().map(|b| b.length).sum()
    }

    pub fn bone_count(&self) -> usize {
        self.bones.len()
    }
}

pub struct FKEvaluator {
    chain: FKChain,
}

impl FKEvaluator {
    pub fn new(chain: FKChain) -> Self {
        Self { chain }
    }

    pub fn chain(&self) -> &FKChain {
        &self.chain
    }

    pub fn chain_mut(&mut self) -> &mut FKChain {
        &mut self.chain
    }

    pub fn evaluate(&mut self) {
        self.chain.evaluate();
    }

    pub fn effector_position(&self) -> Vec3 {
        self.chain.effector_position()
    }

    pub fn compute_jacobian(&self, joint_indices: &[usize]) -> Vec<Vec3> {
        let effector_pos = self.chain.effector_position();
        let mut jacobian = Vec::new();

        for &joint_idx in joint_indices {
            if joint_idx >= self.chain.bones.len() {
                continue;
            }

            let joint_pos = self.chain.bones[joint_idx].world_position;
            let joint_rot = self.chain.bones[joint_idx].world_rotation;

            let z_axis = joint_rot * Vec3::Z;
            let r = effector_pos - joint_pos;
            let jacobian_col = z_axis.cross(r);

            jacobian.push(jacobian_col);
        }

        jacobian
    }

    pub fn set_bone_rotation(&mut self, idx: usize, rotation: Quat) -> bool {
        if let Some(bone) = self.chain.get_bone_mut(idx) {
            bone.local_rotation = rotation;
            true
        } else {
            false
        }
    }

    pub fn set_bone_position(&mut self, idx: usize, position: Vec3) -> bool {
        if let Some(bone) = self.chain.get_bone_mut(idx) {
            bone.local_position = position;
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_simple_chain() -> FKChain {
        let bones = vec![
            FKBone::new(Vec3::ZERO, 1.0),
            FKBone::new(Vec3::new(1.0, 0.0, 0.0), 1.0),
            FKBone::new(Vec3::new(1.0, 0.0, 0.0), 0.0),
        ];

        let mut chain = FKChain::new(bones, 0);
        chain.bones[0].add_child(1);
        chain.bones[1].add_child(2);
        chain
    }

    #[test]
    fn test_fk_bone_creation() {
        let bone = FKBone::new(Vec3::new(1.0, 2.0, 3.0), 2.5);
        assert_eq!(bone.local_position, Vec3::new(1.0, 2.0, 3.0));
        assert_eq!(bone.length, 2.5);
    }

    #[test]
    fn test_fk_chain_creation() {
        let chain = create_simple_chain();
        assert_eq!(chain.bones.len(), 3);
    }

    #[test]
    fn test_fk_chain_evaluate() {
        let mut chain = create_simple_chain();
        chain.evaluate();

        assert_eq!(chain.bones[0].world_position, Vec3::ZERO);
        assert_eq!(chain.bones[1].world_position, Vec3::new(1.0, 0.0, 0.0));
        assert_eq!(chain.bones[2].world_position, Vec3::new(2.0, 0.0, 0.0));
    }

    #[test]
    fn test_fk_evaluator_creation() {
        let chain = create_simple_chain();
        let _evaluator = FKEvaluator::new(chain);
    }

    #[test]
    fn test_fk_evaluator_evaluate() {
        let chain = create_simple_chain();
        let mut evaluator = FKEvaluator::new(chain);
        evaluator.evaluate();

        let effector = evaluator.effector_position();
        assert_eq!(effector, Vec3::new(2.0, 0.0, 0.0));
    }
}
