//! Lens effects and displacement distortion.

use glam::{Vec2, Vec3};

/// Lens distortion parameters
#[derive(Debug, Clone, Copy)]
pub struct LensDistortion {
    pub barrel: f32,       // [-1.0, 1.0] negative = barrel, positive = pincushion
    pub vignette: f32,     // [0.0, 1.0]
    pub chromatic_aberration: f32, // [0.0, 1.0]
    pub focal_length: f32, // [1.0, 100.0]
}

impl LensDistortion {
    pub fn new() -> Self {
        LensDistortion {
            barrel: 0.0,
            vignette: 0.0,
            chromatic_aberration: 0.0,
            focal_length: 50.0,
        }
    }

    /// Apply barrel/pincushion distortion to UV coordinates
    pub fn distort_uv(&self, uv: Vec2) -> Vec2 {
        if self.barrel.abs() < 0.001 {
            return uv;
        }

        // Normalize coordinates to [-1, 1] centered
        let centered = (uv - Vec2::splat(0.5)) * 2.0;
        let r2 = centered.dot(centered);

        let distortion = 1.0 + self.barrel * r2;
        (centered * distortion) * 0.5 + Vec2::splat(0.5)
    }

    /// Calculate vignette factor (1.0 at center, 0.0 at edges)
    pub fn vignette_factor(&self, uv: Vec2) -> f32 {
        let centered = (uv - Vec2::splat(0.5)) * 2.0;
        let distance = centered.length();
        let vignette_radius = 1.0 - self.vignette * 0.3;

        if distance > vignette_radius {
            let falloff = (distance - vignette_radius) / (self.vignette + 0.1);
            (1.0 - falloff).max(0.0)
        } else {
            1.0
        }
    }

    /// Apply chromatic aberration
    pub fn apply_chromatic_aberration(&self, color: Vec3, uv: Vec2) -> Vec3 {
        if self.chromatic_aberration < 0.001 {
            return color;
        }

        let offset = self.chromatic_aberration * 0.02;
        let centered = (uv - Vec2::splat(0.5)) * 2.0;
        let distance = centered.length();

        // Red channel slightly shifted outward
        // Green unchanged
        // Blue channel slightly shifted inward
        let scale_r = 1.0 + offset * distance;
        let scale_b = 1.0 - offset * distance;

        Vec3::new(color.x * scale_r, color.y, color.z * scale_b).clamp(Vec3::ZERO, Vec3::ONE)
    }
}

impl Default for LensDistortion {
    fn default() -> Self {
        Self::new()
    }
}

/// Displacement map for warping
#[derive(Debug, Clone)]
pub struct Displacement {
    pub map: Vec<Vec2>,        // Displacement vectors
    pub width: usize,
    pub height: usize,
    pub strength: f32,         // [0.0, 1.0]
    pub repeat_mode: RepeatMode,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RepeatMode {
    Clamp,
    Wrap,
    Mirror,
}

impl Displacement {
    /// Create a new displacement map
    pub fn new(width: usize, height: usize) -> Self {
        Displacement {
            map: vec![Vec2::ZERO; width * height],
            width,
            height,
            strength: 1.0,
            repeat_mode: RepeatMode::Clamp,
        }
    }

    /// Set displacement at a pixel
    pub fn set(&mut self, x: usize, y: usize, displacement: Vec2) {
        if x < self.width && y < self.height {
            self.map[y * self.width + x] = displacement * self.strength;
        }
    }

    /// Get displacement at a pixel
    pub fn get(&self, x: usize, y: usize) -> Vec2 {
        if x < self.width && y < self.height {
            self.map[y * self.width + x]
        } else {
            Vec2::ZERO
        }
    }

    /// Sample displacement with filtering
    pub fn sample(&self, uv: Vec2) -> Vec2 {
        let pixel_x = (uv.x * self.width as f32).fract();
        let pixel_y = (uv.y * self.height as f32).fract();

        let x0 = pixel_x as usize;
        let y0 = pixel_y as usize;
        let x1 = (x0 + 1).min(self.width - 1);
        let y1 = (y0 + 1).min(self.height - 1);

        let fx = pixel_x.fract();
        let fy = pixel_y.fract();

        // Bilinear filtering
        let d00 = self.get(x0, y0);
        let d10 = self.get(x1, y0);
        let d01 = self.get(x0, y1);
        let d11 = self.get(x1, y1);

        let d0 = d00.lerp(d10, fx);
        let d1 = d01.lerp(d11, fx);
        d0.lerp(d1, fy)
    }

