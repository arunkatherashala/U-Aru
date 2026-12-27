//! Constraint system for glue, joints, and fracture dynamics.
//!
//! Features:
//! - Glue constraints for bonding
//! - Joint constraints with limits
//! - Fracture propagation

use glam::Vec3;
use std::collections::HashMap;

/// Type of constraint.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConstraintType {
    /// Glue constraint (rigid bond)
    Glue,
    /// Hinge joint with limits
    Hinge,
    /// Ball joint with limited rotation
    Ball,
    /// Distance constraint
    Distance,
}

/// Constraint between two bodies.
#[derive(Clone, Debug)]
pub struct Constraint {
    /// ID of first body
    pub body_a: u32,
    /// ID of second body
    pub body_b: u32,
    /// Constraint type
    pub constraint_type: ConstraintType,
    /// Rest distance (for distance constraints)
    pub rest_distance: f32,
    /// Current distance
    pub current_distance: f32,
    /// Strength [0.0, 1.0]
    pub strength: f32,
    /// Break threshold (force to break constraint)
    pub break_threshold: f32,
    /// Break force accumulated
    pub accumulated_force: f32,
    /// Is constraint active
    pub active: bool,
}

impl Constraint {
    /// Create a glue constraint.
    pub fn glue(body_a: u32, body_b: u32, strength: f32, break_threshold: f32) -> Self {
        Constraint {
            body_a,
            body_b,
            constraint_type: ConstraintType::Glue,
            rest_distance: 0.0,
            current_distance: 0.0,
            strength,
            break_threshold,
            accumulated_force: 0.0,
            active: true,
        }
    }

    /// Create a distance constraint.
    pub fn distance(body_a: u32, body_b: u32, distance: f32, strength: f32, break_threshold: f32) -> Self {
        Constraint {
            body_a,
            body_b,
            constraint_type: ConstraintType::Distance,
            rest_distance: distance,
            current_distance: distance,
            strength,
            break_threshold,
            accumulated_force: 0.0,
            active: true,
        }
    }

    /// Create a hinge joint.
    pub fn hinge(body_a: u32, body_b: u32, strength: f32, break_threshold: f32) -> Self {
        Constraint {
            body_a,
            body_b,
            constraint_type: ConstraintType::Hinge,
            rest_distance: 0.0,
            current_distance: 0.0,
            strength,
            break_threshold,
            accumulated_force: 0.0,
            active: true,
        }
    }

    /// Create a ball joint.
    pub fn ball(body_a: u32, body_b: u32, strength: f32, break_threshold: f32) -> Self {
        Constraint {
            body_a,
            body_b,
            constraint_type: ConstraintType::Ball,
            rest_distance: 0.0,
            current_distance: 0.0,
            strength,
            break_threshold,
            accumulated_force: 0.0,
            active: true,
        }
    }

    /// Check if constraint is broken.
    pub fn is_broken(&self) -> bool {
        self.accumulated_force > self.break_threshold
    }

    /// Break the constraint.
    pub fn break_constraint(&mut self) {
        self.active = false;
    }

    /// Apply force to constraint.
    pub fn apply_force(&mut self, force: f32) {
        if self.active {
            self.accumulated_force += force.abs();
            if self.is_broken() {
                self.break_constraint();
            }
        }
    }

    /// Reset accumulated force.
    pub fn reset_force(&mut self) {
        self.accumulated_force = 0.0;
    }

    /// Update constraint distance.
    pub fn update_distance(&mut self, distance: f32) {
        self.current_distance = distance;
    }

    /// Get constraint violation (how much it's stretched).
    pub fn violation(&self) -> f32 {
        (self.current_distance - self.rest_distance).max(0.0)
    }

    /// Get constraint correction (impulse to apply).
    pub fn correction(&self) -> f32 {
        if !self.active {
            return 0.0;
        }
        self.violation() * self.strength
    }
}

/// Solver for constraints.
#[derive(Clone, Debug)]
pub struct ConstraintSolver {
    /// Map of constraint IDs to constraints
    constraints: HashMap<u32, Constraint>,
    /// Next constraint ID
    next_id: u32,
}

