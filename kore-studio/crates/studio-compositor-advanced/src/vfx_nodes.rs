//! VFX nodes: glow, motion blur, depth of field.

use glam::{Vec2, Vec3};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum VFXType {
    Glow,
    MotionBlur,
    DepthOfField,
}

/// Glow effect (bloom)
#[derive(Debug, Clone, Copy)]
pub struct GlowEffect {
    pub threshold: f32,     // [0.0, 1.0] brightness threshold for glow
    pub intensity: f32,     // [0.0, 10.0] glow strength
    pub radius: f32,        // [1.0, 100.0] blur radius in pixels
    pub softness: f32,      // [0.0, 1.0] edge softness
    pub color: Vec3,        // Glow color tint
}

impl GlowEffect {
    pub fn new() -> Self {
        GlowEffect {
            threshold: 0.7,
            intensity: 1.0,
            radius: 10.0,
            softness: 0.5,
            color: Vec3::ONE,
        }
    }

    /// Extract the glow pass from a color
    pub fn extract_glow(&self, color: Vec3) -> Vec3 {
        let brightness = color.dot(Vec3::new(0.299, 0.587, 0.114));

        if brightness > self.threshold {
            let glow_factor = (brightness - self.threshold) / (1.0 - self.threshold);
            (color * glow_factor * self.intensity) * self.color
        } else {
            Vec3::ZERO
        }
    }

    /// Apply gaussian blur to a color (simplified)
    pub fn blur_color(&self, colors: &[Vec3]) -> Vec3 {
        if colors.is_empty() {
            return Vec3::ZERO;
        }

        let sum: Vec3 = colors.iter().sum();
        sum / colors.len() as f32 * self.intensity
    }

    /// Composite glow over original
    pub fn composite(&self, original: Vec3, glow: Vec3) -> Vec3 {
        (original + glow * self.intensity).clamp(Vec3::ZERO, Vec3::ONE)
    }
}

impl Default for GlowEffect {
    fn default() -> Self {
        Self::new()
    }
}

/// Motion blur effect
#[derive(Debug, Clone, Copy)]
pub struct MotionBlur {
    pub velocity: Vec2,     // Movement vector in pixels
    pub samples: u32,       // Number of blur samples (4-32)
    pub shutter_angle: f32, // [0.0, 360.0] degrees
}

impl MotionBlur {
    pub fn new() -> Self {
        MotionBlur {
            velocity: Vec2::ZERO,
            samples: 8,
            shutter_angle: 180.0,
        }
    }

    /// Generate blur samples along motion vector
    pub fn generate_samples(&self) -> Vec<Vec2> {
        let mut samples = Vec::new();
        let shutter_fraction = self.shutter_angle / 360.0;

        for i in 0..self.samples {
            let t = if self.samples > 1 {
                (i as f32 / (self.samples - 1) as f32) - 0.5
            } else {
                0.0
            };

            let offset = self.velocity * t * shutter_fraction;
            samples.push(offset);
        }

        samples
    }

    /// Apply motion blur to multiple samples
    pub fn blur(&self, colors: &[Vec3]) -> Vec3 {
        if colors.is_empty() {
            return Vec3::ZERO;
        }

        let sum: Vec3 = colors.iter().sum();
        sum / colors.len() as f32
    }

    /// Set velocity from direction and speed
    pub fn set_velocity_from_direction(&mut self, direction: Vec2, speed: f32) {
        self.velocity = direction.normalize_or_zero() * speed;
    }
}

impl Default for MotionBlur {
    fn default() -> Self {
        Self::new()
    }
}

/// Depth of field effect
#[derive(Debug, Clone, Copy)]
pub struct DepthOfField {
    pub focus_distance: f32, // Distance to focal plane
    pub aperture: f32,       // [0.0, 10.0] f-stop equivalent
    pub max_blur: f32,       // [0.0, 100.0] maximum blur radius
    pub focal_length: f32,   // [1.0, 100.0] lens focal length
}

impl DepthOfField {
    pub fn new() -> Self {
        DepthOfField {
            focus_distance: 1.0,
            aperture: 2.8,
            max_blur: 20.0,
            focal_length: 50.0,
        }
    }

