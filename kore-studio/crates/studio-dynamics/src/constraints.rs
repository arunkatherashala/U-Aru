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
    pub fn steel() -> Self { Self::new(0.95, 0.2, 0.3) }
    pub fn rubber() -> Self { Self::new(0.5, 0.8, 0.6) }
    pub fn cloth() -> Self { Self::new(0.1, 0.9, 0.0) }
}

#[derive(Debug)]
pub struct ConstraintSolver {
    pub constraints: Vec<Constraint>,
    pub contact_properties: Vec<ContactProperties>,
    pub iterations: usize,
    pub warm_start: bool,
}

impl ConstraintSolver {
    pub fn new() -> Self {
        Self { constraints: Vec::new(), contact_properties: Vec::new(), iterations: 4, warm_start: true }
    }

    pub fn add_ball_socket(&mut self, a: usize, b: usize, pos: Vec3, tol: f32) {
        self.constraints.push(Constraint {
            body_a: a, body_b: b,
            constraint_type: ConstraintType::BallSocket { position: pos, tolerance: tol },
            accumulated_impulse: Vec3::ZERO, error: 0.0,
        });
    }

    pub fn add_revolute(&mut self, a: usize, b: usize, axis: Vec3, limits: (f32, f32)) {
        self.constraints.push(Constraint {
            body_a: a, body_b: b,
            constraint_type: ConstraintType::Revolute { axis: axis.normalize(), angle_limits: limits },
            accumulated_impulse: Vec3::ZERO, error: 0.0,
        });
    }

    pub fn add_prismatic(&mut self, a: usize, b: usize, axis: Vec3, limits: (f32, f32)) {
        self.constraints.push(Constraint {
            body_a: a, body_b: b,
            constraint_type: ConstraintType::Prismatic { axis: axis.normalize(), distance_limits: limits },
            accumulated_impulse: Vec3::ZERO, error: 0.0,
        });
    }

    pub fn add_spring(&mut self, a: usize, b: usize, rest: f32, stiff: f32, damp: f32) {
        self.constraints.push(Constraint {
            body_a: a, body_b: b,
            constraint_type: ConstraintType::Spring { rest_length: rest, stiffness: stiff, damping: damp },
            accumulated_impulse: Vec3::ZERO, error: 0.0,
        });
    }

    pub fn solve(&mut self, _dt: f32) {
        for _ in 0..self.iterations {
            for _constraint in &mut self.constraints { /* TODO: solve */ }
        }
    }

    pub fn constraint_count(&self) -> usize { self.constraints.len() }
    pub fn set_iterations(&mut self, iter: usize) { self.iterations = iter.clamp(1, 10); }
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
