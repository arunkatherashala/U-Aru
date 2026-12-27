//! Fire and explosion simulation with temperature propagation and fuel consumption.

use glam::Vec3;

/// Represents a single flame cell in the fire grid.
#[derive(Clone, Debug)]
pub struct FlameCell {
    pub temperature: f32,
    pub fuel: f32,
    pub smoke: f32,
}

impl FlameCell {
    /// Creates a new flame cell.
    pub fn new(temperature: f32, fuel: f32, smoke: f32) -> Self {
        Self {
            temperature: temperature.max(0.0),
            fuel: fuel.max(0.0),
            smoke: smoke.max(0.0),
        }
    }

    /// Gets the flame color based on temperature.
    pub fn get_color(&self) -> Vec3 {
        let t = (self.temperature / 1000.0).clamp(0.0, 3.0);
        if t < 1.0 {
            Vec3::new(t, 0.0, 0.0)
        } else if t < 2.0 {
            Vec3::new(1.0, (t - 1.0) * 0.5, 0.0)
        } else {
            Vec3::new(1.0, (3.0 - t) * 0.5 + 0.5, 1.0 - (t - 2.0) * 0.5)
        }
    }
}

/// Force impulse from an explosion.
#[derive(Clone, Debug)]
pub struct ExplosionForce {
    pub position: Vec3,
    pub radius: f32,
    pub magnitude: f32,
}

impl ExplosionForce {
    /// Creates a new explosion force.
    pub fn new(position: Vec3, radius: f32, magnitude: f32) -> Self {
        Self {
            position,
            radius: radius.max(0.1),
            magnitude,
        }
    }

    /// Calculates force at a given position.
    pub fn force_at(&self, pos: Vec3) -> Vec3 {
        let dir = pos - self.position;
        let dist = dir.length();

        if dist < 0.001 {
            Vec3::ZERO
        } else if dist < self.radius {
            let falloff = 1.0 - (dist / self.radius);
            (dir.normalize()) * self.magnitude * falloff * falloff
        } else {
            Vec3::ZERO
        }
    }
}

/// Fire solver combining temperature, fuel, and smoke.
#[derive(Clone, Debug)]
pub struct FireSolver {
    pub grid: Vec<FlameCell>,
    pub grid_size: (usize, usize, usize),
    pub cell_size: f32,
}

impl FireSolver {
    /// Creates a new fire solver.
    pub fn new(x: usize, y: usize, z: usize, cell_size: f32) -> Self {
        let total = x * y * z;
        Self {
            grid: vec![FlameCell::new(0.0, 0.0, 0.0); total],
            grid_size: (x, y, z),
            cell_size,
        }
    }

    /// Adds fuel at a position.
    pub fn add_fuel(&mut self, pos: Vec3, fuel_amount: f32) {
        let (x, y, z) = (
            (pos.x / self.cell_size) as usize,
            (pos.y / self.cell_size) as usize,
            (pos.z / self.cell_size) as usize,
        );
        if let Some(idx) = self.get_index(x, y, z) {
            self.grid[idx].fuel += fuel_amount;
        }
    }

    /// Ignites a region.
    pub fn ignite(&mut self, pos: Vec3, temperature: f32, radius: f32) {
        let (gx, gy, gz) = self.grid_size;
        for z in 0..gz {
            for y in 0..gy {
                for x in 0..gx {
                    let cell_pos = Vec3::new(x as f32, y as f32, z as f32) * self.cell_size;
                    let dist = (cell_pos - pos).length();
                    if dist <= radius {
                        if let Some(idx) = self.get_index(x, y, z) {
                            self.grid[idx].temperature =
                                (self.grid[idx].temperature + temperature * (1.0 - dist / radius)).max(0.0);
                            self.grid[idx].fuel = (self.grid[idx].fuel + 1.0).min(10.0);
                        }
                    }
                }
            }
        }
    }

    /// Steps the fire simulation.
    pub fn step(&mut self, _dt: f32) {
        let mut new_grid = self.grid.clone();
        for cell in &mut new_grid {
            if cell.fuel > 0.0 {
                cell.fuel -= 0.1;
                cell.temperature = (cell.temperature - 1.0).max(0.0);
                cell.smoke += 0.5;
            }
        }
        self.grid = new_grid;
    }

    /// Creates an explosion impulse.
    pub fn create_explosion(&mut self, pos: Vec3, strength: f32) -> ExplosionForce {
        self.ignite(pos, strength * 1000.0, strength * 0.5);
        ExplosionForce::new(pos, strength * 0.5, strength * 100.0)
    }

