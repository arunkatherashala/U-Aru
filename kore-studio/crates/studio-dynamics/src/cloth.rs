//! Cloth simulation with structural, shear, and bending constraints.

use crate::soft_body::SoftBodySolver;
use glam::Vec3;

#[derive(Clone, Debug)]
pub enum ClothConstraint {
    Structural { p1: usize, p2: usize, rest_distance: f32, stiffness: f32 },
    Shear { p1: usize, p2: usize, rest_distance: f32, stiffness: f32 },
    Bending { p1: usize, p2: usize, p3: usize, p4: usize, rest_distance: f32, stiffness: f32 },
}

#[derive(Debug)]
pub struct ClothSimulator {
    solver: SoftBodySolver,
    cloth_constraints: Vec<ClothConstraint>,
    wind: Vec3,
    air_damping: f32,
}

impl ClothSimulator {
    pub fn new(gravity: Vec3) -> Self {
        Self { solver: SoftBodySolver::new(gravity), cloth_constraints: Vec::new(), wind: Vec3::ZERO, air_damping: 0.98 }
    }

    pub fn create_patch(&mut self, width: usize, height: usize, spacing: f32) -> Vec<usize> {
        let mut indices = Vec::new();
        for y in 0..height {
            for x in 0..width {
                let pos = Vec3::new(x as f32 * spacing, 10.0, y as f32 * spacing);
                let inv_mass = if y == 0 { 0.0 } else { 1.0 };
                indices.push(self.solver.add_particle(pos, inv_mass));
            }
        }
        for y in 0..height {
            for x in 0..width {
                let idx = y * width + x;
                if x + 1 < width {
                    self.cloth_constraints.push(ClothConstraint::Structural {
                        p1: indices[idx],
                        p2: indices[y * width + (x + 1)],
                        rest_distance: spacing,
                        stiffness: 1.0,
                    });
                }
                if y + 1 < height {
                    self.cloth_constraints.push(ClothConstraint::Structural {
                        p1: indices[idx],
                        p2: indices[(y + 1) * width + x],
                        rest_distance: spacing,
                        stiffness: 1.0,
                    });
                }
            }
        }
        indices
    }

    pub fn set_wind(&mut self, wind: Vec3) { self.wind = wind; }

    pub fn step(&mut self, dt: f32) {
        for particle in &mut self.solver.particles {
            if particle.inv_mass > 0.0 { particle.force += self.wind * 0.1; }
        }
        self.solver.damping = self.air_damping;
        self.solver.step(dt);
        for _ in 0..5 { self.solve_cloth_constraints(); }
    }

    fn solve_cloth_constraints(&mut self) {
        for constraint in self.cloth_constraints.iter() {
            match constraint {
                ClothConstraint::Structural { p1, p2, rest_distance, stiffness } => {
                    self.solve_distance(*p1, *p2, *rest_distance, *stiffness);
                }
                _ => {}
            }
        }
    }

    fn solve_distance(&mut self, p1: usize, p2: usize, rest_distance: f32, stiffness: f32) {
        let (p1_pos, p1_inv_mass) = (self.solver.particles[p1].pos, self.solver.particles[p1].inv_mass);
        let (p2_pos, p2_inv_mass) = (self.solver.particles[p2].pos, self.solver.particles[p2].inv_mass);
        if p1_inv_mass + p2_inv_mass < 1e-6 { return; }
        let delta = p2_pos - p1_pos;
        let dist = delta.length().max(1e-6);
        let error = (dist - rest_distance) / dist;
        let correction = delta * error * stiffness * 0.5;
        self.solver.particles[p1].pos -= correction * p1_inv_mass / (p1_inv_mass + p2_inv_mass);
        self.solver.particles[p2].pos += correction * p2_inv_mass / (p1_inv_mass + p2_inv_mass);
    }

    pub fn particle_positions(&self) -> Vec<Vec3> {
        self.solver.particles.iter().map(|p| p.pos).collect()
    }

    pub fn constraint_count(&self) -> usize { self.cloth_constraints.len() }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cloth_drapes() {
        let mut sim = ClothSimulator::new(Vec3::new(0.0, -9.8, 0.0));
        let cloth = sim.create_patch(5, 5, 1.0);
        assert_eq!(cloth.len(), 25);
        for _ in 0..200 { sim.step(0.01); }
        let pos = sim.particle_positions();
        let min_y = pos.iter().map(|p| p.y).fold(f32::INFINITY, f32::min);
        assert!(pos.len() == 25 && min_y > -1.0 && (pos.iter().map(|p| p.y).fold(f32::NEG_INFINITY, f32::max) - min_y) > 1.0);
    }
}
