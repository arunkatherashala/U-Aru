//! Multi-pass rendering system
//!
//! Provides comprehensive multi-pass rendering for compositing, including beauty,
//! diffuse/specular, normal, depth, cryptomatte, shadow, and AO passes.

use glam::Vec3;
use crate::Result;
use std::collections::HashMap;

/// Render pass types
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RenderPassType {
    /// Final beauty pass
    Beauty,
    /// Diffuse component
    Diffuse,
    /// Specular component
    Specular,
    /// Normal map
    Normal,
    /// Depth map
    Depth,
    /// Object IDs (cryptomatte)
    ObjectId,
    /// Material IDs
    MaterialId,
    /// Shadow pass
    Shadow,
    /// Ambient occlusion
    AmbientOcclusion,
    /// Emission
    Emission,
    /// Ambient
    Ambient,
    /// Subsurface scattering
    Subsurface,
    /// Custom pass
    Custom(u32),
}

impl RenderPassType {
    /// Get pass name
    pub fn name(&self) -> String {
        match self {
            RenderPassType::Beauty => "beauty".to_string(),
            RenderPassType::Diffuse => "diffuse".to_string(),
            RenderPassType::Specular => "specular".to_string(),
            RenderPassType::Normal => "normal".to_string(),
            RenderPassType::Depth => "depth".to_string(),
            RenderPassType::ObjectId => "object_id".to_string(),
            RenderPassType::MaterialId => "material_id".to_string(),
            RenderPassType::Shadow => "shadow".to_string(),
            RenderPassType::AmbientOcclusion => "ambient_occlusion".to_string(),
            RenderPassType::Emission => "emission".to_string(),
            RenderPassType::Ambient => "ambient".to_string(),
            RenderPassType::Subsurface => "subsurface".to_string(),
            RenderPassType::Custom(id) => format!("custom_{}", id),
        }
    }
}

/// Individual render pass
#[derive(Debug, Clone)]
pub struct RenderPass {
    /// Pass type
    pub pass_type: RenderPassType,
    /// Pass enabled
    pub enabled: bool,
    /// Whether this is a linear (non-sRGB) pass
    pub linear: bool,
    /// Multiply factor
    pub multiply: f32,
    /// Add factor
    pub add: f32,
    /// Pass data (height x width x channels)
    pub data: Vec<Vec3>,
    /// Pass width
    pub width: u32,
    /// Pass height
    pub height: u32,
    /// Number of channels (3 for RGB, 4 for RGBA as 2 Vec3s)
    pub channels: u32,
}

impl RenderPass {
    /// Create a new render pass
    pub fn new(pass_type: RenderPassType, width: u32, height: u32) -> Self {
        let total_pixels = (width * height) as usize;
        RenderPass {
            pass_type,
            enabled: true,
            linear: matches!(pass_type, RenderPassType::Depth | RenderPassType::Normal),
            multiply: 1.0,
            add: 0.0,
            data: vec![Vec3::ZERO; total_pixels],
            width,
            height,
            channels: 3,
        }
    }

