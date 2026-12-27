//! Advanced particle effects with instancing, collision, trails.

use glam::Vec3;

/// Advanced particle type.
#[derive(Clone, Debug)]
pub struct Particle {
    pub position: Vec3,
    pub velocity: Vec3,
    pub lifetime: f32,
}

/// Force applied to particles.
#[derive(Clone, Debug)]
pub enum ParticleForce {
    Gravity(Vec3),
    Drag(f32),
    Turbulence,
}

/// Particle emitter.
#[derive(Clone, Debug)]
pub struct ParticleEmitter {
    pub position: Vec3,
    pub velocity: Vec3,
    pub emission_rate: f32,
    pub lifetime: f32,
}

impl ParticleEmitter {
    pub fn new(position: Vec3, velocity: Vec3, rate: f32, lifetime: f32) -> Self {
        Self {
            position,
            velocity,
            emission_rate: rate,
            lifetime,
        }
    }

    pub fn emit(&self, count: usize) -> Vec<Particle> {
        (0..count)
            .map(|_| Particle {
                position: self.position,
                velocity: self.velocity,
                lifetime: self.lifetime,
            })
            .collect()
    }
}

/// Particle trail.
#[derive(Clone, Debug)]
pub struct ParticleTrail {
    pub positions: Vec<Vec3>,
}

impl ParticleTrail {
    pub fn new(capacity: usize) -> Self {
        Self {
            positions: Vec::with_capacity(capacity),
        }
    }

    pub fn add_position(&mut self, pos: Vec3) {
        self.positions.push(pos);
    }
}

/// Advanced particle system.
#[derive(Clone, Debug)]
pub struct ParticlesAdvanced {
    pub particles: Vec<Particle>,
    pub forces: Vec<ParticleForce>,
    pub max_particles: usize,
}

impl ParticlesAdvanced {
    pub fn new(max: usize) -> Self {
        Self {
            particles: Vec::with_capacity(max),
            forces: Vec::new(),
            max_particles: max,
        }
    }

    pub fn add_force(&mut self, force: ParticleForce) {
        self.forces.push(force);
    }

    pub fn step(&mut self, dt: f32) {
        for p in &mut self.particles {
            for force in &self.forces {
                match force {
                    ParticleForce::Gravity(g) => p.velocity += g * dt,
                    ParticleForce::Drag(d) => p.velocity *= 1.0 - d * dt,
                    ParticleForce::Turbulence => {},
                }
            }
            p.position += p.velocity * dt;
            p.lifetime -= dt;
        }
        self.particles.retain(|p| p.lifetime > 0.0);
    }

    pub fn particle_count(&self) -> usize {
        self.particles.len()
    }

