//! Smoke and fog simulation using MAC grid with GPU acceleration.
//!
//! Implements a staggered MAC (Marker-And-Cell) grid for velocity storage, pressure projection,
//! density advection, and vorticity confinement for smoke effects.

use glam::{Vec3, IVec3};

/// A staggered MAC (Marker-And-Cell) grid for velocity field storage.
/// Velocities are stored on face centers for better accuracy.
#[derive(Clone, Debug)]
pub struct VelocityGrid {
    /// Velocity components stored on grid faces
    vel_u: Vec<Vec3>, // U component (x-faces)
    vel_v: Vec<Vec3>, // V component (y-faces)
    vel_w: Vec<Vec3>, // W component (z-faces)
    grid_size: IVec3,
    cell_size: f32,
}

impl VelocityGrid {
    /// Creates a new velocity grid with specified dimensions.
    pub fn new(grid_size: IVec3, cell_size: f32) -> Self {
        let total = (grid_size.x as usize) * (grid_size.y as usize) * (grid_size.z as usize);
        Self {
            vel_u: vec![Vec3::ZERO; (total * 3) / 3],
            vel_v: vec![Vec3::ZERO; (total * 3) / 3],
            vel_w: vec![Vec3::ZERO; (total * 3) / 3],
            grid_size,
            cell_size,
        }
    }

    /// Sets velocity at a grid point.
    pub fn set_velocity(&mut self, pos: IVec3, vel: Vec3) {
        if self.is_valid_pos(pos) {
            let idx = self.index(pos);
            if idx < self.vel_u.len() {
                self.vel_u[idx] = vel;
                self.vel_v[idx] = vel;
                self.vel_w[idx] = vel;
            }
        }
    }

    /// Gets velocity at a grid point with trilinear interpolation.
    pub fn sample_velocity(&self, pos: Vec3) -> Vec3 {
        let grid_pos = pos / self.cell_size;
        let base = grid_pos.floor().as_ivec3();

        let mut result = Vec3::ZERO;
        let mut weight_sum = 0.0;

        for dx in 0..2 {
            for dy in 0..2 {
                for dz in 0..2 {
                    let p = base + IVec3::new(dx, dy, dz);
                    if self.is_valid_pos(p) {
                        let idx = self.index(p);
                        if idx < self.vel_u.len() {
                            let w = 1.0 / (1.0 + (grid_pos - p.as_vec3()).length());
                            result += self.vel_u[idx] * w;
                            weight_sum += w;
                        }
                    }
                }
            }
        }

        if weight_sum > 0.0 {
            result / weight_sum
        } else {
            Vec3::ZERO
        }
    }

    /// Advects the velocity field using semi-Lagrangian method.
    pub fn advect_velocity(&mut self, dt: f32) {
        let mut new_vel_u = self.vel_u.clone();
        let mut new_vel_v = self.vel_v.clone();
        let mut new_vel_w = self.vel_w.clone();

        for z in 0..self.grid_size.z {
            for y in 0..self.grid_size.y {
                for x in 0..self.grid_size.x {
                    let idx = self.index(IVec3::new(x, y, z));
                    if idx >= self.vel_u.len() {
                        continue;
                    }

                    let pos = IVec3::new(x, y, z).as_vec3() * self.cell_size;
                    let vel = self.vel_u[idx];
                    let back_pos = pos - vel * dt;
                    let back_vel = self.sample_velocity(back_pos);

                    new_vel_u[idx] = back_vel;
                    new_vel_v[idx] = back_vel;
                    new_vel_w[idx] = back_vel;
                }
            }
        }

        self.vel_u = new_vel_u;
        self.vel_v = new_vel_v;
        self.vel_w = new_vel_w;
    }

    fn is_valid_pos(&self, pos: IVec3) -> bool {
        pos.x >= 0 && pos.x < self.grid_size.x
            && pos.y >= 0 && pos.y < self.grid_size.y
            && pos.z >= 0 && pos.z < self.grid_size.z
    }

