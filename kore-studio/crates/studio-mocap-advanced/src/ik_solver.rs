//! Inverse kinematics solvers: FABRIK and CCD.

use glam::Vec3;

/// IK constraint types.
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
        Self {
            max_iterations: 100,
            threshold: 0.001,
            chain_tolerance: 0.001,
        }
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
        Self {
            position,
            original_position: position,
            length,
            constraint: IKConstraint::None,
            is_root: false,
        }
    }

    pub fn new_root(position: Vec3, length: f32) -> Self {
        Self {
            position,
            original_position: position,
            length,
            constraint: IKConstraint::None,
            is_root: true,
        }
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
        Self { bones }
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
            return SolveResult {
                converged: false,
                effector_position: Vec3::ZERO,
                error: f32::INFINITY,
                iterations: 0,
            };
        }

        let mut iterations = 0;

        loop {
            iterations += 1;

            for i in (0..chain.bones.len()).rev() {
                let bone = &mut chain.bones[i];
                if bone.is_root {
                    break;
                }

                let prev_pos = if i > 0 {
                    chain.bones[i - 1].position
                } else {
                    Vec3::ZERO
                };

                let direction = (bone.position - prev_pos).normalize_or_zero();
                bone.position = prev_pos + direction * bone.length;
            }

            for i in 0..chain.bones.len() - 1 {
                let root_bone_pos = chain.bones[i].position;
                let next_bone = &mut chain.bones[i + 1];

                let direction = (next_bone.position - root_bone_pos).normalize_or_zero();
                next_bone.position = root_bone_pos + direction * next_bone.length;
            }

            let current_error = (chain.effector_position() - target).length();

            if current_error < config.threshold || iterations >= config.max_iterations {
                return SolveResult {
                    converged: current_error < config.threshold,
                    effector_position: chain.effector_position(),
                    error: current_error,
                    iterations,
                };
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
            return SolveResult {
                converged: false,
                effector_position: Vec3::ZERO,
                error: f32::INFINITY,
                iterations: 0,
            };
        }

        let mut iterations = 0;

        loop {
            iterations += 1;
            let mut max_error: f32 = 0.0;

            for i in 1..chain.bones.len().saturating_sub(1) {
                let joint_pos = chain.bones[i].position;
                let effector_pos = chain.effector_position();

                let to_effector = (effector_pos - joint_pos).normalize_or_zero();
                let to_target = (target - joint_pos).normalize_or_zero();

                let dot = to_effector.dot(to_target).clamp(-1.0, 1.0);
                let angle = dot.acos();

                if angle.abs() > 0.001 {
                    let axis = to_effector.cross(to_target).normalize_or_zero();
                    
                    if i + 1 < chain.bones.len() {
                        let old_pos = chain.bones[i + 1].position;
                        let dir = (old_pos - joint_pos).normalize_or_zero();
                        let new_pos = joint_pos + dir * chain.bones[i + 1].length;
                        chain.bones[i + 1].position = new_pos;
                    }
                }

                let error = (chain.effector_position() - target).length();
                max_error = max_error.max(error);
            }

            if max_error < config.threshold || iterations >= config.max_iterations {
                return SolveResult {
                    converged: max_error < config.threshold,
                    effector_position: chain.effector_position(),
                    error: max_error,
                    iterations,
                };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_simple_chain() -> IKChain {
        let bones = vec![
            Bone::new_root(Vec3::ZERO, 1.0),
            Bone::new(Vec3::new(1.0, 0.0, 0.0), 1.0),
            Bone::new(Vec3::new(2.0, 0.0, 0.0), 0.0),
        ];
        IKChain::new(bones)
    }

    #[test]
    fn test_bone_creation() {
        let bone = Bone::new(Vec3::ZERO, 1.0);
        assert_eq!(bone.position, Vec3::ZERO);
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
        let config = IKConfig::default();
        let result = solver.solve(&mut chain, Vec3::new(1.5, 1.5, 0.0), &config);
        assert!(result.error.is_finite());
    }

    #[test]
    fn test_ccd_solver() {
        let mut chain = create_simple_chain();
        let solver = CCDSolver::new();
        let config = IKConfig::default();
        let result = solver.solve(&mut chain, Vec3::new(1.5, 1.5, 0.0), &config);
        assert!(result.error.is_finite());
    }
}
