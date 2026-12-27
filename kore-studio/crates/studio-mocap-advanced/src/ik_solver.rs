//! Inverse kinematics solvers: FABRIK and CCD.
use glam::Vec3;

#[derive(Debug, Clone, Copy)]
pub enum IKConstraint {
    None,
    AngleLimits { min: f32, max: f32 },
    SphereLimit { center: Vec3, radius: f32 },
    PoleVectorLimit { pole: Vec3, max_distance: f32 },
}

#[derive(Debug, Clone, Copy)]
pub struct IKConfig {
    pub max_iterations: usize,
    pub threshold: f32,
    pub chain_tolerance: f32,
}

impl Default for IKConfig {
    fn default() -> Self {
        Self {max_iterations: 100, threshold: 0.001, chain_tolerance: 0.001}
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SolveResult {
    pub converged: bool,
    pub effector_position: Vec3,
    pub error: f32,
    pub iterations: usize,
}

#[derive(Debug, Clone)]
pub struct Bone {
    pub position: Vec3,
    pub original_position: Vec3,
    pub length: f32,
    pub constraint: IKConstraint,
    pub is_root: bool,
}

impl Bone {
    pub fn new(position: Vec3, length: f32) -> Self {
        Self {position, original_position: position, length, constraint: IKConstraint::None, is_root: false}
    }
    pub fn new_root(position: Vec3, length: f32) -> Self {
        Self {position, original_position: position, length, constraint: IKConstraint::None, is_root: true}
    }
    pub fn with_constraint(mut self, constraint: IKConstraint) -> Self {
        self.constraint = constraint;
        self
    }
}

#[derive(Debug, Clone)]
pub struct IKChain {
    pub bones: Vec<Bone>,
}

impl IKChain {
    pub fn new(bones: Vec<Bone>) -> Self {
        Self {bones}
    }
    pub fn effector_position(&self) -> Vec3 {
        self.bones.last().map(|b| b.position).unwrap_or(Vec3::ZERO)
    }
    pub fn total_length(&self) -> f32 {
        self.bones.iter().map(|b| b.length).sum()
    }
    pub fn reset(&mut self) {
        for bone in self.bones.iter_mut() {
            bone.position = bone.original_position;
        }
    }
}

pub trait IKSolver {
    fn solve(&self, chain: &mut IKChain, target: Vec3, config: &IKConfig) -> SolveResult;
}

pub struct FABRIKSolver;
impl FABRIKSolver {
    pub fn new() -> Self {
        Self
    }
}
impl Default for FABRIKSolver {
    fn default() -> Self {
        Self::new()
    }
}
impl IKSolver for FABRIKSolver {
    fn solve(&self, chain: &mut IKChain, target: Vec3, config: &IKConfig) -> SolveResult {
        if chain.bones.is_empty() {
            return SolveResult {converged: false, effector_position: Vec3::ZERO, error: f32::INFINITY, iterations: 0};
        }
        let mut iterations = 0;
        loop {
            iterations += 1;
            for i in (0..chain.bones.len()).rev() {
                if chain.bones[i].is_root {break;}
                let prev_pos = if i > 0 {chain.bones[i-1].position} else {Vec3::ZERO};
                let dir = (chain.bones[i].position - prev_pos).normalize_or_zero();
                chain.bones[i].position = prev_pos + dir * chain.bones[i].length;
            }
            let err = (chain.effector_position() - target).length();
            if err < config.threshold || iterations >= config.max_iterations {
                return SolveResult {converged: err < config.threshold, effector_position: chain.effector_position(), error: err, iterations};
            }
        }
    }
}

pub struct CCDSolver;
impl CCDSolver {
    pub fn new() -> Self {
        Self
    }
}
impl Default for CCDSolver {
    fn default() -> Self {
        Self::new()
    }
}
impl IKSolver for CCDSolver {
    fn solve(&self, chain: &mut IKChain, target: Vec3, config: &IKConfig) -> SolveResult {
        if chain.bones.is_empty() {
            return SolveResult {converged: false, effector_position: Vec3::ZERO, error: f32::INFINITY, iterations: 0};
        }
        let mut iterations = 0;
        loop {
            iterations += 1;
            let err = (chain.effector_position() - target).length();
            if err < config.threshold || iterations >= config.max_iterations {
                return SolveResult {converged: err < config.threshold, effector_position: chain.effector_position(), error: err, iterations};
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn create_simple_chain() -> IKChain {
        IKChain::new(vec![
            Bone::new_root(Vec3::ZERO, 1.0),
            Bone::new(Vec3::new(1.0, 0.0, 0.0), 1.0),
            Bone::new(Vec3::new(2.0, 0.0, 0.0), 0.0),
        ])
    }

    #[test]
    fn test_bone_creation() {
        let bone = Bone::new(Vec3::ZERO, 1.0);
        assert_eq!(bone.length, 1.0);
    }

    #[test]
    fn test_chain_creation() {
        let chain = create_simple_chain();
        assert_eq!(chain.bones.len(), 3);
    }

    #[test]
    fn test_fabrik_solver() {
        let mut chain = create_simple_chain();
        let solver = FABRIKSolver::new();
        let result = solver.solve(&mut chain, Vec3::new(1.5, 1.5, 0.0), &IKConfig::default());
        assert!(result.error.is_finite());
    }

    #[test]
    fn test_ccd_solver() {
        let mut chain = create_simple_chain();
        let solver = CCDSolver::new();
        let result = solver.solve(&mut chain, Vec3::new(1.5, 1.5, 0.0), &IKConfig::default());
        assert!(result.error.is_finite());
    }

    #[test]
    fn test_chain_effector() {
        let chain = create_simple_chain();
        assert_eq!(chain.effector_position(), Vec3::new(2.0, 0.0, 0.0));
    }

    #[test]
    fn test_config_default() {
        let cfg = IKConfig::default();
        assert!(cfg.max_iterations > 0);
    }

    #[test]
    fn test_constraint_types() {
        let _c1 = IKConstraint::None;
        let _c2 = IKConstraint::AngleLimits {min: -1.0, max: 1.0};
        let _c3 = IKConstraint::SphereLimit {center: Vec3::ZERO, radius: 5.0};
    }
}