    /// Apply displacement to UV coordinates
    pub fn apply_displacement(&self, uv: Vec2) -> Vec2 {
        let displacement = self.sample(uv);
        let displaced = uv + displacement;

        // Apply repeat mode
        match self.repeat_mode {
            RepeatMode::Clamp => displaced.clamp(Vec2::ZERO, Vec2::ONE),
            RepeatMode::Wrap => Vec2::new(displaced.x.fract(), displaced.y.fract()),
            RepeatMode::Mirror => {
                let mx = if (displaced.x.floor() as i32) % 2 == 0 {
                    displaced.x.fract()
                } else {
                    1.0 - displaced.x.fract()
                };
                let my = if (displaced.y.floor() as i32) % 2 == 0 {
                    displaced.y.fract()
                } else {
                    1.0 - displaced.y.fract()
                };
                Vec2::new(mx, my)
            }
        }
    }

    /// Create a radial wave displacement
    pub fn create_wave(&mut self, center: Vec2, radius: f32, amplitude: f32, frequency: f32) {
        for y in 0..self.height {
            for x in 0..self.width {
                let uv = Vec2::new(x as f32 / self.width as f32, y as f32 / self.height as f32);
                let distance = (uv - center).length();

                if distance < radius {
                    let angle = std::f32::consts::PI * 2.0 * frequency * distance;
                    let wave = angle.sin() * amplitude * (1.0 - distance / radius);

                    let direction = (uv - center).normalize_or_zero();
                    let displacement = direction * wave;

                    self.set(x, y, displacement);
                }
            }
        }
    }
}

impl Default for Displacement {
    fn default() -> Self {
        Self::new(256, 256)
    }
}

/// Distortion node wrapper
#[derive(Debug, Clone)]
pub struct DistortionNode {
    pub lens: LensDistortion,
    pub displacement: Option<Displacement>,
}

impl DistortionNode {
    pub fn new() -> Self {
        DistortionNode {
            lens: LensDistortion::new(),
            displacement: None,
        }
    }

    /// Apply all distortions to a UV coordinate
    pub fn apply(&self, uv: Vec2) -> Vec2 {
        let mut result = uv;

        // Apply lens distortion
        result = self.lens.distort_uv(result);

        // Apply displacement
        if let Some(ref disp) = self.displacement {
            result = disp.apply_displacement(result);
        }

        // Clamp to valid range
        result.clamp(Vec2::ZERO, Vec2::ONE)
    }

    /// Get vignette factor for UV
    pub fn vignette(&self, uv: Vec2) -> f32 {
        self.lens.vignette_factor(uv)
    }
}

impl Default for DistortionNode {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lens_distortion_creation() {
        let lens = LensDistortion::new();
        assert_eq!(lens.barrel, 0.0);
        assert_eq!(lens.focal_length, 50.0);
    }

    #[test]
    fn test_lens_identity() {
        let lens = LensDistortion::new();
        let uv = Vec2::new(0.5, 0.5);
        let result = lens.distort_uv(uv);
        assert!((result - uv).length() < 0.001);
    }

    #[test]
    fn test_barrel_distortion() {
        let mut lens = LensDistortion::new();
        lens.barrel = -0.5; // Barrel
        let corner = Vec2::new(0.9, 0.9);
        let result = lens.distort_uv(corner);
        // Corner should move toward center
        assert!(result.length() < corner.length());
    }

    #[test]
    fn test_pincushion_distortion() {
        let mut lens = LensDistortion::new();
        lens.barrel = 0.5; // Pincushion
        let corner = Vec2::new(0.9, 0.9);
        let result = lens.distort_uv(corner);
        // Corner should move away from center
        assert!(result.length() > corner.length());
    }

    #[test]
    fn test_vignette_center() {
        let lens = LensDistortion::new();
        let center = Vec2::new(0.5, 0.5);
        let vignette = lens.vignette_factor(center);
        assert!(vignette > 0.95);
    }

    #[test]
    fn test_vignette_edge() {
        let mut lens = LensDistortion::new();
        lens.vignette = 0.5;
        let edge = Vec2::new(0.95, 0.95);
        let vignette = lens.vignette_factor(edge);
        assert!(vignette < 0.95);
    }

    #[test]
    fn test_vignette_corner() {
        let mut lens = LensDistortion::new();
        lens.vignette = 1.0;
        let corner = Vec2::new(1.0, 1.0);
        let vignette = lens.vignette_factor(corner);
        assert!(vignette < 0.5);
    }

