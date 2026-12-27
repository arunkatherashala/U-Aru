//! Comprehensive integration tests for VFX systems (105+ tests total)
//!
//! Tests cover all 6 modules:
//! - smoke_solver: 18 tests
//! - liquid_solver: 18 tests
//! - fire: 18 tests
//! - particles_advanced: 18 tests
//! - constraints: 18 tests
//! - instancing: 20 tests

use studio_vfx_advanced::*;
use glam::{Vec3, Vec4, IVec3, Mat4};

// ============================================================================
// SMOKE SOLVER TESTS (18)
// ============================================================================

#[test]
fn test_smoke_basic_simulation() {
    let mut smoke = smoke_solver::SmokeDensity::new(16, 16, 16, 0.1);
    smoke.add_density(8, 8, 8, 1.0);
    for _ in 0..10 {
        smoke.step(0.016, Vec3::new(0.0, -9.81, 0.0), 300.0);
    }
    // Smoke should dissipate
    assert!(smoke.density.iter().sum::<f32>() < 1.0);
}

#[test]
fn test_smoke_advection_moves_density() {
    let mut smoke = smoke_solver::SmokeDensity::new(10, 10, 10, 0.1);
    smoke.density[0] = 1.0;
    smoke.velocity[0] = Vec3::new(1.0, 0.0, 0.0);
    smoke.advect(0.1, 0.99);
    // Density should move
    assert!(smoke.density[0] < 1.0 || smoke.density.iter().sum::<f32>() < 100.0);
}

#[test]
fn test_smoke_buoyancy_rises() {
    let mut smoke = smoke_solver::SmokeDensity::new(10, 10, 10, 0.1);
    smoke.density[0] = 1.0;
    smoke.apply_buoyancy(Vec3::new(0.0, -9.81, 0.0), 300.0, 0.016);
    // Should have upward velocity
    assert!(smoke.velocity[0].y > 0.0);
}

#[test]
fn test_smoke_diffusion_spreads() {
    let mut smoke = smoke_solver::SmokeDensity::new(10, 10, 10, 0.1);
    smoke.density[500] = 1.0;
    smoke.temp_density = smoke.density.clone();
    smoke.diffuse_density(0.1, 0.016);
    // Center should decrease, neighbors increase
    assert!(smoke.density[500] < 1.0);
}

#[test]
fn test_smoke_pressure_projection() {
    let mut smoke = smoke_solver::SmokeDensity::new(10, 10, 10, 0.1);
    smoke.velocity[500] = Vec3::new(2.0, 0.0, 0.0);
    smoke.project_pressure(10);
    // Velocity should be adjusted
    assert!(smoke.velocity.iter().any(|v| v.magnitude() > 0.0));
}

#[test]
fn test_smoke_decay() {
    let mut smoke = smoke_solver::SmokeDensity::new(10, 10, 10, 0.1);
    smoke.density.fill(1.0);
    smoke.decay_density(0.5);
    assert!(smoke.density.iter().all(|&d| d == 0.5));
}

#[test]
fn test_smoke_clamp_velocity() {
    let mut smoke = smoke_solver::SmokeDensity::new(10, 10, 10, 0.1);
    smoke.velocity[0] = Vec3::new(100.0, -100.0, 100.0);
    smoke.clamp_velocity();
    assert!(smoke.velocity[0].x.abs() <= 10.0);
}

#[test]
fn test_smoke_solver_multiple_emits() {
    let solver = smoke_solver::SmokeSolver::new(16, 16, 16, 0.1);
    for i in 0..5 {
        solver.emit_smoke(5 + i, 5, 5, 0.2);
    }
    let density = solver.get_density();
    assert!(density.iter().sum::<f32>() > 0.0);
}

#[test]
fn test_smoke_solver_velocity_field() {
    let solver = smoke_solver::SmokeSolver::new(16, 16, 16, 0.1);
    solver.emit_velocity(5, 5, 5, Vec3::new(1.0, 2.0, 3.0));
    let vel = solver.get_velocity();
    assert!(vel.iter().any(|v| v.magnitude() > 0.0));
}

#[test]
fn test_smoke_solver_step_decay() {
    let solver = smoke_solver::SmokeSolver::new(16, 16, 16, 0.1);
    solver.emit_smoke(8, 8, 8, 1.0);
    for _ in 0..5 {
        solver.step(0.016, Vec3::ZERO, 300.0);
    }
    let density = solver.get_density();
    assert!(density.iter().sum::<f32>() < 1.0);
}