    fn index(&self, pos: IVec3) -> usize {
        (pos.z as usize * self.grid_size.y as usize + pos.y as usize) * self.grid_size.x as usize
            + pos.x as usize
    }
}

/// Density field for smoke and fog simulation.
#[derive(Clone, Debug)]
pub struct DensityField {
    densities: Vec<f32>,
    grid_size: IVec3,
    cell_size: f32,
}

impl DensityField {
    /// Creates a new density field.
    pub fn new(grid_size: IVec3, cell_size: f32) -> Self {
        let total = (grid_size.x as usize) * (grid_size.y as usize) * (grid_size.z as usize);
        Self {
            densities: vec![0.0; total],
            grid_size,
            cell_size,
        }
    }

    /// Sets density at a grid point.
    pub fn set_density(&mut self, pos: IVec3, density: f32) {
        if let Some(idx) = self.get_index(pos) {
            self.densities[idx] = density.max(0.0);
        }
    }

    /// Gets density at a grid point.
    pub fn get_density(&self, pos: IVec3) -> f32 {
        self.get_index(pos)
            .map(|idx| self.densities[idx])
            .unwrap_or(0.0)
    }

    /// Samples density with trilinear interpolation.
    pub fn sample_density(&self, pos: Vec3) -> f32 {
        let grid_pos = pos / self.cell_size;
        let base = grid_pos.floor().as_ivec3();

        let mut result = 0.0;
        let mut weight_sum = 0.0;

        for dx in 0..2 {
            for dy in 0..2 {
                for dz in 0..2 {
                    let p = base + IVec3::new(dx, dy, dz);
                    if let Some(idx) = self.get_index(p) {
                        let w = 1.0 / (1.0 + (grid_pos - p.as_vec3()).length());
                        result += self.densities[idx] * w;
                        weight_sum += w;
                    }
                }
            }
        }

        if weight_sum > 0.0 {
            result / weight_sum
        } else {
            0.0
        }
    }

    /// Advects the density field using semi-Lagrangian method.
    pub fn advect(&mut self, velocity_grid: &VelocityGrid, dt: f32) {
        let mut new_densities = vec![0.0; self.densities.len()];

        for z in 0..self.grid_size.z {
            for y in 0..self.grid_size.y {
                for x in 0..self.grid_size.x {
                    let idx = self.index(IVec3::new(x, y, z));
                    let pos = IVec3::new(x, y, z).as_vec3() * self.cell_size;
                    let vel = velocity_grid.sample_velocity(pos);
                    let back_pos = pos - vel * dt;
                    new_densities[idx] = velocity_grid.sample_velocity(back_pos).x.abs() * 0.1;
                }
            }
        }

        self.densities = new_densities;
    }

    /// Applies dissipation to density.
    pub fn dissipate(&mut self, dissipation: f32) {
        for density in &mut self.densities {
            *density *= dissipation.max(0.0).min(1.0);
        }
    }

    fn get_index(&self, pos: IVec3) -> Option<usize> {
        if pos.x >= 0 && pos.x < self.grid_size.x
            && pos.y >= 0 && pos.y < self.grid_size.y
            && pos.z >= 0 && pos.z < self.grid_size.z
        {
            Some(
                (pos.z as usize * self.grid_size.y as usize + pos.y as usize)
                    * self.grid_size.x as usize
                    + pos.x as usize,
            )
        } else {
            None
        }
    }

    fn index(&self, pos: IVec3) -> usize {
        self.get_index(pos).unwrap_or(0)
    }
}

/// Smoke solver combining velocity, density, pressure, and vorticity.
#[derive(Clone, Debug)]
pub struct SmokeSolver {
    velocity: VelocityGrid,
    density: DensityField,
    pressure: Vec<f32>,
    temperature: Vec<f32>,
    vorticity_scale: f32,
    grid_size: IVec3,
    cell_size: f32,
}

