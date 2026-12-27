//! Real-Time Preview System
//!
//! This module provides real-time viewport shading, progressive rendering,
//! and stereo/VR support for virtual production previews.

use std::collections::HashMap;

/// Viewport shader configuration
#[derive(Debug, Clone)]
pub struct ViewportShader {
    pub shader_id: String,
    pub shader_name: String,
    pub parameters: HashMap<String, f32>,
    pub enabled: bool,
    pub intensity: f32,
}

impl ViewportShader {
    /// Create new viewport shader
    pub fn new(shader_id: String, shader_name: String) -> Self {
        ViewportShader {
            shader_id,
            shader_name,
            parameters: HashMap::new(),
            enabled: true,
            intensity: 1.0,
        }
    }

    /// Set shader parameter
    pub fn set_parameter(&mut self, name: String, value: f32) {
        self.parameters.insert(name, value);
    }

    /// Get shader parameter
    pub fn get_parameter(&self, name: &str) -> Option<f32> {
        self.parameters.get(name).copied()
    }

    /// Enable/disable shader
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    /// Set shader intensity
    pub fn set_intensity(&mut self, intensity: f32) {
        self.intensity = intensity.max(0.0).min(1.0);
    }

    /// Get parameter count
    pub fn parameter_count(&self) -> usize {
        self.parameters.len()
    }
}

/// Interactive viewport preview
pub struct InteractivePreview {
    pub preview_id: String,
    pub viewport_width: u32,
    pub viewport_height: u32,
    pub shaders: Vec<ViewportShader>,
    pub background_color: [f32; 4],
    pub exposure: f32,
    pub gamma: f32,
    pub show_wireframe: bool,
    pub show_normals: bool,
}

impl InteractivePreview {
    /// Create new interactive preview
    pub fn new(preview_id: String, width: u32, height: u32) -> Self {
        InteractivePreview {
            preview_id,
            viewport_width: width,
            viewport_height: height,
            shaders: Vec::new(),
            background_color: [0.5, 0.5, 0.5, 1.0],
            exposure: 1.0,
            gamma: 2.2,
            show_wireframe: false,
            show_normals: false,
        }
    }

    /// Add viewport shader
    pub fn add_shader(&mut self, shader: ViewportShader) {
        self.shaders.push(shader);
    }

    /// Remove shader by ID
    pub fn remove_shader(&mut self, shader_id: &str) {
        self.shaders.retain(|s| s.shader_id != shader_id);
    }

    /// Get shader count
    pub fn shader_count(&self) -> usize {
        self.shaders.len()
    }

    /// Set background color
    pub fn set_background_color(&mut self, color: [f32; 4]) {
        self.background_color = color;
    }

    /// Set exposure
    pub fn set_exposure(&mut self, exposure: f32) {
        self.exposure = exposure.max(0.1).min(10.0);
    }

    /// Set gamma correction
    pub fn set_gamma(&mut self, gamma: f32) {
        self.gamma = gamma.max(1.0).min(3.0);
    }

    /// Get aspect ratio
    pub fn get_aspect_ratio(&self) -> f32 {
        if self.viewport_height == 0 {
            1.0
        } else {
            self.viewport_width as f32 / self.viewport_height as f32
        }
    }

    /// Toggle wireframe
    pub fn toggle_wireframe(&mut self) {
        self.show_wireframe = !self.show_wireframe;
    }

    /// Toggle normals display
    pub fn toggle_normals(&mut self) {
        self.show_normals = !self.show_normals;
    }

    /// Apply color correction
    pub fn apply_color_correction(&self, color: [f32; 3]) -> [f32; 3] {
        [
            color[0].powf(1.0 / self.gamma) * self.exposure,
            color[1].powf(1.0 / self.gamma) * self.exposure,
            color[2].powf(1.0 / self.gamma) * self.exposure,
        ]
    }
}

/// Stereo rendering mode
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StereoMode {
    Mono,
    SideBySide,
    TopBottom,
    Interlaced,
    Anaglyph,
}

impl StereoMode {
    /// Get IPD offset (inter-pupillary distance)
    pub fn ipd_offset(&self) -> f32 {
        match self {
            StereoMode::Mono => 0.0,
            StereoMode::SideBySide => 0.06,
            StereoMode::TopBottom => 0.06,
            StereoMode::Interlaced => 0.06,
            StereoMode::Anaglyph => 0.06,
        }
    }

