//! Rendering Performance Optimization
//!
//! This module handles LOD management, texture optimization, shader complexity analysis,
//! and render time prediction for virtual production efficiency.

use std::collections::HashMap;

/// Level of detail configuration
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LODLevel {
    Ultra,
    High,
    Medium,
    Low,
    VeryLow,
}

impl LODLevel {
    /// Get quality factor (0.0 to 1.0)
    pub fn quality_factor(&self) -> f32 {
        match self {
            LODLevel::Ultra => 1.0,
            LODLevel::High => 0.8,
            LODLevel::Medium => 0.6,
            LODLevel::Low => 0.4,
            LODLevel::VeryLow => 0.2,
        }
    }

    /// Get vertex reduction factor
    pub fn vertex_reduction(&self) -> f32 {
        match self {
            LODLevel::Ultra => 1.0,
            LODLevel::High => 0.75,
            LODLevel::Medium => 0.5,
            LODLevel::Low => 0.25,
            LODLevel::VeryLow => 0.1,
        }
    }

    /// Get render cost factor
    pub fn render_cost(&self) -> f32 {
        1.0 / self.quality_factor()
    }
}

/// LOD model representation
#[derive(Debug, Clone)]
pub struct LODModel {
    pub id: String,
    pub name: String,
    pub lod_levels: HashMap<LODLevel, LODData>,
    pub current_lod: LODLevel,
}

#[derive(Debug, Clone)]
pub struct LODData {
    pub vertex_count: u32,
    pub triangle_count: u32,
    pub memory_bytes: u32,
}

impl LODModel {
    /// Create new LOD model
    pub fn new(id: String, name: String, vertex_count: u32, triangle_count: u32) -> Self {
        let mut model = LODModel {
            id,
            name,
            lod_levels: HashMap::new(),
            current_lod: LODLevel::High,
        };

        // Create LOD levels
        for lod in &[LODLevel::Ultra, LODLevel::High, LODLevel::Medium, LODLevel::Low, LODLevel::VeryLow] {
            let reduction = lod.vertex_reduction();
            model.lod_levels.insert(*lod, LODData {
                vertex_count: (vertex_count as f32 * reduction) as u32,
                triangle_count: (triangle_count as f32 * reduction) as u32,
                memory_bytes: (vertex_count as f32 * 20.0 * reduction) as u32,
            });
        }

        model
    }

    /// Set target LOD level
    pub fn set_lod(&mut self, level: LODLevel) {
        self.current_lod = level;
    }

    /// Get current LOD data
    pub fn get_current_lod_data(&self) -> Option<&LODData> {
        self.lod_levels.get(&self.current_lod)
    }

    /// Auto-select LOD based on distance
    pub fn auto_select_lod(&mut self, distance: f32) {
        let lod = if distance < 10.0 {
            LODLevel::Ultra
        } else if distance < 25.0 {
            LODLevel::High
        } else if distance < 50.0 {
            LODLevel::Medium
        } else if distance < 100.0 {
            LODLevel::Low
        } else {
            LODLevel::VeryLow
        };
        self.set_lod(lod);
    }

    /// Get memory savings compared to Ultra
    pub fn get_memory_savings(&self) -> f32 {
        let ultra_memory = self.lod_levels.get(&LODLevel::Ultra).map(|d| d.memory_bytes).unwrap_or(0);
        let current_memory = self.lod_levels.get(&self.current_lod).map(|d| d.memory_bytes).unwrap_or(0);

        if ultra_memory == 0 {
            0.0
        } else {
            ((ultra_memory - current_memory) as f32 / ultra_memory as f32) * 100.0
        }
    }
}

/// LOD manager for scene
pub struct LODManager {
    pub models: Vec<LODModel>,
    pub auto_lod_enabled: bool,
    pub target_frame_time_ms: f32,
}

impl LODManager {
    /// Create new LOD manager
    pub fn new(target_frame_time_ms: f32) -> Self {
        LODManager {
            models: Vec::new(),
            auto_lod_enabled: false,
            target_frame_time_ms,
        }
    }

    /// Add model
    pub fn add_model(&mut self, model: LODModel) {
        self.models.push(model);
    }

    /// Enable auto LOD
    pub fn enable_auto_lod(&mut self) {
        self.auto_lod_enabled = true;
    }

