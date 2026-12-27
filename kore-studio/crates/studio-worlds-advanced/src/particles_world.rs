use glam::{Vec3, Vec4};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
pub struct EmitterId(pub u32);

impl EmitterId {
    pub fn new(id: u32) -> Self {
        Self(id)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Copy)]
pub struct Particle {
    pub position: Vec3,
    pub velocity: Vec3,
    pub acceleration: Vec3,
    pub color: Vec4,
    pub size: f32,
    pub life: f32,
    pub max_life: f32,
    pub rotation: f32,
    pub angular_velocity: f32,
}

impl Particle {
    pub fn new(position: Vec3, velocity: Vec3, life: f32, color: Vec4, size: f32) -> Self {
        Self {
            position,
            velocity,
            acceleration: Vec3::ZERO,
            color,
            size,
            life,
            max_life: life,
            rotation: 0.0,
            angular_velocity: 0.0,
        }
    }

    pub fn get_age_ratio(&self) -> f32 {
        ((self.max_life - self.life) / self.max_life).clamp(0.0, 1.0)
    }

    pub fn is_alive(&self) -> bool {
        self.life > 0.0
    }

    pub fn update(&mut self, delta_time: f32) {
        self.velocity += self.acceleration * delta_time;
        self.position += self.velocity * delta_time;
        self.rotation += self.angular_velocity * delta_time;
        self.life -= delta_time;
        self.acceleration = Vec3::ZERO;
    }

    pub fn apply_force(&mut self, force: Vec3, mass: f32) {
        if mass > 0.0 {
            self.acceleration += force / mass;
        }
    }

    pub fn fade_out_alpha(&self) -> f32 {
        (self.life / self.max_life).clamp(0.0, 1.0)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Copy)]
pub struct EmissionSettings {
    pub emission_rate: f32,
    pub initial_speed: f32,
    pub speed_variance: f32,
    pub lifetime: f32,
    pub lifetime_variance: f32,
    pub emission_shape_radius: f32,
    pub gravity_scale: f32,
}

impl EmissionSettings {
    pub fn new(emission_rate: f32, initial_speed: f32, lifetime: f32) -> Self {
        Self {
            emission_rate: emission_rate.max(0.0),
            initial_speed: initial_speed.max(0.0),
            speed_variance: 0.0,
            lifetime: lifetime.max(0.01),
            lifetime_variance: 0.0,
            emission_shape_radius: 1.0,
            gravity_scale: 1.0,
        }
    }

    pub fn with_speed_variance(mut self, v: f32) -> Self {
        self.speed_variance = v.max(0.0);
        self
    }

    pub fn with_lifetime_variance(mut self, v: f32) -> Self {
        self.lifetime_variance = v.max(0.0);
        self
    }

    pub fn with_shape_radius(mut self, r: f32) -> Self {
        self.emission_shape_radius = r.max(0.0);
        self
    }

    pub fn with_gravity_scale(mut self, s: f32) -> Self {
        self.gravity_scale = s.max(0.0);
        self
    }

    pub fn default_fire() -> Self {
        Self::new(100.0, 5.0, 2.0).with_speed_variance(2.0).with_lifetime_variance(0.5).with_shape_radius(0.5)
    }

    pub fn default_smoke() -> Self {
        Self::new(50.0, 2.0, 5.0).with_speed_variance(1.0).with_lifetime_variance(2.0).with_shape_radius(0.3)
    }

    pub fn default_dust() -> Self {
        Self::new(30.0, 1.0, 3.0).with_speed_variance(0.5).with_lifetime_variance(1.0).with_shape_radius(1.0)
    }

    pub fn default_sparkles() -> Self {
        Self::new(200.0, 10.0, 1.5).with_speed_variance(5.0).with_lifetime_variance(0.3).with_shape_radius(0.2)
    }
}

pub struct ParticleEmitter {
    pub id: EmitterId,
    pub position: Vec3,
    pub rotation: f32,
    pub emission_direction: Vec3,
    pub particles: Vec<Particle>,
    pub settings: EmissionSettings,
    pub emission_accumulator: f32,
    pub enabled: bool,
    pub total_emitted: u64,
}