    /// Get pixel at coordinates
    pub fn get_pixel(&self, x: u32, y: u32) -> Option<Vec3> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let index = (y * self.width + x) as usize;
        Some(self.data.get(index).copied().unwrap_or(Vec3::ZERO))
    }

    /// Set pixel at coordinates
    pub fn set_pixel(&mut self, x: u32, y: u32, color: Vec3) -> Result<()> {
        if x >= self.width || y >= self.height {
            return Err(crate::LightingError::InvalidExposure(0.0));
        }
        let index = (y * self.width + x) as usize;
        if index < self.data.len() {
            self.data[index] = color;
        }
        Ok(())
    }

    /// Fill pass with a constant color
    pub fn fill(&mut self, color: Vec3) {
        self.data.iter_mut().for_each(|p| *p = color);
    }

    /// Apply multiply and add transformation
    pub fn transform_pixels(&mut self) {
        self.data.iter_mut().for_each(|p| {
            *p = (*p * self.multiply) + Vec3::splat(self.add);
        });
    }

    /// Composite this pass over another
    pub fn composite_over(&self, background: &RenderPass) -> RenderPass {
        let mut result = background.clone();

        for (i, pixel) in self.data.iter().enumerate() {
            if i < result.data.len() {
                // Simple alpha blend (use first channel as alpha)
                let alpha = pixel.x.clamp(0.0, 1.0);
                result.data[i] = pixel.lerp(result.data[i], 1.0 - alpha);
            }
        }

        result
    }

    /// Get pixel count
    pub fn pixel_count(&self) -> usize {
        self.data.len()
    }

    /// Enable pass
    pub fn enable(&mut self) {
        self.enabled = true;
    }

    /// Disable pass
    pub fn disable(&mut self) {
        self.enabled = false;
    }

    /// Is pass enabled
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// Get average pixel value
    pub fn average_pixel(&self) -> Vec3 {
        if self.data.is_empty() {
            return Vec3::ZERO;
        }
        let sum: Vec3 = self.data.iter().sum();
        sum / self.data.len() as f32
    }

    /// Get minimum pixel value
    pub fn min_pixel(&self) -> Vec3 {
        self.data.iter().copied()
            .fold(Vec3::splat(f32::MAX), |a, b| a.min(b))
    }

    /// Get maximum pixel value
    pub fn max_pixel(&self) -> Vec3 {
        self.data.iter().copied()
            .fold(Vec3::splat(f32::MIN), |a, b| a.max(b))
    }

    /// Set all pixels to zero
    pub fn clear(&mut self) {
        self.data.iter_mut().for_each(|p| *p = Vec3::ZERO);
    }

    /// Clone with different resolution
    pub fn resample(&self, new_width: u32, new_height: u32) -> RenderPass {
        let scale_x = new_width as f32 / self.width as f32;
        let scale_y = new_height as f32 / self.height as f32;

        let mut resampled = RenderPass::new(self.pass_type, new_width, new_height);
        resampled.linear = self.linear;

        for y in 0..new_height {
            for x in 0..new_width {
                let src_x = ((x as f32) / scale_x) as u32;
                let src_y = ((y as f32) / scale_y) as u32;
                if let Some(pixel) = self.get_pixel(src_x, src_y) {
                    let _ = resampled.set_pixel(x, y, pixel);
                }
            }
        }

        resampled
    }
}

impl Clone for RenderPass {
    fn clone(&self) -> Self {
        RenderPass {
            pass_type: self.pass_type,
            enabled: self.enabled,
            linear: self.linear,
            multiply: self.multiply,
            add: self.add,
            data: self.data.clone(),
            width: self.width,
            height: self.height,
            channels: self.channels,
        }
    }
}

/// Render pass manager
pub struct RenderPassManager {
    passes: HashMap<RenderPassType, RenderPass>,
    width: u32,
    height: u32,
    custom_pass_counter: u32,
}

impl RenderPassManager {
    /// Create a new render pass manager
    pub fn new(width: u32, height: u32) -> Self {
        RenderPassManager {
            passes: HashMap::new(),
            width,
            height,
            custom_pass_counter: 0,
        }
    }

    /// Add a render pass
    pub fn add_pass(&mut self, pass_type: RenderPassType) -> RenderPass {
        let pass = RenderPass::new(pass_type, self.width, self.height);
        self.passes.insert(pass_type, pass.clone());
        pass
    }

    /// Get a render pass
    pub fn get_pass(&self, pass_type: RenderPassType) -> Option<&RenderPass> {
        self.passes.get(&pass_type)
    }

    /// Get mutable render pass
    pub fn get_pass_mut(&mut self, pass_type: RenderPassType) -> Option<&mut RenderPass> {
        self.passes.get_mut(&pass_type)
    }

    /// Remove a render pass
    pub fn remove_pass(&mut self, pass_type: RenderPassType) {
        self.passes.remove(&pass_type);
    }

    /// Get all passes
    pub fn get_all_passes(&self) -> Vec<&RenderPass> {
        self.passes.values().collect()
    }

    /// Get enabled passes
    pub fn get_enabled_passes(&self) -> Vec<&RenderPass> {
        self.passes.values().filter(|p| p.enabled).collect()
    }

    /// Pass count
    pub fn pass_count(&self) -> usize {
        self.passes.len()
    }

