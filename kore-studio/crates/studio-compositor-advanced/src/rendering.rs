//! AOV rendering and denoiser integration.

use glam::Vec3;
use std::collections::HashMap;

/// Arbitrary output variable types
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AOVType {
    Beauty,       // Final composite
    Diffuse,      // Diffuse pass
    Specular,     // Specular pass
    Normal,       // Normal pass
    Depth,        // Z-depth
    Emission,     // Emissive material
    Shadow,       // Shadow pass
    AO,           // Ambient occlusion
    Matte,        // Alpha/matte
    Custom(u32),  // Custom AOV
}

impl AOVType {
    pub fn as_str(&self) -> &str {
        match self {
            AOVType::Beauty => "beauty",
            AOVType::Diffuse => "diffuse",
            AOVType::Specular => "specular",
            AOVType::Normal => "normal",
            AOVType::Depth => "depth",
            AOVType::Emission => "emission",
            AOVType::Shadow => "shadow",
            AOVType::AO => "ao",
            AOVType::Matte => "matte",
            AOVType::Custom(_) => "custom",
        }
    }
}

/// A single render pass (one tile/frame of one AOV)
#[derive(Debug, Clone)]
pub struct RenderPass {
    pub aov_type: AOVType,
    pub data: Vec<Vec3>,   // RGB or other channel data
    pub width: usize,
    pub height: usize,
    pub sample_count: u32, // Number of samples accumulated
}

impl RenderPass {
    /// Create a new render pass
    pub fn new(aov_type: AOVType, width: usize, height: usize) -> Self {
        RenderPass {
            aov_type,
            data: vec![Vec3::ZERO; width * height],
            width,
            height,
            sample_count: 0,
        }
    }

    /// Set pixel value
    pub fn set_pixel(&mut self, x: usize, y: usize, value: Vec3) {
        if x < self.width && y < self.height {
            self.data[y * self.width + x] = value;
        }
    }

    /// Get pixel value
    pub fn get_pixel(&self, x: usize, y: usize) -> Vec3 {
        if x < self.width && y < self.height {
            self.data[y * self.width + x]
        } else {
            Vec3::ZERO
        }
    }

    /// Accumulate a sample (for progressive rendering)
    pub fn accumulate_sample(&mut self, sample: &[Vec3]) {
        if sample.len() != self.data.len() {
            return;
        }

        let count_f = self.sample_count as f32;
        let next_count = self.sample_count + 1;
        let next_count_f = next_count as f32;

        for i in 0..self.data.len() {
            self.data[i] = (self.data[i] * count_f + sample[i]) / next_count_f;
        }

        self.sample_count = next_count;
    }

    /// Get average color
    pub fn get_average(&self) -> Vec3 {
        let sum: Vec3 = self.data.iter().sum();
        sum / self.data.len().max(1) as f32
    }

    /// Apply tonemapping
    pub fn tonemap(&mut self, exposure: f32, gamma: f32) {
        for pixel in &mut self.data {
            // Simple exposure + gamma tonemap
            let tonemapped = (*pixel * exposure).powf(1.0 / gamma);
            *pixel = tonemapped.clamp(Vec3::ZERO, Vec3::ONE);
        }
    }
}

impl Default for RenderPass {
    fn default() -> Self {
        Self::new(AOVType::Beauty, 1920, 1080)
    }
}

/// Denoiser configuration
#[derive(Debug, Clone, Copy)]
pub struct Denoiser {
    pub enabled: bool,
    pub strength: f32,       // [0.0, 1.0]
    pub preserve_edges: bool,
    pub temporal: bool,      // Use temporal denoising
}

impl Denoiser {
    pub fn new() -> Self {
        Denoiser {
            enabled: false,
            strength: 0.5,
            preserve_edges: true,
            temporal: false,
        }
    }

