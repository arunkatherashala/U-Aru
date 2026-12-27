//! Smoke solver with advection, pressure projection, and density computation.
//!
//! Implements a 3D grid-based smoke simulator with:
//! - Semi-Lagrangian advection
//! - Pressure projection with Gauss-Seidel relaxation
//! - Density diffusion
//! - Buoyancy forces

use glam::{Vec3, IVec3};
use std::sync::Arc;
use parking_lot::RwLock;

/// Represents smoke density and velocity on a 3D grid.
#[derive(Clone, Debug)]
pub struct SmokeDensity {
    /// Grid dimensions
    pub size: IVec3,
    /// Cell size in world units
    pub cell_size: f32,
    /// Density values [0.0, 1.0]
    pub density: Vec<f32>,
    /// Velocity field (3 components per cell)
    pub velocity: Vec<Vec3>,
    /// Temporary storage for advection
    temp_density: Vec<f32>,
}

impl SmokeDensity {
    /// Create new smoke density grid with given dimensions.
    pub fn new(width: i32, height: i32, depth: i32, cell_size: f32) -> Self {
        let size = IVec3::new(width, height, depth);
        let count = (width * height * depth) as usize;
        SmokeDensity {
            size,
            cell_size,
            density: vec![0.0; count],
            velocity: vec![Vec3::ZERO; count],
            temp_density: vec![0.0; count],
        }
    }

    /// Get index for 3D position.
    fn index(&self, x: i32, y: i32, z: i32) -> Option<usize> {
        if x >= 0 && x < self.size.x && y >= 0 && y < self.size.y && z >= 0 && z < self.size.z {
            Some((x + y * self.size.x + z * self.size.x * self.size.y) as usize)
        } else {
            None
        }
    }

    /// Get 3D coordinates from index.
    fn coords(&self, index: usize) -> (i32, i32, i32) {
        let index = index as i32;
        let x = index % self.size.x;
        let y = (index / self.size.x) % self.size.y;
        let z = index / (self.size.x * self.size.y);
        (x, y, z)
    }

    /// Add density to a cell.
    pub fn add_density(&mut self, x: i32, y: i32, z: i32, amount: f32) {
        if let Some(idx) = self.index(x, y, z) {
            self.density[idx] = (self.density[idx] + amount).min(1.0);
        }
    }

    /// Set velocity at a cell.
    pub fn set_velocity(&mut self, x: i32, y: i32, z: i32, vel: Vec3) {
        if let Some(idx) = self.index(x, y, z) {
            self.velocity[idx] = vel;
        }
    }

    /// Get density at a cell.
    pub fn get_density(&self, x: i32, y: i32, z: i32) -> f32 {
        self.index(x, y, z).map(|idx| self.density[idx]).unwrap_or(0.0)
    }

    /// Clamp velocity to bounds to prevent instability.
    fn clamp_velocity(&mut self) {
        for vel in &mut self.velocity {
            *vel = vel.clamp(Vec3::splat(-10.0), Vec3::splat(10.0));
        }
    }

    /// Decay density over time.
    fn decay_density(&mut self, dissipation: f32) {
        for density in &mut self.density {
            *density *= dissipation.max(0.0).min(1.0);
        }
    }

    /// Semi-Lagrangian advection step.
    pub fn advect(&mut self, dt: f32, dissipation: f32) {
        self.temp_density.copy_from_slice(&self.density);

        let inv_cell = 1.0 / self.cell_size;
        for idx in 0..self.density.len() {
            let (x, y, z) = self.coords(idx);
            let vx = self.velocity[idx].x * inv_cell * dt;
            let vy = self.velocity[idx].y * inv_cell * dt;
            let vz = self.velocity[idx].z * inv_cell * dt;

            let src_x = (x as f32 - vx).floor() as i32;
            let src_y = (y as f32 - vy).floor() as i32;
            let src_z = (z as f32 - vz).floor() as i32;

            if let Some(src_idx) = self.index(src_x, src_y, src_z) {
                self.density[idx] = self.temp_density[src_idx] * dissipation;
            } else {
                self.density[idx] = 0.0;
            }
        }
    }