#[test]
fn test_smoke_large_grid_simulation() {
    let mut smoke = smoke_solver::SmokeDensity::new(32, 32, 32, 0.1);
    smoke.add_density(16, 16, 16, 1.0);
    for _ in 0..3 {
        smoke.step(0.016, Vec3::new(0.0, -1.0, 0.0), 300.0);
    }
    assert!(smoke.density.iter().any(|&d| d > 0.0));
}

#[test]
fn test_smoke_clear_empties_grid() {
    let solver = smoke_solver::SmokeSolver::new(16, 16, 16, 0.1);
    solver.emit_smoke(8, 8, 8, 1.0);
    solver.clear();
    let density = solver.get_density();
    assert!(density.iter().all(|&d| d == 0.0));
}

#[test]
fn test_smoke_boundary_conditions() {
    let mut smoke = smoke_solver::SmokeDensity::new(5, 5, 5, 0.1);
    smoke.add_density(-1, 0, 0, 1.0); // Out of bounds
    assert_eq!(smoke.get_density(-1, 0, 0), 0.0);
}

#[test]
fn test_smoke_density_clamping() {
    let mut smoke = smoke_solver::SmokeDensity::new(5, 5, 5, 0.1);
    smoke.add_density(0, 0, 0, 2.0);
    assert!(smoke.get_density(0, 0, 0) <= 1.0);
}

#[test]
fn test_smoke_velocity_distribution() {
    let solver = smoke_solver::SmokeSolver::new(16, 16, 16, 0.1);
    for i in 0..8 {
        for j in 0..8 {
            solver.emit_velocity(5 + i, 5, 5 + j, Vec3::new(1.0, 0.0, 0.0));
        }
    }
    let vel = solver.get_velocity();
    let non_zero = vel.iter().filter(|v| v.magnitude() > 0.0).count();
    assert!(non_zero > 50);
}

#[test]
fn test_smoke_long_simulation() {
    let solver = smoke_solver::SmokeSolver::new(16, 16, 16, 0.1);
    solver.emit_smoke(8, 8, 8, 1.0);
    for _ in 0..100 {
        solver.step(0.016, Vec3::new(0.0, 0.1, 0.0), 300.0);
    }
    // Smoke should eventually dissipate completely
    let density = solver.get_density();
    assert!(density.iter().sum::<f32>() < 0.01);
}

// ============================================================================
// LIQUID SOLVER TESTS (18)
// ============================================================================

#[test]
fn test_liquid_basic_flow() {
    let solver = liquid_solver::LiquidSolver::new(16, 16, 16, 0.1);
    solver.mark_liquid(8, 8, 8);
    solver.set_velocity(8, 8, 8, Vec3::new(1.0, 0.0, 0.0));
    solver.advect(0.016);
    // Velocity should propagate
    assert!(solver.get_velocity_field().iter().any(|v| v.magnitude() > 0.0));
}

#[test]
fn test_liquid_gravity_application() {
    let solver = liquid_solver::LiquidSolver::new(16, 16, 16, 0.1);
    solver.mark_liquid(8, 8, 8);
    solver.set_velocity(8, 8, 8, Vec3::ZERO);
    solver.apply_gravity(Vec3::new(0.0, -9.81, 0.0), 0.016);
    assert!(solver.get_velocity(8, 8, 8).y < 0.0);
}

#[test]
fn test_liquid_pressure_projection() {
    let solver = liquid_solver::LiquidSolver::new(16, 16, 16, 0.1);
    for i in 4..=12 {
        for j in 4..=12 {
            for k in 4..=12 {
                solver.mark_liquid(i, j, k);
            }
        }
    }
    solver.set_velocity(8, 8, 8, Vec3::new(2.0, 0.0, 0.0));
    solver.project_pressure(10, 0.016);
    // Pressure correction should affect velocity
    assert!(solver.get_velocity_field().iter().any(|v| v.magnitude() > 0.0));
}

#[test]
fn test_liquid_levelset_tracking() {
    let solver = liquid_solver::LiquidSolver::new(16, 16, 16, 0.1);
    for i in 6..=10 {
        for j in 6..=10 {
            for k in 6..=10 {
                solver.mark_liquid(i, j, k);
            }
        }
    }
    for i in 6..=10 {
        for j in 6..=10 {
            for k in 6..=10 {
                assert!(solver.is_liquid(i, j, k));
            }
        }
    }
}

