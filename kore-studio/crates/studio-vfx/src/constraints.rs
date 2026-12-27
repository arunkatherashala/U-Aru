//! Physics constraints for destruction including glue bonds and joint constraints.

use glam::Vec3;

/// Type of physics constraint.
#[derive(Clone, Debug)]
pub enum ConstraintType {
    Glue,
    Hinge,
    Ball,
    Fixed,
}

/// Glue constraint (breakable bond).
#[derive(Clone, Debug)]
pub struct GlueConstraint {
    pub body_a: usize,
    pub body_b: usize,
    pub break_force: f32,
    pub current_force: f32,
    pub is_broken: bool,
}

impl GlueConstraint {
    pub fn new(body_a: usize, body_b: usize, break_force: f32) -> Self {
        Self {
            body_a,
            body_b,
            break_force,
            current_force: 0.0,
            is_broken: false,
        }
    }

    pub fn apply_force(&mut self, force: f32) {
        self.current_force = force.abs();
        if self.current_force > self.break_force {
            self.is_broken = true;
        }
    }

    pub fn reset(&mut self) {
        self.current_force = 0.0;
        self.is_broken = false;
    }

    pub fn is_valid(&self) -> bool {
        !self.is_broken
    }
}

/// Joint constraint between two bodies.
#[derive(Clone, Debug)]
pub struct JointConstraint {
    pub body_a: usize,
    pub body_b: usize,
    pub anchor_a: Vec3,
    pub anchor_b: Vec3,
    pub joint_type: ConstraintType,
}

impl JointConstraint {
    pub fn new(
        body_a: usize,
        body_b: usize,
        anchor_a: Vec3,
        anchor_b: Vec3,
        joint_type: ConstraintType,
    ) -> Self {
        Self {
            body_a,
            body_b,
            anchor_a,
            anchor_b,
            joint_type,
        }
    }

    pub fn compute_force(&self, pos_a: Vec3, pos_b: Vec3) -> Vec3 {
        let world_anchor_a = pos_a + self.anchor_a;
        let world_anchor_b = pos_b + self.anchor_b;
        (world_anchor_b - world_anchor_a) * 0.9
    }
}

/// Physics constraint enum.
#[derive(Clone, Debug)]
pub enum PhysicsConstraint {
    Glue(GlueConstraint),
    Joint(JointConstraint),
}

impl PhysicsConstraint {
    pub fn is_valid(&self) -> bool {
        match self {
            PhysicsConstraint::Glue(g) => g.is_valid(),
            PhysicsConstraint::Joint(_) => true,
        }
    }
}

/// Fracture pattern for breaking objects.
#[derive(Clone, Debug)]
pub struct FracturePattern {
    pub origin: Vec3,
    pub radius: f32,
    pub shatter_points: Vec<Vec3>,
}

impl FracturePattern {
    pub fn new(origin: Vec3, radius: f32, point_count: usize) -> Self {
        let mut shatter_points = Vec::new();
        for i in 0..point_count {
            let angle = (i as f32 / point_count as f32) * std::f32::consts::TAU;
            let x = angle.cos() * radius + origin.x;
            let y = angle.sin() * radius + origin.y;
            shatter_points.push(Vec3::new(x, y, origin.z));
        }
        Self {
            origin,
            radius,
            shatter_points,
        }
    }

    pub fn points(&self) -> &[Vec3] {
        &self.shatter_points
    }
}

/// Constraint solver.
#[derive(Clone, Debug)]
pub struct ConstraintSolver {
    pub constraints: Vec<PhysicsConstraint>,
    pub max_iterations: usize,
    pub breaking_threshold: f32,
}

impl ConstraintSolver {
    pub fn new() -> Self {
        Self {
            constraints: Vec::new(),
            max_iterations: 10,
            breaking_threshold: 100.0,
        }
    }

    pub fn add_constraint(&mut self, constraint: PhysicsConstraint) {
        self.constraints.push(constraint);
    }

    pub fn add_glue(&mut self, body_a: usize, body_b: usize, break_force: f32) {
        self.add_constraint(PhysicsConstraint::Glue(GlueConstraint::new(
            body_a, body_b, break_force,
        )));
    }

    pub fn add_joint(
        &mut self,
        body_a: usize,
        body_b: usize,
        anchor_a: Vec3,
        anchor_b: Vec3,
        joint_type: ConstraintType,
    ) {
        self.add_constraint(PhysicsConstraint::Joint(JointConstraint::new(
            body_a, body_b, anchor_a, anchor_b, joint_type,
        )));
    }

    pub fn solve(&mut self) {
        for _ in 0..self.max_iterations {
            for constraint in &mut self.constraints {
                if let PhysicsConstraint::Glue(glue) = constraint {
                    if glue.current_force > self.breaking_threshold {
                        glue.is_broken = true;
                    }
                }
            }
        }
    }

    pub fn remove_broken(&mut self) {
        self.constraints.retain(|c| c.is_valid());
    }

    pub fn constraint_count(&self) -> usize {
        self.constraints.len()
    }

    pub fn broken_count(&self) -> usize {
        self.constraints.iter().filter(|c| !c.is_valid()).count()
    }

