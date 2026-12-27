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
        Self {local_position, world_position: local_position, local_rotation: Quat::IDENTITY, world_rotation: Quat::IDENTITY, length, children: Vec::new()}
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
        Self {bones, root_idx}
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
        if bone_idx >= self.bones.len() {return;}
        let lp = self.bones[bone_idx].local_position;
        let lr = self.bones[bone_idx].local_rotation;
        self.bones[bone_idx].world_position = parent_world_pos + parent_world_rot * lp;
        self.bones[bone_idx].world_rotation = parent_world_rot * lr;
        let children = self.bones[bone_idx].children.clone();
        for ch in children {
            self.evaluate_recursive(ch, self.bones[bone_idx].world_position, self.bones[bone_idx].world_rotation);
        }
    }
    pub fn chain_length(&self) -> f32 {
        self.bones.iter().map(|b| b.length).sum()
    }
}

pub struct FKEvaluator {
    chain: FKChain,
}

impl FKEvaluator {
    pub fn new(chain: FKChain) -> Self {
        Self {chain}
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
        let ep = self.chain.effector_position();
        joint_indices.iter().filter_map(|&i| {
            if i >= self.chain.bones.len() {return None;}
            let jp = self.chain.bones[i].world_position;
            let r = ep - jp;
            Some(Vec3::Z.cross(r))
        }).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn create_simple_chain() -> FKChain {
        let mut c = FKChain::new(vec![
            FKBone::new(Vec3::ZERO, 1.0),
            FKBone::new(Vec3::new(1.0, 0.0, 0.0), 1.0),
            FKBone::new(Vec3::new(1.0, 0.0, 0.0), 0.0),
        ], 0);
        c.bones[0].add_child(1);
        c.bones[1].add_child(2);
        c
    }

    #[test]
    fn test_fk_bone_creation() {
        let b = FKBone::new(Vec3::new(1.0, 2.0, 3.0), 2.5);
        assert_eq!(b.length, 2.5);
    }

    #[test]
    fn test_fk_chain_evaluate() {
        let mut c = create_simple_chain();
        c.evaluate();
        assert_eq!(c.bones[0].world_position, Vec3::ZERO);
        assert_eq!(c.bones[1].world_position, Vec3::new(1.0, 0.0, 0.0));
    }

    #[test]
    fn test_fk_evaluator() {
        let mut e = FKEvaluator::new(create_simple_chain());
        e.evaluate();
        assert_eq!(e.effector_position(), Vec3::new(2.0, 0.0, 0.0));
    }

    #[test]
    fn test_jacobian() {
        let c = create_simple_chain();
        let e = FKEvaluator::new(c);
        let j = e.compute_jacobian(&[0, 1]);
        assert_eq!(j.len(), 2);
    }

    #[test]
    fn test_chain_length() {
        let c = create_simple_chain();
        assert!((c.chain_length() - 2.0).abs() < 0.001);
    }
}
