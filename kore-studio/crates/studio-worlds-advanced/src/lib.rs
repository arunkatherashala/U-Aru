pub mod environment;
pub mod physics_world;
pub mod water;
pub mod particles_world;

pub use environment::{SkyColor, Weather, Atmosphere, EnvironmentSystem};
pub use physics_world::{RigidBodyId, RigidBody, Constraint, ConstraintType, PhysicsWorld};
pub use water::{Wave, OceanSurface, Buoyancy, WaveParticle, WaterSystem};
pub use particles_world::{EmitterId, Particle, EmissionSettings, ParticleEmitter, ParticleSystem};

#[cfg(test)]
mod integration_tests {
    use super::*;
    use glam::Vec3;

    #[test]
    fn test_all_systems() {
        let env = EnvironmentSystem::new();
        let mut physics = PhysicsWorld::new();
        let mut water = WaterSystem::new();
        let mut particles = ParticleSystem::new();

        let body_id = physics.create_rigid_body(Vec3::new(0.0, 50.0, 0.0), 10.0);
        water.add_swell_wave();
        let _sparkle_id = particles.create_sparkle_emitter(Vec3::new(0.0, 50.0, 0.0));

        for _ in 0..10 {
            env.get_time_of_day();
            physics.step(0.016);
            water.update(0.016);
            particles.update(0.016);
        }

        let body = physics.get_body(body_id).unwrap();
        assert!(body.position.y < 50.0);
        assert!(water.get_ocean().get_wave_count() > 0);
    }

    #[test]
    fn test_deterministic_simulation() {
        let mut physics1 = PhysicsWorld::new();
        let mut physics2 = PhysicsWorld::new();

        let id1 = physics1.create_rigid_body(Vec3::ZERO, 10.0);
        let id2 = physics2.create_rigid_body(Vec3::ZERO, 10.0);

        for _ in 0..50 {
            physics1.step(0.016);
            physics2.step(0.016);
        }

        let pos1 = physics1.get_body(id1).unwrap().position;
        let pos2 = physics2.get_body(id2).unwrap().position;

        assert!((pos1 - pos2).length() < 0.0001);
    }
}
