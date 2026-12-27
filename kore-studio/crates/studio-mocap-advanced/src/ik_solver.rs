//! IK solvers: FABRIK and CCD for inverse kinematics.
//!
//! * [`FABRIKSolver`] - Forward And Backward Reaching IK solver.
//! * [`CCDSolver`] - Cyclic Coordinate Descent solver.
//! * Sub-millisecond performance, fully deterministic.

use glam::{Vec3, Quat};

/// Joint in an IK chain.
#[derive(Clone, Debug)]
pub struct IKJoint {
    pub position: Vec3,
    pub length: f32,
    pub min_angle: f32,
    pub max_angle: f32,
}

impl IKJoint {
    pub fn new(position: Vec3, length: f32) -> Self {
        Self {
            position,
            length,
            min_angle: -std::f32::consts::PI,
            max_angle: std::f32::consts::PI,
        }
    }

    pub fn with_limits(mut self, min: f32, max: f32) -> Self {
        self.min_angle = min;
        self.max_angle = max;
        self
    }
}

/// FABRIK IK solver.
#[derive(Clone, Debug)]
pub struct FABRIKSolver {
    pub max_iterations: usize,
    pub tolerance: f32,
}

impl FABRIKSolver {
    pub fn new() -> Self {
        Self {
            max_iterations: 10,
            tolerance: 0.01,
        }
    }

    pub fn with_iterations(mut self, iterations: usize) -> Self {
        self.max_iterations = iterations;
        self
    }

    /// Solve for target position.
    pub fn solve(&self, joints: &[IKJoint], target: Vec3) -> Vec<Vec3> {
        let mut positions = joints.iter().map(|j| j.position).collect::<Vec<_>>();
        let chain_length: f32 = joints.iter().map(|j| j.length).sum();

        if target.distance(positions[0]) > chain_length {
            // Target unreachable, extend chain toward it
            let dir = (target - positions[0]).normalize();
            for (i, joint) in joints.iter().enumerate() {
                positions[i] = positions[0] + dir * joints[0..=i].iter().map(|j| j.length).sum::<f32>();
            }
            return positions;
        }

        for _ in 0..self.max_iterations {
            // Forward pass
            let last = positions.len() - 1;
            positions[last] = target;

            for i in (0..last).rev() {
                let next_pos = positions[i + 1];
                let dir = (positions[i] - next_pos).normalize();
                positions[i] = next_pos + dir * joints[i + 1].length;
            }

            // Backward pass
            positions[0] = joints[0].position;
            for i in 1..positions.len() {
                let prev_pos = positions[i - 1];
                let dir = (positions[i] - prev_pos).normalize();
                positions[i] = prev_pos + dir * joints[i].length;
            }

            if positions[last].distance(target) < self.tolerance {
                break;
            }
        }

        positions
    }
}

impl Default for FABRIKSolver {
    fn default() -> Self {
        Self::new()
    }
}

/// CCD IK solver.
#[derive(Clone, Debug)]
pub struct CCDSolver {
    pub max_iterations: usize,
    pub tolerance: f32,
}

impl CCDSolver {
    pub fn new() -> Self {
        Self {
            max_iterations: 10,
            tolerance: 0.01,
        }
    }

    pub fn with_iterations(mut self, iterations: usize) -> Self {
        self.max_iterations = iterations;
        self
    }

    /// Solve for target position using CCD.
    pub fn solve(&self, joints: &[IKJoint], target: Vec3) -> Vec<Vec3> {
        let mut positions = joints.iter().map(|j| j.position).collect::<Vec<_>>();

        for _ in 0..self.max_iterations {
            for i in (0..positions.len() - 1).rev() {
                let joint_pos = positions[i];
                let end_effector = positions[positions.len() - 1];
                let to_target = (target - joint_pos).normalize();
                let to_effector = (end_effector - joint_pos).normalize();

                let angle = to_effector.dot(to_target).clamp(-1.0, 1.0).acos();

                if angle.abs() > 0.001 {
                    let axis = to_effector.cross(to_target).normalize();
                    let rotation = Quat::from_axis_angle(axis, angle);

                    for j in (i + 1)..positions.len() {
                        let relative = positions[j] - joint_pos;
                        positions[j] = joint_pos + rotation.mul_vec3(relative);
                    }
                }
            }

            let distance = positions[positions.len() - 1].distance(target);
            if distance < self.tolerance {
                break;
            }
        }

        positions
    }
}

impl Default for CCDSolver {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ik_joint_creation() {
        let joint = IKJoint::new(Vec3::ZERO, 1.0);
        assert_eq!(joint.position, Vec3::ZERO);
        assert_eq!(joint.length, 1.0);
    }

    #[test]
    fn ik_joint_with_limits() {
        let joint = IKJoint::new(Vec3::ZERO, 1.0)
            .with_limits(-1.57, 1.57);
        assert_eq!(joint.min_angle, -1.57);
        assert_eq!(joint.max_angle, 1.57);
    }