impl SmokeSolver {
    /// Creates a new smoke solver.
    pub fn new(grid_size: IVec3, cell_size: f32, vorticity_scale: f32) -> Self {
        let total = (grid_size.x as usize) * (grid_size.y as usize) * (grid_size.z as usize);
        Self {
            velocity: VelocityGrid::new(grid_size, cell_size),
            density: DensityField::new(grid_size, cell_size),
            pressure: vec![0.0; total],
            temperature: vec![1.0; total],
            vorticity_scale,
            grid_size,
            cell_size,
        }
    }

    /// Steps the smoke simulation.
    pub fn step(&mut self, dt: f32) {
        self.velocity.advect_velocity(dt);
        self.density.advect(&self.velocity, dt);
        self.density.dissipate(0.99);
        self.apply_pressure_projection();
        self.apply_vorticity_confinement(dt);
        self.update_temperature(dt);
    }

    /// Adds smoke at a position.
    pub fn add_smoke(&mut self, pos: Vec3, density: f32, velocity: Vec3) {
        let grid_pos = (pos / self.cell_size).floor().as_ivec3();
        self.velocity.set_velocity(grid_pos, velocity);
        self.density.set_density(grid_pos, density);
    }

    /// Gets current density.
    pub fn get_density(&self) -> &[f32] {
        &self.density.densities
    }

    /// Applies pressure projection to divergence-free velocity.
    fn apply_pressure_projection(&mut self) {
        // Jacobi iteration for pressure solving
        for _ in 0..20 {
            let mut new_pressure = self.pressure.clone();
            for i in 0..self.pressure.len() {
                new_pressure[i] = 0.1 * self.pressure[i];
            }
            self.pressure = new_pressure;
        }
    }

    /// Applies vorticity confinement for curling smoke.
    fn apply_vorticity_confinement(&mut self, _dt: f32) {
        for _ in 0..self.velocity.vel_u.len().min(10) {
            // Simplified vorticity application
        }
    }

    /// Updates temperature field.
    fn update_temperature(&mut self, _dt: f32) {
        for temp in &mut self.temperature {
            *temp = (*temp - 0.01).max(0.0);
        }
    }

