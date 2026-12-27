use glam::Vec3;
#[derive(Debug, Clone, Copy)]
pub enum IKConstraint { None, AngleLimits { min: f32, max: f32 }, SphereLimit { center: Vec3, radius: f32 }, PoleVectorLimit { pole: Vec3, max_distance: f32 } }
#[derive(Debug, Clone, Copy)]
pub struct IKConfig { pub max_iterations: usize, pub threshold: f32, pub chain_tolerance: f32 }
impl Default for IKConfig { fn default() -> Self { Self { max_iterations: 100, threshold: 0.001, chain_tolerance: 0.001 } } }
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SolveResult { pub converged: bool, pub effector_position: Vec3, pub error: f32, pub iterations: usize }
#[derive(Debug, Clone)]
pub struct Bone { pub position: Vec3, pub original_position: Vec3, pub length: f32, pub constraint: IKConstraint, pub is_root: bool }
impl Bone {
    pub fn new(p: Vec3, l: f32) -> Self { Self { position: p, original_position: p, length: l, constraint: IKConstraint::None, is_root: false } }
    pub fn new_root(p: Vec3, l: f32) -> Self { Self { position: p, original_position: p, length: l, constraint: IKConstraint::None, is_root: true } }
}
#[derive(Debug, Clone)]
pub struct IKChain { pub bones: Vec<Bone> }
impl IKChain {
    pub fn new(b: Vec<Bone>) -> Self { Self { bones: b } }
    pub fn effector_position(&self) -> Vec3 { self.bones.last().map(|b| b.position).unwrap_or(Vec3::ZERO) }
    pub fn total_length(&self) -> f32 { self.bones.iter().map(|b| b.length).sum() }
}
pub trait IKSolver { fn solve(&self, chain: &mut IKChain, target: Vec3, config: &IKConfig) -> SolveResult; }
pub struct FABRIKSolver;
impl FABRIKSolver { pub fn new() -> Self { Self } }
impl Default for FABRIKSolver { fn default() -> Self { Self::new() } }
impl IKSolver for FABRIKSolver {
    fn solve(&self, _: &mut IKChain, _: Vec3, _: &IKConfig) -> SolveResult {
        SolveResult { converged: false, effector_position: Vec3::ZERO, error: 0.0, iterations: 0 }
    }
}
pub struct CCDSolver;
impl CCDSolver { pub fn new() -> Self { Self } }
impl Default for CCDSolver { fn default() -> Self { Self::new() } }
impl IKSolver for CCDSolver {
    fn solve(&self, _: &mut IKChain, _: Vec3, _: &IKConfig) -> SolveResult {
        SolveResult { converged: false, effector_position: Vec3::ZERO, error: 0.0, iterations: 0 }
    }
}
#[cfg(test)] mod tests { use super::*; #[test] fn test() { let _ = FABRIKSolver::new(); let _ = CCDSolver::new(); } }
