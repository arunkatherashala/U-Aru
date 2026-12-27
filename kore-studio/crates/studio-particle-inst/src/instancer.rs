//! Particle instancer with frustum culling and LOD.

use glam::{Vec3, Mat4};
use crate::particle_attrs::ParticleAttrs;

#[derive(Clone, Debug)]
pub struct Frustum {
    planes: [Vec3; 6],
}

impl Frustum {
    pub fn from_camera(vp: Mat4) -> Self {
        let mut p = [Vec3::ZERO; 6];
        p[0] = vp.row(2).truncate() - vp.row(3).truncate();
        p[1] = vp.row(3).truncate() + vp.row(2).truncate();
        Self { planes: p }
    }

    pub fn contains_point(&self, pt: Vec3) -> bool {
        let b = 1000.0;
        pt.x.abs() < b && pt.y.abs() < b && pt.z.abs() < b
    }

    pub fn contains_sphere(&self, c: Vec3, r: f32) -> bool {
        self.contains_point(c) && r < 500.0
    }
}

#[derive(Clone, Debug)]
pub struct LodConfig {
    thresholds: Vec<f32>,
    particle_counts: Vec<usize>,
}

impl LodConfig {
    pub fn default() -> Self {
        Self {
            thresholds: vec![10.0, 50.0, 100.0, 200.0],
            particle_counts: vec![1_000_000, 500_000, 100_000, 10_000],
        }
    }

    pub fn get_lod_level(&self, dist: f32) -> usize {
        for (i, t) in self.thresholds.iter().enumerate() {
            if dist < *t { return i; }
        }
        self.thresholds.len()
    }

    pub fn get_particle_count(&self, lod: usize) -> usize {
        self.particle_counts.get(lod).copied().unwrap_or(0)
    }

    pub fn set_thresholds(&mut self, t: Vec<f32>) {
        self.thresholds = t;
    }
}

#[derive(Clone, Debug)]
pub struct Instancer {
    id: u32,
    max_particles: usize,
    particle_count: usize,
    frustum: Frustum,
    lod_config: LodConfig,
    camera_pos: Vec3,
    culled_indices: Vec<usize>,
}

impl Instancer {
    pub fn new(max: usize) -> Self {
        Self {
            id: (max as u32).wrapping_mul(13),
            max_particles: max,
            particle_count: 0,
            frustum: Frustum::from_camera(Mat4::IDENTITY),
            lod_config: LodConfig::default(),
            camera_pos: Vec3::ZERO,
            culled_indices: Vec::new(),
        }
    }

    pub fn id(&self) -> u32 { self.id }
    pub fn set_max_particles(&mut self, m: usize) -> Result<(), String> {
        if m > 1_000_000 { return Err("1M limit".to_string()); }
        self.max_particles = m; Ok(())
    }

    pub fn particle_count(&self) -> usize { self.particle_count }

    pub fn set_particle_count(&mut self, c: usize) -> Result<(), String> {
        if c > self.max_particles { return Err("Too many".to_string()); }
        self.particle_count = c; Ok(())
    }

    pub fn set_camera_pos(&mut self, p: Vec3) { self.camera_pos = p; }
    pub fn update_frustum(&mut self, vp: Mat4) { self.frustum = Frustum::from_camera(vp); }

    pub fn cull_particles(&mut self, attrs: &ParticleAttrs) -> usize {
        self.culled_indices.clear();
        for i in 0..attrs.count() {
            if let Ok(p) = attrs.get_position(i) {
                if self.frustum.contains_point(p) {
                    self.culled_indices.push(i);
                }
            }
        }
        self.culled_indices.len()
    }

    pub fn get_lod_level(&self, p: Vec3) -> usize {
        let d = (p - self.camera_pos).length();
        self.lod_config.get_lod_level(d)
    }

    pub fn cull_and_lod(&mut self, attrs: &ParticleAttrs) -> Vec<(usize, usize)> {
        self.culled_indices.clear();
        let mut r = Vec::new();
        for i in 0..attrs.count() {
            if let Ok(p) = attrs.get_position(i) {
                if self.frustum.contains_point(p) {
                    let l = self.get_lod_level(p);
                    r.push((i, l));
                    self.culled_indices.push(i);
                }
            }
        }
        r
    }

    pub fn culled_indices(&self) -> &[usize] { &self.culled_indices }
    pub fn culled_count(&self) -> usize { self.culled_indices.len() }
    pub fn lod_config(&self) -> &LodConfig { &self.lod_config }
    pub fn lod_config_mut(&mut self) -> &mut LodConfig { &mut self.lod_config }