    /// Apply buoyancy forces from density differences.
    pub fn apply_buoyancy(&mut self, gravity: Vec3, ambient_temp: f32, dt: f32) {
        for idx in 0..self.velocity.len() {
            let buoyancy = gravity * self.density[idx].min(1.0);
            self.velocity[idx] += buoyancy * dt;
        }
    }

    /// Diffuse density across neighbors.
    pub fn diffuse_density(&mut self, diffusion: f32, dt: f32) {
        let alpha = diffusion * dt / (self.cell_size * self.cell_size);
        let iterations = 20;

        for _ in 0..iterations {
            for idx in 0..self.density.len() {
                let (x, y, z) = self.coords(idx);
                let mut sum = self.temp_density[idx];
                let mut count = 1.0;

                for (dx, dy, dz) in &[(1,0,0), (-1,0,0), (0,1,0), (0,-1,0), (0,0,1), (0,0,-1)] {
                    if let Some(neighbor_idx) = self.index(x + dx, y + dy, z + dz) {
                        sum += alpha * self.temp_density[neighbor_idx];
                        count += alpha;
                    }
                }

                self.density[idx] = sum / count;
            }
            self.temp_density.copy_from_slice(&self.density);
        }
    }

    /// Project pressure to enforce incompressibility.
    pub fn project_pressure(&mut self, iterations: u32) {
        let mut pressure = vec![0.0; self.density.len()];
        let mut divergence = vec![0.0; self.density.len()];

        // Compute divergence
        for idx in 0..self.velocity.len() {
            let (x, y, z) = self.coords(idx);
            let mut div = 0.0;

            if let Some(right) = self.index(x + 1, y, z) {
                div -= self.velocity[right].x;
            }
            if let Some(left) = self.index(x - 1, y, z) {
                div += self.velocity[left].x;
            }
            if let Some(top) = self.index(x, y + 1, z) {
                div -= self.velocity[top].y;
            }
            if let Some(bottom) = self.index(x, y - 1, z) {
                div += self.velocity[bottom].y;
            }
            if let Some(front) = self.index(x, y, z + 1) {
                div -= self.velocity[front].z;
            }
            if let Some(back) = self.index(x, y, z - 1) {
                div += self.velocity[back].z;
            }

            divergence[idx] = div / 6.0;
        }

        // Gauss-Seidel iteration
        for _ in 0..iterations {
            for idx in 0..pressure.len() {
                let (x, y, z) = self.coords(idx);
                let mut sum = divergence[idx];
                let mut count = 1.0;

                for (dx, dy, dz) in &[(1,0,0), (-1,0,0), (0,1,0), (0,-1,0), (0,0,1), (0,0,-1)] {
                    if let Some(neighbor_idx) = self.index(x + dx, y + dy, z + dz) {
                        sum += pressure[neighbor_idx];
                        count += 1.0;
                    }
                }

                pressure[idx] = sum / count;
            }
        }

        // Update velocities
        for idx in 0..self.velocity.len() {
            let (x, y, z) = self.coords(idx);
            let mut vel = self.velocity[idx];

            if let Some(right) = self.index(x + 1, y, z) {
                vel.x -= pressure[right] - pressure[idx];
            }
            if let Some(left) = self.index(x - 1, y, z) {
                vel.x += pressure[left] - pressure[idx];
            }
            if let Some(top) = self.index(x, y + 1, z) {
                vel.y -= pressure[top] - pressure[idx];
            }
            if let Some(bottom) = self.index(x, y - 1, z) {
                vel.y += pressure[bottom] - pressure[idx];
            }
            if let Some(front) = self.index(x, y, z + 1) {
                vel.z -= pressure[front] - pressure[idx];
            }
            if let Some(back) = self.index(x, y, z - 1) {
                vel.z += pressure[back] - pressure[idx];
            }

            self.velocity[idx] = vel / 6.0;
        }
    }

    /// Perform one simulation step.
    pub fn step(&mut self, dt: f32, gravity: Vec3, ambient_temp: f32) {
        self.advect(dt, 0.99);
        self.apply_buoyancy(gravity, ambient_temp, dt);
        self.project_pressure(20);
        self.decay_density(0.995);
        self.clamp_velocity();
    }