impl ParticleEmitter {
    pub fn new(id: EmitterId, position: Vec3, settings: EmissionSettings) -> Self {
        Self {
            id,
            position,
            rotation: 0.0,
            emission_direction: Vec3::Y,
            particles: Vec::new(),
            settings,
            emission_accumulator: 0.0,
            enabled: true,
            total_emitted: 0,
        }
    }

    pub fn set_position(&mut self, position: Vec3) {
        self.position = position;
    }

    pub fn set_emission_direction(&mut self, direction: Vec3) {
        self.emission_direction = direction.normalize();
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    pub fn emit_particles(&mut self, delta_time: f32) {
        if !self.enabled {
            return;
        }

        self.emission_accumulator += self.settings.emission_rate * delta_time;
        let particles_to_emit = self.emission_accumulator.floor() as u32;
        self.emission_accumulator -= particles_to_emit as f32;

        for _ in 0..particles_to_emit {
            let variation = (rand::random::<f32>() - 0.5) * 2.0;
            let speed = self.settings.initial_speed + variation * self.settings.speed_variance;
            let lifetime = self.settings.lifetime + (rand::random::<f32>() - 0.5) * 2.0 * self.settings.lifetime_variance;

            let velocity = self.emission_direction * speed;
            let color = Vec4::new(
                0.8 + rand::random::<f32>() * 0.2,
                0.5 + rand::random::<f32>() * 0.3,
                0.1 + rand::random::<f32>() * 0.2,
                1.0,
            );

            let particle = Particle::new(self.position, velocity, lifetime, color, 0.1);
            self.particles.push(particle);
            self.total_emitted += 1;
        }
    }

    pub fn update(&mut self, delta_time: f32, gravity: Vec3) {
        for particle in &mut self.particles {
            let gravity_scaled = gravity * self.settings.gravity_scale;
            particle.apply_force(gravity_scaled, 1.0);
            particle.update(delta_time);
        }

        self.particles.retain(|p| p.is_alive());
    }

    pub fn get_particle_count(&self) -> usize {
        self.particles.len()
    }

    pub fn clear_particles(&mut self) {
        self.particles.clear();
    }
}

pub struct ParticleSystem {
    emitters: HashMap<EmitterId, ParticleEmitter>,
    next_emitter_id: u32,
    gravity: Vec3,
    max_total_particles: usize,
}

impl ParticleSystem {
    pub fn new() -> Self {
        Self {
            emitters: HashMap::new(),
            next_emitter_id: 0,
            gravity: Vec3::new(0.0, -9.81, 0.0),
            max_total_particles: 50000,
        }
    }

    pub fn with_gravity(mut self, gravity: Vec3) -> Self {
        self.gravity = gravity;
        self
    }

    pub fn with_max_particles(mut self, max: usize) -> Self {
        self.max_total_particles = max.max(100);
        self
    }

    pub fn create_emitter(&mut self, position: Vec3, settings: EmissionSettings) -> EmitterId {
        let id = EmitterId::new(self.next_emitter_id);
        self.next_emitter_id += 1;
        let emitter = ParticleEmitter::new(id, position, settings);
        self.emitters.insert(id, emitter);
        id
    }

    pub fn get_emitter(&self, id: EmitterId) -> Option<&ParticleEmitter> {
        self.emitters.get(&id)
    }

    pub fn get_emitter_mut(&mut self, id: EmitterId) -> Option<&mut ParticleEmitter> {
        self.emitters.get_mut(&id)
    }

    pub fn remove_emitter(&mut self, id: EmitterId) -> Option<ParticleEmitter> {
        self.emitters.remove(&id)
    }

    pub fn create_fire_emitter(&mut self, position: Vec3) -> EmitterId {
        self.create_emitter(position, EmissionSettings::default_fire())
    }

    pub fn create_smoke_emitter(&mut self, position: Vec3) -> EmitterId {
        self.create_emitter(position, EmissionSettings::default_smoke())
    }