    /// Simple bilateral denoise (edge-preserving blur)
    pub fn denoise_pass(&self, pass: &RenderPass) -> Vec<Vec3> {
        if !self.enabled || self.strength < 0.001 {
            return pass.data.clone();
        }

        let mut denoised = vec![Vec3::ZERO; pass.data.len()];
        let kernel_size = ((self.strength * 4.0) as usize).max(1);

        for y in 0..pass.height {
            for x in 0..pass.width {
                let center_color = pass.get_pixel(x, y);
                let mut sum = Vec3::ZERO;
                let mut weight_sum = 0.0;

                // 3x3 kernel
                for dy in 0..=kernel_size * 2 {
                    for dx in 0..=kernel_size * 2 {
                        let sx = x.saturating_sub(kernel_size) + dx;
                        let sy = y.saturating_sub(kernel_size) + dy;

                        if sx >= pass.width || sy >= pass.height {
                            continue;
                        }

                        let neighbor = pass.get_pixel(sx, sy);
                        let color_diff = (neighbor - center_color).length();

                        // Spatial weight (gaussian)
                        let spatial_dist = ((dx as f32 - kernel_size as f32).powi(2)
                            + (dy as f32 - kernel_size as f32).powi(2))
                        .sqrt();
                        let spatial_weight = (-spatial_dist * spatial_dist / 2.0).exp();

                        // Range weight (color similarity)
                        let range_weight = (-color_diff * color_diff / (self.strength * 0.1)).exp();

                        // Combined weight
                        let weight = spatial_weight * range_weight;

                        sum += neighbor * weight;
                        weight_sum += weight;
                    }
                }

                denoised[y * pass.width + x] = sum / weight_sum.max(0.001);
            }
        }

        // Blend with original based on strength
        for i in 0..pass.data.len() {
            denoised[i] = pass.data[i].lerp(denoised[i], self.strength);
        }

        denoised
    }
}

impl Default for Denoiser {
    fn default() -> Self {
        Self::new()
    }
}

/// AOV renderer combining multiple passes
pub struct AOVRenderer {
    passes: HashMap<AOVType, RenderPass>,
    width: usize,
    height: usize,
    denoiser: Denoiser,
}

impl AOVRenderer {
    /// Create a new AOV renderer
    pub fn new(width: usize, height: usize) -> Self {
        AOVRenderer {
            passes: HashMap::new(),
            width,
            height,
            denoiser: Denoiser::new(),
        }
    }

    /// Create a render pass for an AOV type
    pub fn create_pass(&mut self, aov_type: AOVType) -> &mut RenderPass {
        self.passes
            .entry(aov_type)
            .or_insert_with(|| RenderPass::new(aov_type, self.width, self.height))
    }

    /// Get a render pass
    pub fn get_pass(&self, aov_type: AOVType) -> Option<&RenderPass> {
        self.passes.get(&aov_type)
    }

    /// Get mutable render pass
    pub fn get_pass_mut(&mut self, aov_type: AOVType) -> Option<&mut RenderPass> {
        self.passes.get_mut(&aov_type)
    }

    /// Composite passes (beauty from diffuse + specular)
    pub fn composite_beauty(&mut self) -> Option<()> {
        let diffuse = self.passes.get(&AOVType::Diffuse)?.data.clone();
        let specular = self
            .passes
            .get(&AOVType::Specular)
            .map(|p| p.data.clone())
            .unwrap_or_else(|| vec![Vec3::ZERO; diffuse.len()]);

        let beauty_pass = self.create_pass(AOVType::Beauty);
        for i in 0..diffuse.len() {
            beauty_pass.data[i] = (diffuse[i] + specular[i]).clamp(Vec3::ZERO, Vec3::ONE);
        }

        Some(())
    }

    /// Denoise all passes
    pub fn denoise_all(&mut self) {
        let passes_to_denoise: Vec<AOVType> = self.passes.keys().copied().collect();

        for aov_type in passes_to_denoise {
            if let Some(pass) = self.passes.get(&aov_type).cloned() {
                let denoised = self.denoiser.denoise_pass(&pass);
                self.passes.get_mut(&aov_type).unwrap().data = denoised;
            }
        }
    }