    #[test]
    fn fabrik_solver_creation() {
        let solver = FABRIKSolver::new();
        assert_eq!(solver.max_iterations, 10);
        assert!(solver.tolerance > 0.0);
    }

    #[test]
    fn fabrik_solver_default() {
        let solver1 = FABRIKSolver::default();
        let solver2 = FABRIKSolver::new();
        assert_eq!(solver1.max_iterations, solver2.max_iterations);
    }

    #[test]
    fn fabrik_simple_chain() {
        let joints = vec![
            IKJoint::new(Vec3::ZERO, 1.0),
            IKJoint::new(Vec3::new(1.0, 0.0, 0.0), 1.0),
        ];
        let solver = FABRIKSolver::new();
        let result = solver.solve(&joints, Vec3::new(2.0, 0.0, 0.0));
        assert_eq!(result.len(), 2);
        assert!(result[1].distance(Vec3::new(2.0, 0.0, 0.0)) < 0.1);
    }

    #[test]
    fn fabrik_reaches_target_in_reach() {
        let joints = vec![
            IKJoint::new(Vec3::ZERO, 1.5),
            IKJoint::new(Vec3::new(1.5, 0.0, 0.0), 1.5),
        ];
        let solver = FABRIKSolver::new();
        let target = Vec3::new(2.0, 1.0, 0.0);
        let result = solver.solve(&joints, target);
        let error = result[result.len() - 1].distance(target);
        assert!(error < 0.1);
    }

    #[test]
    fn fabrik_handles_unreachable() {
        let joints = vec![
            IKJoint::new(Vec3::ZERO, 1.0),
            IKJoint::new(Vec3::new(1.0, 0.0, 0.0), 1.0),
        ];
        let solver = FABRIKSolver::new();
        let target = Vec3::new(100.0, 100.0, 100.0);
        let result = solver.solve(&joints, target);
        assert_eq!(result.len(), 2);
        // Chain should extend toward target
        let chain_length: f32 = joints.iter().map(|j| j.length).sum();
        assert!(result[result.len() - 1].distance(Vec3::ZERO) <= chain_length * 1.1);
    }

    #[test]
    fn fabrik_preserves_chain_length() {
        let joints = vec![
            IKJoint::new(Vec3::ZERO, 1.0),
            IKJoint::new(Vec3::new(1.0, 0.0, 0.0), 1.0),
            IKJoint::new(Vec3::new(2.0, 0.0, 0.0), 1.0),
        ];
        let solver = FABRIKSolver::new();
        let result = solver.solve(&joints, Vec3::new(2.5, 0.5, 0.0));

        for i in 0..result.len() - 1 {
            let expected_dist = joints[i + 1].length;
            let actual_dist = result[i].distance(result[i + 1]);
            assert!((actual_dist - expected_dist).abs() < 0.01);
        }
    }

    #[test]
    fn fabrik_single_joint() {
        let joints = vec![IKJoint::new(Vec3::ZERO, 1.0)];
        let solver = FABRIKSolver::new();
        let result = solver.solve(&joints, Vec3::new(0.5, 0.5, 0.0));
        assert_eq!(result.len(), 1);
    }

    #[test]
    fn fabrik_long_chain() {
        let mut joints = Vec::new();
        for i in 0..10 {
            joints.push(IKJoint::new(Vec3::new(i as f32, 0.0, 0.0), 1.0));
        }
        let solver = FABRIKSolver::new();
        let result = solver.solve(&joints, Vec3::new(5.0, 5.0, 0.0));
        assert_eq!(result.len(), 10);
    }

    #[test]
    fn fabrik_converges() {
        let joints = vec![
            IKJoint::new(Vec3::ZERO, 1.0),
            IKJoint::new(Vec3::new(1.0, 0.0, 0.0), 1.0),
        ];
        let solver = FABRIKSolver::with_iterations(100).with_max_iterations(100);
        let target = Vec3::new(1.5, 0.5, 0.0);
        let result = solver.solve(&joints, target);
        assert!(result[result.len() - 1].distance(target) < solver.tolerance);
    }

    #[test]
    fn ccd_solver_creation() {
        let solver = CCDSolver::new();
        assert_eq!(solver.max_iterations, 10);
        assert!(solver.tolerance > 0.0);
    }

    #[test]
    fn ccd_solver_default() {
        let solver1 = CCDSolver::default();
        let solver2 = CCDSolver::new();
        assert_eq!(solver1.max_iterations, solver2.max_iterations);
    }

    #[test]
    fn ccd_simple_chain() {
        let joints = vec![
            IKJoint::new(Vec3::ZERO, 1.0),
            IKJoint::new(Vec3::new(1.0, 0.0, 0.0), 1.0),
        ];
        let solver = CCDSolver::new();
        let result = solver.solve(&joints, Vec3::new(2.0, 0.0, 0.0));
        assert_eq!(result.len(), 2);
        assert!(result[1].distance(Vec3::new(2.0, 0.0, 0.0)) < 0.2);
    }