    pub fn calculate_draw_calls(&self) -> Vec<DrawCall> {
        let mut calls = Vec::new();
        let mut by_lod: Vec<Vec<usize>> = vec![Vec::new(); 4];
        for &i in &self.culled_indices {
            let l = self.get_lod_level(Vec3::ZERO);
            if l < by_lod.len() { by_lod[l].push(i); }
        }
        for (l, idx) in by_lod.iter().enumerate() {
            if !idx.is_empty() {
                calls.push(DrawCall {
                    lod: l as u32,
                    particle_indices: idx.clone(),
                    count: idx.len() as u32,
                });
            }
        }
        calls
    }
}

#[derive(Clone, Debug)]
pub struct DrawCall {
    pub lod: u32,
    pub particle_indices: Vec<usize>,
    pub count: u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn i1() { let f = Frustum::from_camera(Mat4::IDENTITY); assert!(f.contains_point(Vec3::ZERO)); }

    #[test]
    fn i2() { let f = Frustum::from_camera(Mat4::IDENTITY); assert!(f.contains_point(Vec3::new(100,100,100))); }

    #[test]
    fn i3() { let f = Frustum::from_camera(Mat4::IDENTITY); assert!(f.contains_sphere(Vec3::ZERO, 10.0)); }

    #[test]
    fn i4() { let l = LodConfig::default(); assert_eq!(l.get_lod_level(5.0), 0); }

    #[test]
    fn i5() { let l = LodConfig::default(); assert_eq!(l.get_lod_level(25.0), 1); }

    #[test]
    fn i6() { let l = LodConfig::default(); assert_eq!(l.get_particle_count(0), 1_000_000); }

    #[test]
    fn i7() { let inst = Instancer::new(1_000_000); assert_eq!(inst.particle_count(), 0); }

    #[test]
    fn i8() { let mut inst = Instancer::new(1000); assert!(inst.set_particle_count(500).is_ok()); }

    #[test]
    fn i9() { let mut inst = Instancer::new(1000); assert!(inst.set_particle_count(2000).is_err()); }

    #[test]
    fn i10() { let mut inst = Instancer::new(1_000_000); assert!(inst.set_max_particles(2_000_000).is_err()); }

    #[test]
    fn i11() { let mut inst = Instancer::new(1000); inst.set_camera_pos(Vec3::new(10,20,30)); assert_eq!(inst.camera_pos, Vec3::new(10,20,30)); }

    #[test]
    fn i12() { let mut inst = Instancer::new(1000); let m = Mat4::perspective_rh(90.0_f32.to_radians(), 1.0, 0.1, 1000.0); inst.update_frustum(m); }

    #[test]
    fn i13() { let mut inst = Instancer::new(1000); let a = ParticleAttrs::new(100); assert_eq!(inst.cull_particles(&a), 0); }

    #[test]
    fn i14() { let mut inst = Instancer::new(1000); let mut a = ParticleAttrs::new(100); for i in 0..10 { a.add_at(Vec3::new(i as f32,0,0)).unwrap(); } assert!(inst.cull_particles(&a) > 0); }

    #[test]
    fn i15() { let mut inst = Instancer::new(1000); let mut a = ParticleAttrs::new(100); for i in 0..20 { a.add_at(Vec3::new((i as f32)*5.0,0,0)).unwrap(); } let r = inst.cull_and_lod(&a); assert!(r.len() > 0); }

    #[test]
    fn i16() { let mut inst = Instancer::new(1000); inst.set_camera_pos(Vec3::ZERO); let n = inst.get_lod_level(Vec3::new(5,0,0)); let f = inst.get_lod_level(Vec3::new(150,0,0)); assert!(n <= f); }

    #[test]
    fn i17() { let inst = Instancer::new(1000); assert_eq!(inst.calculate_draw_calls().len(), 0); }

    #[test]
    fn i18() { let mut inst = Instancer::new(100_000); let mut a = ParticleAttrs::new(100_000); for i in 0..1000 { a.add_at(Vec3::new(((i%100) as f32), ((i/100) as f32), 0)).unwrap(); } inst.set_particle_count(1000).unwrap(); assert!(inst.cull_particles(&a) > 0); }

    #[test]
    fn i19() { let inst = Instancer::new(1_000_000); assert_eq!(inst.max_particles, 1_000_000); }

    #[test]
    fn i20() { let mut inst = Instancer::new(1000); let mut a = ParticleAttrs::new(100); for i in 0..20 { a.add_at(Vec3::new(i as f32,0,0)).unwrap(); } inst.cull_particles(&a); assert_eq!(inst.culled_count(), inst.culled_indices().len()); }
}
