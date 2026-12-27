use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, Copy)]
pub struct Wave {
    pub direction: Vec2,
    pub amplitude: f32,
    pub wavelength: f32,
    pub speed: f32,
    pub steepness: f32,
}

impl Wave {
    pub fn new(dir: Vec2, amp: f32, wave_len: f32, spd: f32, steep: f32) -> Self {
        Self {
            direction: dir.normalize(),
            amplitude: amp.max(0.0),
            wavelength: wave_len.max(0.1),
            speed: spd.max(0.0),
            steepness: steep.clamp(0.0, 1.0),
        }
    }

    pub fn get_phase(&self, position: Vec2, time: f32) -> f32 {
        let k = 2.0 * std::f32::consts::PI / self.wavelength;
        let omega = k * self.speed;
        k * self.direction.dot(position) - omega * time
    }

    pub fn sample_height(&self, position: Vec2, time: f32) -> f32 {
        let phase = self.get_phase(position, time);
        self.amplitude * phase.cos()
    }

    pub fn sample_height_and_normal(&self, position: Vec2, time: f32) -> (f32, Vec3) {
        let phase = self.get_phase(position, time);
        let height = self.amplitude * phase.cos();
        let k = 2.0 * std::f32::consts::PI / self.wavelength;
        let cos_p = phase.cos();
        let sin_p = phase.sin();
        let normal = Vec3::new(
            -self.direction.x * k * self.amplitude * cos_p,
            1.0 - k * k * self.amplitude * self.amplitude * sin_p * sin_p,
            -self.direction.y * k * self.amplitude * cos_p,
        ).normalize();
        (height, normal)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OceanSurface {
    pub waves: Vec<Wave>,
    pub time: f32,
    pub grid_resolution: u32,
    pub foam_threshold: f32,
    pub transparency: f32,
}

impl OceanSurface {
    pub fn new(grid_resolution: u32) -> Self {
        Self {
            waves: Vec::new(),
            time: 0.0,
            grid_resolution: grid_resolution.max(2),
            foam_threshold: 0.5,
            transparency: 0.7,
        }
    }

    pub fn add_wave(&mut self, wave: Wave) {
        self.waves.push(wave);
    }

    pub fn add_swell_wave(&mut self) {
        self.add_wave(Wave::new(Vec2::new(1.0, 0.0), 2.0, 100.0, 12.5, 0.25));
    }

    pub fn add_wind_wave(&mut self) {
        self.add_wave(Wave::new(Vec2::new(0.8, 0.6).normalize(), 0.5, 25.0, 7.5, 0.5));
    }

    pub fn get_height(&self, position: Vec2) -> f32 {
        self.waves.iter().map(|w| w.sample_height(position, self.time)).sum()
    }

    pub fn get_height_and_normal(&self, position: Vec2) -> (f32, Vec3) {
        let mut height = 0.0;
        let mut normal = Vec3::Y;
        for wave in &self.waves {
            let (h, n) = wave.sample_height_and_normal(position, self.time);
            height += h;
            normal += n;
        }
        (height, normal.normalize())
    }

    pub fn get_foam_amount(&self, position: Vec2) -> f32 {
        let (_, normal) = self.get_height_and_normal(position);
        let steepness = 1.0 - normal.y;
        if steepness > self.foam_threshold {
            ((steepness - self.foam_threshold) / (1.0 - self.foam_threshold)).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    pub fn update(&mut self, delta_time: f32) {
        self.time = (self.time + delta_time) % 1000.0;
    }

    pub fn get_wave_count(&self) -> usize {
        self.waves.len()
    }

    pub fn get_time(&self) -> f32 {
        self.time
    }

    pub fn clear_waves(&mut self) {
        self.waves.clear();
    }
}

impl Default for OceanSurface {
    fn default() -> Self {
        Self::new(64)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Copy)]
pub struct Buoyancy {
    pub density: f32,
    pub volume: f32,
    pub depth_submerged: f32,
}

impl Buoyancy {
    pub fn new(density: f32, volume: f32) -> Self {
        Self {
            density: density.max(0.1),
            volume: volume.max(0.0),
            depth_submerged: 0.0,
        }
    }

    pub fn calculate_force(&self) -> f32 {
        self.density * 9.81 * self.volume * (self.depth_submerged.max(0.0).min(1.0))
    }

    pub fn get_mass_equivalent(&self) -> f32 {
        self.density * self.volume
    }

    pub fn default_seawater() -> Self {
        Self::new(1025.0, 1.0)
    }

    pub fn default_freshwater() -> Self {
        Self::new(1000.0, 1.0)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Copy)]
pub struct WaveParticle {
    pub position: Vec3,
    pub velocity: Vec3,
    pub acceleration: Vec3,
    pub mass: f32,
    pub life: f32,
}

impl WaveParticle {
    pub fn new(position: Vec3, velocity: Vec3, life: f32) -> Self {
        Self {
            position,
            velocity,
            acceleration: Vec3::ZERO,
            mass: 1.0,
            life,
        }
    }

    pub fn update(&mut self, delta_time: f32) {
        self.velocity += self.acceleration * delta_time;
        self.position += self.velocity * delta_time;
        self.acceleration = Vec3::ZERO;
        self.life -= delta_time;
    }

    pub fn apply_force(&mut self, force: Vec3) {
        self.acceleration += force / self.mass;
    }

    pub fn is_alive(&self) -> bool {
        self.life > 0.0
    }
}

pub struct WaterSystem {
    ocean: OceanSurface,
    particles: Vec<WaveParticle>,
    foam_particles: Vec<WaveParticle>,
    spray_particles: Vec<WaveParticle>,
    max_particles: usize,
}

impl WaterSystem {
    pub fn new() -> Self {
        Self {
            ocean: OceanSurface::new(128),
            particles: Vec::new(),
            foam_particles: Vec::new(),
            spray_particles: Vec::new(),
            max_particles: 10000,
        }
    }

    pub fn get_ocean(&self) -> &OceanSurface {
        &self.ocean
    }

    pub fn get_ocean_mut(&mut self) -> &mut OceanSurface {
        &mut self.ocean
    }

    pub fn add_wave(&mut self, wave: Wave) {
        self.ocean.add_wave(wave);
    }

    pub fn emit_splash(&mut self, position: Vec3, velocity: Vec3, strength: f32) {
        let particle_count = (strength * 20.0) as usize;
        for _ in 0..particle_count {
            if self.foam_particles.len() < self.max_particles {
                let angle = (std::f32::consts::PI * 2.0 * rand::random::<f32>());
                let dir = Vec3::new(angle.cos(), 0.5, angle.sin()) * strength;
                let particle = WaveParticle::new(position, velocity + dir, 2.0);
                self.foam_particles.push(particle);
            }
        }
    }

    pub fn emit_spray(&mut self, position: Vec3, direction: Vec3, count: usize) {
        for _ in 0..count {
            if self.spray_particles.len() < self.max_particles {
                let particle = WaveParticle::new(position, direction + Vec3::Y * 5.0, 3.0);
                self.spray_particles.push(particle);
            }
        }
    }

    pub fn update(&mut self, delta_time: f32) {
        self.ocean.update(delta_time);

        for particle in &mut self.foam_particles {
            particle.apply_force(Vec3::new(0.0, -9.81, 0.0));
            particle.update(delta_time);
        }
        self.foam_particles.retain(|p| p.is_alive());

        for particle in &mut self.spray_particles {
            particle.apply_force(Vec3::new(0.0, -9.81 * 0.5, 0.0));
            particle.update(delta_time);
        }
        self.spray_particles.retain(|p| p.is_alive());
    }

    pub fn get_foam_particle_count(&self) -> usize {
        self.foam_particles.len()
    }

    pub fn get_spray_particle_count(&self) -> usize {
        self.spray_particles.len()
    }

    pub fn clear_particles(&mut self) {
        self.particles.clear();
        self.foam_particles.clear();
        self.spray_particles.clear();
    }
}

impl Default for WaterSystem {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test] fn test_wave_new() { let w = Wave::new(Vec2::new(1.0, 0.0), 1.0, 50.0, 10.0, 0.5); assert_eq!(w.amplitude, 1.0); }
    #[test] fn test_wave_norm() { let w = Wave::new(Vec2::new(3.0, 4.0), 1.0, 50.0, 10.0, 0.5); assert!((w.direction.length() - 1.0).abs() < 0.001); }
    #[test] fn test_wave_steep() { let w = Wave::new(Vec2::new(1.0, 0.0), 1.0, 50.0, 10.0, 2.0); assert!(w.steepness <= 1.0); }
    #[test] fn test_wave_phase() { let w = Wave::new(Vec2::new(1.0, 0.0), 1.0, 50.0, 10.0, 0.5); let p1 = w.get_phase(Vec2::ZERO, 0.0); let p2 = w.get_phase(Vec2::ZERO, 1.0); assert_ne!(p1, p2); }
    #[test] fn test_wave_height() { let w = Wave::new(Vec2::new(1.0, 0.0), 2.0, 50.0, 10.0, 0.5); let h = w.sample_height(Vec2::ZERO, 0.0); assert!(h.abs() <= 2.0); }
    #[test] fn test_wave_normal() { let w = Wave::new(Vec2::new(1.0, 0.0), 1.0, 50.0, 10.0, 0.5); let (_, n) = w.sample_height_and_normal(Vec2::ZERO, 0.0); assert!((n.length() - 1.0).abs() < 0.01); }
    #[test] fn test_ocean_new() { let o = OceanSurface::new(64); assert_eq!(o.grid_resolution, 64); }
    #[test] fn test_ocean_add() { let mut o = OceanSurface::new(64); o.add_wave(Wave::new(Vec2::new(1.0, 0.0), 1.0, 50.0, 10.0, 0.5)); assert_eq!(o.get_wave_count(), 1); }
    #[test] fn test_ocean_swell() { let mut o = OceanSurface::new(64); o.add_swell_wave(); o.add_wind_wave(); assert_eq!(o.get_wave_count(), 2); }
    #[test] fn test_ocean_height() { let mut o = OceanSurface::new(64); o.add_wave(Wave::new(Vec2::new(1.0, 0.0), 2.0, 50.0, 10.0, 0.5)); let h = o.get_height(Vec2::ZERO); assert!(h.abs() <= 2.0); }
    #[test] fn test_ocean_foam() { let mut o = OceanSurface::new(64); o.add_wave(Wave::new(Vec2::new(1.0, 0.0), 1.0, 50.0, 10.0, 0.9)); let f = o.get_foam_amount(Vec2::ZERO); assert!(f >= 0.0 && f <= 1.0); }
    #[test] fn test_ocean_upd() { let mut o = OceanSurface::new(64); let t1 = o.time; o.update(0.016); assert!(o.time > t1); }
    #[test] fn test_ocean_det() { let mut o1 = OceanSurface::new(64); let mut o2 = OceanSurface::new(64); let w = Wave::new(Vec2::new(1.0, 0.0), 1.0, 50.0, 10.0, 0.5); o1.add_wave(w); o2.add_wave(w); for _ in 0..10 { o1.update(0.016); o2.update(0.016); } let h1 = o1.get_height(Vec2::new(10.0, 10.0)); let h2 = o2.get_height(Vec2::new(10.0, 10.0)); assert!((h1 - h2).abs() < 0.001); }
    #[test] fn test_buoy_new() { let b = Buoyancy::new(1025.0, 2.0); assert_eq!(b.density, 1025.0); }
    #[test] fn test_buoy_force() { let mut b = Buoyancy::new(1000.0, 1.0); b.depth_submerged = 1.0; let f = b.calculate_force(); assert!(f > 0.0); }
    #[test] fn test_buoy_sea() { let s = Buoyancy::default_seawater(); let f = Buoyancy::default_freshwater(); assert!(s.density > f.density); }
    #[test] fn test_wave_p_new() { let p = WaveParticle::new(Vec3::ZERO, Vec3::ONE, 2.0); assert_eq!(p.position, Vec3::ZERO); assert!(p.is_alive()); }
    #[test] fn test_wave_p_upd() { let mut p = WaveParticle::new(Vec3::ZERO, Vec3::ONE, 2.0); let pb = p.position; p.update(0.1); assert!(p.position.length() > pb.length()); }
    #[test] fn test_water_new() { let w = WaterSystem::new(); assert_eq!(w.get_foam_particle_count(), 0); }
    #[test] fn test_water_splash() { let mut w = WaterSystem::new(); w.emit_splash(Vec3::ZERO, Vec3::ONE, 1.0); assert!(w.get_foam_particle_count() > 0); }
    #[test] fn test_water_spray() { let mut w = WaterSystem::new(); w.emit_spray(Vec3::ZERO, Vec3::ONE, 10); assert_eq!(w.get_spray_particle_count(), 10); }
    #[test] fn test_water_upd() { let mut w = WaterSystem::new(); w.emit_splash(Vec3::ZERO, Vec3::ONE, 1.0); for _ in 0..200 { w.update(0.016); } assert!(w.get_foam_particle_count() == 0); }
    #[test] fn test_water_clear() { let mut w = WaterSystem::new(); w.emit_splash(Vec3::ZERO, Vec3::ONE, 2.0); w.clear_particles(); assert_eq!(w.get_foam_particle_count(), 0); }
}