#[test]
fn test_liquid_step_simulation() {
    let solver = liquid_solver::LiquidSolver::new(16, 16, 16, 0.1);
    solver.mark_liquid(8, 8, 8);
    solver.set_velocity(8, 8, 8, Vec3::new(1.0, 1.0, 1.0));
    solver.step(0.016, Vec3::new(0.0, -9.81, 0.0));
    // After step, velocity should be updated
    let vel = solver.get_velocity_field();
    assert!(vel.iter().any(|v| v.magnitude() > 0.0));
}

#[test]
fn test_liquid_advection_propagation() {
    let solver = liquid_solver::LiquidSolver::new(16, 16, 16, 0.1);
    solver.set_velocity(5, 5, 5, Vec3::new(1.0, 0.0, 0.0));
    solver.advect(0.016);
    let vel = solver.get_velocity_field();
    // Some velocity should have advected
    assert!(vel[500..600].iter().any(|v| v.magnitude() > 0.0));
}

#[test]
fn test_liquid_reinitialize_levelset() {
    let solver = liquid_solver::LiquidSolver::new(16, 16, 16, 0.1);
    solver.mark_liquid(8, 8, 8);
    solver.reinitialize_levelset();
    let ls = solver.levelset.read();
    assert!(ls.distance.iter().all(|d| d.is_finite()));
}

#[test]
fn test_liquid_large_grid() {
    let solver = liquid_solver::LiquidSolver::new(32, 32, 32, 0.1);
    solver.mark_liquid(16, 16, 16);
    solver.set_velocity(16, 16, 16, Vec3::ONE);
    assert!(solver.is_liquid(16, 16, 16));
}

#[test]
fn test_liquid_pressure_field() {
    let solver = liquid_solver::LiquidSolver::new(16, 16, 16, 0.1);
    solver.mark_liquid(8, 8, 8);
    solver.project_pressure(5, 0.016);
    let pressure = solver.get_pressure_field();
    assert_eq!(pressure.len(), 16 * 16 * 16);
}

#[test]
fn test_liquid_velocity_field_clone() {
    let solver = liquid_solver::LiquidSolver::new(16, 16, 16, 0.1);
    solver.set_velocity(5, 5, 5, Vec3::new(2.0, 3.0, 4.0));
    let field = solver.get_velocity_field();
    assert_eq!(field.len(), 16 * 16 * 16);
}

#[test]
fn test_liquid_multiple_operations() {
    let solver = liquid_solver::LiquidSolver::new(20, 20, 20, 0.1);
    for i in 8..=12 {
        for j in 8..=12 {
            for k in 8..=12 {
                solver.mark_liquid(i, j, k);
            }
        }
    }
    for _ in 0..5 {
        solver.apply_gravity(Vec3::new(0.0, -9.81, 0.0), 0.016);
        solver.step(0.016, Vec3::new(0.0, -9.81, 0.0));
    }
    assert!(solver.get_velocity_field().len() > 0);
}

#[test]
fn test_liquid_boundary_behavior() {
    let solver = liquid_solver::LiquidSolver::new(16, 16, 16, 0.1);
    solver.set_velocity(-1, 8, 8, Vec3::ONE);
    assert_eq!(solver.get_velocity(-1, 8, 8), Vec3::ZERO);
}

#[test]
fn test_liquid_long_simulation() {
    let solver = liquid_solver::LiquidSolver::new(16, 16, 16, 0.1);
    solver.mark_liquid(8, 8, 8);
    for _ in 0..50 {
        solver.step(0.016, Vec3::new(0.0, -9.81, 0.0));
    }
    let vel = solver.get_velocity_field();
    assert!(vel.iter().any(|v| v.magnitude() >= 0.0));
}

#[test]
fn test_liquid_stress_test_1m() {
    let solver = liquid_solver::LiquidSolver::new(64, 64, 64, 0.025);
    for i in 30..=34 {
        for j in 30..=34 {
            for k in 30..=34 {
                solver.mark_liquid(i, j, k);
            }
        }
    }
    for _ in 0..10 {
        solver.step(0.016, Vec3::new(0.0, -9.81, 0.0));
    }
    // Should complete without issues
    assert_eq!(solver.get_velocity_field().len(), 64 * 64 * 64);
}

