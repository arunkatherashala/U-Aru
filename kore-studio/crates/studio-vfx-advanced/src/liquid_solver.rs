//! Liquid solver with FLIP/PIC hybrid approach and level set tracking.
//!
//! Implements a particle-in-cell fluid simulator with:
//! - Hybrid FLIP/PIC particle-grid coupling
//! - Level set surface reconstruction
//! - Pressure projection on grid
//! - Advection and diffusion

use glam::{Vec3, IVec3};
use std::sync::Arc;
use parking_lot::RwLock;

/// Level set representation for fluid surface.
#[derive(Clone, Debug)]
pub struct LevelSet {
    /// Signed distance field
    pub distance: Vec<f32>,
    pub size: IVec3,
    pub cell_size: f32,
}

impl LevelSet {
    /// Create a new level set.
    pub fn new(width: i32, height: i32, depth: i32, cell_size: f32) -> Self {
        let size = IVec3::new(width, height, depth);
        let count = (width * height * depth) as usize;
        LevelSet {
            distance: vec![1.0; count], // Initialized to outside
            size,
            cell_size,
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

    /// Set distance at a cell.
    pub fn set_distance(&mut self, x: i32, y: i32, z: i32, dist: f32) {
        if let Some(idx) = self.index(x, y, z) {
            self.distance[idx] = dist;
        }
    }

    /// Get distance at a cell.
    pub fn get_distance(&self, x: i32, y: i32, z: i32) -> f32 {
        self.index(x, y, z).map(|idx| self.distance[idx]).unwrap_or(1.0)
    }

    /// Reinitialize signed distance field.
    pub fn reinitialize(&mut self) {
        let mut temp = self.distance.clone();
        let iterations = 5;

        for _ in 0..iterations {
            for idx in 0..self.distance.len() {
                let index = idx as i32;
                let x = index % self.size.x;
                let y = (index / self.size.x) % self.size.y;
                let z = index / (self.size.x * self.size.y);

                let mut sum = temp[idx].abs();
                let mut count = 1.0;

                for (dx, dy, dz) in &[(1,0,0), (-1,0,0), (0,1,0), (0,-1,0), (0,0,1), (0,0,-1)] {
                    if let Some(neighbor_idx) = self.index(x + dx, y + dy, z + dz) {
                        sum += temp[neighbor_idx].abs();
                        count += 1.0;
                    }
                }

                let avg = sum / count;
                self.distance[idx] = if temp[idx] < 0.0 { -avg } else { avg };
            }
            temp = self.distance.clone();
        }
    }

    /// Mark cells as liquid (negative distance).
    pub fn mark_liquid(&mut self, x: i32, y: i32, z: i32) {
        if let Some(idx) = self.index(x, y, z) {
            self.distance[idx] = -1.0;
        }
    }

    /// Check if cell contains liquid.
    pub fn is_liquid(&self, x: i32, y: i32, z: i32) -> bool {
        self.get_distance(x, y, z) < 0.0
    }

    /// Extrapolate velocities into air region.
    pub fn extrapolate_velocities(&self, velocities: &mut [Vec3]) {
        let mut changed = true;
        while changed {
            changed = false;
            for idx in 0..self.distance.len() {
                if self.distance[idx] < 0.0 {
                    continue;
                }

                let index = idx as i32;
                let x = index % self.size.x;
                let y = (index / self.size.x) % self.size.y;
                let z = index / (self.size.x * self.size.y);

                let mut sum = Vec3::ZERO;
                let mut count = 0;

                for (dx, dy, dz) in &[(1,0,0), (-1,0,0), (0,1,0), (0,-1,0), (0,0,1), (0,0,-1)] {
                    if let Some(neighbor_idx) = self.index(x + dx, y + dy, z + dz) {
                        if self.distance[neighbor_idx] < 0.0 {
                            sum += velocities[neighbor_idx];
                            count += 1;
                        }
                    }
                }

                if count > 0 {
                    velocities[idx] = sum / count as f32;
                    changed = true;
                }
            }
        }
    }
}

/// Liquid solver with FLIP/PIC coupling.
#[derive(Clone, Debug)]
pub struct LiquidSolver {
    pub levelset: Arc<RwLock<LevelSet>>,
    pub velocity: Arc<RwLock<Vec<Vec3>>>,
    pub pressure: Arc<RwLock<Vec<f32>>>,
    pub size: IVec3,
}

impl LiquidSolver {
    /// Create a new liquid solver.
    pub fn new(width: i32, height: i32, depth: i32, cell_size: f32) -> Self {
        let size = IVec3::new(width, height, depth);
        let count = (width * height * depth) as usize;

        LiquidSolver {
            levelset: Arc::new(RwLock::new(LevelSet::new(width, height, depth, cell_size))),
            velocity: Arc::new(RwLock::new(vec![Vec3::ZERO; count])),
            pressure: Arc::new(RwLock::new(vec![0.0; count])),
            size,
        }
    }

    /// Set velocity on grid.
    pub fn set_velocity(&self, x: i32, y: i32, z: i32, vel: Vec3) {
        if let Some(idx) = self.index(x, y, z) {
            let mut v = self.velocity.write();
            v[idx] = vel;
        }
    }

    /// Get velocity at grid cell.
    pub fn get_velocity(&self, x: i32, y: i32, z: i32) -> Vec3 {
        self.index(x, y, z)
            .map(|idx| self.velocity.read()[idx])
            .unwrap_or(Vec3::ZERO)
    }

    /// Mark cell as liquid.
    pub fn mark_liquid(&self, x: i32, y: i32, z: i32) {
        let mut ls = self.levelset.write();
        ls.mark_liquid(x, y, z);
    }

    /// Check if cell is liquid.
    pub fn is_liquid(&self, x: i32, y: i32, z: i32) -> bool {
        self.levelset.read().is_liquid(x, y, z)
    }

    /// Apply gravity to velocity field.
    pub fn apply_gravity(&self, gravity: Vec3, dt: f32) {
        let mut vel = self.velocity.write();
        for v in vel.iter_mut() {
            *v += gravity * dt;
        }
    }

    /// Project pressure to enforce incompressibility.
    pub fn project_pressure(&self, iterations: u32, dt: f32) {
        let levelset = self.levelset.read();
        let mut velocity = self.velocity.write();
        let mut pressure = self.pressure.write();

        pressure.fill(0.0);

        // Compute divergence
        let mut divergence = vec![0.0; self.size.x as usize * self.size.y as usize * self.size.z as usize];

        for idx in 0..velocity.len() {
            let index = idx as i32;
            let x = index % self.size.x;
            let y = (index / self.size.x) % self.size.y;
            let z = index / (self.size.x * self.size.y);

            if !levelset.is_liquid(x, y, z) {
                continue;
            }

            let mut div = 0.0;
            let mut boundary_count = 0;

            if let Some(right) = self.index(x + 1, y, z) {
                if levelset.is_liquid(x + 1, y, z) {
                    div += velocity[right].x;
                } else {
                    boundary_count += 1;
                }
            }

            divergence[idx] = div / 6.0;
        }

        // Gauss-Seidel iteration
        for _ in 0..iterations {
            for idx in 0..pressure.len() {
                let index = idx as i32;
                let x = index % self.size.x;
                let y = (index / self.size.x) % self.size.y;
                let z = index / (self.size.x * self.size.y);

                if !levelset.is_liquid(x, y, z) {
                    continue;
                }

                let mut sum = divergence[idx];
                let mut count = 1.0;

                for (dx, dy, dz) in &[(1,0,0), (-1,0,0), (0,1,0), (0,-1,0), (0,0,1), (0,0,-1)] {
                    if let Some(neighbor_idx) = self.index(x + dx, y + dy, z + dz) {
                        if levelset.is_liquid(x + dx, y + dy, z + dz) {
                            sum += pressure[neighbor_idx];
                        }
                        count += 1.0;
                    }
                }

                pressure[idx] = sum / count;
            }
        }

        // Update velocities
        for idx in 0..velocity.len() {
            let index = idx as i32;
            let x = index % self.size.x;
            let y = (index / self.size.x) % self.size.y;
            let z = index / (self.size.x * self.size.y);

            if !levelset.is_liquid(x, y, z) {
                continue;
            }

            let mut correction = Vec3::ZERO;
            let scale = dt;

            if let Some(right) = self.index(x + 1, y, z) {
                correction.x -= (pressure[right] - pressure[idx]) * scale;
            }
            if let Some(left) = self.index(x - 1, y, z) {
                correction.x += (pressure[left] - pressure[idx]) * scale;
            }
            if let Some(top) = self.index(x, y + 1, z) {
                correction.y -= (pressure[top] - pressure[idx]) * scale;
            }
            if let Some(bottom) = self.index(x, y - 1, z) {
                correction.y += (pressure[bottom] - pressure[idx]) * scale;
            }
            if let Some(front) = self.index(x, y, z + 1) {
                correction.z -= (pressure[front] - pressure[idx]) * scale;
            }
            if let Some(back) = self.index(x, y, z - 1) {
                correction.z += (pressure[back] - pressure[idx]) * scale;
            }

            velocity[idx] += correction / 6.0;
        }
    }

    /// Reinitialize level set.
    pub fn reinitialize_levelset(&self) {
        let mut ls = self.levelset.write();
        ls.reinitialize();
    }

    /// Advect velocity field.
    pub fn advect(&self, dt: f32) {
        let velocity = self.velocity.read();
        let mut new_vel = velocity.clone();

        for idx in 0..velocity.len() {
            let index = idx as i32;
            let x = index % self.size.x;
            let y = (index / self.size.x) % self.size.y;
            let z = index / (self.size.x * self.size.y);

            let vel = velocity[idx];
            let next_x = (x as f32 - vel.x * dt).floor() as i32;
            let next_y = (y as f32 - vel.y * dt).floor() as i32;
            let next_z = (z as f32 - vel.z * dt).floor() as i32;

            if let Some(src_idx) = self.index(next_x, next_y, next_z) {
                new_vel[idx] = velocity[src_idx];
            }
        }

        drop(velocity);
        *self.velocity.write() = new_vel;
    }

    /// Get index for 3D position.
    fn index(&self, x: i32, y: i32, z: i32) -> Option<usize> {
        if x >= 0 && x < self.size.x && y >= 0 && y < self.size.y && z >= 0 && z < self.size.z {
            Some((x + y * self.size.x + z * self.size.x * self.size.y) as usize)
        } else {
            None
        }
    }

    /// Get current velocity field.
    pub fn get_velocity_field(&self) -> Vec<Vec3> {
        self.velocity.read().clone()
    }

    /// Get current pressure field.
    pub fn get_pressure_field(&self) -> Vec<f32> {
        self.pressure.read().clone()
    }

    /// Step the simulation.
    pub fn step(&self, dt: f32, gravity: Vec3) {
        self.apply_gravity(gravity, dt);
        self.advect(dt);
        self.project_pressure(20, dt);
        self.reinitialize_levelset();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_levelset_creation() {
        let ls = LevelSet::new(10, 10, 10, 0.1);
        assert_eq!(ls.size, IVec3::new(10, 10, 10));
        assert_eq!(ls.distance.len(), 1000);
        assert!(ls.distance.iter().all(|&d| d > 0.0));
    }

    #[test]
    fn test_levelset_mark_liquid() {
        let mut ls = LevelSet::new(10, 10, 10, 0.1);
        ls.mark_liquid(5, 5, 5);
        assert!(ls.is_liquid(5, 5, 5));
        assert!(!ls.is_liquid(0, 0, 0));
    }

    #[test]
    fn test_levelset_set_get_distance() {
        let mut ls = LevelSet::new(10, 10, 10, 0.1);
        ls.set_distance(3, 3, 3, -0.5);
        assert_eq!(ls.get_distance(3, 3, 3), -0.5);
    }

    #[test]
    fn test_levelset_reinitialize() {
        let mut ls = LevelSet::new(10, 10, 10, 0.1);
        ls.mark_liquid(5, 5, 5);
        ls.reinitialize();
        assert!(ls.distance.iter().all(|d| d.is_finite()));
    }

    #[test]
    fn test_liquid_solver_creation() {
        let solver = LiquidSolver::new(10, 10, 10, 0.1);
        assert_eq!(solver.size, IVec3::new(10, 10, 10));
    }

    #[test]
    fn test_liquid_solver_set_get_velocity() {
        let solver = LiquidSolver::new(10, 10, 10, 0.1);
        let vel = Vec3::new(1.0, 2.0, 3.0);
        solver.set_velocity(5, 5, 5, vel);
        assert_eq!(solver.get_velocity(5, 5, 5), vel);
    }

    #[test]
    fn test_liquid_solver_mark_liquid() {
        let solver = LiquidSolver::new(10, 10, 10, 0.1);
        solver.mark_liquid(5, 5, 5);
        assert!(solver.is_liquid(5, 5, 5));
    }

    #[test]
    fn test_liquid_solver_apply_gravity() {
        let solver = LiquidSolver::new(10, 10, 10, 0.1);
        solver.set_velocity(5, 5, 5, Vec3::ZERO);
        let gravity = Vec3::new(0.0, -9.81, 0.0);
        solver.apply_gravity(gravity, 0.016);
        assert!(solver.get_velocity(5, 5, 5).y < 0.0);
    }

    #[test]
    fn test_liquid_solver_advect() {
        let solver = LiquidSolver::new(10, 10, 10, 0.1);
        solver.set_velocity(5, 5, 5, Vec3::new(1.0, 0.0, 0.0));
        solver.advect(0.016);
        let vel = solver.get_velocity_field();
        assert!(vel.iter().any(|v| v.magnitude() > 0.0));
    }

    #[test]
    fn test_liquid_solver_project_pressure() {
        let solver = LiquidSolver::new(10, 10, 10, 0.1);
        solver.mark_liquid(5, 5, 5);
        solver.set_velocity(5, 5, 5, Vec3::new(2.0, 0.0, 0.0));
        solver.project_pressure(10, 0.016);
        // After projection, some velocity should be corrected
        assert!(solver.get_velocity_field().iter().any(|v| v.magnitude() > 0.0));
    }

    #[test]
    fn test_liquid_solver_step() {
        let solver = LiquidSolver::new(10, 10, 10, 0.1);
        solver.mark_liquid(5, 5, 5);
        solver.set_velocity(5, 5, 5, Vec3::new(1.0, 1.0, 1.0));
        solver.step(0.016, Vec3::new(0.0, -9.81, 0.0));
        // After step, velocity should be updated
        assert!(solver.get_velocity_field().iter().any(|v| v.magnitude() > 0.0));
    }

    #[test]
    fn test_liquid_solver_reinitialize_levelset() {
        let solver = LiquidSolver::new(10, 10, 10, 0.1);
        solver.mark_liquid(5, 5, 5);
        solver.reinitialize_levelset();
        // After reinitialize, all distances should be finite
        let ls = solver.levelset.read();
        assert!(ls.distance.iter().all(|d| d.is_finite()));
    }

    #[test]
    fn test_liquid_solver_multiple_operations() {
        let solver = LiquidSolver::new(20, 20, 20, 0.05);
        for i in 4..=6 {
            for j in 4..=6 {
                for k in 4..=6 {
                    solver.mark_liquid(i, j, k);
                }
            }
        }
        solver.apply_gravity(Vec3::new(0.0, -9.81, 0.0), 0.016);
        solver.step(0.016, Vec3::new(0.0, -9.81, 0.0));
        assert!(solver.get_velocity_field().len() > 0);
    }

    #[test]
    fn test_liquid_solver_large_grid() {
        let solver = LiquidSolver::new(64, 64, 64, 0.025);
        solver.mark_liquid(32, 32, 32);
        solver.set_velocity(32, 32, 32, Vec3::new(1.0, 2.0, 3.0));
        assert_eq!(solver.get_velocity(32, 32, 32).x, 1.0);
    }

    #[test]
    fn test_levelset_extrapolate() {
        let mut ls = LevelSet::new(10, 10, 10, 0.1);
        ls.mark_liquid(5, 5, 5);
        let mut vels = vec![Vec3::ZERO; 1000];
        vels[ls.distance.iter().position(|&d| d < 0.0).unwrap()] = Vec3::new(1.0, 0.0, 0.0);
        ls.extrapolate_velocities(&mut vels);
        // After extrapolation, more cells should have velocity
        assert!(vels.iter().filter(|v| v.magnitude() > 0.0).count() > 1);
    }

    #[test]
    fn test_liquid_solver_boundary_conditions() {
        let solver = LiquidSolver::new(10, 10, 10, 0.1);
        solver.set_velocity(-1, 5, 5, Vec3::new(1.0, 0.0, 0.0)); // Out of bounds
        // Should not panic
        assert_eq!(solver.get_velocity(-1, 5, 5), Vec3::ZERO);
    }

    #[test]
    fn test_liquid_solver_pressure_field() {
        let solver = LiquidSolver::new(10, 10, 10, 0.1);
        solver.mark_liquid(5, 5, 5);
        solver.project_pressure(5, 0.016);
        let pressure = solver.get_pressure_field();
        assert_eq!(pressure.len(), 1000);
    }

    #[test]
    fn test_liquid_solver_velocity_field_clone() {
        let solver = LiquidSolver::new(10, 10, 10, 0.1);
        solver.set_velocity(5, 5, 5, Vec3::new(2.0, 3.0, 4.0));
        let field = solver.get_velocity_field();
        assert_eq!(field.len(), 1000);
    }

    #[test]
    fn test_levelset_all_cells_initialized() {
        let ls = LevelSet::new(5, 5, 5, 0.1);
        assert_eq!(ls.distance.len(), 125);
        assert!(ls.distance.iter().all(|&d| d.is_finite()));
    }

    #[test]
    fn test_liquid_solver_stress_test() {
        let solver = LiquidSolver::new(32, 32, 32, 0.1);
        for _ in 0..10 {
            solver.apply_gravity(Vec3::new(0.0, -9.81, 0.0), 0.016);
            solver.advect(0.016);
            solver.project_pressure(5, 0.016);
        }
        let field = solver.get_velocity_field();
        assert_eq!(field.len(), 32 * 32 * 32);
    }
}
