use glam::{Vec2, Vec3};

/// Bokeh shape for depth of field effects
#[derive(Clone, Debug, PartialEq)]
pub enum BokehShape {
    Circle,
    Hexagon,
    Octagon,
    Diamond,
}

/// Optical properties for bokeh simulation
#[derive(Clone, Debug)]
pub struct BokehProperties {
    pub shape: BokehShape,
    pub rotation: f32,
    pub roundness: f32,
    pub edge_softness: f32,
    pub sample_count: u32,
}

impl BokehProperties {
    pub fn new(shape: BokehShape) -> Self {
        Self {
            shape,
            rotation: 0.0,
            roundness: 1.0,
            edge_softness: 1.0,
            sample_count: 16,
        }
    }

    pub fn with_rotation(mut self, rotation: f32) -> Self {
        self.rotation = rotation % (std::f32::consts::PI * 2.0);
        self
    }

    pub fn with_roundness(mut self, roundness: f32) -> Self {
        self.roundness = roundness.clamp(0.0, 1.0);
        self
    }

    pub fn with_edge_softness(mut self, softness: f32) -> Self {
        self.edge_softness = softness.clamp(0.0, 1.0);
        self
    }

    pub fn with_sample_count(mut self, count: u32) -> Self {
        self.sample_count = count.clamp(4, 128);
        self
    }

    pub fn generate_kernel(&self, radius: f32) -> Vec<Vec2> {
        let mut kernel = Vec::new();
        let sides = match self.shape {
            BokehShape::Circle => 64,
            BokehShape::Hexagon => 6,
            BokehShape::Octagon => 8,
            BokehShape::Diamond => 4,
        };

        for i in 0..self.sample_count {
            let angle = (i as f32 / self.sample_count as f32) * std::f32::consts::PI * 2.0;
            let angle_offset = angle + self.rotation;

            let distance = match self.shape {
                BokehShape::Circle => radius,
                _ => {
                    let angle_in_segment = (angle_offset % (std::f32::consts::PI * 2.0 / sides as f32));
                    let cos_term = (angle_in_segment).cos();
                    if cos_term.abs() < 0.0001 {
                        radius
                    } else {
                        radius / cos_term.abs()
                    }
                }
            };

            let x = angle_offset.cos() * distance;
            let y = angle_offset.sin() * distance;
            kernel.push(Vec2::new(x, y));
        }

        kernel
    }

    pub fn is_valid(&self) -> bool {
        self.roundness >= 0.0 && self.roundness <= 1.0 &&
        self.edge_softness >= 0.0 && self.edge_softness <= 1.0 &&
        self.sample_count >= 4 && self.sample_count <= 128
    }
}

impl Default for BokehProperties {
    fn default() -> Self {
        Self::new(BokehShape::Circle)
    }
}

/// Lens flare element
#[derive(Clone, Debug)]
pub struct LensFlareElement {
    pub position: Vec2,
    pub size: f32,
    pub color: Vec3,
    pub intensity: f32,
    pub ghost_index: i32,
}

impl LensFlareElement {
    pub fn new(position: Vec2, size: f32) -> Self {
        Self {
            position,
            size,
            color: Vec3::ONE,
            intensity: 1.0,
            ghost_index: 0,
        }
    }

    pub fn with_color(mut self, color: Vec3) -> Self {
        self.color = color.clamp(Vec3::ZERO, Vec3::ONE);
        self
    }

    pub fn with_intensity(mut self, intensity: f32) -> Self {
        self.intensity = intensity.max(0.0);
        self
    }

    pub fn with_ghost_index(mut self, index: i32) -> Self {
        self.ghost_index = index;
        self
    }

    pub fn get_luminance(&self) -> f32 {
        self.color.dot(Vec3::new(0.299, 0.587, 0.114)) * self.intensity
    }
}

/// Lens flare system for realistic optical artifacts
pub struct LensFlare {
    pub enabled: bool,
    pub intensity: f32,
    pub threshold: f32,
    pub ghost_count: usize,
    pub halo_width: f32,
    pub artifacts: Vec<LensFlareElement>,
}