    /// Get convergence distance
    pub fn convergence_distance(&self) -> f32 {
        match self {
            StereoMode::Mono => 0.0,
            _ => 2.0,
        }
    }

    /// Check if stereo
    pub fn is_stereo(&self) -> bool {
        *self != StereoMode::Mono
    }
}

/// Progressive rendering configuration
pub struct ProgressiveRenderer {
    pub renderer_id: String,
    pub current_sample: u32,
    pub target_samples: u32,
    pub sample_buffer: Vec<[f32; 3]>,
    pub is_rendering: bool,
    pub denoise_enabled: bool,
}

impl ProgressiveRenderer {
    /// Create new progressive renderer
    pub fn new(renderer_id: String, pixel_count: u32, target_samples: u32) -> Self {
        ProgressiveRenderer {
            renderer_id,
            current_sample: 0,
            target_samples,
            sample_buffer: vec![[0.0, 0.0, 0.0]; pixel_count as usize],
            is_rendering: false,
            denoise_enabled: true,
        }
    }

    /// Start progressive render
    pub fn start_render(&mut self) {
        self.is_rendering = true;
        self.current_sample = 0;
        self.sample_buffer.fill([0.0, 0.0, 0.0]);
    }

    /// Complete render sample
    pub fn complete_sample(&mut self, samples: &[[f32; 3]]) {
        if !self.is_rendering {
            return;
        }

        if samples.len() > self.sample_buffer.len() {
            return;
        }

        // Accumulate samples
        for (i, sample) in samples.iter().enumerate() {
            self.sample_buffer[i][0] += sample[0];
            self.sample_buffer[i][1] += sample[1];
            self.sample_buffer[i][2] += sample[2];
        }

        self.current_sample += 1;

        if self.current_sample >= self.target_samples {
            self.is_rendering = false;
        }
    }

    /// Get current render progress
    pub fn get_progress(&self) -> f32 {
        if self.target_samples == 0 {
            0.0
        } else {
            (self.current_sample as f32 / self.target_samples as f32).min(1.0)
        }
    }

    /// Get averaged result
    pub fn get_averaged_result(&self) -> Vec<[f32; 3]> {
        let divisor = (self.current_sample as f32).max(1.0);
        self.sample_buffer.iter()
            .map(|s| [s[0] / divisor, s[1] / divisor, s[2] / divisor])
            .collect()
    }

    /// Enable/disable denoising
    pub fn set_denoise(&mut self, enabled: bool) {
        self.denoise_enabled = enabled;
    }

    /// Is rendering complete
    pub fn is_complete(&self) -> bool {
        !self.is_rendering && self.current_sample > 0
    }

    /// Reset renderer
    pub fn reset(&mut self) {
        self.current_sample = 0;
        self.is_rendering = false;
        self.sample_buffer.fill([0.0, 0.0, 0.0]);
    }
}

/// Real-time preview renderer
pub fn render(
    preview: &InteractivePreview,
    stereo_mode: StereoMode,
) -> RenderResult {
    let mut result = RenderResult::new(preview.viewport_width, preview.viewport_height);

    // Calculate eye offset for stereo
    let ipd = stereo_mode.ipd_offset();

    // Set up render parameters
    result.stereo_mode = stereo_mode;
    result.shader_count = preview.shader_count() as u32;
    result.background_color = preview.background_color;

    // Calculate render time estimate
    let base_time = 10.0;
    let shader_overhead = preview.shader_count() as f32 * 0.5;
    let resolution_factor = (preview.viewport_width as f32 * preview.viewport_height as f32) / 2073600.0; // 1080p baseline

    result.render_time_ms = base_time + shader_overhead * resolution_factor;
    result.is_stereo = stereo_mode.is_stereo();

    result
}

/// Result of rendering
#[derive(Debug, Clone)]
pub struct RenderResult {
    pub width: u32,
    pub height: u32,
    pub stereo_mode: StereoMode,
    pub shader_count: u32,
    pub background_color: [f32; 4],
    pub render_time_ms: f32,
    pub is_stereo: bool,
}

impl RenderResult {
    /// Create new render result
    pub fn new(width: u32, height: u32) -> Self {
        RenderResult {
            width,
            height,
            stereo_mode: StereoMode::Mono,
            shader_count: 0,
            background_color: [0.5, 0.5, 0.5, 1.0],
            render_time_ms: 0.0,
            is_stereo: false,
        }
    }

    /// Get pixel count
    pub fn pixel_count(&self) -> u32 {
        self.width * self.height
    }