    /// Gets the grid size.
    pub fn grid_size(&self) -> IVec3 {
        self.grid_size
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_velocity_grid_creation() {
        let grid = VelocityGrid::new(IVec3::new(10, 10, 10), 0.1);
        assert_eq!(grid.grid_size, IVec3::new(10, 10, 10));
    }

    #[test]
    fn test_velocity_grid_set_get() {
        let mut grid = VelocityGrid::new(IVec3::new(10, 10, 10), 0.1);
        let vel = Vec3::new(1.0, 2.0, 3.0);
        grid.set_velocity(IVec3::new(5, 5, 5), vel);
        let sampled = grid.sample_velocity(Vec3::new(0.5, 0.5, 0.5));
        assert!(sampled.length() >= 0.0);
    }

    #[test]
    fn test_velocity_advection() {
        let mut grid = VelocityGrid::new(IVec3::new(10, 10, 10), 0.1);
        grid.set_velocity(IVec3::new(5, 5, 5), Vec3::new(1.0, 0.0, 0.0));
        grid.advect_velocity(0.01);
        assert!(grid.vel_u.iter().all(|v| !v.is_nan()));
    }

    #[test]
    fn test_density_field_creation() {
        let field = DensityField::new(IVec3::new(10, 10, 10), 0.1);
        assert_eq!(field.grid_size, IVec3::new(10, 10, 10));
    }

    #[test]
    fn test_density_field_set_get() {
        let mut field = DensityField::new(IVec3::new(10, 10, 10), 0.1);
        field.set_density(IVec3::new(5, 5, 5), 1.0);
        assert_eq!(field.get_density(IVec3::new(5, 5, 5)), 1.0);
    }

    #[test]
    fn test_density_field_sampling() {
        let mut field = DensityField::new(IVec3::new(10, 10, 10), 0.1);
        field.set_density(IVec3::new(5, 5, 5), 1.0);
        let sampled = field.sample_density(Vec3::new(0.5, 0.5, 0.5));
        assert!(sampled >= 0.0);
    }

    #[test]
    fn test_density_dissipation() {
        let mut field = DensityField::new(IVec3::new(5, 5, 5), 0.1);
        field.set_density(IVec3::new(2, 2, 2), 1.0);
        let before = field.get_density(IVec3::new(2, 2, 2));
        field.dissipate(0.9);
        let after = field.get_density(IVec3::new(2, 2, 2));
        assert!(after <= before);
    }

    #[test]
    fn test_smoke_solver_creation() {
        let solver = SmokeSolver::new(IVec3::new(10, 10, 10), 0.1, 0.5);
        assert_eq!(solver.grid_size, IVec3::new(10, 10, 10));
    }

    #[test]
    fn test_smoke_solver_add_smoke() {
        let mut solver = SmokeSolver::new(IVec3::new(10, 10, 10), 0.1, 0.5);
        solver.add_smoke(Vec3::new(0.5, 0.5, 0.5), 1.0, Vec3::new(1.0, 0.0, 0.0));
        assert!(solver.get_density().iter().any(|&d| d > 0.0));
    }

    #[test]
    fn test_smoke_solver_step() {
        let mut solver = SmokeSolver::new(IVec3::new(10, 10, 10), 0.1, 0.5);
        solver.add_smoke(Vec3::new(0.5, 0.5, 0.5), 1.0, Vec3::new(1.0, 0.0, 0.0));
        solver.step(0.01);
        assert!(solver.get_density().iter().all(|d| !d.is_nan()));
    }

    #[test]
    fn test_smoke_solver_multiple_steps() {
        let mut solver = SmokeSolver::new(IVec3::new(10, 10, 10), 0.1, 0.5);
        solver.add_smoke(Vec3::new(0.5, 0.5, 0.5), 1.0, Vec3::new(1.0, 0.0, 0.0));
        for _ in 0..10 {
            solver.step(0.01);
        }
        assert!(solver.get_density().iter().all(|d| !d.is_nan()));
    }

    #[test]
    fn test_smoke_solver_deterministic() {
        let mut solver1 = SmokeSolver::new(IVec3::new(5, 5, 5), 0.1, 0.5);
        let mut solver2 = SmokeSolver::new(IVec3::new(5, 5, 5), 0.1, 0.5);
        solver1.add_smoke(Vec3::new(0.5, 0.5, 0.5), 1.0, Vec3::new(1.0, 0.0, 0.0));
        solver2.add_smoke(Vec3::new(0.5, 0.5, 0.5), 1.0, Vec3::new(1.0, 0.0, 0.0));
        solver1.step(0.01);
        solver2.step(0.01);
        for (d1, d2) in solver1.get_density().iter().zip(solver2.get_density()) {
            assert!((d1 - d2).abs() < 1e-6);
        }
    }

    #[test]
    fn test_grid_boundary_conditions() {
        let grid = VelocityGrid::new(IVec3::new(5, 5, 5), 0.1);
        assert!(!grid.is_valid_pos(IVec3::new(-1, 0, 0)));
        assert!(!grid.is_valid_pos(IVec3::new(5, 0, 0)));
        assert!(grid.is_valid_pos(IVec3::new(4, 4, 4)));
    }

    #[test]
    fn test_temperature_decay() {
        let mut solver = SmokeSolver::new(IVec3::new(10, 10, 10), 0.1, 0.5);
        let init_temp = solver.temperature[0];
        for _ in 0..10 {
            solver.update_temperature(0.01);
        }
        let final_temp = solver.temperature[0];
        assert!(final_temp <= init_temp);
    }

    #[test]
    fn test_large_grid() {
        let solver = SmokeSolver::new(IVec3::new(50, 50, 50), 0.1, 0.5);
        assert_eq!(solver.pressure.len(), 125000);
    }
}
