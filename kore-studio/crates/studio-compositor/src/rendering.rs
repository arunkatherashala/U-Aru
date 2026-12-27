//! Render pipeline with multi-pass rendering and AOV support.
//!
//! Provides render target management, AOV (Arbitrary Output Variable) handling,
//! denoiser integration hooks, and EXR sequence rendering capabilities.

use crate::comp_editor::PixelValue;
use std::collections::HashMap;

/// Types of Arbitrary Output Variables (AOVs) for rendering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AovType {
    // Beauty passes
    Beauty,
    Diffuse,
    Specular,

    // Geometry data
    Normal,
    Depth,
    Uv,
    ObjectId,
    MaterialId,

    // Lighting
    AmbientOcclusion,
    Direct,
    Indirect,
    Emission,

    // Material properties
    Position,
    Albedo,
    Roughness,
    Metallic,

    // Custom
    Custom(u32),
}

impl AovType {
    pub fn name(&self) -> &str {
        match self {
            AovType::Beauty => "beauty",
            AovType::Diffuse => "diffuse",
            AovType::Specular => "specular",
            AovType::Normal => "normal",
            AovType::Depth => "depth",
            AovType::Uv => "uv",
            AovType::ObjectId => "objectId",
            AovType::MaterialId => "materialId",
            AovType::AmbientOcclusion => "ao",
            AovType::Direct => "direct",
            AovType::Indirect => "indirect",
            AovType::Emission => "emission",
            AovType::Position => "position",
            AovType::Albedo => "albedo",
            AovType::Roughness => "roughness",
            AovType::Metallic => "metallic",
            AovType::Custom(_id) => "custom",
        }
    }
}

/// A single AOV buffer (arbitrary output variable).
#[derive(Debug, Clone)]
pub struct AovBuffer {
    pub aov_type: AovType,
    pub width: u32,
    pub height: u32,
    pub data: Vec<PixelValue>,
}

impl AovBuffer {
    /// Create a new AOV buffer.
    pub fn new(aov_type: AovType, width: u32, height: u32) -> Self {
        let size = (width * height) as usize;
        Self {
            aov_type,
            width,
            height,
            data: vec![PixelValue::new(0.0, 0.0, 0.0, 0.0); size],
        }
    }

    /// Get pixel at coordinate.
    pub fn get(&self, x: u32, y: u32) -> Option<PixelValue> {
        if x < self.width && y < self.height {
            Some(self.data[(y * self.width + x) as usize])
        } else {
            None
        }
    }

    /// Set pixel at coordinate.
    pub fn set(&mut self, x: u32, y: u32, pixel: PixelValue) -> bool {
        if x < self.width && y < self.height {
            self.data[(y * self.width + x) as usize] = pixel;
            true
        } else {
            false
        }
    }

    /// Fill buffer with a constant value.
    pub fn fill(&mut self, pixel: PixelValue) {
        for data_pixel in &mut self.data {
            *data_pixel = pixel;
        }
    }

    /// Get buffer size in bytes (for memory tracking).
    pub fn size_bytes(&self) -> usize {
        self.data.len() * std::mem::size_of::<PixelValue>()
    }
}

/// Render target containing multiple AOV buffers.
pub struct RenderTarget {
    aovs: HashMap<AovType, AovBuffer>,
    width: u32,
    height: u32,
}

impl RenderTarget {
    /// Create a new render target.
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            aovs: HashMap::new(),
            width,
            height,
        }
    }

    /// Add an AOV to this render target.
    pub fn add_aov(&mut self, aov_type: AovType) -> &mut AovBuffer {
        self.aovs
            .entry(aov_type)
            .or_insert_with(|| AovBuffer::new(aov_type, self.width, self.height))
    }

    /// Remove an AOV from this render target.
    pub fn remove_aov(&mut self, aov_type: AovType) -> Option<AovBuffer> {
        self.aovs.remove(&aov_type)
    }

    /// Get an AOV buffer (immutable).
    pub fn get_aov(&self, aov_type: AovType) -> Option<&AovBuffer> {
        self.aovs.get(&aov_type)
    }

    /// Get an AOV buffer (mutable).
    pub fn get_aov_mut(&mut self, aov_type: AovType) -> Option<&mut AovBuffer> {
        self.aovs.get_mut(&aov_type)
    }

    /// Check if an AOV exists.
    pub fn has_aov(&self, aov_type: AovType) -> bool {
        self.aovs.contains_key(&aov_type)
    }

    /// Get all AOV types in this target.
    pub fn aov_types(&self) -> Vec<AovType> {
        self.aovs.keys().copied().collect()
    }

    /// Get width.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Get height.
    pub fn height(&self) -> u32 {
        self.height
    }

    /// Total memory used by all AOVs.
    pub fn memory_usage(&self) -> usize {
        self.aovs.values().map(|aov| aov.size_bytes()).sum()
    }
}