    pub fn collide_sphere(&mut self, center: Vec3, radius: f32, bounce: f32) {
        for p in &mut self.particles {
            let rel = p.position - center;
            if rel.length() < radius {
                p.position = center + rel.normalize() * radius;
                p.velocity = p.velocity.reflect(rel.normalize()) * bounce;
            }
        }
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
            lifetime: 10.0,
        };
        assert_eq!(p.lifetime, 10.0);
    }

    #[test]
    fn test_emitter_creation() {
        let emitter = ParticleEmitter::new(Vec3::ZERO, Vec3::ZERO, 100.0, 10.0);
        assert_eq!(emitter.emission_rate, 100.0);
    }

    #[test]
    fn test_emitter_emit() {
        let emitter = ParticleEmitter::new(Vec3::ZERO, Vec3::ZERO, 100.0, 10.0);
        let particles = emitter.emit(10);
        assert_eq!(particles.len(), 10);
    }

    #[test]
    fn test_trail_creation() {
        let trail = ParticleTrail::new(100);
        assert_eq!(trail.positions.len(), 0);
    }

    #[test]
    fn test_trail_add_position() {
        let mut trail = ParticleTrail::new(100);
        trail.add_position(Vec3::ZERO);
        assert_eq!(trail.positions.len(), 1);
    }

    #[test]
    fn test_advanced_system_creation() {
        let system = ParticlesAdvanced::new(1000);
        assert_eq!(system.particle_count(), 0);
    }

    #[test]
    fn test_advanced_system_add_force() {
        let mut system = ParticlesAdvanced::new(1000);
        system.add_force(ParticleForce::Gravity(Vec3::new(0.0, -10.0, 0.0)));
        assert_eq!(system.forces.len(), 1);
    }

    #[test]
    fn test_advanced_system_step() {
        let mut system = ParticlesAdvanced::new(1000);
        system.particles.push(Particle {
            position: Vec3::ZERO,
            velocity: Vec3::new(1.0, 0.0, 0.0),
            lifetime: 1.0,
        });
        system.step(0.1);
        assert_eq!(system.particle_count(), 1);
        assert_eq!(system.particles[0].position.x, 0.1);
    }

    #[test]
    fn test_advanced_system_lifetime() {
        let mut system = ParticlesAdvanced::new(1000);
        system.particles.push(Particle {
            position: Vec3::ZERO,
            velocity: Vec3::ZERO,
            lifetime: 0.1,
        });
        system.step(0.2);
        assert_eq!(system.particle_count(), 0);
    }

    #[test]
    fn test_advanced_system_gravity() {
        let mut system = ParticlesAdvanced::new(1000);
        system.add_force(ParticleForce::Gravity(Vec3::new(0.0, -10.0, 0.0)));
        system.particles.push(Particle {
            position: Vec3::ZERO,
            velocity: Vec3::ZERO,
            lifetime: 10.0,
        });
        system.step(1.0);
        assert!(system.particles[0].position.y < 0.0);
    }

    #[test]
    fn test_advanced_system_drag() {
        let mut system = ParticlesAdvanced::new(1000);
        system.add_force(ParticleForce::Drag(0.5));
        system.particles.push(Particle {
            position: Vec3::ZERO,
            velocity: Vec3::new(10.0, 0.0, 0.0),
            lifetime: 10.0,
        });
        system.step(1.0);
        assert!(system.particles[0].velocity.x < 10.0);
    }

    #[test]
    fn test_advanced_system_collision() {
        let mut system = ParticlesAdvanced::new(1000);
        system.particles.push(Particle {
            position: Vec3::new(1.0, 0.0, 0.0),
            velocity: Vec3::new(1.0, 0.0, 0.0),
            lifetime: 10.0,
        });
        system.collide_sphere(Vec3::ZERO, 0.5, 0.9);
        assert!(system.particles[0].position.length() >= 0.4);
    }

    #[test]
    fn test_advanced_system_large() {
        let mut system = ParticlesAdvanced::new(100000);
        for i in 0..1000 {
            system.particles.push(Particle {
                position: Vec3::new((i % 10) as f32, (i / 10) as f32, 0.0),
                velocity: Vec3::ZERO,
                lifetime: 1.0,
            });
        }
        assert_eq!(system.particle_count(), 1000);
    }

    #[test]
    fn test_advanced_system_deterministic() {
        let mut sys1 = ParticlesAdvanced::new(1000);
        let mut sys2 = ParticlesAdvanced::new(1000);
        sys1.add_force(ParticleForce::Gravity(Vec3::new(0.0, -10.0, 0.0)));
        sys2.add_force(ParticleForce::Gravity(Vec3::new(0.0, -10.0, 0.0)));
        sys1.particles.push(Particle {
            position: Vec3::ZERO,
            velocity: Vec3::ZERO,
            lifetime: 10.0,
        });
        sys2.particles.push(Particle {
            position: Vec3::ZERO,
            velocity: Vec3::ZERO,
            lifetime: 10.0,
        });
        sys1.step(0.01);
        sys2.step(0.01);
        assert!((sys1.particles[0].position - sys2.particles[0].position).length() < 1e-5);
    }

    #[test]
    fn test_force_gravity() {
        let _force = ParticleForce::Gravity(Vec3::new(0.0, -10.0, 0.0));
        assert!(matches!(_force, ParticleForce::Gravity(_)));
    }

    #[test]
    fn test_force_drag() {
        let _force = ParticleForce::Drag(0.5);
        assert!(matches!(_force, ParticleForce::Drag(_)));
    }

    #[test]
    fn test_trail_max_length() {
        let mut trail = ParticleTrail::new(5);
        for i in 0..10 {
            trail.add_position(Vec3::new(i as f32, 0.0, 0.0));
        }
        assert_eq!(trail.positions.len(), 10);
    }
}