    /// Add a custom pass
    pub fn add_custom_pass(&mut self) -> RenderPassType {
        self.custom_pass_counter += 1;
        let pass_type = RenderPassType::Custom(self.custom_pass_counter);
        self.add_pass(pass_type);
        pass_type
    }

    /// Enable pass
    pub fn enable_pass(&mut self, pass_type: RenderPassType) {
        if let Some(pass) = self.passes.get_mut(&pass_type) {
            pass.enable();
        }
    }

    /// Disable pass
    pub fn disable_pass(&mut self, pass_type: RenderPassType) {
        if let Some(pass) = self.passes.get_mut(&pass_type) {
            pass.disable();
        }
    }

    /// Create beauty pass from components
    pub fn composite_beauty(&mut self) -> Option<RenderPass> {
        let mut beauty = RenderPass::new(RenderPassType::Beauty, self.width, self.height);

        // Composite: diffuse + specular + emission
        if let Some(diffuse) = self.get_pass(RenderPassType::Diffuse) {
            for (i, pixel) in diffuse.data.iter().enumerate() {
                beauty.data[i] += *pixel;
            }
        }
        if let Some(specular) = self.get_pass(RenderPassType::Specular) {
            for (i, pixel) in specular.data.iter().enumerate() {
                beauty.data[i] += *pixel;
            }
        }
        if let Some(emission) = self.get_pass(RenderPassType::Emission) {
            for (i, pixel) = emission.data.iter().enumerate() {
                beauty.data[i] += *pixel;
            }
        }

        // Add ambient
        if let Some(ambient) = self.get_pass(RenderPassType::Ambient) {
            for (i, pixel) = ambient.data.iter().enumerate() {
                beauty.data[i] += *pixel;
            }
        }

        Some(beauty)
    }

    /// Set all passes to resolution
    pub fn resize(&mut self, new_width: u32, new_height: u32) {
        self.width = new_width;
        self.height = new_height;

        for pass in self.passes.values_mut() {
            *pass = pass.resample(new_width, new_height);
        }
    }