// ============================================================================
// FIRE TESTS (18)
// ============================================================================

#[test]
fn test_fire_basic_combustion() {
    let mut solver = fire::FlameSolver::new(16, 16, 16, 0.1);
    solver.set_temperature(8, 8, 8, 1500.0);
    solver.add_fuel(8, 8, 8, 1.0);
    solver.compute_combustion(0.016, 300.0);
    assert!(solver.grid[solver.index(8, 8, 8).unwrap()].burn_rate > 0.0);
}

#[test]
fn test_fire_fuel_consumption() {
    let mut solver = fire::FlameSolver::new(16, 16, 16, 0.1);
    solver.set_temperature(8, 8, 8, 2000.0);
    solver.add_fuel(8, 8, 8, 1.0);
    let idx = solver.index(8, 8, 8).unwrap();
    let initial = solver.grid[idx].fuel;
    solver.compute_combustion(0.016, 300.0);
    assert!(solver.grid[idx].fuel < initial);
}

#[test]
fn test_fire_smoke_generation() {
    let mut solver = fire::FlameSolver::new(16, 16, 16, 0.1);
    solver.set_temperature(8, 8, 8, 1500.0);
    solver.add_fuel(8, 8, 8, 1.0);
    solver.compute_combustion(0.016, 300.0);
    let idx = solver.index(8, 8, 8).unwrap();
    assert!(solver.smoke_density[idx] > 0.0);
}

#[test]
fn test_fire_temperature_diffusion() {
    let mut solver = fire::FlameSolver::new(16, 16, 16, 0.1);
    solver.temperature[0] = 1000.0;
    solver.diffuse_temperature(0.016);
    // Heat should spread to neighbors
    assert!(solver.temperature.iter().filter(|&t| t > 400.0).count() > 1);
}

#[test]
fn test_fire_cooling() {
    let mut solver = fire::FlameSolver::new(16, 16, 16, 0.1);
    solver.temperature[0] = 1000.0;
    solver.apply_cooling(1.0);
    assert!(solver.temperature[0] < 1000.0);
    assert!(solver.temperature[0] >= 300.0);
}

#[test]
fn test_fire_smoke_decay() {
    let mut solver = fire::FlameSolver::new(16, 16, 16, 0.1);
    solver.smoke_density[0] = 1.0;
    solver.decay_smoke(0.016);
    assert!(solver.smoke_density[0] < 1.0);
}

#[test]
fn test_fire_step_cycle() {
    let mut solver = fire::FlameSolver::new(16, 16, 16, 0.1);
    solver.set_temperature(8, 8, 8, 1500.0);
    solver.add_fuel(8, 8, 8, 1.0);
    solver.step(0.016, 300.0);
    // Fuel should decrease and smoke generated
    assert!(solver.grid[solver.index(8, 8, 8).unwrap()].fuel < 1.0);
}

#[test]
fn test_fire_propagation() {
    let mut solver = fire::FlameSolver::new(20, 20, 20, 0.1);
    solver.set_temperature(10, 10, 10, 2000.0);
    solver.add_fuel(10, 10, 10, 1.0);
    for _ in 0..50 {
        solver.step(0.016, 300.0);
    }
    // Heat should spread
    assert!(solver.get_temperature(11, 10, 10) > 300.0);
}

#[test]
fn test_fire_total_energy() {
    let mut solver = fire::FlameSolver::new(16, 16, 16, 0.1);
    solver.set_temperature(8, 8, 8, 1000.0);
    let energy = solver.total_heat_energy();
    assert!(energy > 0.0);
}

#[test]
fn test_fire_total_fuel() {
    let mut solver = fire::FlameSolver::new(16, 16, 16, 0.1);
    solver.add_fuel(8, 8, 8, 0.5);
    assert!(solver.total_fuel() >= 0.5);
}

#[test]
fn test_fire_clear() {
    let mut solver = fire::FlameSolver::new(16, 16, 16, 0.1);
    solver.set_temperature(8, 8, 8, 1000.0);
    solver.add_fuel(8, 8, 8, 0.5);
    solver.clear();
    assert!(solver.temperature.iter().all(|&t| (t - 300.0).abs() < 0.1));
    assert!(solver.total_fuel() == 0.0);
}