    /// Calculate circle of confusion (blur amount) at a depth
    pub fn circle_of_confusion(&self, depth: f32) -> f32 {
        if (depth - self.focus_distance).abs() < 0.001 {
            return 0.0;
        }

        let defocus_distance = (depth - self.focus_distance).abs();
        let coc = (self.focal_length * self.focal_length) / self.aperture
            * defocus_distance
            / (depth * self.focus_distance);

        (coc / self.max_blur).min(1.0) * self.max_blur
    }

    /// Generate DOF blur samples
    pub fn generate_bokeh_samples(&self, samples: usize) -> Vec<Vec2> {
        let mut bokeh = Vec::new();

        // Generate samples in a circular pattern
        for i in 0..samples {
            let angle = 2.0 * std::f32::consts::PI * i as f32 / samples as f32;
            let radius = (i as f32 / samples as f32).sqrt();

            let x = radius * angle.cos();
            let y = radius * angle.sin();

            bokeh.push(Vec2::new(x, y));
        }

        bokeh
    }

    /// Blend depths with DOF
    pub fn blend_with_dof(&self, foreground: Vec3, background: Vec3, fg_depth: f32, bg_depth: f32) -> Vec3 {
        let fg_blur = self.circle_of_confusion(fg_depth) / self.max_blur;
        let bg_blur = self.circle_of_confusion(bg_depth) / self.max_blur;

        let blend_factor = (bg_blur / (fg_blur + bg_blur + 0.001)).clamp(0.0, 1.0);
        foreground.lerp(background, blend_factor)
    }
}

impl Default for DepthOfField {
    fn default() -> Self {
        Self::new()
    }
}

/// VFX node wrapper
#[derive(Debug, Clone)]
pub struct VFXNode {
    pub vfx_type: VFXType,
    pub glow: GlowEffect,
    pub motion_blur: MotionBlur,
    pub dof: DepthOfField,
    pub enabled: bool,
}

impl VFXNode {
    pub fn new(vfx_type: VFXType) -> Self {
        VFXNode {
            vfx_type,
            glow: GlowEffect::new(),
            motion_blur: MotionBlur::new(),
            dof: DepthOfField::new(),
            enabled: true,
        }
    }

    /// Apply the VFX to a color
    pub fn apply(&self, color: Vec3) -> Vec3 {
        if !self.enabled {
            return color;
        }

        match self.vfx_type {
            VFXType::Glow => {
                let glow = self.glow.extract_glow(color);
                self.glow.composite(color, glow)
            }
            VFXType::MotionBlur => color, // Would need temporal data
            VFXType::DepthOfField => color, // Would need depth data
        }
    }
}