    /// Set denoiser parameters
    pub fn set_denoiser(&mut self, denoiser: Denoiser) {
        self.denoiser = denoiser;
    }

    /// Export pass to byte array (simple 8-bit RGB)
    pub fn export_pass_8bit(&self, aov_type: AOVType) -> Option<Vec<u8>> {
        let pass = self.passes.get(&aov_type)?;
        let mut bytes = Vec::with_capacity(pass.data.len() * 3);

        for pixel in &pass.data {
            bytes.push((pixel.x * 255.0) as u8);
            bytes.push((pixel.y * 255.0) as u8);
            bytes.push((pixel.z * 255.0) as u8);
        }

        Some(bytes)
    }

    /// Get pass count
    pub fn pass_count(&self) -> usize {
        self.passes.len()
    }

    /// Get all AOV types in renderer
    pub fn get_aov_types(&self) -> Vec<AOVType> {
        self.passes.keys().copied().collect()
    }
}

impl Default for AOVRenderer {
    fn default() -> Self {
        Self::new(1920, 1080)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_aov_type_names() {
        assert_eq!(AOVType::Beauty.as_str(), "beauty");
        assert_eq!(AOVType::Diffuse.as_str(), "diffuse");
        assert_eq!(AOVType::Depth.as_str(), "depth");
    }

    #[test]
    fn test_render_pass_creation() {
        let pass = RenderPass::new(AOVType::Beauty, 1920, 1080);
        assert_eq!(pass.width, 1920);
        assert_eq!(pass.height, 1080);
        assert_eq!(pass.data.len(), 1920 * 1080);
    }

    #[test]
    fn test_render_pass_set_get_pixel() {
        let mut pass = RenderPass::new(AOVType::Beauty, 100, 100);
        let color = Vec3::new(0.5, 0.6, 0.7);
        pass.set_pixel(50, 50, color);
        assert_eq!(pass.get_pixel(50, 50), color);
    }

    #[test]
    fn test_render_pass_get_average() {
        let mut pass = RenderPass::new(AOVType::Beauty, 2, 2);
        pass.set_pixel(0, 0, Vec3::ONE);
        pass.set_pixel(1, 0, Vec3::ONE);
        pass.set_pixel(0, 1, Vec3::ONE);
        pass.set_pixel(1, 1, Vec3::ONE);

        let avg = pass.get_average();
        assert!((avg - Vec3::ONE).length() < 0.01);
    }

    #[test]
    fn test_render_pass_accumulate() {
        let mut pass = RenderPass::new(AOVType::Beauty, 2, 1);
        let sample1 = vec![Vec3::new(0.5, 0.5, 0.5), Vec3::new(0.5, 0.5, 0.5)];
        pass.accumulate_sample(&sample1);
        assert_eq!(pass.sample_count, 1);

        let sample2 = vec![Vec3::new(1.0, 1.0, 1.0), Vec3::new(1.0, 1.0, 1.0)];
        pass.accumulate_sample(&sample2);
        assert_eq!(pass.sample_count, 2);
    }

    #[test]
    fn test_render_pass_tonemap() {
        let mut pass = RenderPass::new(AOVType::Beauty, 1, 1);
        pass.set_pixel(0, 0, Vec3::new(2.0, 2.0, 2.0)); // Overbright
        pass.tonemap(0.5, 2.2);
        let pixel = pass.get_pixel(0, 0);
        assert!(pixel.x <= 1.0);
    }

    #[test]
    fn test_denoiser_creation() {
        let denoiser = Denoiser::new();
        assert!(!denoiser.enabled);
    }

    #[test]
    fn test_denoiser_disabled() {
        let pass = RenderPass::new(AOVType::Beauty, 10, 10);
        let denoiser = Denoiser::new(); // Disabled by default
        let denoised = denoiser.denoise_pass(&pass);
        assert_eq!(denoised.len(), pass.data.len());
    }

    #[test]
    fn test_denoiser_enabled() {
        let mut pass = RenderPass::new(AOVType::Beauty, 10, 10);
        for i in 0..pass.data.len() {
            pass.data[i] = Vec3::new(0.5, 0.5, 0.5);
        }

        let mut denoiser = Denoiser::new();
        denoiser.enabled = true;
        denoiser.strength = 0.5;
        let denoised = denoiser.denoise_pass(&pass);

        assert_eq!(denoised.len(), pass.data.len());
    }

    #[test]
    fn test_aov_renderer_creation() {
        let renderer = AOVRenderer::new(1920, 1080);
        assert_eq!(renderer.pass_count(), 0);
    }

    #[test]
    fn test_aov_renderer_create_pass() {
        let mut renderer = AOVRenderer::new(1920, 1080);
        renderer.create_pass(AOVType::Beauty);
        assert_eq!(renderer.pass_count(), 1);
    }

    #[test]
    fn test_aov_renderer_multiple_passes() {
        let mut renderer = AOVRenderer::new(100, 100);
        renderer.create_pass(AOVType::Beauty);
        renderer.create_pass(AOVType::Diffuse);
        renderer.create_pass(AOVType::Specular);
        assert_eq!(renderer.pass_count(), 3);
    }

    #[test]
    fn test_aov_renderer_composite() {
        let mut renderer = AOVRenderer::new(10, 10);

        let diffuse = renderer.create_pass(AOVType::Diffuse);
        for i in 0..diffuse.data.len() {
            diffuse.data[i] = Vec3::new(0.5, 0.5, 0.5);
        }

        let specular = renderer.create_pass(AOVType::Specular);
        for i in 0..specular.data.len() {
            specular.data[i] = Vec3::new(0.3, 0.3, 0.3);
        }

        renderer.composite_beauty();
        assert!(renderer.get_pass(AOVType::Beauty).is_some());
    }

    #[test]
    fn test_aov_renderer_denoise() {
        let mut renderer = AOVRenderer::new(10, 10);

        let beauty = renderer.create_pass(AOVType::Beauty);
        for i in 0..beauty.data.len() {
            beauty.data[i] = Vec3::new(0.5, 0.5, 0.5);
        }

        let mut denoiser = Denoiser::new();
        denoiser.enabled = true;
        renderer.set_denoiser(denoiser);
        renderer.denoise_all();

        // Should still have the pass
        assert!(renderer.get_pass(AOVType::Beauty).is_some());
    }

    #[test]
    fn test_aov_renderer_export_8bit() {
        let mut renderer = AOVRenderer::new(2, 2);
        let beauty = renderer.create_pass(AOVType::Beauty);
        beauty.set_pixel(0, 0, Vec3::ONE);
        beauty.set_pixel(1, 0, Vec3::ZERO);
        beauty.set_pixel(0, 1, Vec3::new(0.5, 0.5, 0.5));
        beauty.set_pixel(1, 1, Vec3::ONE);

        let bytes = renderer.export_pass_8bit(AOVType::Beauty);
        assert!(bytes.is_some());
        let bytes = bytes.unwrap();
        assert_eq!(bytes.len(), 2 * 2 * 3); // 4 pixels * 3 channels
    }

    #[test]
    fn test_aov_renderer_get_aov_types() {
        let mut renderer = AOVRenderer::new(100, 100);
        renderer.create_pass(AOVType::Beauty);
        renderer.create_pass(AOVType::Diffuse);

        let types = renderer.get_aov_types();
        assert_eq!(types.len(), 2);
    }

    #[test]
    fn test_render_pass_out_of_bounds() {
        let mut pass = RenderPass::new(AOVType::Beauty, 10, 10);
        let color = Vec3::new(0.5, 0.6, 0.7);
        pass.set_pixel(100, 100, color);
        // Should not panic, just ignore

        let pixel = pass.get_pixel(100, 100);
        assert_eq!(pixel, Vec3::ZERO);
    }
}