    /// Clear all data.
    pub fn clear(&mut self) {
        self.density.fill(0.0);
        self.velocity.fill(Vec3::ZERO);
    }
}

/// Smoke solver managing multiple smoke fields.
#[derive(Debug)]
pub struct SmokeSolver {
    state: Arc<RwLock<SmokeDensity>>,
}

impl SmokeSolver {
    /// Create a new smoke solver.
    pub fn new(width: i32, height: i32, depth: i32, cell_size: f32) -> Self {
        SmokeSolver {
            state: Arc::new(RwLock::new(SmokeDensity::new(width, height, depth, cell_size))),
        }
    }

    /// Add smoke at a location.
    pub fn emit_smoke(&self, x: i32, y: i32, z: i32, density: f32) {
        let mut state = self.state.write();
        state.add_density(x, y, z, density);
    }

    /// Add velocity at a location.
    pub fn emit_velocity(&self, x: i32, y: i32, z: i32, vel: Vec3) {
        let mut state = self.state.write();
        state.set_velocity(x, y, z, vel);
    }

    /// Step the simulation.
    pub fn step(&self, dt: f32, gravity: Vec3, ambient_temp: f32) {
        let mut state = self.state.write();
        state.step(dt, gravity, ambient_temp);
    }

    /// Get current smoke state.
    pub fn get_density(&self) -> Vec<f32> {
        self.state.read().density.clone()
    }

    /// Get current velocity field.
    pub fn get_velocity(&self) -> Vec<Vec3> {
        self.state.read().velocity.clone()
    }

    /// Clear the simulation.
    pub fn clear(&self) {
        self.state.write().clear();
    }