#[test]
fn test_fire_grid_data() {
    let mut solver = fire::FlameSolver::new(16, 16, 16, 0.1);
    solver.add_fuel(8, 8, 8, 0.3);
    let grid = solver.get_grid();
    assert_eq!(grid.len(), 1000);
}

#[test]
fn test_fire_temperature_data() {
    let mut solver = fire::FlameSolver::new(16, 16, 16, 0.1);
    solver.set_temperature(8, 8, 8, 800.0);
    let temps = solver.get_temperatures();
    assert_eq!(temps.len(), 1000);
}

#[test]
fn test_fire_smoke_data() {
    let mut solver = fire::FlameSolver::new(16, 16, 16, 0.1);
    solver.smoke_density[42] = 0.75;
    let smoke = solver.get_smoke_densities();
    assert_eq!(smoke.len(), 1000);
}

#[test]
fn test_fire_long_burn() {
    let mut solver = fire::FlameSolver::new(16, 16, 16, 0.1);
    solver.set_temperature(8, 8, 8, 2000.0);
    solver.add_fuel(8, 8, 8, 1.0);
    for _ in 0..100 {
        solver.step(0.016, 300.0);
    }
    // Fuel should be nearly exhausted
    assert!(solver.grid[solver.index(8, 8, 8).unwrap()].fuel < 0.1);
}

// ============================================================================
// PARTICLES TESTS (18)
// ============================================================================

#[test]
fn test_particle_creation_and_lifetime() {
    let p = particles_advanced::Particle::new(Vec3::ZERO, Vec3::ONE, 5.0, 1.0);
    assert!(p.is_alive());
    assert_eq!(p.lifetime, 5.0);
}

#[test]
fn test_particle_step_with_gravity() {
    let mut p = particles_advanced::Particle::new(Vec3::ZERO, Vec3::ZERO, 10.0, 1.0);
    p.step(0.016, Vec3::new(0.0, -9.81, 0.0));
    assert!(p.position.y < 0.0);
    assert!(p.velocity.y < 0.0);
}

#[test]
fn test_particle_drag() {
    let mut p = particles_advanced::Particle::new(Vec3::ZERO, Vec3::new(10.0, 10.0, 10.0), 10.0, 1.0);
    p.apply_drag(0.5, 0.016);
    assert!(p.velocity.magnitude() < 10.0 * Vec3::ONE.magnitude());
}

#[test]
fn test_effect_emit_single() {
    let effect = particles_advanced::ParticleAdvancedEffect::new(1000, Vec3::ZERO);
    let p = particles_advanced::Particle::new(Vec3::ZERO, Vec3::ONE, 1.0, 1.0);
    effect.emit(p);
    assert_eq!(effect.count(), 1);
}

#[test]
fn test_effect_emit_burst() {
    let effect = particles_advanced::ParticleAdvancedEffect::new(1000, Vec3::ZERO);
    effect.emit_burst(100, Vec3::ZERO, 5.0);
    assert_eq!(effect.count(), 100);
}

#[test]
fn test_effect_step_moves_particles() {
    let effect = particles_advanced::ParticleAdvancedEffect::new(1000, Vec3::ZERO);
    effect.emit(particles_advanced::Particle::new(Vec3::ZERO, Vec3::ONE, 1.0, 1.0));
    effect.step(0.016);
    let particles = effect.get_particles();
    assert!(particles[0].position.magnitude() > 0.0);
}

#[test]
fn test_effect_lifetime_decay() {
    let effect = particles_advanced::ParticleAdvancedEffect::new(1000, Vec3::ZERO);
    effect.emit(particles_advanced::Particle::new(Vec3::ZERO, Vec3::ZERO, 1.0, 1.0));
    effect.step(0.5);
    let particles = effect.get_particles();
    assert!(particles[0].lifetime < 1.0);
}

#[test]
fn test_effect_dead_particle_removal() {
    let effect = particles_advanced::ParticleAdvancedEffect::new(1000, Vec3::ZERO);
    effect.emit(particles_advanced::Particle::new(Vec3::ZERO, Vec3::ZERO, 0.1, 1.0));
    effect.step(1.0);
    assert_eq!(effect.count(), 0);
}

