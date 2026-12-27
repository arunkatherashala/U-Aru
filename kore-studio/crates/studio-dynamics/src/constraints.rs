//! Constraint stacking: prismatic, revolute, ball-socket, spring.

use glam::Vec3;

#[derive(Clone, Debug)]
pub enum ConstraintType {
    BallSocket { position: Vec3, tolerance: f32 },
    Revolute { axis: Vec3, angle_limits: (f32, f32) },
    Prismatic { axis: Vec3, distance_limits: (f32, f32) },
    Spring { rest_length: f32, stiffness: f32, damping: f32 },
}

#[derive(Clone, Debug)]
pub struct Constraint {
    pub body_a: usize,
    pub body_b: usize,
    pub constraint_type: ConstraintType,
    pub accumulated_impulse: Vec3,
    pub error: f32,
}

#[derive(Clone, Debug)]
pub struct ContactProperties {
    pub hardness: f32,
    pub friction: f32,
    pub restitution: f32,
}

impl ContactProperties {
    pub fn new(h: f32, f: f32, r: f32) -> Self {
        Self { hardness: h.clamp(0.0, 1.0), friction: f.max(0.0), restitution: r.clamp(0.0, 1.0) }
    }
}

#[derive(Debug)]
pub struct ConstraintSolver {
    pub constraints: Vec<Constraint>,
    pub iterations: usize,
}

impl ConstraintSolver {
    pub fn new() -> Self {
        Self { constraints: Vec::new(), iterations: 4 }
    }
    pub fn add_ball_socket(&mut self, a: usize, b: usize, pos: Vec3, tol: f32) {
        self.constraints.push(Constraint {
            body_a: a, body_b: b,
            constraint_type: ConstraintType::BallSocket { position: pos, tolerance: tol },
            accumulated_impulse: Vec3::ZERO, error: 0.0,
        });
    }
    pub fn constraint_count(&self) -> usize { self.constraints.len() }
}

impl Default for ConstraintSolver {
    fn default() -> Self { Self::new() }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn constraint_solver_init() {
        let s = ConstraintSolver::new();
        assert_eq!(s.constraint_count(), 0);
    }
}