    /// Get aspect ratio
    pub fn aspect_ratio(&self) -> f32 {
        if self.height == 0 {
            1.0
        } else {
            self.width as f32 / self.height as f32
        }
    }

    /// Calculate pixels per millisecond
    pub fn pixels_per_ms(&self) -> f32 {
        if self.render_time_ms > 0.0 {
            self.pixel_count() as f32 / self.render_time_ms
        } else {
            0.0
        }
    }

    /// Check if meets target FPS
    pub fn meets_fps_target(&self, target_fps: f32) -> bool {
        let target_frame_time = 1000.0 / target_fps;
        self.render_time_ms < target_frame_time
    }

    /// Add shader to result
    pub fn add_shader(&mut self) {
        self.shader_count += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_viewport_shader_creation() {
        let shader = ViewportShader::new("shader_1".to_string(), "Bloom".to_string());
        assert_eq!(shader.shader_id, "shader_1");
        assert_eq!(shader.shader_name, "Bloom");
        assert!(shader.enabled);
    }

    #[test]
    fn test_viewport_shader_set_parameter() {
        let mut shader = ViewportShader::new("shader_1".to_string(), "Bloom".to_string());
        shader.set_parameter("threshold".to_string(), 0.8);
        assert_eq!(shader.get_parameter("threshold"), Some(0.8));
    }

    #[test]
    fn test_viewport_shader_intensity() {
        let mut shader = ViewportShader::new("shader_1".to_string(), "Bloom".to_string());
        shader.set_intensity(0.5);
        assert_eq!(shader.intensity, 0.5);
    }

    #[test]
    fn test_viewport_shader_intensity_clamped() {
        let mut shader = ViewportShader::new("shader_1".to_string(), "Bloom".to_string());
        shader.set_intensity(1.5);
        assert_eq!(shader.intensity, 1.0);
    }

    #[test]
    fn test_interactive_preview_creation() {
        let preview = InteractivePreview::new("preview_1".to_string(), 1920, 1080);
        assert_eq!(preview.viewport_width, 1920);
        assert_eq!(preview.viewport_height, 1080);
    }

    #[test]
    fn test_interactive_preview_add_shader() {
        let mut preview = InteractivePreview::new("preview_1".to_string(), 1920, 1080);
        let shader = ViewportShader::new("shader_1".to_string(), "Bloom".to_string());
        preview.add_shader(shader);
        assert_eq!(preview.shader_count(), 1);
    }

    #[test]
    fn test_interactive_preview_remove_shader() {
        let mut preview = InteractivePreview::new("preview_1".to_string(), 1920, 1080);
        let shader = ViewportShader::new("shader_1".to_string(), "Bloom".to_string());
        preview.add_shader(shader);
        preview.remove_shader("shader_1");
        assert_eq!(preview.shader_count(), 0);
    }

    #[test]
    fn test_interactive_preview_aspect_ratio() {
        let preview = InteractivePreview::new("preview_1".to_string(), 1920, 1080);
        let ratio = preview.get_aspect_ratio();
        assert!((ratio - 1.777).abs() < 0.01);
    }

    #[test]
    fn test_interactive_preview_toggle_wireframe() {
        let mut preview = InteractivePreview::new("preview_1".to_string(), 1920, 1080);
        assert!(!preview.show_wireframe);
        preview.toggle_wireframe();
        assert!(preview.show_wireframe);
    }

    #[test]
    fn test_interactive_preview_toggle_normals() {
        let mut preview = InteractivePreview::new("preview_1".to_string(), 1920, 1080);
        assert!(!preview.show_normals);
        preview.toggle_normals();
        assert!(preview.show_normals);
    }

    #[test]
    fn test_interactive_preview_color_correction() {
        let preview = InteractivePreview::new("preview_1".to_string(), 1920, 1080);
        let corrected = preview.apply_color_correction([0.5, 0.5, 0.5]);
        assert!(corrected[0] > 0.0);
    }

    #[test]
    fn test_stereo_mode_mono_no_offset() {
        assert_eq!(StereoMode::Mono.ipd_offset(), 0.0);
    }

    #[test]
    fn test_stereo_mode_sidebyside() {
        assert!(StereoMode::SideBySide.ipd_offset() > 0.0);
        assert!(StereoMode::SideBySide.is_stereo());
    }

    #[test]
    fn test_stereo_mode_topbottom() {
        assert!(StereoMode::TopBottom.ipd_offset() > 0.0);
        assert!(StereoMode::TopBottom.is_stereo());
    }

    #[test]
    fn test_stereo_mode_mono_not_stereo() {
        assert!(!StereoMode::Mono.is_stereo());
    }

    #[test]
    fn test_progressive_renderer_creation() {
        let renderer = ProgressiveRenderer::new("renderer_1".to_string(), 1000, 64);
        assert_eq!(renderer.current_sample, 0);
        assert_eq!(renderer.target_samples, 64);
    }

    #[test]
    fn test_progressive_renderer_start() {
        let mut renderer = ProgressiveRenderer::new("renderer_1".to_string(), 10, 64);
        renderer.start_render();
        assert!(renderer.is_rendering);
        assert_eq!(renderer.current_sample, 0);
    }

    #[test]
    fn test_progressive_renderer_progress() {
        let mut renderer = ProgressiveRenderer::new("renderer_1".to_string(), 10, 64);
        renderer.start_render();
        assert_eq!(renderer.get_progress(), 0.0);
        renderer.current_sample = 32;
        assert_eq!(renderer.get_progress(), 0.5);
    }

    #[test]
    fn test_progressive_renderer_complete_sample() {
        let mut renderer = ProgressiveRenderer::new("renderer_1".to_string(), 2, 2);
        renderer.start_render();
        let samples = vec![[1.0, 1.0, 1.0], [2.0, 2.0, 2.0]];
        renderer.complete_sample(&samples);
        assert_eq!(renderer.current_sample, 1);
    }

    #[test]
    fn test_progressive_renderer_averaged_result() {
        let mut renderer = ProgressiveRenderer::new("renderer_1".to_string(), 2, 1);
        renderer.start_render();
        let samples = vec![[2.0, 2.0, 2.0], [4.0, 4.0, 4.0]];
        renderer.complete_sample(&samples);
        let result = renderer.get_averaged_result();
        assert_eq!(result[0], [2.0, 2.0, 2.0]);
    }

    #[test]
    fn test_progressive_renderer_denoise() {
        let mut renderer = ProgressiveRenderer::new("renderer_1".to_string(), 10, 64);
        assert!(renderer.denoise_enabled);
        renderer.set_denoise(false);
        assert!(!renderer.denoise_enabled);
    }

    #[test]
    fn test_progressive_renderer_is_complete() {
        let mut renderer = ProgressiveRenderer::new("renderer_1".to_string(), 10, 1);
        renderer.start_render();
        assert!(!renderer.is_complete());
        let samples = vec![[1.0; 3]; 10];
        renderer.complete_sample(&samples);
        assert!(renderer.is_complete());
    }

    #[test]
    fn test_progressive_renderer_reset() {
        let mut renderer = ProgressiveRenderer::new("renderer_1".to_string(), 10, 64);
        renderer.current_sample = 32;
        renderer.reset();
        assert_eq!(renderer.current_sample, 0);
        assert!(!renderer.is_rendering);
    }

    #[test]
    fn test_render_result_creation() {
        let result = RenderResult::new(1920, 1080);
        assert_eq!(result.width, 1920);
        assert_eq!(result.height, 1080);
    }

    #[test]
    fn test_render_result_pixel_count() {
        let result = RenderResult::new(1920, 1080);
        assert_eq!(result.pixel_count(), 1920 * 1080);
    }

    #[test]
    fn test_render_result_aspect_ratio() {
        let result = RenderResult::new(1920, 1080);
        let ratio = result.aspect_ratio();
        assert!((ratio - 1.777).abs() < 0.01);
    }

    #[test]
    fn test_render_result_pixels_per_ms() {
        let mut result = RenderResult::new(1920, 1080);
        result.render_time_ms = 10.0;
        let ppm = result.pixels_per_ms();
        assert!(ppm > 0.0);
    }

    #[test]
    fn test_render_result_meets_fps_target() {
        let mut result = RenderResult::new(1920, 1080);
        result.render_time_ms = 8.0; // ~125fps
        assert!(result.meets_fps_target(60.0));
    }

    #[test]
    fn test_render() {
        let preview = InteractivePreview::new("preview_1".to_string(), 1920, 1080);
        let result = render(&preview, StereoMode::Mono);
        assert!(!result.is_stereo);
        assert_eq!(result.width, 1920);
    }

    #[test]
    fn test_render_stereo() {
        let preview = InteractivePreview::new("preview_1".to_string(), 1920, 1080);
        let result = render(&preview, StereoMode::SideBySide);
        assert!(result.is_stereo);
    }
}