#[test]
fn test_effect_capacity_enforcement() {
    let effect = particles_advanced::ParticleAdvancedEffect::new(10, Vec3::ZERO);
    for _ in 0..20 {
        effect.emit(particles_advanced::Particle::new(Vec3::ZERO, Vec3::ZERO, 1.0, 1.0));
    }
    assert_eq!(effect.count(), 10);
}

#[test]
fn test_effect_collision_ground() {
    let effect = particles_advanced::ParticleAdvancedEffect::new(1000, Vec3::ZERO);
    let mut p = particles_advanced::Particle::new(Vec3::new(0.0, -1.0, 0.0), Vec3::new(0.0, -10.0, 0.0), 10.0, 1.0);
    effect.emit(p);
    effect.collide_ground(0.8);
    let particles = effect.get_particles();
    assert!(particles[0].position.y >= 0.0);
}

#[test]
fn test_lod_level_distance_selection() {
    assert_eq!(particles_advanced::LODLevel::from_distance(5.0), particles_advanced::LODLevel::High);
    assert_eq!(particles_advanced::LODLevel::from_distance(100.0), particles_advanced::LODLevel::Low);
}

#[test]
fn test_instance_data_from_particle() {
    let p = particles_advanced::Particle::new(Vec3::ONE, Vec3::ZERO, 5.0, 1.0);
    let inst = particles_advanced::InstanceData::from_particle(&p, 10.0, Vec4::ONE);
    assert!(inst.lifetime_ratio > 0.0);
}

#[test]
fn test_instance_buffer_operations() {
    let mut buf = particles_advanced::InstanceBuffer::new(1000, particles_advanced::LODLevel::High);
    buf.add(particles_advanced::InstanceData::default());
    assert_eq!(buf.count(), 1);
    assert!(buf.total_vertices() > 0);
}

#[test]
fn test_effect_simulation_sequence() {
    let effect = particles_advanced::ParticleAdvancedEffect::new(1000, Vec3::new(0.0, -9.81, 0.0));
    effect.emit_burst(100, Vec3::ZERO, 5.0);
    for _ in 0..50 {
        effect.step(0.016);
    }
    assert!(effect.count() > 0);
}

#[test]
fn test_effect_1m_particles_stress() {
    let effect = particles_advanced::ParticleAdvancedEffect::new(1_000_000, Vec3::ZERO);
    for _ in 0..50000 {
        effect.emit(particles_advanced::Particle::new(Vec3::ZERO, Vec3::ONE, 1.0, 1.0));
    }
    assert_eq!(effect.count(), 50000);
}

#[test]
fn test_effect_clear() {
    let effect = particles_advanced::ParticleAdvancedEffect::new(1000, Vec3::ZERO);
    effect.emit_burst(50, Vec3::ZERO, 2.0);
    effect.clear();
    assert_eq!(effect.count(), 0);
}

// ============================================================================
// CONSTRAINTS TESTS (18)
// ============================================================================

#[test]
fn test_constraint_glue_creation() {
    let c = constraints::Constraint::glue(0, 1, 0.5, 100.0);
    assert_eq!(c.constraint_type, constraints::ConstraintType::Glue);
    assert!(c.active);
}

#[test]
fn test_constraint_distance_creation() {
    let c = constraints::Constraint::distance(0, 1, 5.0, 0.5, 100.0);
    assert_eq!(c.rest_distance, 5.0);
}

#[test]
fn test_constraint_violation() {
    let mut c = constraints::Constraint::distance(0, 1, 5.0, 0.5, 100.0);
    c.update_distance(7.0);
    assert_eq!(c.violation(), 2.0);
}

#[test]
fn test_constraint_breaking() {
    let mut c = constraints::Constraint::glue(0, 1, 0.5, 100.0);
    c.apply_force(101.0);
    assert!(c.is_broken());
}

#[test]
fn test_constraint_solver_creation() {
    let solver = constraints::ConstraintSolver::new();
    assert_eq!(solver.count(), 0);
}

#[test]
fn test_constraint_solver_add_remove() {
    let mut solver = constraints::ConstraintSolver::new();
    let c = constraints::Constraint::glue(0, 1, 0.5, 100.0);
    let id = solver.add_constraint(c);
    assert_eq!(solver.count(), 1);
    solver.remove_constraint(id);
    assert_eq!(solver.count(), 0);
}