/// Denoiser hook for integration.
pub trait DenoiserHook: Send + Sync {
    /// Apply denoising to the render target.
    fn denoise(&self, target: &mut RenderTarget);
}

/// No-op denoiser (passes through unchanged).
pub struct NoOpDenoiser;

impl DenoiserHook for NoOpDenoiser {
    fn denoise(&self, _target: &mut RenderTarget) {}
}

/// Render pass configuration.
pub struct RenderPass {
    pub name: String,
    pub aovs: Vec<AovType>,
    pub samples: u32,
}

impl RenderPass {
    pub fn new(name: String, aovs: Vec<AovType>, samples: u32) -> Self {
        Self { name, aovs, samples }
    }
}

/// Multi-pass renderer for EXR sequences.
pub struct MultiPassRenderer {
    passes: Vec<RenderPass>,
    current_frame: u32,
    denoiser: Option<Box<dyn DenoiserHook>>,
}

impl MultiPassRenderer {
    /// Create a new multi-pass renderer.
    pub fn new() -> Self {
        Self {
            passes: Vec::new(),
            current_frame: 0,
            denoiser: None,
        }
    }

    /// Add a render pass.
    pub fn add_pass(&mut self, pass: RenderPass) {
        self.passes.push(pass);
    }

    /// Set the denoiser hook.
    pub fn set_denoiser(&mut self, denoiser: Box<dyn DenoiserHook>) {
        self.denoiser = Some(denoiser);
    }

    /// Set current frame for sequence rendering.
    pub fn set_frame(&mut self, frame: u32) {
        self.current_frame = frame;
    }

    /// Get current frame.
    pub fn frame(&self) -> u32 {
        self.current_frame
    }

    /// Get all render passes.
    pub fn passes(&self) -> &[RenderPass] {
        &self.passes
    }

    /// Render a frame with all passes.
    pub fn render(&self, width: u32, height: u32) -> RenderTarget {
        let mut target = RenderTarget::new(width, height);

        // Add all AOVs from all passes
        for pass in &self.passes {
            for aov_type in &pass.aovs {
                target.add_aov(*aov_type);
            }
        }

        target
    }

    /// Apply denoising to render target if denoiser is set.
    pub fn apply_denoising(&self, target: &mut RenderTarget) {
        if let Some(denoiser) = &self.denoiser {
            denoiser.denoise(target);
        }
    }

    /// Export to EXR sequence (placeholder for I/O).
    pub fn export_exr(&self, _target: &RenderTarget, _path: &str) -> std::io::Result<()> {
        // In a full implementation, this would write EXR files
        Ok(())
    }
}

impl Default for MultiPassRenderer {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_aov_type_names() {
        assert_eq!(AovType::Beauty.name(), "beauty");
        assert_eq!(AovType::Depth.name(), "depth");
        assert_eq!(AovType::Normal.name(), "normal");
    }

    #[test]
    fn test_aov_buffer_creation() {
        let buffer = AovBuffer::new(AovType::Beauty, 1024, 1024);
        assert_eq!(buffer.width, 1024);
        assert_eq!(buffer.height, 1024);
        assert_eq!(buffer.data.len(), 1024 * 1024);
    }

    #[test]
    fn test_aov_buffer_get_set() {
        let mut buffer = AovBuffer::new(AovType::Beauty, 10, 10);
        let pixel = PixelValue::new(0.5, 0.5, 0.5, 1.0);

        assert!(buffer.set(0, 0, pixel));
        assert_eq!(buffer.get(0, 0), Some(pixel));
    }

    #[test]
    fn test_aov_buffer_out_of_bounds() {
        let buffer = AovBuffer::new(AovType::Beauty, 10, 10);
        assert_eq!(buffer.get(100, 100), None);
    }

    #[test]
    fn test_aov_buffer_fill() {
        let mut buffer = AovBuffer::new(AovType::Beauty, 10, 10);
        let pixel = PixelValue::new(1.0, 1.0, 1.0, 1.0);
        buffer.fill(pixel);

        for i in 0..10 {
            for j in 0..10 {
                assert_eq!(buffer.get(i, j), Some(pixel));
            }
        }
    }

    #[test]
    fn test_aov_buffer_size_bytes() {
        let buffer = AovBuffer::new(AovType::Beauty, 100, 100);
        let size = buffer.size_bytes();
        assert_eq!(size, 100 * 100 * std::mem::size_of::<PixelValue>());
    }

    #[test]
    fn test_render_target_creation() {
        let target = RenderTarget::new(1024, 1024);
        assert_eq!(target.width(), 1024);
        assert_eq!(target.height(), 1024);
        assert_eq!(target.aov_types().len(), 0);
    }