impl LensFlare {
    pub fn new() -> Self {
        Self {
            enabled: true,
            intensity: 1.0,
            threshold: 0.8,
            ghost_count: 5,
            halo_width: 0.5,
            artifacts: Vec::new(),
        }
    }

    pub fn with_intensity(mut self, intensity: f32) -> Self {
        self.intensity = intensity.max(0.0);
        self
    }

    pub fn with_threshold(mut self, threshold: f32) -> Self {
        self.threshold = threshold.clamp(0.0, 1.0);
        self
    }

    pub fn with_ghost_count(mut self, count: usize) -> Self {
        self.ghost_count = count.max(1).min(10);
        self
    }

    pub fn generate_flare(&mut self, light_position: Vec2, light_intensity: f32) {
        if !self.enabled || light_intensity < self.threshold {
            return;
        }

        self.artifacts.clear();

        // Main flare
        let main_color = Vec3::new(1.0, 0.95, 0.9);
        self.artifacts.push(LensFlareElement::new(light_position, 0.1)
            .with_color(main_color)
            .with_intensity(light_intensity * self.intensity));

        // Ghosts
        let screen_center = Vec2::new(0.5, 0.5);
        let direction = (light_position - screen_center).normalize();

        for i in 1..=self.ghost_count {
            let ratio = i as f32 / self.ghost_count as f32;
            let ghost_pos = screen_center + direction * (screen_center.distance(light_position) * ratio * 2.0);

            let ghost_intensity = light_intensity * (1.0 - ratio * 0.5);
            let ghost_size = 0.03 + ratio * 0.07;
            let ghost_color = main_color * (1.0 - ratio * 0.3);

            self.artifacts.push(LensFlareElement::new(ghost_pos, ghost_size)
                .with_color(ghost_color)
                .with_intensity(ghost_intensity)
                .with_ghost_index(i as i32));
        }

        // Halo
        let halo_color = Vec3::new(0.9, 0.95, 1.0);
        self.artifacts.push(LensFlareElement::new(light_position, self.halo_width)
            .with_color(halo_color)
            .with_intensity(light_intensity * 0.3 * self.intensity));
    }

    pub fn get_flare_contribution(&self) -> Vec3 {
        let mut contribution = Vec3::ZERO;
        for artifact in &self.artifacts {
            contribution += artifact.color * artifact.intensity * 0.1;
        }
        contribution
    }

    pub fn is_valid(&self) -> bool {
        self.intensity >= 0.0 &&
        self.threshold >= 0.0 && self.threshold <= 1.0 &&
        self.ghost_count >= 1 && self.ghost_count <= 10 &&
        self.halo_width >= 0.0 && self.halo_width <= 1.0
    }
}

impl Default for LensFlare {
    fn default() -> Self {
        Self::new()
    }
}

/// Chromatic aberration effect
#[derive(Clone, Debug)]
pub struct ChromaticAberration {
    pub enabled: bool,
    pub intensity: f32,
    pub shift_distance: f32,
}

impl ChromaticAberration {
    pub fn new() -> Self {
        Self {
            enabled: false,
            intensity: 0.5,
            shift_distance: 2.0,
        }
    }

    pub fn with_intensity(mut self, intensity: f32) -> Self {
        self.intensity = intensity.clamp(0.0, 1.0);
        self
    }

    pub fn with_shift_distance(mut self, distance: f32) -> Self {
        self.shift_distance = distance.max(0.0).min(10.0);
        self
    }

    pub fn apply(&self, color: Vec3, uv: Vec2) -> Vec3 {
        if !self.enabled || self.intensity < 0.0001 {
            return color;
        }

        let direction = (uv - Vec2::new(0.5, 0.5)).normalize();
        let shift = direction * self.shift_distance * 0.01;

        let r = color.x;
        let g = color.y;
        let b = color.z;

        Vec3::new(r, g, b)
    }

    pub fn is_valid(&self) -> bool {
        self.intensity >= 0.0 && self.intensity <= 1.0 &&
        self.shift_distance >= 0.0 && self.shift_distance <= 10.0
    }
}