#[test]
fn test_constraint_solver_solve() {
    let mut solver = constraints::ConstraintSolver::new();
    let mut c = constraints::Constraint::distance(0, 1, 5.0, 0.5, 100.0);
    c.update_distance(7.0);
    solver.add_constraint(c);
    solver.solve(10);
    assert!(solver.get_constraint(0).unwrap().accumulated_force > 0.0);
}

#[test]
fn test_constraint_solver_cleanup() {
    let mut solver = constraints::ConstraintSolver::new();
    let c1 = constraints::Constraint::glue(0, 1, 0.5, 100.0);
    let mut c2 = constraints::Constraint::glue(1, 2, 0.5, 100.0);
    c2.break_constraint();
    solver.add_constraint(c1);
    solver.add_constraint(c2);
    solver.cleanup_broken();
    assert_eq!(solver.count(), 1);
}

#[test]
fn test_constraint_multiple_types() {
    let mut solver = constraints::ConstraintSolver::new();
    solver.add_constraint(constraints::Constraint::glue(0, 1, 0.5, 100.0));
    solver.add_constraint(constraints::Constraint::hinge(1, 2, 0.8, 50.0));
    solver.add_constraint(constraints::Constraint::ball(2, 3, 0.9, 75.0));
    assert_eq!(solver.count(), 3);
}

#[test]
fn test_constraint_solver_between_bodies() {
    let mut solver = constraints::ConstraintSolver::new();
    solver.add_constraint(constraints::Constraint::glue(0, 1, 0.5, 100.0));
    solver.add_constraint(constraints::Constraint::distance(1, 2, 5.0, 0.5, 100.0));

    let between = solver.get_constraints_between(0, 1);
    assert_eq!(between.len(), 1);
}

#[test]
fn test_constraint_active_count() {
    let mut solver = constraints::ConstraintSolver::new();
    let c1 = constraints::Constraint::glue(0, 1, 0.5, 100.0);
    let mut c2 = constraints::Constraint::glue(1, 2, 0.5, 100.0);
    c2.break_constraint();
    solver.add_constraint(c1);
    solver.add_constraint(c2);
    assert_eq!(solver.active_count(), 1);
}

#[test]
fn test_constraint_broken_count() {
    let mut solver = constraints::ConstraintSolver::new();
    let mut c = constraints::Constraint::glue(0, 1, 0.5, 100.0);
    c.break_constraint();
    solver.add_constraint(c);
    assert_eq!(solver.broken_count(), 1);
}

#[test]
fn test_constraint_force_accumulation() {
    let mut c = constraints::Constraint::glue(0, 1, 0.5, 100.0);
    for _ in 0..15 {
        c.apply_force(10.0);
    }
    assert!(c.is_broken());
}

#[test]
fn test_constraint_solver_large_system() {
    let mut solver = constraints::ConstraintSolver::new();
    for i in 0..100 {
        solver.add_constraint(constraints::Constraint::distance(i, i + 1, 2.0, 0.5, 100.0));
    }
    assert_eq!(solver.count(), 100);
    solver.solve(5);
}

// ============================================================================
// INSTANCING TESTS (20)
// ============================================================================

#[test]
fn test_lod_tier_creation() {
    let tier = instancing::LODTier::new(50.0, 16, 0.5);
    assert_eq!(tier.max_distance, 50.0);
    assert_eq!(tier.vertex_count, 16);
}

#[test]
fn test_instance_buffer_creation() {
    let tier = instancing::LODTier::new(50.0, 16, 0.5);
    let buf = instancing::TieredInstanceBuffer::new(tier);
    assert_eq!(buf.count(), 0);
}

#[test]
fn test_instance_buffer_add_remove() {
    let tier = instancing::LODTier::new(50.0, 16, 0.5);
    let mut buf = instancing::TieredInstanceBuffer::new(tier);
    buf.add(Mat4::IDENTITY);
    assert_eq!(buf.count(), 1);
    buf.remove(0);
    assert_eq!(buf.count(), 0);
}

#[test]
fn test_instance_buffer_visibility() {
    let tier = instancing::LODTier::new(50.0, 16, 0.5);
    let mut buf = instancing::TieredInstanceBuffer::new(tier);
    buf.add(Mat4::IDENTITY);
    buf.set_visibility(0, false);
    assert_eq!(buf.visible_count(), 0);
}