impl Default for VFXNode {
    fn default() -> Self {
        Self::new(VFXType::Glow)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_glow_creation() {
        let glow = GlowEffect::new();
        assert!(glow.threshold > 0.0);
        assert!(glow.intensity > 0.0);
    }

    #[test]
    fn test_glow_extract_dark() {
        let glow = GlowEffect::new();
        let dark = Vec3::new(0.1, 0.1, 0.1);
        let glow_pass = glow.extract_glow(dark);
        assert_eq!(glow_pass, Vec3::ZERO);
    }

    #[test]
    fn test_glow_extract_bright() {
        let glow = GlowEffect::new();
        let bright = Vec3::new(1.0, 1.0, 1.0);
        let glow_pass = glow.extract_glow(bright);
        assert!(glow_pass.length() > 0.0);
    }

    #[test]
    fn test_glow_extract_mid() {
        let glow = GlowEffect::new();
        let mid = Vec3::new(0.75, 0.75, 0.75);
        let glow_pass = glow.extract_glow(mid);
        assert!(glow_pass.length() > 0.0);
    }

    #[test]
    fn test_glow_blur_color() {
        let glow = GlowEffect::new();
        let colors = vec![Vec3::new(0.5, 0.5, 0.5); 4];
        let result = glow.blur_color(&colors);
        assert!(result.length() > 0.0);
    }

    #[test]
    fn test_glow_composite() {
        let glow = GlowEffect::new();
        let original = Vec3::new(0.5, 0.5, 0.5);
        let glow_layer = Vec3::new(0.3, 0.3, 0.3);
        let result = glow.composite(original, glow_layer);
        assert!(result.length() > 0.0);
    }

    #[test]
    fn test_motion_blur_creation() {
        let mb = MotionBlur::new();
        assert!(mb.samples > 0);
        assert!(mb.shutter_angle > 0.0);
    }

    #[test]
    fn test_motion_blur_samples() {
        let mb = MotionBlur::new();
        let samples = mb.generate_samples();
        assert_eq!(samples.len(), mb.samples as usize);
    }

    #[test]
    fn test_motion_blur_velocity() {
        let mut mb = MotionBlur::new();
        mb.velocity = Vec2::new(10.0, 5.0);
        let samples = mb.generate_samples();
        assert!(!samples.is_empty());
    }

    #[test]
    fn test_motion_blur_set_velocity() {
        let mut mb = MotionBlur::new();
        mb.set_velocity_from_direction(Vec2::X, 10.0);
        assert!(mb.velocity.length() > 0.0);
    }

    #[test]
    fn test_motion_blur_blur() {
        let mb = MotionBlur::new();
        let colors = vec![Vec3::new(0.5, 0.5, 0.5); 4];
        let result = mb.blur(&colors);
        assert!((result - Vec3::new(0.5, 0.5, 0.5)).length() < 0.01);
    }

    #[test]
    fn test_dof_creation() {
        let dof = DepthOfField::new();
        assert!(dof.focus_distance > 0.0);
        assert!(dof.aperture > 0.0);
    }

    #[test]
    fn test_dof_coc_at_focus() {
        let dof = DepthOfField::new();
        let coc = dof.circle_of_confusion(dof.focus_distance);
        assert!(coc < 0.1);
    }

    #[test]
    fn test_dof_coc_in_focus_region() {
        let dof = DepthOfField::new();
        let coc = dof.circle_of_confusion(dof.focus_distance + 0.1);
        assert!(coc > 0.0);
    }

    #[test]
    fn test_dof_bokeh_samples() {
        let dof = DepthOfField::new();
        let samples = dof.generate_bokeh_samples(8);
        assert_eq!(samples.len(), 8);
    }

    #[test]
    fn test_dof_blend_with_dof() {
        let dof = DepthOfField::new();
        let fg = Vec3::new(1.0, 0.0, 0.0);
        let bg = Vec3::new(0.0, 1.0, 0.0);
        let result = dof.blend_with_dof(fg, bg, dof.focus_distance, dof.focus_distance + 0.5);
        assert!(result.length() > 0.0);
    }

    #[test]
    fn test_vfx_node_creation() {
        let node = VFXNode::new(VFXType::Glow);
        assert!(node.enabled);
    }

    #[test]
    fn test_vfx_node_apply() {
        let node = VFXNode::new(VFXType::Glow);
        let color = Vec3::new(0.8, 0.8, 0.8);
        let result = node.apply(color);
        assert!(result.x >= 0.0 && result.x <= 1.0);
    }

    #[test]
    fn test_vfx_node_disabled() {
        let mut node = VFXNode::new(VFXType::Glow);
        node.enabled = false;
        let color = Vec3::new(0.5, 0.5, 0.5);
        let result = node.apply(color);
        assert_eq!(result, color);
    }

    #[test]
    fn test_glow_color_tint() {
        let mut glow = GlowEffect::new();
        glow.color = Vec3::new(1.0, 0.0, 0.0); // Red tint
        let bright = Vec3::ONE;
        let glow_pass = glow.extract_glow(bright);
        // Red channel should be strong
        assert!(glow_pass.x > glow_pass.y || glow_pass.x > glow_pass.z);
    }

    #[test]
    fn test_dof_aperture_affects_blur() {
        let dof1 = DepthOfField {
            aperture: 1.0,
            ..Default::default()
        };
        let dof2 = DepthOfField {
            aperture: 8.0,
            ..Default::default()
        };

        let coc1 = dof1.circle_of_confusion(1.5);
        let coc2 = dof2.circle_of_confusion(1.5);

        // Smaller aperture = more DOF = less blur
        assert!(coc1 < coc2);
    }
}