    pub fn create_dust_emitter(&mut self, position: Vec3) -> EmitterId {
        self.create_emitter(position, EmissionSettings::default_dust())
    }

    pub fn create_sparkle_emitter(&mut self, position: Vec3) -> EmitterId {
        self.create_emitter(position, EmissionSettings::default_sparkles())
    }

    pub fn update(&mut self, delta_time: f32) {
        for emitter in self.emitters.values_mut() {
            emitter.emit_particles(delta_time);
            emitter.update(delta_time, self.gravity);
        }

        let total_particles: usize = self.emitters.values().map(|e| e.get_particle_count()).sum();
        if total_particles > self.max_total_particles {
            for emitter in self.emitters.values_mut() {
                if emitter.particles.len() > 0 {
                    let remove_count = (emitter.particles.len() / 2).max(1);
                    emitter.particles.drain(0..remove_count.min(emitter.particles.len()));
                }
            }
        }
    }

    pub fn get_all_particles(&self) -> Vec<&Particle> {
        self.emitters.values().flat_map(|e| e.particles.iter()).collect()
    }

    pub fn get_total_particle_count(&self) -> usize {
        self.emitters.values().map(|e| e.get_particle_count()).sum()
    }

    pub fn get_emitter_count(&self) -> usize {
        self.emitters.len()
    }

    pub fn clear_all(&mut self) {
        self.emitters.clear();
        self.next_emitter_id = 0;
    }

