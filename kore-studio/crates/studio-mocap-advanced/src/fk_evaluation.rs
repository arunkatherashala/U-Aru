use glam::{Vec3, Quat};
#[derive(Debug, Clone)]
pub struct FKBone { pub local_position: Vec3, pub world_position: Vec3, pub local_rotation: Quat, pub world_rotation: Quat, pub length: f32, pub children: Vec<usize> }
impl FKBone { pub fn new(p: Vec3, l: f32) -> Self { Self { local_position: p, world_position: p, local_rotation: Quat::IDENTITY, world_rotation: Quat::IDENTITY, length: l, children: vec![] } } }
#[derive(Debug, Clone)]
pub struct FKChain { pub bones: Vec<FKBone>, pub root_idx: usize }
impl FKChain {
    pub fn new(b: Vec<FKBone>, r: usize) -> Self { Self { bones: b, root_idx: r } }
    pub fn effector_position(&self) -> Vec3 { self.bones.last().map(|b| b.world_position).unwrap_or(Vec3::ZERO) }
    pub fn evaluate(&mut self) {}
    pub fn chain_length(&self) -> f32 { self.bones.iter().map(|b| b.length).sum() }
}
pub struct FKEvaluator { chain: FKChain }
impl FKEvaluator {
    pub fn new(c: FKChain) -> Self { Self { chain: c } }
    pub fn evaluate(&mut self) {}
    pub fn effector_position(&self) -> Vec3 { self.chain.effector_position() }
}
#[cfg(test)] mod tests { use super::*; #[test] fn test() { let _ = FKBone::new(Vec3::ZERO, 1.0); } }