impl ConstraintSolver {
    /// Create a new constraint solver.
    pub fn new() -> Self {
        ConstraintSolver {
            constraints: HashMap::new(),
            next_id: 0,
        }
    }

    /// Add a constraint.
    pub fn add_constraint(&mut self, constraint: Constraint) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        self.constraints.insert(id, constraint);
        id
    }

    /// Remove a constraint.
    pub fn remove_constraint(&mut self, id: u32) -> Option<Constraint> {
        self.constraints.remove(&id)
    }

    /// Get constraint by ID.
    pub fn get_constraint(&self, id: u32) -> Option<&Constraint> {
        self.constraints.get(&id)
    }

    /// Get mutable constraint by ID.
    pub fn get_constraint_mut(&mut self, id: u32) -> Option<&mut Constraint> {
        self.constraints.get_mut(&id)
    }

    /// Solve all constraints (Gauss-Seidel iteration).
    pub fn solve(&mut self, iterations: u32) {
        for _ in 0..iterations {
            for constraint in self.constraints.values_mut() {
                if !constraint.active {
                    continue;
                }

                match constraint.constraint_type {
                    ConstraintType::Glue => {
                        // Glue keeps bodies together - no violation allowed
                        constraint.apply_force(constraint.violation() * 100.0);
                    }
                    ConstraintType::Distance => {
                        // Distance keeps bodies at specific distance
                        let correction = constraint.correction();
                        constraint.apply_force(correction.abs());
                    }
                    ConstraintType::Hinge => {
                        // Hinge allows rotation around axis
                        let correction = constraint.correction() * 0.5;
                        constraint.apply_force(correction.abs());
                    }
                    ConstraintType::Ball => {
                        // Ball joint allows rotation in all directions
                        let correction = constraint.correction() * 0.3;
                        constraint.apply_force(correction.abs());
                    }
                }
            }
        }
    }

    /// Get all constraints.
    pub fn get_constraints(&self) -> Vec<&Constraint> {
        self.constraints.values().collect()
    }

    /// Get active constraint count.
    pub fn active_count(&self) -> u32 {
        self.constraints.values().filter(|c| c.active).count() as u32
    }

    /// Get broken constraint count.
    pub fn broken_count(&self) -> u32 {
        self.constraints.values().filter(|c| c.is_broken()).count() as u32
    }

    /// Update all constraints with new distances.
    pub fn update_all(&mut self, positions: &[(u32, u32, Vec3, Vec3)]) {
        for constraint in self.constraints.values_mut() {
            // Find positions for the two bodies
            let pos_a = positions
                .iter()
                .find(|(id, _, _, _)| *id == constraint.body_a)
                .map(|(_, _, pos, _)| *pos);
            let pos_b = positions
                .iter()
                .find(|(id, _, _, _)| *id == constraint.body_b)
                .map(|(_, _, pos, _)| *pos);

            if let (Some(a), Some(b)) = (pos_a, pos_b) {
                let distance = (b - a).length();
                constraint.update_distance(distance);
            }
        }
    }

    /// Remove all broken constraints.
    pub fn cleanup_broken(&mut self) {
        self.constraints.retain(|_, c| !c.is_broken());
    }

    /// Reset all constraint forces.
    pub fn reset_forces(&mut self) {
        for constraint in self.constraints.values_mut() {
            constraint.reset_force();
        }
    }

    /// Get constraints between two bodies.
    pub fn get_constraints_between(&self, body_a: u32, body_b: u32) -> Vec<&Constraint> {
        self.constraints
            .values()
            .filter(|c| (c.body_a == body_a && c.body_b == body_b) || (c.body_a == body_b && c.body_b == body_a))
            .collect()
    }

    /// Total constraint count.
    pub fn count(&self) -> u32 {
        self.constraints.len() as u32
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
    fn test_constraint_creation() {
        let c = Constraint::glue(0, 1, 0.5, 100.0);
        assert_eq!(c.body_a, 0);
        assert_eq!(c.body_b, 1);
        assert_eq!(c.constraint_type, ConstraintType::Glue);
        assert!(c.active);
    }

    #[test]
    fn test_constraint_distance() {
        let c = Constraint::distance(0, 1, 5.0, 0.5, 100.0);
        assert_eq!(c.rest_distance, 5.0);
        assert_eq!(c.constraint_type, ConstraintType::Distance);
    }

    #[test]
    fn test_constraint_hinge() {
        let c = Constraint::hinge(0, 1, 0.8, 50.0);
        assert_eq!(c.constraint_type, ConstraintType::Hinge);
    }

    #[test]
    fn test_constraint_ball() {
        let c = Constraint::ball(0, 1, 0.9, 75.0);
        assert_eq!(c.constraint_type, ConstraintType::Ball);
    }

    #[test]
    fn test_constraint_violation() {
        let mut c = Constraint::distance(0, 1, 5.0, 0.5, 100.0);
        c.update_distance(7.0);
        assert_eq!(c.violation(), 2.0);
    }

    #[test]
    fn test_constraint_correction() {
        let mut c = Constraint::distance(0, 1, 5.0, 0.5, 100.0);
        c.update_distance(7.0);
        let corr = c.correction();
        assert!(corr > 0.0);
    }

    #[test]
    fn test_constraint_apply_force() {
        let mut c = Constraint::glue(0, 1, 0.5, 100.0);
        c.apply_force(50.0);
        assert_eq!(c.accumulated_force, 50.0);
    }

    #[test]
    fn test_constraint_break() {
        let mut c = Constraint::glue(0, 1, 0.5, 100.0);
        c.apply_force(101.0);
        assert!(c.is_broken());
        assert!(!c.active);
    }

    #[test]
    fn test_constraint_reset_force() {
        let mut c = Constraint::glue(0, 1, 0.5, 100.0);
        c.apply_force(50.0);
        c.reset_force();
        assert_eq!(c.accumulated_force, 0.0);
    }

    #[test]
    fn test_constraint_solver_creation() {
        let solver = ConstraintSolver::new();
        assert_eq!(solver.count(), 0);
    }

    #[test]
    fn test_constraint_solver_add() {
        let mut solver = ConstraintSolver::new();
        let c = Constraint::glue(0, 1, 0.5, 100.0);
        let id = solver.add_constraint(c);
        assert_eq!(solver.count(), 1);
        assert!(solver.get_constraint(id).is_some());
    }

    #[test]
    fn test_constraint_solver_remove() {
        let mut solver = ConstraintSolver::new();
        let c = Constraint::glue(0, 1, 0.5, 100.0);
        let id = solver.add_constraint(c);
        let removed = solver.remove_constraint(id);
        assert!(removed.is_some());
        assert_eq!(solver.count(), 0);
    }

    #[test]
    fn test_constraint_solver_get() {
        let mut solver = ConstraintSolver::new();
        let c = Constraint::glue(0, 1, 0.5, 100.0);
        let id = solver.add_constraint(c);
        assert!(solver.get_constraint(id).is_some());
    }

    #[test]
    fn test_constraint_solver_active_count() {
        let mut solver = ConstraintSolver::new();
        let c1 = Constraint::glue(0, 1, 0.5, 100.0);
        let mut c2 = Constraint::glue(1, 2, 0.5, 100.0);
        c2.break_constraint();
        solver.add_constraint(c1);
        solver.add_constraint(c2);
        assert_eq!(solver.active_count(), 1);
    }

    #[test]
    fn test_constraint_solver_broken_count() {
        let mut solver = ConstraintSolver::new();
        let c1 = Constraint::glue(0, 1, 0.5, 100.0);
        let mut c2 = Constraint::glue(1, 2, 0.5, 100.0);
        c2.break_constraint();
        solver.add_constraint(c1);
        solver.add_constraint(c2);
        assert_eq!(solver.broken_count(), 1);
    }

    #[test]
    fn test_constraint_solver_solve() {
        let mut solver = ConstraintSolver::new();
        let mut c = Constraint::distance(0, 1, 5.0, 0.5, 100.0);
        c.update_distance(7.0);
        solver.add_constraint(c);
        solver.solve(10);
        // After solve, constraint should have accumulated force
        let constraint = solver.get_constraint(0).unwrap();
        assert!(constraint.accumulated_force > 0.0);
    }

    #[test]
    fn test_constraint_solver_cleanup_broken() {
        let mut solver = ConstraintSolver::new();
        let c1 = Constraint::glue(0, 1, 0.5, 100.0);
        let mut c2 = Constraint::glue(1, 2, 0.5, 100.0);
        c2.break_constraint();
        solver.add_constraint(c1);
        solver.add_constraint(c2);
        solver.cleanup_broken();
        assert_eq!(solver.count(), 1);
    }

    #[test]
    fn test_constraint_solver_reset_forces() {
        let mut solver = ConstraintSolver::new();
        let mut c = Constraint::glue(0, 1, 0.5, 100.0);
        c.apply_force(50.0);
        solver.add_constraint(c);
        solver.reset_forces();
        assert_eq!(solver.get_constraint(0).unwrap().accumulated_force, 0.0);
    }

    #[test]
    fn test_constraint_solver_get_constraints_between() {
        let mut solver = ConstraintSolver::new();
        solver.add_constraint(Constraint::glue(0, 1, 0.5, 100.0));
        solver.add_constraint(Constraint::glue(1, 2, 0.5, 100.0));
        solver.add_constraint(Constraint::glue(0, 2, 0.5, 100.0));

        let between = solver.get_constraints_between(0, 1);
        assert_eq!(between.len(), 1);
    }

    #[test]
    fn test_constraint_multiple_operations() {
        let mut solver = ConstraintSolver::new();
        for i in 0..10 {
            solver.add_constraint(Constraint::glue(i, i + 1, 0.5, 100.0));
        }
        assert_eq!(solver.count(), 10);

        solver.solve(5);
        let broken = solver.broken_count();

        solver.cleanup_broken();
        assert_eq!(solver.broken_count(), broken);
    }

    #[test]
    fn test_constraint_type_equality() {
        assert_eq!(ConstraintType::Glue, ConstraintType::Glue);
        assert_ne!(ConstraintType::Glue, ConstraintType::Distance);
    }

    #[test]
    fn test_constraint_solver_default() {
        let solver = ConstraintSolver::default();
        assert_eq!(solver.count(), 0);
    }

    #[test]
    fn test_constraint_no_violation_no_correction() {
        let mut c = Constraint::distance(0, 1, 5.0, 0.5, 100.0);
        c.update_distance(5.0);
        assert_eq!(c.violation(), 0.0);
        assert_eq!(c.correction(), 0.0);
    }

    #[test]
    fn test_constraint_inactive_no_correction() {
        let mut c = Constraint::distance(0, 1, 5.0, 0.5, 100.0);
        c.update_distance(7.0);
        c.break_constraint();
        assert_eq!(c.correction(), 0.0);
    }

    #[test]
    fn test_constraint_solver_update_all() {
        let mut solver = ConstraintSolver::new();
        solver.add_constraint(Constraint::distance(0, 1, 5.0, 0.5, 100.0));

        let positions = vec![
            (0, 0, Vec3::ZERO, Vec3::ZERO),
            (1, 0, Vec3::new(5.0, 0.0, 0.0), Vec3::ZERO),
        ];

        solver.update_all(&positions);
        let c = solver.get_constraint(0).unwrap();
        assert!((c.current_distance - 5.0).abs() < 0.01);
    }

    #[test]
    fn test_constraint_solver_large_system() {
        let mut solver = ConstraintSolver::new();
        for i in 0..1000 {
            solver.add_constraint(Constraint::glue(i, i + 1, 0.5, 100.0));
        }
        assert_eq!(solver.count(), 1000);
        solver.solve(1);
        assert!(solver.broken_count() == 0);
    }

    #[test]
    fn test_constraint_force_accumulation() {
        let mut c = Constraint::glue(0, 1, 0.5, 100.0);
        for _ in 0..10 {
            c.apply_force(15.0);
        }
        assert!(c.is_broken());
    }

    #[test]
    fn test_constraint_solver_multiple_constraints_per_pair() {
        let mut solver = ConstraintSolver::new();
        solver.add_constraint(Constraint::glue(0, 1, 0.5, 100.0));
        solver.add_constraint(Constraint::distance(0, 1, 2.0, 0.5, 100.0));

        let between = solver.get_constraints_between(0, 1);
        assert_eq!(between.len(), 2);
    }
}
