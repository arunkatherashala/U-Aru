//! Fire and flame solver with temperature diffusion and combustion.
//!
//! Implements a 3D grid-based flame simulator with:
//! - Temperature diffusion
//! - Combustion rates
//! - Fuel consumption
//! - Smoke generation

use glam::{Vec3, IVec3};
use std::sync::Arc;
use parking_lot::RwLock;

/// Represents a flame cell with temperature and fuel.
#[derive(Clone, Copy, Debug, Default)]
pub struct FlameCell {
    /// Temperature in Kelvin (ambient 300K, combustion 1500K+)
    pub temperature: f32,
    /// Fuel amount [0.0, 1.0]
    pub fuel: f32,
    /// Burn rate multiplier [0.0, 1.0]
    pub burn_rate: f32,
}

/// Flame solver managing combustion and temperature.
#[derive(Clone, Debug)]
pub struct FlameSolver {
    pub size: IVec3,
    pub cell_size: f32,
    /// Current flame grid
    pub grid: Vec<FlameCell>,
    /// Temperature field
    pub temperature: Vec<f32>,
    /// Smoke generation
    pub smoke_density: Vec<f32>,
    /// Temporary buffer for diffusion
    temp_buffer: Vec<f32>,
}

impl FlameSolver {
    /// Create a new flame solver.
    pub fn new(width: i32, height: i32, depth: i32, cell_size: f32) -> Self {
        let size = IVec3::new(width, height, depth);
        let count = (width * height * depth) as usize;

        FlameSolver {
            size,
            cell_size,
            grid: vec![FlameCell::default(); count],
            temperature: vec![300.0; count],
            smoke_density: vec![0.0; count],
            temp_buffer: vec![300.0; count],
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

    /// Add fuel to a cell.
    pub fn add_fuel(&mut self, x: i32, y: i32, z: i32, amount: f32) {
        if let Some(idx) = self.index(x, y, z) {
            self.grid[idx].fuel = (self.grid[idx].fuel + amount).min(1.0);
        }
    }

    /// Set temperature at a cell.
    pub fn set_temperature(&mut self, x: i32, y: i32, z: i32, temp: f32) {
        if let Some(idx) = self.index(x, y, z) {
            self.temperature[idx] = temp;
            self.grid[idx].temperature = temp;
        }
    }

    /// Get temperature at a cell.
    pub fn get_temperature(&self, x: i32, y: i32, z: i32) -> f32 {
        self.index(x, y, z).map(|idx| self.temperature[idx]).unwrap_or(300.0)
    }

    /// Get smoke density at a cell.
    pub fn get_smoke(&self, x: i32, y: i32, z: i32) -> f32 {
        self.index(x, y, z).map(|idx| self.smoke_density[idx]).unwrap_or(0.0)
    }

    /// Compute combustion reaction rates.
    fn compute_combustion(&mut self, dt: f32, ambient_temp: f32) {
        for idx in 0..self.grid.len() {
            let cell = &mut self.grid[idx];

            // Combustion temperature threshold
            let combustion_temp = 600.0;
            let temp_above_ambient = (cell.temperature - ambient_temp).max(0.0);
            let combustion_factor = (temp_above_ambient / (combustion_temp - ambient_temp)).min(1.0);

            // Burn rate depends on temperature and available fuel
            let burn_rate = combustion_factor * combustion_factor * 0.5;
            cell.burn_rate = burn_rate;

            // Consume fuel
            if cell.fuel > 0.0 && burn_rate > 0.0 {
                let consumed = burn_rate * dt;
                let actual_consumed = consumed.min(cell.fuel);
                cell.fuel -= actual_consumed;

                // Heat generation from combustion
                let heat_generation = actual_consumed * 2000.0; // Energy per unit fuel
                cell.temperature += heat_generation * 0.1; // Transfer to temperature

                // Generate smoke
                self.smoke_density[idx] = (self.smoke_density[idx] + actual_consumed * 0.5).min(1.0);
            }
        }
    }

    /// Diffuse temperature to neighboring cells.
    pub fn diffuse_temperature(&mut self, dt: f32) {
        let diffusion = 0.1;
        let alpha = diffusion * dt / (self.cell_size * self.cell_size);
        let iterations = 20;

        self.temp_buffer.copy_from_slice(&self.temperature);

        for _ in 0..iterations {
            for idx in 0..self.temperature.len() {
                let (x, y, z) = self.coords(idx);
                let mut sum = self.temp_buffer[idx];
                let mut count = 1.0;

                for (dx, dy, dz) in &[(1,0,0), (-1,0,0), (0,1,0), (0,-1,0), (0,0,1), (0,0,-1)] {
                    if let Some(neighbor_idx) = self.index(x + dx, y + dy, z + dz) {
                        sum += alpha * self.temp_buffer[neighbor_idx];
                        count += alpha;
                    }
                }

                self.temperature[idx] = (sum / count).max(300.0); // Clamp to ambient
            }
            self.temp_buffer.copy_from_slice(&self.temperature);
        }
    }

    /// Apply radiative cooling.
    pub fn apply_cooling(&mut self, dt: f32) {
        let ambient = 300.0;
        let cooling_rate = 0.95; // per second
        let cooling_factor = cooling_rate.powf(dt);

        for temp in &mut self.temperature {
            *temp = ambient + (*temp - ambient) * cooling_factor;
        }
    }

    /// Decay smoke density.
    pub fn decay_smoke(&mut self, dt: f32) {
        let decay = 0.98;
        let decay_factor = decay.powf(dt);

        for smoke in &mut self.smoke_density {
            *smoke *= decay_factor;
        }
    }

    /// Step the simulation.
    pub fn step(&mut self, dt: f32, ambient_temp: f32) {
        self.compute_combustion(dt, ambient_temp);
        self.diffuse_temperature(dt);
        self.apply_cooling(dt);
        self.decay_smoke(dt);
    }

    /// Get all flame data.
    pub fn get_grid(&self) -> Vec<FlameCell> {
        self.grid.clone()
    }

    /// Get all temperatures.
    pub fn get_temperatures(&self) -> Vec<f32> {
        self.temperature.clone()
    }

    /// Get all smoke densities.
    pub fn get_smoke_densities(&self) -> Vec<f32> {
        self.smoke_density.clone()
    }

    /// Clear simulation.
    pub fn clear(&mut self) {
        self.grid.fill(FlameCell::default());
        self.temperature.fill(300.0);
        self.smoke_density.fill(0.0);
    }

    /// Get total heat energy in the system.
    pub fn total_heat_energy(&self) -> f32 {
        self.temperature.iter().sum::<f32>() - 300.0 * self.temperature.len() as f32
    }

    /// Get total fuel in the system.
    pub fn total_fuel(&self) -> f32 {
        self.grid.iter().map(|c| c.fuel).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_flame_solver_creation() {
        let solver = FlameSolver::new(10, 10, 10, 0.1);
        assert_eq!(solver.size, IVec3::new(10, 10, 10));
        assert_eq!(solver.temperature.len(), 1000);
        assert_eq!(solver.grid.len(), 1000);
        assert!(solver.temperature.iter().all(|&t| (t - 300.0).abs() < 0.1));
    }

    #[test]
    fn test_flame_cell_default() {
        let cell = FlameCell::default();
        assert_eq!(cell.temperature, 0.0);
        assert_eq!(cell.fuel, 0.0);
        assert_eq!(cell.burn_rate, 0.0);
    }

    #[test]
    fn test_add_fuel() {
        let mut solver = FlameSolver::new(10, 10, 10, 0.1);
        solver.add_fuel(5, 5, 5, 0.5);
        assert_eq!(solver.grid[solver.index(5, 5, 5).unwrap()].fuel, 0.5);
        solver.add_fuel(5, 5, 5, 0.6);
        assert_eq!(solver.grid[solver.index(5, 5, 5).unwrap()].fuel, 1.0); // clamped
    }

    #[test]
    fn test_set_temperature() {
        let mut solver = FlameSolver::new(10, 10, 10, 0.1);
        solver.set_temperature(5, 5, 5, 1000.0);
        assert_eq!(solver.get_temperature(5, 5, 5), 1000.0);
    }

    #[test]
    fn test_get_temperature_out_of_bounds() {
        let solver = FlameSolver::new(10, 10, 10, 0.1);
        assert_eq!(solver.get_temperature(-1, 5, 5), 300.0);
        assert_eq!(solver.get_temperature(10, 5, 5), 300.0);
    }

    #[test]
    fn test_coords_roundtrip() {
        let solver = FlameSolver::new(5, 5, 5, 0.1);
        for idx in 0..125 {
            let (x, y, z) = solver.coords(idx);
            assert_eq!(solver.index(x, y, z), Some(idx));
        }
    }

    #[test]
    fn test_combustion_no_fuel() {
        let mut solver = FlameSolver::new(10, 10, 10, 0.1);
        solver.set_temperature(5, 5, 5, 1000.0);
        solver.compute_combustion(0.016, 300.0);
        // No fuel, no burn
        assert_eq!(solver.grid[solver.index(5, 5, 5).unwrap()].burn_rate, 0.0);
    }

    #[test]
    fn test_combustion_with_fuel() {
        let mut solver = FlameSolver::new(10, 10, 10, 0.1);
        solver.set_temperature(5, 5, 5, 1000.0);
        solver.add_fuel(5, 5, 5, 0.5);
        solver.compute_combustion(0.016, 300.0);
        // With fuel and high temperature, burn rate should be positive
        assert!(solver.grid[solver.index(5, 5, 5).unwrap()].burn_rate > 0.0);
    }

    #[test]
    fn test_combustion_fuel_consumption() {
        let mut solver = FlameSolver::new(10, 10, 10, 0.1);
        let idx = solver.index(5, 5, 5).unwrap();
        solver.set_temperature(5, 5, 5, 1500.0);
        solver.add_fuel(5, 5, 5, 1.0);
        let initial_fuel = solver.grid[idx].fuel;
        solver.compute_combustion(0.016, 300.0);
        // Fuel should decrease after combustion
        assert!(solver.grid[idx].fuel < initial_fuel);
    }

    #[test]
    fn test_combustion_smoke_generation() {
        let mut solver = FlameSolver::new(10, 10, 10, 0.1);
        solver.set_temperature(5, 5, 5, 1500.0);
        solver.add_fuel(5, 5, 5, 1.0);
        solver.compute_combustion(0.016, 300.0);
        // Combustion should generate smoke
        assert!(solver.smoke_density[solver.index(5, 5, 5).unwrap()] > 0.0);
    }

    #[test]
    fn test_diffuse_temperature() {
        let mut solver = FlameSolver::new(10, 10, 10, 0.1);
        solver.temperature[0] = 1000.0;
        solver.diffuse_temperature(0.016);
        // After diffusion, center should cool and neighbors should heat
        assert!(solver.temperature[0] < 1000.0);
    }

    #[test]
    fn test_apply_cooling() {
        let mut solver = FlameSolver::new(10, 10, 10, 0.1);
        solver.temperature[0] = 1000.0;
        solver.apply_cooling(1.0);
        // Temperature should decrease to ambient
        assert!(solver.temperature[0] < 1000.0);
        assert!(solver.temperature[0] >= 300.0);
    }

    #[test]
    fn test_decay_smoke() {
        let mut solver = FlameSolver::new(10, 10, 10, 0.1);
        solver.smoke_density[0] = 1.0;
        solver.decay_smoke(0.016);
        // Smoke should decrease
        assert!(solver.smoke_density[0] < 1.0);
    }

    #[test]
    fn test_step_simulation() {
        let mut solver = FlameSolver::new(10, 10, 10, 0.1);
        solver.set_temperature(5, 5, 5, 1500.0);
        solver.add_fuel(5, 5, 5, 1.0);
        solver.step(0.016, 300.0);
        // After step, fuel should decrease and smoke generated
        assert!(solver.grid[solver.index(5, 5, 5).unwrap()].fuel < 1.0);
        assert!(solver.smoke_density.iter().sum::<f32>() > 0.0);
    }

    #[test]
    fn test_step_multiple_iterations() {
        let mut solver = FlameSolver::new(10, 10, 10, 0.1);
        solver.set_temperature(5, 5, 5, 1500.0);
        solver.add_fuel(5, 5, 5, 1.0);
        for _ in 0..10 {
            solver.step(0.016, 300.0);
        }
        // After multiple steps, fuel should be nearly depleted
        assert!(solver.grid[solver.index(5, 5, 5).unwrap()].fuel < 0.1);
    }

    #[test]
    fn test_total_heat_energy() {
        let mut solver = FlameSolver::new(10, 10, 10, 0.1);
        assert_eq!(solver.total_heat_energy(), 0.0);
        solver.set_temperature(5, 5, 5, 1000.0);
        assert!(solver.total_heat_energy() > 0.0);
    }

    #[test]
    fn test_total_fuel() {
        let mut solver = FlameSolver::new(10, 10, 10, 0.1);
        assert_eq!(solver.total_fuel(), 0.0);
        solver.add_fuel(5, 5, 5, 0.5);
        assert!(solver.total_fuel() >= 0.5);
    }

    #[test]
    fn test_clear() {
        let mut solver = FlameSolver::new(10, 10, 10, 0.1);
        solver.set_temperature(5, 5, 5, 1000.0);
        solver.add_fuel(5, 5, 5, 0.5);
        solver.smoke_density[0] = 1.0;
        solver.clear();
        assert!(solver.temperature.iter().all(|&t| (t - 300.0).abs() < 0.1));
        assert!(solver.grid.iter().all(|c| c.fuel == 0.0));
        assert!(solver.smoke_density.iter().all(|&s| s == 0.0));
    }

    #[test]
    fn test_get_grid() {
        let mut solver = FlameSolver::new(10, 10, 10, 0.1);
        solver.add_fuel(5, 5, 5, 0.3);
        let grid = solver.get_grid();
        assert_eq!(grid.len(), 1000);
        assert_eq!(grid[solver.index(5, 5, 5).unwrap()].fuel, 0.3);
    }

    #[test]
    fn test_get_temperatures() {
        let mut solver = FlameSolver::new(10, 10, 10, 0.1);
        solver.set_temperature(3, 3, 3, 800.0);
        let temps = solver.get_temperatures();
        assert_eq!(temps.len(), 1000);
        assert_eq!(temps[solver.index(3, 3, 3).unwrap()], 800.0);
    }

    #[test]
    fn test_get_smoke_densities() {
        let mut solver = FlameSolver::new(10, 10, 10, 0.1);
        solver.smoke_density[42] = 0.75;
        let smoke = solver.get_smoke_densities();
        assert_eq!(smoke.len(), 1000);
        assert_eq!(smoke[42], 0.75);
    }

    #[test]
    fn test_large_grid() {
        let solver = FlameSolver::new(64, 64, 64, 0.025);
        assert_eq!(solver.temperature.len(), 64 * 64 * 64);
    }

    #[test]
    fn test_fire_propagation() {
        let mut solver = FlameSolver::new(20, 20, 20, 0.1);
        // Ignite center
        solver.set_temperature(10, 10, 10, 2000.0);
        solver.add_fuel(10, 10, 10, 1.0);

        for _ in 0..50 {
            solver.step(0.016, 300.0);
        }

        // Heat should spread to neighbors
        assert!(solver.get_temperature(11, 10, 10) > 300.0);
    }

    #[test]
    fn test_flame_cell_copy() {
        let cell1 = FlameCell {
            temperature: 1000.0,
            fuel: 0.5,
            burn_rate: 0.2,
        };
        let cell2 = cell1;
        assert_eq!(cell1.temperature, cell2.temperature);
    }
}