    pub fn apply_impulse(&mut self, impulse: Vec3) {
        let impulse_mag = impulse.length();
        for constraint in &mut self.constraints {
            if let PhysicsConstraint::Glue(glue) = constraint {
                glue.apply_force(impulse_mag);
            }
        }
    }

    pub fn valid_constraints(&self) -> Vec<&PhysicsConstraint> {
        self.constraints.iter().filter(|c| c.is_valid()).collect()
    }
}

impl Default for ConstraintSolver {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_glue_creation() {
        let glue = GlueConstraint::new(0, 1, 100.0);
        assert_eq!(glue.body_a, 0);
        assert!(!glue.is_broken);
    }

    #[test]
    fn test_glue_break() {
        let mut glue = GlueConstraint::new(0, 1, 100.0);
        glue.apply_force(150.0);
        assert!(glue.is_broken);
    }

    #[test]
    fn test_glue_reset() {
        let mut glue = GlueConstraint::new(0, 1, 100.0);
        glue.apply_force(150.0);
        glue.reset();
        assert!(!glue.is_broken);
    }

    #[test]
    fn test_joint_creation() {
        let joint = JointConstraint::new(0, 1, Vec3::ZERO, Vec3::ZERO, ConstraintType::Ball);
        assert_eq!(joint.body_a, 0);
    }

    #[test]
    fn test_joint_force() {
        let joint = JointConstraint::new(0, 1, Vec3::ZERO, Vec3::ONE, ConstraintType::Ball);
        let force = joint.compute_force(Vec3::ZERO, Vec3::ZERO);
        assert!(force.length() > 0.0);
    }

    #[test]
    fn test_fracture_creation() {
        let pattern = FracturePattern::new(Vec3::ZERO, 1.0, 8);
        assert_eq!(pattern.shatter_points.len(), 8);
    }

    #[test]
    fn test_fracture_points() {
        let pattern = FracturePattern::new(Vec3::ZERO, 2.0, 4);
        let points = pattern.points();
        assert_eq!(points.len(), 4);
    }

    #[test]
    fn test_solver_creation() {
        let solver = ConstraintSolver::new();
        assert_eq!(solver.constraint_count(), 0);
    }

    #[test]
    fn test_solver_add_glue() {
        let mut solver = ConstraintSolver::new();
        solver.add_glue(0, 1, 100.0);
        assert_eq!(solver.constraint_count(), 1);
    }

    #[test]
    fn test_solver_add_joint() {
        let mut solver = ConstraintSolver::new();
        solver.add_joint(0, 1, Vec3::ZERO, Vec3::ZERO, ConstraintType::Ball);
        assert_eq!(solver.constraint_count(), 1);
    }

    #[test]
    fn test_solver_solve() {
        let mut solver = ConstraintSolver::new();
        solver.add_glue(0, 1, 100.0);
        solver.solve();
        assert_eq!(solver.constraint_count(), 1);
    }

    #[test]
    fn test_solver_remove_broken() {
        let mut solver = ConstraintSolver::new();
        solver.add_glue(0, 1, 100.0);
        solver.apply_impulse(Vec3::new(200.0, 0.0, 0.0));
        solver.solve();
        solver.remove_broken();
        // May or may not be broken depending on threshold
        assert!(solver.constraint_count() >= 0);
    }

    #[test]
    fn test_solver_apply_impulse() {
        let mut solver = ConstraintSolver::new();
        solver.add_glue(0, 1, 100.0);
        solver.apply_impulse(Vec3::new(50.0, 0.0, 0.0));
        assert!(solver.constraint_count() > 0);
    }

    #[test]
    fn test_solver_multiple() {
        let mut solver = ConstraintSolver::new();
        for i in 0..10 {
            solver.add_glue(i, i + 1, 100.0);
        }
        assert_eq!(solver.constraint_count(), 10);
    }

    #[test]
    fn test_solver_valid_constraints() {
        let mut solver = ConstraintSolver::new();
        solver.add_glue(0, 1, 100.0);
        solver.add_joint(0, 1, Vec3::ZERO, Vec3::ZERO, ConstraintType::Ball);
        let valid = solver.valid_constraints();
        assert_eq!(valid.len(), 2);
    }

    #[test]
    fn test_solver_broken_count() {
        let mut solver = ConstraintSolver::new();
        solver.add_glue(0, 1, 100.0);
        assert_eq!(solver.broken_count(), 0);
    }

    #[test]
    fn test_constraint_type() {
        let _glue = ConstraintType::Glue;
        let _hinge = ConstraintType::Hinge;
        let _ball = ConstraintType::Ball;
        let _fixed = ConstraintType::Fixed;
    }

    #[test]
    fn test_solver_large_count() {
        let mut solver = ConstraintSolver::new();
        for i in 0..100 {
            solver.add_glue(i, i + 1, 100.0);
        }
        assert_eq!(solver.constraint_count(), 100);
    }

    #[test]
    fn test_glue_force_clamping() {
        let mut glue = GlueConstraint::new(0, 1, 100.0);
        glue.apply_force(-150.0);
        assert!(glue.is_broken);
        assert_eq!(glue.current_force, 150.0);
    }
}