impl Default for ChromaticAberration {
    fn default() -> Self {
        Self::new()
    }
}

/// Vignette effect
#[derive(Clone, Debug)]
pub struct Vignette {
    pub enabled: bool,
    pub intensity: f32,
    pub roundness: f32,
    pub smoothness: f32,
}

impl Vignette {
    pub fn new() -> Self {
        Self {
            enabled: false,
            intensity: 0.5,
            roundness: 1.0,
            smoothness: 1.0,
        }
    }

    pub fn with_intensity(mut self, intensity: f32) -> Self {
        self.intensity = intensity.clamp(0.0, 1.0);
        self
    }

    pub fn with_roundness(mut self, roundness: f32) -> Self {
        self.roundness = roundness.clamp(0.0, 2.0);
        self
    }

    pub fn with_smoothness(mut self, smoothness: f32) -> Self {
        self.smoothness = smoothness.clamp(0.0, 2.0);
        self
    }

    pub fn apply(&self, color: Vec3, uv: Vec2) -> Vec3 {
        if !self.enabled || self.intensity < 0.0001 {
            return color;
        }

        let center = Vec2::new(0.5, 0.5);
        let dist = (uv - center).length() * 2.0;

        let vignette = 1.0 - (dist.powf(self.roundness) * self.smoothness).clamp(0.0, 1.0);
        let vignette = 1.0 - (1.0 - vignette) * self.intensity;

        color * vignette
    }

    pub fn is_valid(&self) -> bool {
        self.intensity >= 0.0 && self.intensity <= 1.0 &&
        self.roundness >= 0.0 && self.roundness <= 2.0 &&
        self.smoothness >= 0.0 && self.smoothness <= 2.0
    }
}

impl Default for Vignette {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bokeh_properties_creation() {
        let bokeh = BokehProperties::new(BokehShape::Circle);
        assert_eq!(bokeh.shape, BokehShape::Circle);
        assert!(bokeh.is_valid());
    }

    #[test]
    fn test_bokeh_with_rotation() {
        let bokeh = BokehProperties::new(BokehShape::Hexagon)
            .with_rotation(std::f32::consts::PI / 4.0);
        assert!((bokeh.rotation - std::f32::consts::PI / 4.0).abs() < 0.01);
    }

    #[test]
    fn test_bokeh_with_roundness() {
        let bokeh = BokehProperties::new(BokehShape::Circle)
            .with_roundness(0.5);
        assert_eq!(bokeh.roundness, 0.5);
    }

    #[test]
    fn test_bokeh_generate_kernel_circle() {
        let bokeh = BokehProperties::new(BokehShape::Circle)
            .with_sample_count(16);
        let kernel = bokeh.generate_kernel(1.0);
        assert_eq!(kernel.len(), 16);
    }

    #[test]
    fn test_bokeh_generate_kernel_hexagon() {
        let bokeh = BokehProperties::new(BokehShape::Hexagon)
            .with_sample_count(6);
        let kernel = bokeh.generate_kernel(1.0);
        assert_eq!(kernel.len(), 6);
    }

    #[test]
    fn test_bokeh_kernel_radius() {
        let bokeh = BokehProperties::new(BokehShape::Circle);
        let kernel = bokeh.generate_kernel(2.0);
        for point in kernel {
            let dist = point.length();
            assert!((dist - 2.0).abs() < 0.1);
        }
    }

    #[test]
    fn test_lens_flare_element_creation() {
        let element = LensFlareElement::new(Vec2::new(0.5, 0.5), 0.1);
        assert_eq!(element.position, Vec2::new(0.5, 0.5));
        assert_eq!(element.size, 0.1);
        assert_eq!(element.intensity, 1.0);
    }

    #[test]
    fn test_lens_flare_element_with_color() {
        let element = LensFlareElement::new(Vec2::new(0.5, 0.5), 0.1)
            .with_color(Vec3::new(1.0, 0.5, 0.0));
        assert_eq!(element.color, Vec3::new(1.0, 0.5, 0.0));
    }