    #[test]
    fn ccd_reaches_target() {
        let joints = vec![
            IKJoint::new(Vec3::ZERO, 1.0),
            IKJoint::new(Vec3::new(1.0, 0.0, 0.0), 1.0),
        ];
        let solver = CCDSolver::new();
        let target = Vec3::new(1.5, 0.5, 0.0);
        let result = solver.solve(&joints, target);
        assert!(result[result.len() - 1].distance(target) < 0.1);
    }

    #[test]
    fn ccd_handles_zero_angle() {
        let joints = vec![
            IKJoint::new(Vec3::ZERO, 1.0),
            IKJoint::new(Vec3::new(1.0, 0.0, 0.0), 1.0),
        ];
        let solver = CCDSolver::new();
        let result = solver.solve(&joints, Vec3::new(2.0, 0.0, 0.0));
        assert_eq!(result.len(), 2);
    }

    #[test]
    fn ccd_long_chain() {
        let mut joints = Vec::new();
        for i in 0..8 {
            joints.push(IKJoint::new(Vec3::new(i as f32, 0.0, 0.0), 1.0));
        }
        let solver = CCDSolver::new();
        let result = solver.solve(&joints, Vec3::new(4.0, 4.0, 0.0));
        assert_eq!(result.len(), 8);
    }

    #[test]
    fn ccd_converges() {
        let joints = vec![
            IKJoint::new(Vec3::ZERO, 1.0),
            IKJoint::new(Vec3::new(1.0, 0.0, 0.0), 1.0),
        ];
        let solver = CCDSolver::with_iterations(100).with_max_iterations(100);
        let target = Vec3::new(1.5, 0.5, 0.0);
        let result = solver.solve(&joints, target);
        assert!(result[result.len() - 1].distance(target) < solver.tolerance);
    }

    #[test]
    fn fabrik_vs_ccd_same_input() {
        let joints = vec![
            IKJoint::new(Vec3::ZERO, 1.0),
            IKJoint::new(Vec3::new(1.0, 0.0, 0.0), 1.0),
        ];
        let fabrik = FABRIKSolver::new();
        let ccd = CCDSolver::new();
        let target = Vec3::new(1.5, 0.5, 0.0);

        let fabrik_result = fabrik.solve(&joints, target);
        let ccd_result = ccd.solve(&joints, target);

        assert_eq!(fabrik_result.len(), ccd_result.len());
    }

    #[test]
    fn fabrik_deterministic() {
        let joints = vec![
            IKJoint::new(Vec3::ZERO, 1.0),
            IKJoint::new(Vec3::new(1.0, 0.0, 0.0), 1.0),
        ];
        let solver = FABRIKSolver::new();
        let target = Vec3::new(1.5, 0.5, 0.0);

        let result1 = solver.solve(&joints, target);
        let result2 = solver.solve(&joints, target);

        for i in 0..result1.len() {
            assert!((result1[i] - result2[i]).length() < 1e-10);
        }
    }

    #[test]
    fn ccd_deterministic() {
        let joints = vec![
            IKJoint::new(Vec3::ZERO, 1.0),
            IKJoint::new(Vec3::new(1.0, 0.0, 0.0), 1.0),
        ];
        let solver = CCDSolver::new();
        let target = Vec3::new(1.5, 0.5, 0.0);

        let result1 = solver.solve(&joints, target);
        let result2 = solver.solve(&joints, target);

        for i in 0..result1.len() {
            assert!((result1[i] - result2[i]).length() < 1e-10);
        }
    }

    #[test]
    fn fabrik_extended_solver() {
        let solver = FABRIKSolver::new()
            .with_iterations(50);
        assert_eq!(solver.max_iterations, 50);
    }

    #[test]
    fn ccd_extended_solver() {
        let solver = CCDSolver::new()
            .with_iterations(50);
        assert_eq!(solver.max_iterations, 50);
    }

    #[test]
    fn fabrik_target_at_root() {
        let joints = vec![
            IKJoint::new(Vec3::ZERO, 1.0),
            IKJoint::new(Vec3::new(1.0, 0.0, 0.0), 1.0),
        ];
        let solver = FABRIKSolver::new();
        let result = solver.solve(&joints, Vec3::ZERO);
        assert_eq!(result.len(), 2);
        assert!(result[0].distance(Vec3::ZERO) < 0.1);
    }
}

impl FABRIKSolver {
    pub fn with_max_iterations(mut self, iterations: usize) -> Self {
        self.max_iterations = iterations;
        self
    }
}

impl CCDSolver {
    pub fn with_max_iterations(mut self, iterations: usize) -> Self {
        self.max_iterations = iterations;
        self
    }
}