    /// Get resolution
    pub fn resolution(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Clear all passes
    pub fn clear_all(&mut self) {
        for pass in self.passes.values_mut() {
            pass.clear();
        }
    }

    /// Setup standard passes (Beauty, Diffuse, Specular, Normal, Depth, AO, Shadow)
    pub fn setup_standard_passes(&mut self) {
        self.add_pass(RenderPassType::Beauty);
        self.add_pass(RenderPassType::Diffuse);
        self.add_pass(RenderPassType::Specular);
        self.add_pass(RenderPassType::Normal);
        self.add_pass(RenderPassType::Depth);
        self.add_pass(RenderPassType::AmbientOcclusion);
        self.add_pass(RenderPassType::Shadow);
    }

    /// Get total memory usage in bytes (approximate)
    pub fn memory_usage(&self) -> usize {
        self.passes.len() * self.width as usize * self.height as usize * 12 // 3 floats per pixel
    }
}

impl Default for RenderPassManager {
    fn default() -> Self {
        RenderPassManager::new(1920, 1080)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_render_pass_type_name() {
        assert_eq!(RenderPassType::Beauty.name(), "beauty");
        assert_eq!(RenderPassType::Diffuse.name(), "diffuse");
        assert_eq!(RenderPassType::Normal.name(), "normal");
        assert_eq!(RenderPassType::Custom(5).name(), "custom_5");
    }

    #[test]
    fn test_render_pass_creation() {
        let pass = RenderPass::new(RenderPassType::Beauty, 1920, 1080);
        assert_eq!(pass.width, 1920);
        assert_eq!(pass.height, 1080);
        assert!(pass.enabled);
    }

    #[test]
    fn test_render_pass_pixel_count() {
        let pass = RenderPass::new(RenderPassType::Beauty, 100, 100);
        assert_eq!(pass.pixel_count(), 10000);
    }

    #[test]
    fn test_render_pass_get_set_pixel() {
        let mut pass = RenderPass::new(RenderPassType::Beauty, 100, 100);
        let color = Vec3::new(1.0, 0.5, 0.25);
        pass.set_pixel(50, 50, color).unwrap();

        let retrieved = pass.get_pixel(50, 50);
        assert_eq!(retrieved, Some(color));
    }

    #[test]
    fn test_render_pass_set_pixel_out_of_bounds() {
        let mut pass = RenderPass::new(RenderPassType::Beauty, 100, 100);
        assert!(pass.set_pixel(200, 200, Vec3::ONE).is_err());
    }

    #[test]
    fn test_render_pass_fill() {
        let mut pass = RenderPass::new(RenderPassType::Beauty, 10, 10);
        let color = Vec3::new(0.5, 0.5, 0.5);
        pass.fill(color);

        for i in 0..pass.data.len() {
            assert_eq!(pass.data[i], color);
        }
    }

    #[test]
    fn test_render_pass_transform() {
        let mut pass = RenderPass::new(RenderPassType::Beauty, 10, 10);
        pass.fill(Vec3::ONE);
        pass.multiply = 2.0;
        pass.add = 1.0;
        pass.transform_pixels();

        assert_eq!(pass.data[0], Vec3::new(3.0, 3.0, 3.0));
    }

    #[test]
    fn test_render_pass_average_pixel() {
        let mut pass = RenderPass::new(RenderPassType::Beauty, 10, 10);
        pass.fill(Vec3::new(0.5, 0.5, 0.5));

        let avg = pass.average_pixel();
        assert_eq!(avg, Vec3::new(0.5, 0.5, 0.5));
    }

    #[test]
    fn test_render_pass_min_max_pixel() {
        let mut pass = RenderPass::new(RenderPassType::Beauty, 10, 10);
        pass.fill(Vec3::ZERO);
        pass.set_pixel(0, 0, Vec3::ONE).ok();

        let min = pass.min_pixel();
        let max = pass.max_pixel();

        assert_eq!(min, Vec3::ZERO);
        assert_eq!(max, Vec3::ONE);
    }

    #[test]
    fn test_render_pass_enable_disable() {
        let mut pass = RenderPass::new(RenderPassType::Beauty, 100, 100);
        pass.disable();
        assert!(!pass.is_enabled());

        pass.enable();
        assert!(pass.is_enabled());
    }

    #[test]
    fn test_render_pass_clear() {
        let mut pass = RenderPass::new(RenderPassType::Beauty, 10, 10);
        pass.fill(Vec3::ONE);
        pass.clear();

        for pixel in &pass.data {
            assert_eq!(*pixel, Vec3::ZERO);
        }
    }

    #[test]
    fn test_render_pass_resample() {
        let mut pass = RenderPass::new(RenderPassType::Beauty, 100, 100);
        pass.fill(Vec3::new(0.5, 0.5, 0.5));

        let resampled = pass.resample(50, 50);
        assert_eq!(resampled.width, 50);
        assert_eq!(resampled.height, 50);
        assert_eq!(resampled.pixel_count(), 2500);
    }

    #[test]
    fn test_render_pass_manager_creation() {
        let manager = RenderPassManager::new(1920, 1080);
        assert_eq!(manager.pass_count(), 0);
        assert_eq!(manager.resolution(), (1920, 1080));
    }

    #[test]
    fn test_render_pass_manager_add_pass() {
        let mut manager = RenderPassManager::new(1920, 1080);
        manager.add_pass(RenderPassType::Beauty);
        assert_eq!(manager.pass_count(), 1);
    }

    #[test]
    fn test_render_pass_manager_get_pass() {
        let mut manager = RenderPassManager::new(1920, 1080);
        manager.add_pass(RenderPassType::Beauty);

        assert!(manager.get_pass(RenderPassType::Beauty).is_some());
        assert!(manager.get_pass(RenderPassType::Diffuse).is_none());
    }

    #[test]
    fn test_render_pass_manager_remove_pass() {
        let mut manager = RenderPassManager::new(1920, 1080);
        manager.add_pass(RenderPassType::Beauty);
        manager.remove_pass(RenderPassType::Beauty);

        assert_eq!(manager.pass_count(), 0);
    }

    #[test]
    fn test_render_pass_manager_enable_disable() {
        let mut manager = RenderPassManager::new(1920, 1080);
        manager.add_pass(RenderPassType::Beauty);
        manager.disable_pass(RenderPassType::Beauty);

        let pass = manager.get_pass(RenderPassType::Beauty).unwrap();
        assert!(!pass.is_enabled());
    }

    #[test]
    fn test_render_pass_manager_add_custom_pass() {
        let mut manager = RenderPassManager::new(1920, 1080);
        let custom1 = manager.add_custom_pass();
        let custom2 = manager.add_custom_pass();

        assert_ne!(custom1, custom2);
        assert_eq!(manager.pass_count(), 2);
    }

    #[test]
    fn test_render_pass_manager_setup_standard_passes() {
        let mut manager = RenderPassManager::new(1920, 1080);
        manager.setup_standard_passes();

        assert!(manager.pass_count() >= 7);
    }

    #[test]
    fn test_render_pass_manager_resize() {
        let mut manager = RenderPassManager::new(1920, 1080);
        manager.add_pass(RenderPassType::Beauty);
        manager.resize(960, 540);

        assert_eq!(manager.resolution(), (960, 540));
        let pass = manager.get_pass(RenderPassType::Beauty).unwrap();
        assert_eq!(pass.width, 960);
        assert_eq!(pass.height, 540);
    }

    #[test]
    fn test_render_pass_manager_clear_all() {
        let mut manager = RenderPassManager::new(100, 100);
        manager.add_pass(RenderPassType::Beauty);
        manager.add_pass(RenderPassType::Diffuse);

        if let Some(pass) = manager.get_pass_mut(RenderPassType::Beauty) {
            pass.fill(Vec3::ONE);
        }

        manager.clear_all();

        let pass = manager.get_pass(RenderPassType::Beauty).unwrap();
        for pixel in &pass.data {
            assert_eq!(*pixel, Vec3::ZERO);
        }
    }

    #[test]
    fn test_render_pass_manager_memory_usage() {
        let mut manager = RenderPassManager::new(1920, 1080);
        manager.add_pass(RenderPassType::Beauty);

        let memory = manager.memory_usage();
        assert!(memory > 0);
    }

    #[test]
    fn test_render_pass_manager_composite_beauty() {
        let mut manager = RenderPassManager::new(10, 10);
        manager.add_pass(RenderPassType::Diffuse);
        manager.add_pass(RenderPassType::Specular);

        if let Some(pass) = manager.get_pass_mut(RenderPassType::Diffuse) {
            pass.fill(Vec3::new(0.5, 0.5, 0.5));
        }

        let beauty = manager.composite_beauty();
        assert!(beauty.is_some());
    }

    #[test]
    fn test_render_pass_linear_flag() {
        let depth_pass = RenderPass::new(RenderPassType::Depth, 100, 100);
        assert!(depth_pass.linear);

        let beauty_pass = RenderPass::new(RenderPassType::Beauty, 100, 100);
        assert!(!beauty_pass.linear);
    }

    #[test]
    fn test_render_pass_composite_over() {
        let mut bg = RenderPass::new(RenderPassType::Beauty, 10, 10);
        bg.fill(Vec3::new(0.0, 0.0, 1.0));

        let mut fg = RenderPass::new(RenderPassType::Beauty, 10, 10);
        fg.fill(Vec3::new(1.0, 0.0, 0.0));

        let result = fg.composite_over(&bg);
        assert!(!result.data.is_empty());
    }

    #[test]
    fn test_render_pass_manager_get_all_passes() {
        let mut manager = RenderPassManager::new(100, 100);
        manager.add_pass(RenderPassType::Beauty);
        manager.add_pass(RenderPassType::Diffuse);
        manager.add_pass(RenderPassType::Specular);

        let all = manager.get_all_passes();
        assert_eq!(all.len(), 3);
    }

    #[test]
    fn test_render_pass_manager_get_enabled_passes() {
        let mut manager = RenderPassManager::new(100, 100);
        manager.add_pass(RenderPassType::Beauty);
        manager.add_pass(RenderPassType::Diffuse);
        manager.disable_pass(RenderPassType::Diffuse);

        let enabled = manager.get_enabled_passes();
        assert_eq!(enabled.len(), 1);
    }
}