    fn get_index(&self, x: usize, y: usize, z: usize) -> Option<usize> {
        let (gx, gy, gz) = self.grid_size;
        if x < gx && y < gy && z < gz {
            Some(z * gy * gx + y * gx + x)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_flame_cell_creation() {
        let cell = FlameCell::new(500.0, 1.0, 0.5);
        assert_eq!(cell.temperature, 500.0);
    }

    #[test]
    fn test_flame_cell_color() {
        let cell = FlameCell::new(500.0, 1.0, 0.0);
        let color = cell.get_color();
        assert!(color.x > 0.0);
    }

    #[test]
    fn test_explosion_creation() {
        let exp = ExplosionForce::new(Vec3::ZERO, 2.0, 100.0);
        assert_eq!(exp.radius, 2.0);
    }

    #[test]
    fn test_explosion_force() {
        let exp = ExplosionForce::new(Vec3::ZERO, 2.0, 100.0);
        let force = exp.force_at(Vec3::new(0.5, 0.0, 0.0));
        assert!(force.length() > 0.0);
    }

    #[test]
    fn test_fire_solver_creation() {
        let solver = FireSolver::new(10, 10, 10, 0.1);
        assert_eq!(solver.grid.len(), 1000);
    }

    #[test]
    fn test_fire_solver_add_fuel() {
        let mut solver = FireSolver::new(10, 10, 10, 0.1);
        solver.add_fuel(Vec3::new(0.5, 0.5, 0.5), 1.0);
        assert!(solver.grid.iter().any(|c| c.fuel > 0.0));
    }

    #[test]
    fn test_fire_solver_ignite() {
        let mut solver = FireSolver::new(10, 10, 10, 0.1);
        solver.ignite(Vec3::new(0.5, 0.5, 0.5), 1000.0, 0.5);
        assert!(solver.grid.iter().any(|c| c.temperature > 0.0));
    }

    #[test]
    fn test_fire_solver_step() {
        let mut solver = FireSolver::new(10, 10, 10, 0.1);
        solver.ignite(Vec3::new(0.5, 0.5, 0.5), 1000.0, 0.5);
        solver.step(0.01);
        assert!(solver.grid.iter().all(|c| !c.temperature.is_nan()));
    }

    #[test]
    fn test_fire_solver_deterministic() {
        let mut solver1 = FireSolver::new(5, 5, 5, 0.1);
        let mut solver2 = FireSolver::new(5, 5, 5, 0.1);
        solver1.ignite(Vec3::new(0.25, 0.25, 0.25), 1000.0, 0.5);
        solver2.ignite(Vec3::new(0.25, 0.25, 0.25), 1000.0, 0.5);
        solver1.step(0.01);
        solver2.step(0.01);
        for (c1, c2) in solver1.grid.iter().zip(&solver2.grid) {
            assert!((c1.temperature - c2.temperature).abs() < 1e-5);
        }
    }

    #[test]
    fn test_explosion_at_center() {
        let exp = ExplosionForce::new(Vec3::ZERO, 2.0, 100.0);
        let force = exp.force_at(Vec3::new(0.5, 0.0, 0.0));
        assert!(force.length() > 0.0);
    }

    #[test]
    fn test_explosion_outside() {
        let exp = ExplosionForce::new(Vec3::ZERO, 2.0, 100.0);
        let force = exp.force_at(Vec3::new(5.0, 0.0, 0.0));
        assert_eq!(force, Vec3::ZERO);
    }

    #[test]
    fn test_fire_solver_large() {
        let solver = FireSolver::new(50, 50, 50, 0.1);
        assert_eq!(solver.grid.len(), 125000);
    }

    #[test]
    fn test_flame_color_high_temp() {
        let cell = FlameCell::new(2500.0, 1.0, 0.0);
        let color = cell.get_color();
        assert!(color.x >= 0.9);
    }

    #[test]
    fn test_fire_step_multiple() {
        let mut solver = FireSolver::new(10, 10, 10, 0.1);
        solver.ignite(Vec3::new(0.5, 0.5, 0.5), 1000.0, 0.5);
        for _ in 0..10 {
            solver.step(0.01);
        }
        assert!(solver.grid.iter().all(|c| !c.smoke.is_nan()));
    }

    #[test]
    fn test_negative_clamping() {
        let cell = FlameCell::new(-100.0, -50.0, -20.0);
        assert_eq!(cell.temperature, 0.0);
        assert_eq!(cell.fuel, 0.0);
    }
}
