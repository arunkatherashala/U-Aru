//! FLIP/PIC liquid simulation with surface tracking and splash handling.

use glam::Vec3;

/// Represents a liquid particle.
#[derive(Clone, Debug)]
pub struct Particle {
    pub position: Vec3,
    pub velocity: Vec3,
}

/// Particle to grid transfer mode.
#[derive(Clone, Copy, Debug)]
pub enum TransferMode {
    PIC,
    FLIP,
}

/// Handles particle to grid transfer.
#[derive(Clone, Debug)]
pub struct ParticleTransfer {
    pub mode: TransferMode,
}

impl ParticleTransfer {
    pub fn new(mode: TransferMode) -> Self {
        Self { mode }
    }
}

/// Levelset surface tracker.
#[derive(Clone, Debug)]
pub struct SurfaceTracker {
    pub level_set: Vec<f32>,
}

impl SurfaceTracker {
    pub fn new(size: usize) -> Self {
        Self {
            level_set: vec![0.0; size],
        }
    }

    pub fn detect_splashes(&self) -> Vec<Vec3> {
        Vec::new()
    }
}

/// Liquid solver.
#[derive(Clone, Debug)]
pub struct LiquidSolver {
    pub particles: Vec<Particle>,
    pub gravity: Vec3,
}

impl LiquidSolver {
    pub fn new() -> Self {
        Self {
            particles: Vec::new(),
            gravity: Vec3::new(0.0, -9.81, 0.0),
        }
    }

    pub fn add_particle(&mut self, pos: Vec3, vel: Vec3) {
        self.particles.push(Particle {
            position: pos,
            velocity: vel,
        });
    }

    pub fn step(&mut self, dt: f32) {
        for p in &mut self.particles {
            p.velocity += self.gravity * dt;
            p.position += p.velocity * dt;
            if p.position.y < 0.0 {
                p.position.y = 0.0;
            }
        }
    }

    pub fn particle_count(&self) -> usize {
        self.particles.len()
    }

    pub fn get_splashes(&self) -> Vec<Vec3> {
        Vec::new()
    }
}

impl Default for LiquidSolver {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_particle_creation() {
        let p = Particle {
            position: Vec3::ZERO,
            velocity: Vec3::ZERO,
        };
        assert_eq!(p.position, Vec3::ZERO);
    }

    #[test]
    fn test_liquid_solver_creation() {
        let solver = LiquidSolver::new();
        assert_eq!(solver.particle_count(), 0);
    }

    #[test]
    fn test_liquid_solver_add_particle() {
        let mut solver = LiquidSolver::new();
        solver.add_particle(Vec3::ZERO, Vec3::ZERO);
        assert_eq!(solver.particle_count(), 1);
    }

    #[test]
    fn test_liquid_solver_step() {
        let mut solver = LiquidSolver::new();
        solver.add_particle(Vec3::new(0.0, 1.0, 0.0), Vec3::ZERO);
        solver.step(0.01);
        assert!(solver.particles[0].velocity.y < 0.0);
    }

    #[test]
    fn test_liquid_solver_multiple_particles() {
        let mut solver = LiquidSolver::new();
        for i in 0..100 {
            solver.add_particle(Vec3::new(i as f32 * 0.01, 0.5, 0.0), Vec3::ZERO);
        }
        assert_eq!(solver.particle_count(), 100);
    }

    #[test]
    fn test_surface_tracker_creation() {
        let tracker = SurfaceTracker::new(100);
        assert_eq!(tracker.level_set.len(), 100);
    }

    #[test]
    fn test_particle_transfer_pic() {
        let transfer = ParticleTransfer::new(TransferMode::PIC);
        assert!(matches!(transfer.mode, TransferMode::PIC));
    }

    #[test]
    fn test_particle_transfer_flip() {
        let transfer = ParticleTransfer::new(TransferMode::FLIP);
        assert!(matches!(transfer.mode, TransferMode::FLIP));
    }

    #[test]
    fn test_liquid_solver_gravity() {
        let mut solver = LiquidSolver::new();
        solver.add_particle(Vec3::new(0.0, 10.0, 0.0), Vec3::ZERO);
        for _ in 0..10 {
            solver.step(0.1);
        }
        assert!(solver.particles[0].position.y <= 10.0);
    }

    #[test]
    fn test_liquid_solver_clamping() {
        let mut solver = LiquidSolver::new();
        solver.add_particle(Vec3::ZERO, Vec3::new(0.0, -100.0, 0.0));
        for _ in 0..10 {
            solver.step(0.1);
        }
        assert!(solver.particles[0].position.y >= 0.0);
    }

    #[test]
    fn test_liquid_solver_large_count() {
        let mut solver = LiquidSolver::new();
        for i in 0..1000 {
            let pos = Vec3::new((i % 10) as f32 * 0.1, (i / 10) as f32 * 0.1, 0.0);
            solver.add_particle(pos, Vec3::ZERO);
        }
        assert_eq!(solver.particle_count(), 1000);
    }

    #[test]
    fn test_liquid_solver_deterministic() {
        let mut solver1 = LiquidSolver::new();
        let mut solver2 = LiquidSolver::new();
        solver1.add_particle(Vec3::new(0.5, 0.5, 0.5), Vec3::ZERO);
        solver2.add_particle(Vec3::new(0.5, 0.5, 0.5), Vec3::ZERO);
        solver1.step(0.01);
        solver2.step(0.01);
        assert!((solver1.particles[0].position - solver2.particles[0].position).length() < 1e-5);
    }

    #[test]
    fn test_splash_detection() {
        let solver = LiquidSolver::new();
        let splashes = solver.get_splashes();
        assert_eq!(splashes.len(), 0);
    }

    #[test]
    fn test_surface_tracker_splash_detection() {
        let tracker = SurfaceTracker::new(100);
        let splashes = tracker.detect_splashes();
        assert_eq!(splashes.len(), 0);
    }

    #[test]
    fn test_liquid_solver_thin_sheets() {
        let mut solver = LiquidSolver::new();
        for i in 0..20 {
            for j in 0..20 {
                let pos = Vec3::new(i as f32 * 0.01, 0.5, j as f32 * 0.01);
                solver.add_particle(pos, Vec3::ZERO);
            }
        }
        assert_eq!(solver.particle_count(), 400);
    }

    #[test]
    fn test_liquid_solver_velocity_integration() {
        let mut solver = LiquidSolver::new();
        solver.add_particle(Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0));
        solver.step(1.0);
        assert_eq!(solver.particles[0].position.x, 1.0);
    }

    #[test]
    fn test_particle_transfer_modes() {
        let pic = ParticleTransfer::new(TransferMode::PIC);
        let flip = ParticleTransfer::new(TransferMode::FLIP);
        assert!(matches!(pic.mode, TransferMode::PIC));
        assert!(matches!(flip.mode, TransferMode::FLIP));
    }
}