    /// Update LODs based on camera distance
    pub fn update_lods(&mut self, camera_positions: &[[f32; 3]]) {
        if !self.auto_lod_enabled {
            return;
        }

        for model in &mut self.models {
            if let Some(cam_pos) = camera_positions.first() {
                // Find the minimum distance to any LOD data position (simplified)
                let distance = 50.0; // Placeholder
                model.auto_select_lod(distance);
            }
        }
    }

    /// Get total vertex count
    pub fn get_total_vertex_count(&self) -> u32 {
        self.models.iter()
            .filter_map(|m| m.get_current_lod_data())
            .map(|d| d.vertex_count)
            .sum()
    }

    /// Get total memory usage
    pub fn get_total_memory_bytes(&self) -> u32 {
        self.models.iter()
            .filter_map(|m| m.get_current_lod_data())
            .map(|d| d.memory_bytes)
            .sum()
    }
}

/// Texture optimization settings
#[derive(Debug, Clone)]
pub struct TextureOptimizer {
    pub texture_id: String,
    pub width: u32,
    pub height: u32,
    pub format: TextureFormat,
    pub mipmap_enabled: bool,
    pub compression: CompressionType,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TextureFormat {
    RGBA8,
    RGB8,
    RGBA16F,
    RGBA32F,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CompressionType {
    None,
    BC1,
    BC4,
    BC5,
    BC7,
    ASTC,
}

impl TextureFormat {
    /// Get bytes per pixel
    pub fn bytes_per_pixel(&self) -> u32 {
        match self {
            TextureFormat::RGBA8 => 4,
            TextureFormat::RGB8 => 3,
            TextureFormat::RGBA16F => 8,
            TextureFormat::RGBA32F => 16,
        }
    }
}

impl CompressionType {
    /// Get compression ratio
    pub fn compression_ratio(&self) -> f32 {
        match self {
            CompressionType::None => 1.0,
            CompressionType::BC1 => 0.5,
            CompressionType::BC4 => 0.5,
            CompressionType::BC5 => 0.5,
            CompressionType::BC7 => 0.5,
            CompressionType::ASTC => 0.33,
        }
    }
}

impl TextureOptimizer {
    /// Create new texture optimizer
    pub fn new(texture_id: String, width: u32, height: u32) -> Self {
        TextureOptimizer {
            texture_id,
            width,
            height,
            format: TextureFormat::RGBA8,
            mipmap_enabled: true,
            compression: CompressionType::BC7,
        }
    }

    /// Calculate uncompressed size
    pub fn uncompressed_size_bytes(&self) -> u32 {
        self.width * self.height * self.format.bytes_per_pixel()
    }

    /// Calculate compressed size
    pub fn compressed_size_bytes(&self) -> u32 {
        ((self.uncompressed_size_bytes() as f32) * self.compression.compression_ratio()) as u32
    }

    /// Calculate with mipmaps
    pub fn size_with_mipmaps(&self) -> u32 {
        if self.mipmap_enabled {
            (self.compressed_size_bytes() as f32 * 1.33) as u32
        } else {
            self.compressed_size_bytes()
        }
    }

    /// Set format
    pub fn set_format(&mut self, format: TextureFormat) {
        self.format = format;
    }

    /// Set compression
    pub fn set_compression(&mut self, compression: CompressionType) {
        self.compression = compression;
    }

    /// Get memory savings percentage
    pub fn get_memory_savings_percent(&self) -> f32 {
        let uncompressed = self.uncompressed_size_bytes();
        let compressed = self.size_with_mipmaps();

        if uncompressed == 0 {
            0.0
        } else {
            ((uncompressed - compressed) as f32 / uncompressed as f32) * 100.0
        }
    }
}

/// Shader complexity analysis
#[derive(Debug, Clone)]
pub struct ShaderComplexity {
    pub shader_id: String,
    pub instruction_count: u32,
    pub texture_samples: u32,
    pub arithmetic_ops: u32,
    pub memory_bandwidth_mb: f32,
}

impl ShaderComplexity {
    /// Create new shader complexity
    pub fn new(shader_id: String) -> Self {
        ShaderComplexity {
            shader_id,
            instruction_count: 0,
            texture_samples: 0,
            arithmetic_ops: 0,
            memory_bandwidth_mb: 0.0,
        }
    }

    /// Calculate complexity score (0.0 - 1.0)
    pub fn complexity_score(&self) -> f32 {
        let instruction_score = (self.instruction_count as f32 / 1000.0).min(1.0);
        let texture_score = (self.texture_samples as f32 / 100.0).min(1.0);
        let arithmetic_score = (self.arithmetic_ops as f32 / 500.0).min(1.0);

        (instruction_score + texture_score + arithmetic_score) / 3.0
    }

    /// Estimate GPU time
    pub fn estimate_gpu_time_us(&self, pixel_count: u32) -> f32 {
        let base = pixel_count as f32 / 1000000.0; // Per megapixel
        let complexity = self.complexity_score();
        base * complexity * 1000.0 // microseconds
    }

    /// Is shader simple
    pub fn is_simple(&self) -> bool {
        self.complexity_score() < 0.3
    }

    /// Is shader complex
    pub fn is_complex(&self) -> bool {
        self.complexity_score() > 0.7
    }
}

/// Performance metrics
#[derive(Debug, Clone)]
pub struct PerformanceMetrics {
    pub frame_time_ms: f32,
    pub gpu_time_ms: f32,
    pub memory_used_mb: f32,
    pub vertex_count: u32,
    pub triangle_count: u32,
    pub draw_calls: u32,
    pub texture_memory_mb: f32,
}

impl PerformanceMetrics {
    /// Create new metrics
    pub fn new() -> Self {
        PerformanceMetrics {
            frame_time_ms: 0.0,
            gpu_time_ms: 0.0,
            memory_used_mb: 0.0,
            vertex_count: 0,
            triangle_count: 0,
            draw_calls: 0,
            texture_memory_mb: 0.0,
        }
    }

    /// Calculate FPS
    pub fn fps(&self) -> f32 {
        if self.frame_time_ms > 0.0 {
            1000.0 / self.frame_time_ms
        } else {
            0.0
        }
    }

    /// Check if meeting target FPS
    pub fn meets_target(&self, target_fps: f32) -> bool {
        self.fps() >= target_fps
    }

    /// Get memory efficiency
    pub fn memory_efficiency(&self) -> f32 {
        if self.memory_used_mb > 0.0 {
            self.triangle_count as f32 / (self.memory_used_mb * 1000000.0)
        } else {
            0.0
        }
    }
}

impl Default for PerformanceMetrics {
    fn default() -> Self {
        Self::new()
    }
}

/// Optimize scene for performance
pub fn optimize(
    target_fps: f32,
    current_fps: f32,
    models: &mut [LODModel],
) -> OptimizationResult {
    let mut result = OptimizationResult::new();

    if current_fps < target_fps {
        // Need to optimize - reduce LOD levels
        for model in models.iter_mut() {
            match model.current_lod {
                LODLevel::Ultra => model.set_lod(LODLevel::High),
                LODLevel::High => model.set_lod(LODLevel::Medium),
                LODLevel::Medium => model.set_lod(LODLevel::Low),
                LODLevel::Low => model.set_lod(LODLevel::VeryLow),
                LODLevel::VeryLow => {},
            }
            result.models_optimized += 1;
        }
    }

    result
}

#[derive(Debug, Clone)]
pub struct OptimizationResult {
    pub models_optimized: u32,
    pub memory_saved_bytes: u32,
    pub vertex_reduction: u32,
}

impl OptimizationResult {
    fn new() -> Self {
        OptimizationResult {
            models_optimized: 0,
            memory_saved_bytes: 0,
            vertex_reduction: 0,
        }
    }
}

/// Predict render time
pub fn predict_render_time(
    triangle_count: u32,
    shader_complexity: f32,
    texture_complexity: f32,
) -> f32 {
    let triangle_time = (triangle_count as f32 / 1000000.0) * 0.5;
    let shader_time = shader_complexity * 2.0;
    let texture_time = texture_complexity * 1.5;

    triangle_time + shader_time + texture_time
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lod_level_quality_factor() {
        assert_eq!(LODLevel::Ultra.quality_factor(), 1.0);
        assert_eq!(LODLevel::High.quality_factor(), 0.8);
        assert_eq!(LODLevel::Medium.quality_factor(), 0.6);
        assert_eq!(LODLevel::Low.quality_factor(), 0.4);
        assert_eq!(LODLevel::VeryLow.quality_factor(), 0.2);
    }

    #[test]
    fn test_lod_level_vertex_reduction() {
        assert_eq!(LODLevel::Ultra.vertex_reduction(), 1.0);
        assert_eq!(LODLevel::High.vertex_reduction(), 0.75);
        assert_eq!(LODLevel::Medium.vertex_reduction(), 0.5);
        assert_eq!(LODLevel::Low.vertex_reduction(), 0.25);
        assert_eq!(LODLevel::VeryLow.vertex_reduction(), 0.1);
    }

    #[test]
    fn test_lod_level_render_cost() {
        assert_eq!(LODLevel::Ultra.render_cost(), 1.0);
        assert!(LODLevel::High.render_cost() > 1.0);
    }

    #[test]
    fn test_lod_model_creation() {
        let model = LODModel::new("model_1".to_string(), "Mesh".to_string(), 10000, 5000);
        assert_eq!(model.id, "model_1");
        assert_eq!(model.lod_levels.len(), 5);
    }

    #[test]
    fn test_lod_model_set_lod() {
        let mut model = LODModel::new("model_1".to_string(), "Mesh".to_string(), 10000, 5000);
        model.set_lod(LODLevel::Low);
        assert_eq!(model.current_lod, LODLevel::Low);
    }

    #[test]
    fn test_lod_model_get_current_lod_data() {
        let model = LODModel::new("model_1".to_string(), "Mesh".to_string(), 10000, 5000);
        let data = model.get_current_lod_data();
        assert!(data.is_some());
    }

    #[test]
    fn test_lod_model_auto_select_very_close() {
        let mut model = LODModel::new("model_1".to_string(), "Mesh".to_string(), 10000, 5000);
        model.auto_select_lod(5.0);
        assert_eq!(model.current_lod, LODLevel::Ultra);
    }

    #[test]
    fn test_lod_model_auto_select_close() {
        let mut model = LODModel::new("model_1".to_string(), "Mesh".to_string(), 10000, 5000);
        model.auto_select_lod(15.0);
        assert_eq!(model.current_lod, LODLevel::High);
    }

    #[test]
    fn test_lod_model_auto_select_medium() {
        let mut model = LODModel::new("model_1".to_string(), "Mesh".to_string(), 10000, 5000);
        model.auto_select_lod(35.0);
        assert_eq!(model.current_lod, LODLevel::Medium);
    }

    #[test]
    fn test_lod_model_auto_select_far() {
        let mut model = LODModel::new("model_1".to_string(), "Mesh".to_string(), 10000, 5000);
        model.auto_select_lod(75.0);
        assert_eq!(model.current_lod, LODLevel::Low);
    }

    #[test]
    fn test_lod_model_auto_select_very_far() {
        let mut model = LODModel::new("model_1".to_string(), "Mesh".to_string(), 10000, 5000);
        model.auto_select_lod(150.0);
        assert_eq!(model.current_lod, LODLevel::VeryLow);
    }

    #[test]
    fn test_lod_model_memory_savings() {
        let mut model = LODModel::new("model_1".to_string(), "Mesh".to_string(), 10000, 5000);
        model.set_lod(LODLevel::Medium);
        let savings = model.get_memory_savings();
        assert!(savings > 0.0 && savings <= 100.0);
    }

    #[test]
    fn test_lod_manager_creation() {
        let manager = LODManager::new(16.67);
        assert_eq!(manager.target_frame_time_ms, 16.67);
        assert!(!manager.auto_lod_enabled);
    }

    #[test]
    fn test_lod_manager_add_model() {
        let mut manager = LODManager::new(16.67);
        let model = LODModel::new("model_1".to_string(), "Mesh".to_string(), 10000, 5000);
        manager.add_model(model);
        assert_eq!(manager.models.len(), 1);
    }

    #[test]
    fn test_lod_manager_enable_auto_lod() {
        let mut manager = LODManager::new(16.67);
        manager.enable_auto_lod();
        assert!(manager.auto_lod_enabled);
    }

    #[test]
    fn test_lod_manager_total_vertex_count() {
        let mut manager = LODManager::new(16.67);
        let model = LODModel::new("model_1".to_string(), "Mesh".to_string(), 10000, 5000);
        manager.add_model(model);
        let total = manager.get_total_vertex_count();
        assert!(total > 0);
    }

    #[test]
    fn test_lod_manager_total_memory() {
        let mut manager = LODManager::new(16.67);
        let model = LODModel::new("model_1".to_string(), "Mesh".to_string(), 10000, 5000);
        manager.add_model(model);
        let total = manager.get_total_memory_bytes();
        assert!(total > 0);
    }

    #[test]
    fn test_texture_format_bytes_per_pixel() {
        assert_eq!(TextureFormat::RGBA8.bytes_per_pixel(), 4);
        assert_eq!(TextureFormat::RGB8.bytes_per_pixel(), 3);
        assert_eq!(TextureFormat::RGBA16F.bytes_per_pixel(), 8);
        assert_eq!(TextureFormat::RGBA32F.bytes_per_pixel(), 16);
    }

    #[test]
    fn test_compression_type_ratio() {
        assert_eq!(CompressionType::None.compression_ratio(), 1.0);
        assert_eq!(CompressionType::BC1.compression_ratio(), 0.5);
        assert_eq!(CompressionType::ASTC.compression_ratio(), 0.33);
    }

    #[test]
    fn test_texture_optimizer_creation() {
        let optimizer = TextureOptimizer::new("tex_1".to_string(), 2048, 2048);
        assert_eq!(optimizer.width, 2048);
        assert_eq!(optimizer.height, 2048);
    }

    #[test]
    fn test_texture_optimizer_uncompressed_size() {
        let optimizer = TextureOptimizer::new("tex_1".to_string(), 1024, 1024);
        let size = optimizer.uncompressed_size_bytes();
        assert_eq!(size, 1024 * 1024 * 4);
    }

    #[test]
    fn test_texture_optimizer_compressed_size() {
        let optimizer = TextureOptimizer::new("tex_1".to_string(), 1024, 1024);
        let compressed = optimizer.compressed_size_bytes();
        assert!(compressed < optimizer.uncompressed_size_bytes());
    }

    #[test]
    fn test_texture_optimizer_set_format() {
        let mut optimizer = TextureOptimizer::new("tex_1".to_string(), 1024, 1024);
        optimizer.set_format(TextureFormat::RGB8);
        assert_eq!(optimizer.format, TextureFormat::RGB8);
    }

    #[test]
    fn test_texture_optimizer_set_compression() {
        let mut optimizer = TextureOptimizer::new("tex_1".to_string(), 1024, 1024);
        optimizer.set_compression(CompressionType::BC1);
        assert_eq!(optimizer.compression, CompressionType::BC1);
    }

    #[test]
    fn test_texture_optimizer_memory_savings() {
        let optimizer = TextureOptimizer::new("tex_1".to_string(), 1024, 1024);
        let savings = optimizer.get_memory_savings_percent();
        assert!(savings > 0.0 && savings < 100.0);
    }

    #[test]
    fn test_shader_complexity_creation() {
        let shader = ShaderComplexity::new("shader_1".to_string());
        assert_eq!(shader.shader_id, "shader_1");
    }

    #[test]
    fn test_shader_complexity_score() {
        let mut shader = ShaderComplexity::new("shader_1".to_string());
        shader.instruction_count = 100;
        let score = shader.complexity_score();
        assert!(score >= 0.0 && score <= 1.0);
    }

    #[test]
    fn test_shader_complexity_is_simple() {
        let shader = ShaderComplexity::new("shader_1".to_string());
        assert!(shader.is_simple());
    }

    #[test]
    fn test_shader_complexity_is_complex() {
        let mut shader = ShaderComplexity::new("shader_1".to_string());
        shader.instruction_count = 2000;
        shader.texture_samples = 500;
        assert!(shader.is_complex());
    }

    #[test]
    fn test_performance_metrics_creation() {
        let metrics = PerformanceMetrics::new();
        assert_eq!(metrics.frame_time_ms, 0.0);
    }

    #[test]
    fn test_performance_metrics_fps() {
        let mut metrics = PerformanceMetrics::new();
        metrics.frame_time_ms = 16.67;
        let fps = metrics.fps();
        assert!((fps - 60.0).abs() < 1.0);
    }

    #[test]
    fn test_performance_metrics_meets_target() {
        let mut metrics = PerformanceMetrics::new();
        metrics.frame_time_ms = 16.67;
        assert!(metrics.meets_target(60.0));
    }

    #[test]
    fn test_optimize() {
        let mut models = vec![
            LODModel::new("model_1".to_string(), "Mesh".to_string(), 10000, 5000),
        ];
        models[0].set_lod(LODLevel::Ultra);

        let result = optimize(60.0, 30.0, &mut models);
        assert!(result.models_optimized > 0);
    }

    #[test]
    fn test_predict_render_time() {
        let time = predict_render_time(1000000, 0.5, 0.3);
        assert!(time > 0.0);
    }
}
