//! Volumetric particle rendering (god rays, volumetric fog, dust).

use glam::Vec3;

#[derive(Debug)]
pub struct VolumetricRenderer {
    particle_count: usize,
    scattering: f32,
    extinction: f32,
    ambient: f32,
}

impl VolumetricRenderer {
    pub fn new() -> Self {
        Self { particle_count: 0, scattering: 0.1, extinction: 0.05, ambient: 0.3 }
    }

    pub fn set_scattering(&mut self, s: f32) { self.scattering = s.clamp(0.0, 1.0); }
    pub fn set_extinction(&mut self, e: f32) { self.extinction = e.clamp(0.0, 1.0); }

    pub fn transmittance(&self, distance: f32) -> f32 {
        (-self.extinction * distance).exp()
    }

    pub fn inscatter(&self, distance: f32, light_dir: Vec3, view_dir: Vec3) -> f32 {
        let cos_angle = light_dir.dot(view_dir);
        let phase = 0.25 / std::f32::consts::PI * (1.0 + cos_angle * cos_angle);
        let transmittance = self.transmittance(distance);
        self.scattering * transmittance * phase + self.ambient * transmittance
    }

    pub fn create_god_rays(&mut self, ray_count: usize) -> Vec<Vec3> {
        self.particle_count = ray_count;
        (0..ray_count).map(|i| {
            let angle = i as f32 / ray_count as f32 * std::f32::consts::TAU;
            let distance = (i as f32 / ray_count as f32) * 10.0;
            Vec3::new(angle.cos() * distance, 5.0 + (i as f32 / ray_count as f32) * 5.0, angle.sin() * distance)
        }).collect()
    }

    pub fn create_dust(&mut self, density: f32) -> Vec<Vec3> {
        let count = (density * 10000.0) as usize;
        self.particle_count = count;
        (0..count).map(|i| {
            let s = i as f32;
            Vec3::new((s * 12.9898).sin() * 10.0, (s * 78.233).sin() * 5.0 + 2.5, (s * 45.164).sin() * 10.0)
        }).collect()
    }

    pub fn particle_count(&self) -> usize { self.particle_count }
}

impl Default for VolumetricRenderer {
    fn default() -> Self { Self::new() }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn volumetric_transmittance() {
        let r = VolumetricRenderer::new();
        let (t0, t1) = (r.transmittance(0.0), r.transmittance(1.0));
        assert!(t0 > t1 && t0.abs_diff_from(1.0) < 1e-5);
    }
    #[test]
    fn god_rays_generation() {
        let mut r = VolumetricRenderer::new();
        let rays = r.create_god_rays(100);
        assert_eq!(rays.len(), 100);
    }
}