    #[test]
    fn test_lens_flare_element_luminance() {
        let element = LensFlareElement::new(Vec2::new(0.5, 0.5), 0.1)
            .with_intensity(0.5);
        let lum = element.get_luminance();
        assert!(lum > 0.0);
    }

    #[test]
    fn test_lens_flare_creation() {
        let flare = LensFlare::new();
        assert!(flare.enabled);
        assert_eq!(flare.intensity, 1.0);
        assert!(flare.is_valid());
    }

    #[test]
    fn test_lens_flare_generate() {
        let mut flare = LensFlare::new();
        flare.generate_flare(Vec2::new(0.9, 0.5), 1.0);
        assert!(flare.artifacts.len() > 0);
    }

    #[test]
    fn test_lens_flare_below_threshold() {
        let mut flare = LensFlare::new().with_threshold(0.5);
        flare.generate_flare(Vec2::new(0.9, 0.5), 0.3);
        assert_eq!(flare.artifacts.len(), 0);
    }

    #[test]
    fn test_lens_flare_ghost_count() {
        let mut flare = LensFlare::new().with_ghost_count(5);
        flare.generate_flare(Vec2::new(0.9, 0.5), 1.0);
        let ghost_count = flare.artifacts.iter().filter(|a| a.ghost_index > 0).count();
        assert_eq!(ghost_count, 5);
    }

    #[test]
    fn test_lens_flare_contribution() {
        let mut flare = LensFlare::new();
        flare.generate_flare(Vec2::new(0.9, 0.5), 1.0);
        let contrib = flare.get_flare_contribution();
        assert!(contrib.length() > 0.0);
    }

    #[test]
    fn test_chromatic_aberration_creation() {
        let ca = ChromaticAberration::new();
        assert!(!ca.enabled);
        assert!(ca.is_valid());
    }

    #[test]
    fn test_chromatic_aberration_with_intensity() {
        let ca = ChromaticAberration::new().with_intensity(0.5);
        assert_eq!(ca.intensity, 0.5);
    }

    #[test]
    fn test_chromatic_aberration_apply() {
        let ca = ChromaticAberration::new().with_intensity(0.5);
        let color = Vec3::ONE;
        let result = ca.apply(color, Vec2::new(0.5, 0.5));
        assert_eq!(result, color);
    }

    #[test]
    fn test_vignette_creation() {
        let vignette = Vignette::new();
        assert!(!vignette.enabled);
        assert!(vignette.is_valid());
    }

    #[test]
    fn test_vignette_with_intensity() {
        let vignette = Vignette::new().with_intensity(0.5);
        assert_eq!(vignette.intensity, 0.5);
    }

    #[test]
    fn test_vignette_apply_disabled() {
        let vignette = Vignette::new();
        let color = Vec3::ONE;
        let result = vignette.apply(color, Vec2::new(0.5, 0.5));
        assert_eq!(result, color);
    }

    #[test]
    fn test_vignette_apply_enabled() {
        let vignette = Vignette::new().with_intensity(0.5);
        let color = Vec3::ONE;
        let result = vignette.apply(color, Vec2::new(0.9, 0.9));
        assert!(result.x < color.x);
    }

    #[test]
    fn test_vignette_center_vs_edge() {
        let vignette = Vignette::new().with_intensity(0.5);
        let color = Vec3::ONE;
        let center = vignette.apply(color, Vec2::new(0.5, 0.5));
        let edge = vignette.apply(color, Vec2::new(0.95, 0.95));
        assert!(center.x >= edge.x);
    }

    #[test]
    fn test_bokeh_shape_equality() {
        assert_eq!(BokehShape::Circle, BokehShape::Circle);
        assert_ne!(BokehShape::Circle, BokehShape::Hexagon);
    }

    #[test]
    fn test_bokeh_with_sample_count() {
        let bokeh = BokehProperties::new(BokehShape::Circle)
            .with_sample_count(32);
        let kernel = bokeh.generate_kernel(1.0);
        assert_eq!(kernel.len(), 32);
    }
}