    pub fn set_gravity(&mut self, gravity: Vec3) {
        self.gravity = gravity;
    }
}

impl Default for ParticleSystem {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test] fn test_emitter_id() { let i1 = EmitterId::new(0); let i2 = EmitterId::new(1); assert_ne!(i1, i2); }
    #[test] fn test_particle_new() { let p = Particle::new(Vec3::ZERO, Vec3::ONE, 2.0, Vec4::new(1.0, 1.0, 1.0, 1.0), 0.1); assert_eq!(p.position, Vec3::ZERO); assert!(p.is_alive()); }
    #[test] fn test_particle_age() { let mut p = Particle::new(Vec3::ZERO, Vec3::ZERO, 2.0, Vec4::ONE, 0.1); p.life = 1.0; let r = p.get_age_ratio(); assert!((r - 0.5).abs() < 0.001); }
    #[test] fn test_particle_upd() { let mut p = Particle::new(Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0), 2.0, Vec4::ONE, 0.1); let pb = p.position; p.update(0.1); assert!(p.position.x > pb.x); assert!(p.life < 2.0); }
    #[test] fn test_particle_force() { let mut p = Particle::new(Vec3::ZERO, Vec3::ZERO, 2.0, Vec4::ONE, 0.1); p.apply_force(Vec3::new(10.0, 0.0, 0.0), 1.0); assert!(p.acceleration.x > 0.0); }
    #[test] fn test_particle_fade() { let mut p = Particle::new(Vec3::ZERO, Vec3::ZERO, 2.0, Vec4::ONE, 0.1); p.life = 2.0; assert!((p.fade_out_alpha() - 1.0).abs() < 0.001); p.life = 1.0; assert!((p.fade_out_alpha() - 0.5).abs() < 0.001); }
    #[test] fn test_emission_new() { let s = EmissionSettings::new(100.0, 5.0, 2.0); assert_eq!(s.emission_rate, 100.0); assert_eq!(s.initial_speed, 5.0); }
    #[test] fn test_emission_build() { let s = EmissionSettings::new(100.0, 5.0, 2.0).with_speed_variance(2.0).with_lifetime_variance(0.5); assert_eq!(s.speed_variance, 2.0); assert_eq!(s.lifetime_variance, 0.5); }
    #[test] fn test_emission_fire() { let f = EmissionSettings::default_fire(); let d = EmissionSettings::default_dust(); assert!(f.emission_rate > d.emission_rate); }
    #[test] fn test_emitter_new() { let id = EmitterId::new(0); let s = EmissionSettings::new(100.0, 5.0, 2.0); let e = ParticleEmitter::new(id, Vec3::ZERO, s); assert_eq!(e.id, id); assert_eq!(e.get_particle_count(), 0); }
    #[test] fn test_emitter_emit() { let id = EmitterId::new(0); let s = EmissionSettings::new(100.0, 5.0, 2.0); let mut e = ParticleEmitter::new(id, Vec3::ZERO, s); e.emit_particles(0.1); assert!(e.get_particle_count() > 0); }
    #[test] fn test_emitter_disable() { let id = EmitterId::new(0); let s = EmissionSettings::new(100.0, 5.0, 2.0); let mut e = ParticleEmitter::new(id, Vec3::ZERO, s); e.set_enabled(false); e.emit_particles(0.1); assert_eq!(e.get_particle_count(), 0); }
    #[test] fn test_emitter_dir() { let id = EmitterId::new(0); let s = EmissionSettings::new(10.0, 5.0, 2.0); let mut e = ParticleEmitter::new(id, Vec3::ZERO, s); e.set_emission_direction(Vec3::new(1.0, 1.0, 0.0)); e.emit_particles(0.1); if let Some(p) = e.particles.first() { assert!(p.velocity.length() > 0.0); } }
    #[test] fn test_emitter_total() { let id = EmitterId::new(0); let s = EmissionSettings::new(100.0, 5.0, 2.0); let mut e = ParticleEmitter::new(id, Vec3::ZERO, s); e.emit_particles(0.1); let c1 = e.total_emitted; e.emit_particles(0.1); assert!(e.total_emitted > c1); }
    #[test] fn test_system_new() { let p = ParticleSystem::new(); assert_eq!(p.get_emitter_count(), 0); assert_eq!(p.get_total_particle_count(), 0); }
    #[test] fn test_system_create() { let mut p = ParticleSystem::new(); let s = EmissionSettings::new(100.0, 5.0, 2.0); let id = p.create_emitter(Vec3::ZERO, s); assert_eq!(p.get_emitter_count(), 1); assert!(p.get_emitter(id).is_some()); }
    #[test] fn test_system_presets() { let mut p = ParticleSystem::new(); let f = p.create_fire_emitter(Vec3::ZERO); let s = p.create_smoke_emitter(Vec3::ZERO); let d = p.create_dust_emitter(Vec3::ZERO); assert_eq!(p.get_emitter_count(), 3); assert!(p.get_emitter(f).is_some()); }
    #[test] fn test_system_upd() { let mut p = ParticleSystem::new(); p.create_emitter(Vec3::ZERO, EmissionSettings::new(100.0, 5.0, 2.0)); p.update(0.1); assert!(p.get_total_particle_count() > 0); }
    #[test] fn test_system_remove() { let mut p = ParticleSystem::new(); let id = p.create_emitter(Vec3::ZERO, EmissionSettings::new(100.0, 5.0, 2.0)); p.remove_emitter(id); assert_eq!(p.get_emitter_count(), 0); }
    #[test] fn test_system_gravity() { let p = ParticleSystem::new().with_gravity(Vec3::new(0.0, -20.0, 0.0)); assert_eq!(p.gravity.y, -20.0); }
    #[test] fn test_system_det() { let mut p1 = ParticleSystem::new(); let mut p2 = ParticleSystem::new(); let s = EmissionSettings::new(10.0, 5.0, 2.0).with_speed_variance(0.0).with_lifetime_variance(0.0); p1.create_emitter(Vec3::ZERO, s); p2.create_emitter(Vec3::ZERO, s); for _ in 0..10 { p1.update(0.016); p2.update(0.016); } assert_eq!(p1.get_total_particle_count(), p2.get_total_particle_count()); }
    #[test] fn test_system_clear() { let mut p = ParticleSystem::new(); p.create_fire_emitter(Vec3::ZERO); p.update(0.1); p.clear_all(); assert_eq!(p.get_emitter_count(), 0); }
    #[test] fn test_emitter_clear() { let id = EmitterId::new(0); let s = EmissionSettings::new(100.0, 5.0, 2.0); let mut e = ParticleEmitter::new(id, Vec3::ZERO, s); e.emit_particles(0.1); e.clear_particles(); assert_eq!(e.get_particle_count(), 0); }
}
