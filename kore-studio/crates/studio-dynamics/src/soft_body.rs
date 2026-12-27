//! Soft body simulation using Verlet integration.

use glam::Vec3;

#[derive(Clone, Debug)]
pub struct SoftBodyParticle {
    pub pos: Vec3,
    pub prev_pos: Vec3,
    pub inv_mass: f32,
    pub force: Vec3,
}

impl SoftBodyParticle {
    pub fn new(pos: Vec3, inv_mass: f32) -> Self {
        Self { pos, prev_pos: pos, inv_mass, force: Vec3::ZERO }
    }
    pub fn pin(&mut self) { self.inv_mass = 0.0; }
    pub fn apply_impulse(&mut self, impulse: Vec3) {
        if self.inv_mass > 0.0 { self.prev_pos -= impulse * self.inv_mass; }
    }
}

#[derive(Debug)]
pub struct SoftBodySolver {
    pub particles: Vec<SoftBodyParticle>,
    pub constraints: Vec<DistanceConstraint>,
    pub gravity: Vec3,
    pub damping: f32,
    pub iterations: usize,
    pub dt: f32,
}

#[derive(Clone, Debug)]
pub struct DistanceConstraint {
    pub p1: usize,
    pub p2: usize,
    pub rest_distance: f32,
    pub stiffness: f32,
}

impl SoftBodySolver {
    pub fn new(gravity: Vec3) -> Self {
        Self { particles: Vec::new(), constraints: Vec::new(), gravity, damping: 0.99, iterations: 10, dt: 1.0 / 60.0 }
    }

    pub fn add_particle(&mut self, pos: Vec3, inv_mass: f32) -> usize {
        let idx = self.particles.len();
        self.particles.push(SoftBodyParticle::new(pos, inv_mass));
        idx
    }

    pub fn add_constraint(&mut self, p1: usize, p2: usize, stiffness: f32) {
        let rest_distance = (self.particles[p1].pos - self.particles[p2].pos).length();
        self.constraints.push(DistanceConstraint { p1, p2, rest_distance, stiffness });
    }

    pub fn step(&mut self, dt: f32) {
        self.dt = dt;
        for particle in &mut self.particles {
            if particle.inv_mass > 0.0 {
                let vel = (particle.pos - particle.prev_pos) * self.damping;
                let accel = (particle.force + self.gravity) * particle.inv_mass;
                particle.prev_pos = particle.pos;
                particle.pos += vel + accel * dt * dt;
                particle.force = Vec3::ZERO;
            }
        }
        for _ in 0..self.iterations { self.solve_constraints(); }
        self.resolve_collisions();
    }

    fn solve_constraints(&mut self) {
        for constraint in self.constraints.iter() {
            let (p1_pos, p1_inv_mass) = (self.particles[constraint.p1].pos, self.particles[constraint.p1].inv_mass);
            let (p2_pos, p2_inv_mass) = (self.particles[constraint.p2].pos, self.particles[constraint.p2].inv_mass);
            if p1_inv_mass + p2_inv_mass < 1e-6 { continue; }
            let delta = p2_pos - p1_pos;
            let dist = delta.length().max(1e-6);
            let error = (dist - constraint.rest_distance) / dist;
            let correction = delta * error * constraint.stiffness * 0.5;
            self.particles[constraint.p1].pos -= correction * p1_inv_mass / (p1_inv_mass + p2_inv_mass);
            self.particles[constraint.p2].pos += correction * p2_inv_mass / (p1_inv_mass + p2_inv_mass);
        }
    }

    fn resolve_collisions(&mut self) {
        for particle in &mut self.particles {
            if particle.pos.y < 0.0 {
                particle.pos.y = 0.0;
                let vel = particle.pos - particle.prev_pos;
                particle.prev_pos = particle.pos - vel * Vec3::new(0.8, -0.3, 0.8);
            }
        }
    }

    pub fn particle_velocity(&self, idx: usize) -> Vec3 {
        (self.particles[idx].pos - self.particles[idx].prev_pos) / self.dt
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn soft_body_jello_falls() {
        let mut solver = SoftBodySolver::new(Vec3::new(0.0, -9.8, 0.0));
        let (p0, p1, p2, p3) = (
            solver.add_particle(Vec3::new(0.0, 5.0, 0.0), 1.0),
            solver.add_particle(Vec3::new(1.0, 5.0, 0.0), 1.0),
            solver.add_particle(Vec3::new(0.0, 4.0, 0.0), 1.0),
            solver.add_particle(Vec3::new(1.0, 4.0, 0.0), 1.0),
        );
        solver.add_constraint(p0, p1, 1.0);
        solver.add_constraint(p0, p2, 1.0);
        solver.add_constraint(p1, p3, 1.0);
        solver.add_constraint(p2, p3, 1.0);
        let init_y = solver.particles[p0].pos.y;
        for _ in 0..100 { solver.step(0.01); }
        assert!(solver.particles[p0].pos.y < init_y && solver.particles[p0].pos.y > 0.0);
    }
}