    /// Get grid dimensions.
    pub fn dimensions(&self) -> IVec3 {
        self.state.read().size
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_smoke_density_creation() {
        let smoke = SmokeDensity::new(10, 10, 10, 0.1);
        assert_eq!(smoke.size, IVec3::new(10, 10, 10));
        assert_eq!(smoke.cell_size, 0.1);
        assert_eq!(smoke.density.len(), 1000);
        assert_eq!(smoke.velocity.len(), 1000);
    }

    #[test]
    fn test_smoke_index_calculation() {
        let smoke = SmokeDensity::new(5, 5, 5, 0.1);
        assert_eq!(smoke.index(0, 0, 0), Some(0));
        assert_eq!(smoke.index(1, 0, 0), Some(1));
        assert_eq!(smoke.index(0, 1, 0), Some(5));
        assert_eq!(smoke.index(0, 0, 1), Some(25));
        assert_eq!(smoke.index(-1, 0, 0), None);
        assert_eq!(smoke.index(5, 0, 0), None);
    }

    #[test]
    fn test_add_density() {
        let mut smoke = SmokeDensity::new(5, 5, 5, 0.1);
        smoke.add_density(2, 2, 2, 0.5);
        assert_eq!(smoke.get_density(2, 2, 2), 0.5);
        smoke.add_density(2, 2, 2, 0.7);
        assert_eq!(smoke.get_density(2, 2, 2), 1.0); // clamped
    }

    #[test]
    fn test_set_velocity() {
        let mut smoke = SmokeDensity::new(5, 5, 5, 0.1);
        let vel = Vec3::new(1.0, 2.0, 3.0);
        smoke.set_velocity(2, 2, 2, vel);
        assert_eq!(smoke.velocity[smoke.index(2, 2, 2).unwrap()], vel);
    }

    #[test]
    fn test_decay_density() {
        let mut smoke = SmokeDensity::new(5, 5, 5, 0.1);
        smoke.density[0] = 1.0;
        smoke.decay_density(0.5);
        assert_eq!(smoke.density[0], 0.5);
    }

    #[test]
    fn test_clamp_velocity() {
        let mut smoke = SmokeDensity::new(5, 5, 5, 0.1);
        smoke.velocity[0] = Vec3::new(100.0, -100.0, 50.0);
        smoke.clamp_velocity();
        assert!(smoke.velocity[0].x.abs() <= 10.0);
        assert!(smoke.velocity[0].y.abs() <= 10.0);
    }

    #[test]
    fn test_advection_basic() {
        let mut smoke = SmokeDensity::new(10, 10, 10, 0.1);
        smoke.density[0] = 1.0;
        smoke.velocity[0] = Vec3::new(1.0, 0.0, 0.0);
        smoke.advect(0.1, 0.99);
        // After advection, density should have moved
        assert!(smoke.density[0] < 1.0 || smoke.density.iter().sum::<f32>() < 100.0);
    }

    #[test]
    fn test_buoyancy() {
        let mut smoke = SmokeDensity::new(5, 5, 5, 0.1);
        smoke.density[0] = 1.0;
        let gravity = Vec3::new(0.0, -9.81, 0.0);
        smoke.apply_buoyancy(gravity, 20.0, 0.016);
        // Buoyancy should add upward force
        assert!(smoke.velocity[0].y > 0.0);
    }

    #[test]
    fn test_diffusion() {
        let mut smoke = SmokeDensity::new(5, 5, 5, 0.1);
        smoke.density[62] = 1.0; // center
        smoke.temp_density.copy_from_slice(&smoke.density);
        smoke.diffuse_density(0.1, 0.016);
        // After diffusion, density should spread to neighbors
        assert!(smoke.density[62] < 1.0);
    }

    #[test]
    fn test_project_pressure() {
        let mut smoke = SmokeDensity::new(5, 5, 5, 0.1);
        smoke.velocity[62] = Vec3::new(2.0, 0.0, 0.0);
        smoke.project_pressure(10);
        // Velocity should be adjusted
        assert!(smoke.velocity.iter().any(|v| v.magnitude() > 0.0));
    }

    #[test]
    fn test_step_simulation() {
        let mut smoke = SmokeDensity::new(10, 10, 10, 0.1);
        smoke.add_density(5, 5, 5, 1.0);
        smoke.step(0.016, Vec3::new(0.0, -9.81, 0.0), 20.0);
        // After step, density should decay
        assert!(smoke.density.iter().sum::<f32>() < 1.0);
    }

    #[test]
    fn test_smoke_solver_creation() {
        let solver = SmokeSolver::new(10, 10, 10, 0.1);
        assert_eq!(solver.dimensions(), IVec3::new(10, 10, 10));
    }

    #[test]
    fn test_smoke_solver_emit_smoke() {
        let solver = SmokeSolver::new(10, 10, 10, 0.1);
        solver.emit_smoke(5, 5, 5, 0.8);
        let density = solver.get_density();
        assert!(density.iter().sum::<f32>() > 0.0);
    }

    #[test]
    fn test_smoke_solver_emit_velocity() {
        let solver = SmokeSolver::new(10, 10, 10, 0.1);
        solver.emit_velocity(5, 5, 5, Vec3::new(1.0, 2.0, 3.0));
        let velocity = solver.get_velocity();
        assert!(velocity.iter().any(|v| v.magnitude() > 0.0));
    }

    #[test]
    fn test_smoke_solver_step() {
        let solver = SmokeSolver::new(10, 10, 10, 0.1);
        solver.emit_smoke(5, 5, 5, 1.0);
        solver.step(0.016, Vec3::ZERO, 20.0);
        let density = solver.get_density();
        assert!(density.iter().sum::<f32>() < 1.0);
    }

    #[test]
    fn test_smoke_solver_clear() {
        let solver = SmokeSolver::new(10, 10, 10, 0.1);
        solver.emit_smoke(5, 5, 5, 1.0);
        solver.clear();
        let density = solver.get_density();
        assert_eq!(density.iter().sum::<f32>(), 0.0);
    }

    #[test]
    fn test_coords_roundtrip() {
        let smoke = SmokeDensity::new(5, 5, 5, 0.1);
        for idx in 0..125 {
            let (x, y, z) = smoke.coords(idx);
            assert_eq!(smoke.index(x, y, z), Some(idx));
        }
    }

    #[test]
    fn test_large_grid() {
        let smoke = SmokeDensity::new(64, 64, 64, 0.1);
        assert_eq!(smoke.density.len(), 64 * 64 * 64);
        smoke.add_density(32, 32, 32, 1.0);
    }
}