    #[test]
    fn test_render_target_add_aov() {
        let mut target = RenderTarget::new(512, 512);
        target.add_aov(AovType::Beauty);
        target.add_aov(AovType::Depth);

        assert!(target.has_aov(AovType::Beauty));
        assert!(target.has_aov(AovType::Depth));
        assert_eq!(target.aov_types().len(), 2);
    }

    #[test]
    fn test_render_target_remove_aov() {
        let mut target = RenderTarget::new(512, 512);
        target.add_aov(AovType::Beauty);

        let removed = target.remove_aov(AovType::Beauty);
        assert!(removed.is_some());
        assert!(!target.has_aov(AovType::Beauty));
    }

    #[test]
    fn test_render_target_get_aov() {
        let mut target = RenderTarget::new(512, 512);
        let beauty = target.add_aov(AovType::Beauty);
        beauty.fill(PixelValue::new(0.5, 0.5, 0.5, 1.0));

        let retrieved = target.get_aov(AovType::Beauty).unwrap();
        assert_eq!(retrieved.width, 512);
        assert_eq!(retrieved.height, 512);
    }

    #[test]
    fn test_render_target_memory_usage() {
        let mut target = RenderTarget::new(100, 100);
        target.add_aov(AovType::Beauty);
        target.add_aov(AovType::Depth);

        let memory = target.memory_usage();
        assert!(memory > 0);
    }

    #[test]
    fn test_render_pass_creation() {
        let pass = RenderPass::new(
            "beauty".to_string(),
            vec![AovType::Beauty, AovType::Diffuse],
            256,
        );
        assert_eq!(pass.name, "beauty");
        assert_eq!(pass.aovs.len(), 2);
        assert_eq!(pass.samples, 256);
    }

    #[test]
    fn test_multi_pass_renderer_creation() {
        let renderer = MultiPassRenderer::new();
        assert_eq!(renderer.frame(), 0);
        assert_eq!(renderer.passes().len(), 0);
    }

    #[test]
    fn test_multi_pass_renderer_add_pass() {
        let mut renderer = MultiPassRenderer::new();
        let pass = RenderPass::new(
            "beauty".to_string(),
            vec![AovType::Beauty],
            256,
        );
        renderer.add_pass(pass);

        assert_eq!(renderer.passes().len(), 1);
    }

    #[test]
    fn test_multi_pass_renderer_set_frame() {
        let mut renderer = MultiPassRenderer::new();
        renderer.set_frame(42);
        assert_eq!(renderer.frame(), 42);
    }

    #[test]
    fn test_multi_pass_renderer_render() {
        let mut renderer = MultiPassRenderer::new();
        let pass = RenderPass::new(
            "beauty".to_string(),
            vec![AovType::Beauty, AovType::Depth],
            128,
        );
        renderer.add_pass(pass);

        let target = renderer.render(512, 512);
        assert_eq!(target.width(), 512);
        assert_eq!(target.height(), 512);
        assert!(target.has_aov(AovType::Beauty));
        assert!(target.has_aov(AovType::Depth));
    }

    #[test]
    fn test_no_op_denoiser() {
        let mut target = RenderTarget::new(100, 100);
        target.add_aov(AovType::Beauty);
        let beauty = target.get_aov_mut(AovType::Beauty).unwrap();
        beauty.fill(PixelValue::new(0.5, 0.5, 0.5, 1.0));

        let denoiser = NoOpDenoiser;
        denoiser.denoise(&mut target);

        // Should be unchanged
        let beauty = target.get_aov(AovType::Beauty).unwrap();
        assert_eq!(beauty.get(0, 0), Some(PixelValue::new(0.5, 0.5, 0.5, 1.0)));
    }

    #[test]
    fn test_multi_pass_renderer_set_denoiser() {
        let mut renderer = MultiPassRenderer::new();
        let denoiser = Box::new(NoOpDenoiser);
        renderer.set_denoiser(denoiser);
        // Should not panic
    }

    #[test]
    fn test_render_target_multiple_aovs() {
        let mut target = RenderTarget::new(256, 256);

        let aov_types = vec![
            AovType::Beauty,
            AovType::Diffuse,
            AovType::Specular,
            AovType::Normal,
            AovType::Depth,
        ];

        for aov_type in aov_types {
            target.add_aov(aov_type);
        }

        assert_eq!(target.aov_types().len(), 5);
    }

    #[test]
    fn test_aov_buffer_large_resolution() {
        let buffer = AovBuffer::new(AovType::Beauty, 4096, 2160);
        assert_eq!(buffer.data.len(), 4096 * 2160);
    }

    #[test]
    fn test_render_pass_multiple_aovs() {
        let aovs = vec![
            AovType::Beauty,
            AovType::Diffuse,
            AovType::Specular,
            AovType::Normal,
            AovType::Depth,
            AovType::AmbientOcclusion,
        ];

        let pass = RenderPass::new("full".to_string(), aovs, 1024);
        assert_eq!(pass.aovs.len(), 6);
    }
}