    #[test]
    fn test_chromatic_aberration() {
        let mut lens = LensDistortion::new();
        lens.chromatic_aberration = 0.5;
        let color = Vec3::new(1.0, 0.5, 0.0);
        let result = lens.apply_chromatic_aberration(color, Vec2::new(0.5, 0.5));
        // Should be modified
        assert!(result != color);
    }

    #[test]
    fn test_chromatic_aberration_zero() {
        let lens = LensDistortion::new();
        let color = Vec3::new(1.0, 0.5, 0.0);
        let result = lens.apply_chromatic_aberration(color, Vec2::new(0.5, 0.5));
        assert_eq!(result, color);
    }

    #[test]
    fn test_displacement_creation() {
        let disp = Displacement::new(256, 256);
        assert_eq!(disp.width, 256);
        assert_eq!(disp.height, 256);
        assert_eq!(disp.map.len(), 256 * 256);
    }

    #[test]
    fn test_displacement_set_get() {
        let mut disp = Displacement::new(100, 100);
        let test_val = Vec2::new(0.1, 0.2);
        disp.set(50, 50, test_val);
        assert_eq!(disp.get(50, 50), test_val);
    }

    #[test]
    fn test_displacement_clamp_repeat() {
        let mut disp = Displacement::new(100, 100);
        disp.repeat_mode = RepeatMode::Clamp;
        let displaced = disp.apply_displacement(Vec2::new(1.5, 0.5));
        assert!(displaced.x >= 0.0 && displaced.x <= 1.0);
        assert!(displaced.y >= 0.0 && displaced.y <= 1.0);
    }

    #[test]
    fn test_displacement_wrap_repeat() {
        let disp = Displacement::new(100, 100);
        let wrapped = Displacement {
            repeat_mode: RepeatMode::Wrap,
            ..disp
        };
        let displaced = wrapped.apply_displacement(Vec2::new(1.5, 0.5));
        assert!(displaced.x >= 0.0 && displaced.x <= 1.0);
        assert!(displaced.y >= 0.0 && displaced.y <= 1.0);
    }

    #[test]
    fn test_displacement_mirror_repeat() {
        let disp = Displacement::new(100, 100);
        let mirrored = Displacement {
            repeat_mode: RepeatMode::Mirror,
            ..disp
        };
        let displaced = mirrored.apply_displacement(Vec2::new(1.5, 0.5));
        assert!(displaced.x >= 0.0 && displaced.x <= 1.0);
        assert!(displaced.y >= 0.0 && displaced.y <= 1.0);
    }

    #[test]
    fn test_displacement_wave() {
        let mut disp = Displacement::new(256, 256);
        disp.create_wave(Vec2::new(0.5, 0.5), 0.3, 0.05, 2.0);
        // Check that some displacement was created
        let center_disp = disp.get(128, 128);
        assert!(center_disp.length() > 0.0);
    }

    #[test]
    fn test_distortion_node_creation() {
        let node = DistortionNode::new();
        assert_eq!(node.lens.barrel, 0.0);
    }

    #[test]
    fn test_distortion_node_apply() {
        let node = DistortionNode::new();
        let uv = Vec2::new(0.5, 0.5);
        let result = node.apply(uv);
        assert!(result.x >= 0.0 && result.x <= 1.0);
        assert!(result.y >= 0.0 && result.y <= 1.0);
    }

    #[test]
    fn test_distortion_node_with_displacement() {
        let mut node = DistortionNode::new();
        let mut disp = Displacement::new(100, 100);
        disp.set(50, 50, Vec2::new(0.1, 0.0));
        node.displacement = Some(disp);

        let result = node.apply(Vec2::new(0.5, 0.5));
        assert!(result.x >= 0.0 && result.x <= 1.0);
    }

    #[test]
    fn test_lens_focal_length_parameter() {
        let mut lens1 = LensDistortion::new();
        let mut lens2 = LensDistortion::new();
        lens1.focal_length = 24.0;
        lens2.focal_length = 85.0;

        // Both should work without error
        let _ = lens1.distort_uv(Vec2::new(0.5, 0.5));
        let _ = lens2.distort_uv(Vec2::new(0.5, 0.5));
    }

    #[test]
    fn test_displacement_sample_interpolation() {
        let mut disp = Displacement::new(10, 10);
        disp.set(0, 0, Vec2::new(0.0, 0.0));
        disp.set(1, 0, Vec2::new(1.0, 0.0));
        disp.set(0, 1, Vec2::new(0.0, 1.0));
        disp.set(1, 1, Vec2::new(1.0, 1.0));

        // Sample should interpolate between values
        let sample = disp.sample(Vec2::new(0.05, 0.05));
        assert!(sample.x > 0.0);
        assert!(sample.y > 0.0);
    }
}