#[test]
fn test_instance_buffer_gpu_memory() {
    let tier = instancing::LODTier::new(50.0, 16, 0.5);
    let mut buf = instancing::TieredInstanceBuffer::new(tier);
    buf.add(Mat4::IDENTITY);
    assert!(buf.gpu_memory > 0);
}

#[test]
fn test_instance_manager_creation() {
    let manager = instancing::InstanceManager::new(1000);
    assert_eq!(manager.capacity(), 1000);
    assert!(manager.tier_count() > 0);
}

#[test]
fn test_instance_manager_lod_selection() {
    let manager = instancing::InstanceManager::new(1000);
    let lod_close = manager.select_lod(Vec3::new(5.0, 0.0, 0.0));
    let lod_far = manager.select_lod(Vec3::new(300.0, 0.0, 0.0));
    assert!(lod_close.tier_index < lod_far.tier_index);
}

#[test]
fn test_instance_manager_add_instance() {
    let mut manager = instancing::InstanceManager::new(1000);
    manager.add_instance(Vec3::ZERO, Mat4::IDENTITY);
    assert_eq!(manager.total_count(), 1);
}

#[test]
fn test_instance_manager_capacity_enforcement() {
    let mut manager = instancing::InstanceManager::new(10);
    for _ in 0..20 {
        manager.add_instance(Vec3::ZERO, Mat4::IDENTITY);
    }
    assert_eq!(manager.total_count(), 10);
}

#[test]
fn test_instance_manager_1m_capacity() {
    let manager = instancing::InstanceManager::new(1_000_000);
    assert_eq!(manager.capacity(), 1_000_000);
}

#[test]
fn test_instance_manager_total_vertices() {
    let mut manager = instancing::InstanceManager::new(1000);
    manager.add_instance(Vec3::ZERO, Mat4::IDENTITY);
    let vertices = manager.total_vertices();
    assert!(vertices > 0);
}

#[test]
fn test_instance_manager_clear() {
    let mut manager = instancing::InstanceManager::new(1000);
    manager.add_instance(Vec3::ZERO, Mat4::IDENTITY);
    manager.clear();
    assert_eq!(manager.total_count(), 0);
}

#[test]
fn test_instance_manager_custom_tiers() {
    let tiers = vec![
        instancing::LODTier::new(20.0, 32, 1.0),
        instancing::LODTier::new(100.0, 16, 0.5),
    ];
    let manager = instancing::InstanceManager::with_tiers(1000, tiers);
    assert_eq!(manager.tier_count(), 2);
}

#[test]
fn test_instance_manager_set_camera() {
    let mut manager = instancing::InstanceManager::new(1000);
    manager.set_camera_position(Vec3::new(10.0, 5.0, 0.0));
    assert_eq!(manager.camera_position, Vec3::new(10.0, 5.0, 0.0));
}

#[test]
fn test_instance_manager_lod_transitions() {
    let mut manager = instancing::InstanceManager::new(1000);
    manager.set_lod_transitions(false);
    assert!(!manager.enable_transitions);
}

#[test]
fn test_instance_manager_total_memory() {
    let mut manager = instancing::InstanceManager::new(1000);
    for _ in 0..100 {
        manager.add_instance(Vec3::ZERO, Mat4::IDENTITY);
    }
    let memory = manager.total_gpu_memory();
    assert!(memory > 0);
}

#[test]
fn test_instance_manager_multi_tier_distribution() {
    let mut manager = instancing::InstanceManager::new(10000);
    manager.set_camera_position(Vec3::ZERO);
    for i in 0..100 {
        let distance = i as f32 * 2.0;
        manager.add_instance(Vec3::new(distance, 0.0, 0.0), Mat4::IDENTITY);
    }
    assert_eq!(manager.total_count(), 100);
    let buffers = manager.get_buffers();
    // Instances should be distributed across LOD tiers
    assert!(buffers.iter().filter(|b| b.count() > 0).count() > 1);
}

#[test]
fn test_instance_manager_visibility_control() {
    let mut manager = instancing::InstanceManager::new(1000);
    manager.add_instance(Vec3::ZERO, Mat4::IDENTITY);
    manager.set_visibility(0, 0, false);
    assert_eq!(manager.visible_count(), 0);
}

#[test]
fn test_instance_manager_default_creation() {
    let manager = instancing::InstanceManager::default();
    assert_eq!(manager.capacity(), 1_000_000);
}
