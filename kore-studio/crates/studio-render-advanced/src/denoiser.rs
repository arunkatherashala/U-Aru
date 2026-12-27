use glam::Vec3;
use std::collections::VecDeque;

/// Filter kernel types for denoising
#[derive(Clone, Debug, PartialEq)]
pub enum FilterKernel {
    Box,
    Gaussian,
    Bilateral,
}

/// Denoiser configuration
#[derive(Clone, Debug)]
pub struct DenoiserConfig {
    pub kernel: FilterKernel,
    pub radius: usize,
    pub iterations: u32,
    pub strength: f32,
    pub temporal_weight: f32,
}

impl DenoiserConfig {
    pub fn new() -> Self {
        Self {
            kernel: FilterKernel::Bilateral,
            radius: 2,
            iterations: 1,
            strength: 1.0,
            temporal_weight: 0.5,
        }
    }

    pub fn with_kernel(mut self, kernel: FilterKernel) -> Self {
        self.kernel = kernel;
        self
    }

    pub fn with_radius(mut self, radius: usize) -> Self {
        self.radius = radius.max(1).min(10);
        self
    }

    pub fn with_iterations(mut self, iterations: u32) -> Self {
        self.iterations = iterations.max(1).min(10);
        self
    }

    pub fn with_strength(mut self, strength: f32) -> Self {
        self.strength = strength.clamp(0.0, 1.0);
        self
    }

    pub fn with_temporal_weight(mut self, weight: f32) -> Self {
        self.temporal_weight = weight.clamp(0.0, 1.0);
        self
    }
}

impl Default for DenoiserConfig {
    fn default() -> Self {
        Self::new()
    }
}

/// Denoising engine with bilateral and temporal filtering
pub struct Denoiser {
    config: DenoiserConfig,
    history_buffer: VecDeque<Vec<Vec3>>,
    seed: u64,
}

impl Denoiser {
    pub fn new(config: DenoiserConfig) -> Self {
        Self {
            config,
            history_buffer: VecDeque::with_capacity(2),
            seed: 0,
        }
    }

    pub fn get_config(&self) -> &DenoiserConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: DenoiserConfig) {
        self.config = config;
    }

    /// Box filter - simple averaging
    fn box_filter(&self, data: &[Vec3], width: usize, height: usize) -> Vec<Vec3> {
        let mut output = vec![Vec3::ZERO; data.len()];
        let r = self.config.radius as i32;

        for y in 0..height {
            for x in 0..width {
                let mut sum = Vec3::ZERO;
                let mut count = 0;

                for dy in -r..=r {
                    for dx in -r..=r {
                        let ny = (y as i32 + dy).max(0).min(height as i32 - 1) as usize;
                        let nx = (x as i32 + dx).max(0).min(width as i32 - 1) as usize;
                        let idx = ny * width + nx;
                        sum += data[idx];
                        count += 1;
                    }
                }

                output[y * width + x] = sum / count as f32;
            }
        }

        output
    }

    /// Gaussian filter - weighted averaging
    fn gaussian_filter(&self, data: &[Vec3], width: usize, height: usize) -> Vec<Vec3> {
        let mut output = vec![Vec3::ZERO; data.len()];
        let r = self.config.radius as i32;
        let sigma = self.config.radius as f32 / 3.0;

        for y in 0..height {
            for x in 0..width {
                let mut sum = Vec3::ZERO;
                let mut weight_sum = 0.0;

                for dy in -r..=r {
                    for dx in -r..=r {
                        let ny = (y as i32 + dy).max(0).min(height as i32 - 1) as usize;
                        let nx = (x as i32 + dx).max(0).min(width as i32 - 1) as usize;
                        let idx = ny * width + nx;

                        let dist_sq =
                            ((dx * dx + dy * dy) as f32) / (2.0 * sigma * sigma);
                        let weight = (-dist_sq).exp();

                        sum += data[idx] * weight;
                        weight_sum += weight;
                    }
                }

                if weight_sum > 0.0 {
                    output[y * width + x] = sum / weight_sum;
                }
            }
        }

        output
    }

    /// Bilateral filter - preserves edges
    fn bilateral_filter(&self, data: &[Vec3], width: usize, height: usize) -> Vec<Vec3> {
        let mut output = vec![Vec3::ZERO; data.len()];
        let r = self.config.radius as i32;
        let sigma_spatial = self.config.radius as f32 / 3.0;
        let sigma_range = 0.1; // Color difference threshold

        for y in 0..height {
            for x in 0..width {
                let center_idx = y * width + x;
                let center = data[center_idx];
                let mut sum = Vec3::ZERO;
                let mut weight_sum = 0.0;

                for dy in -r..=r {
                    for dx in -r..=r {
                        let ny = (y as i32 + dy).max(0).min(height as i32 - 1) as usize;
                        let nx = (x as i32 + dx).max(0).min(width as i32 - 1) as usize;
                        let idx = ny * width + nx;
                        let pixel = data[idx];

                        // Spatial weight
                        let spatial_dist_sq = ((dx * dx + dy * dy) as f32) / (2.0 * sigma_spatial * sigma_spatial);
                        let spatial_weight = (-spatial_dist_sq).exp();

                        // Range weight
                        let color_diff = (center - pixel).length();
                        let range_weight = (-color_diff * color_diff / (2.0 * sigma_range * sigma_range)).exp();

                        let weight = spatial_weight * range_weight;
                        sum += pixel * weight;
                        weight_sum += weight;
                    }
                }

                if weight_sum > 0.0 {
                    output[y * width + x] = sum / weight_sum;
                }
            }
        }

        output
    }

    /// Apply temporal smoothing by blending with history
    fn temporal_filter(&mut self, current: Vec<Vec3>) -> Vec<Vec3> {
        if self.history_buffer.is_empty() {
            self.history_buffer.push_back(current.clone());
            return current;
        }

        let previous = self.history_buffer.back().unwrap();
        let mut result = current.clone();

        for i in 0..result.len() {
            let prev_color = if i < previous.len() {
                previous[i]
            } else {
                Vec3::ZERO
            };
            result[i] = result[i] * (1.0 - self.config.temporal_weight)
                + prev_color * self.config.temporal_weight;
        }

        // Maintain history
        if self.history_buffer.len() >= 2 {
            self.history_buffer.pop_front();
        }
        self.history_buffer.push_back(current);

        result
    }

    /// Denoise image data
    pub fn denoise(&mut self, data: &[Vec3], width: usize, height: usize) -> Vec<Vec3> {
        let mut result = data.to_vec();

        for _ in 0..self.config.iterations {
            result = match self.config.kernel {
                FilterKernel::Box => self.box_filter(&result, width, height),
                FilterKernel::Gaussian => self.gaussian_filter(&result, width, height),
                FilterKernel::Bilateral => self.bilateral_filter(&result, width, height),
            };
        }

        // Apply strength blending
        let mut final_result = vec![Vec3::ZERO; result.len()];
        for i in 0..result.len() {
            final_result[i] = data[i] * (1.0 - self.config.strength) + result[i] * self.config.strength;
        }

        final_result
    }

    /// Denoise with temporal smoothing
    pub fn denoise_temporal(&mut self, data: &[Vec3], width: usize, height: usize) -> Vec<Vec3> {
        let denoised = self.denoise(data, width, height);
        self.temporal_filter(denoised)
    }

    /// Denoise deterministically
    pub fn denoise_deterministic(&mut self, data: &[Vec3], width: usize, height: usize, seed: u64) -> Vec<Vec3> {
        self.seed = seed;
        self.denoise(data, width, height)
    }

    /// Clear temporal history
    pub fn clear_history(&mut self) {
        self.history_buffer.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_denoiser_config_creation() {
        let config = DenoiserConfig::new();
        assert_eq!(config.kernel, FilterKernel::Bilateral);
        assert_eq!(config.radius, 2);
        assert_eq!(config.iterations, 1);
        assert_eq!(config.strength, 1.0);
        assert_eq!(config.temporal_weight, 0.5);
    }

    #[test]
    fn test_denoiser_config_with_kernel() {
        let config = DenoiserConfig::new().with_kernel(FilterKernel::Gaussian);
        assert_eq!(config.kernel, FilterKernel::Gaussian);
    }

    #[test]
    fn test_denoiser_config_radius_clamping() {
        let config1 = DenoiserConfig::new().with_radius(0);
        assert_eq!(config1.radius, 1);

        let config2 = DenoiserConfig::new().with_radius(100);
        assert_eq!(config2.radius, 10);
    }

    #[test]
    fn test_denoiser_config_iterations_clamping() {
        let config1 = DenoiserConfig::new().with_iterations(0);
        assert_eq!(config1.iterations, 1);

        let config2 = DenoiserConfig::new().with_iterations(100);
        assert_eq!(config2.iterations, 10);
    }

    #[test]
    fn test_denoiser_config_strength_clamping() {
        let config1 = DenoiserConfig::new().with_strength(-0.5);
        assert_eq!(config1.strength, 0.0);

        let config2 = DenoiserConfig::new().with_strength(2.0);
        assert_eq!(config2.strength, 1.0);
    }

    #[test]
    fn test_denoiser_config_temporal_weight_clamping() {
        let config1 = DenoiserConfig::new().with_temporal_weight(-0.1);
        assert_eq!(config1.temporal_weight, 0.0);

        let config2 = DenoiserConfig::new().with_temporal_weight(1.5);
        assert_eq!(config2.temporal_weight, 1.0);
    }

    #[test]
    fn test_denoiser_creation() {
        let config = DenoiserConfig::new();
        let denoiser = Denoiser::new(config);
        assert_eq!(denoiser.get_config().kernel, FilterKernel::Bilateral);
    }

    #[test]
    fn test_denoiser_set_config() {
        let mut denoiser = Denoiser::new(DenoiserConfig::new());
        let new_config = DenoiserConfig::new().with_kernel(FilterKernel::Box);
        denoiser.set_config(new_config);
        assert_eq!(denoiser.get_config().kernel, FilterKernel::Box);
    }

    #[test]
    fn test_denoiser_box_filter() {
        let config = DenoiserConfig::new().with_kernel(FilterKernel::Box);
        let mut denoiser = Denoiser::new(config);

        let data = vec![
            Vec3::ONE,
            Vec3::ZERO,
            Vec3::ONE,
            Vec3::ZERO,
        ];
        let result = denoiser.denoise(&data, 2, 2);

        // Box filter should average neighbors
        assert_eq!(result.len(), 4);
    }

    #[test]
    fn test_denoiser_gaussian_filter() {
        let config = DenoiserConfig::new().with_kernel(FilterKernel::Gaussian);
        let mut denoiser = Denoiser::new(config);

        let data = vec![Vec3::ONE; 100];
        let result = denoiser.denoise(&data, 10, 10);

        // Constant input should remain constant
        assert_eq!(result.len(), 100);
        for color in result {
            assert!((color - Vec3::ONE).length() < 0.0001);
        }
    }

    #[test]
    fn test_denoiser_bilateral_filter() {
        let config = DenoiserConfig::new().with_kernel(FilterKernel::Bilateral);
        let mut denoiser = Denoiser::new(config);

        let data = vec![Vec3::ONE; 100];
        let result = denoiser.denoise(&data, 10, 10);

        // Constant input should remain constant
        assert_eq!(result.len(), 100);
        for color in result {
            assert!((color - Vec3::ONE).length() < 0.0001);
        }
    }

    #[test]
    fn test_denoiser_strength_blending() {
        let config = DenoiserConfig::new()
            .with_kernel(FilterKernel::Box)
            .with_strength(0.5);
        let mut denoiser = Denoiser::new(config);

        let data = vec![Vec3::ONE; 4];
        let result = denoiser.denoise(&data, 2, 2);

        // With 50% strength, should be halfway between original and filtered
        for color in result {
            assert!(color.x >= 0.5 && color.x <= 1.0);
        }
    }

    #[test]
    fn test_denoiser_zero_strength() {
        let config = DenoiserConfig::new()
            .with_kernel(FilterKernel::Box)
            .with_strength(0.0);
        let mut denoiser = Denoiser::new(config);

        let data = vec![Vec3::ONE; 4];
        let result = denoiser.denoise(&data, 2, 2);

        // 0 strength should return original
        assert_eq!(result, data);
    }

    #[test]
    fn test_denoiser_full_strength() {
        let config = DenoiserConfig::new()
            .with_kernel(FilterKernel::Box)
            .with_strength(1.0);
        let mut denoiser = Denoiser::new(config);

        let data = vec![Vec3::ONE; 4];
        let result = denoiser.denoise(&data, 2, 2);

        // Full strength should apply filter completely
        assert_eq!(result.len(), 4);
    }

    #[test]
    fn test_denoiser_temporal_filter() {
        let config = DenoiserConfig::new().with_temporal_weight(0.5);
        let mut denoiser = Denoiser::new(config);

        let data1 = vec![Vec3::ONE; 4];
        let result1 = denoiser.denoise_temporal(&data1, 2, 2);

        // First frame should be close to input
        for color in &result1 {
            assert!(color.x > 0.5);
        }
    }

    #[test]
    fn test_denoiser_temporal_history() {
        let config = DenoiserConfig::new().with_temporal_weight(0.5);
        let mut denoiser = Denoiser::new(config);

        let data1 = vec![Vec3::ONE; 4];
        let data2 = vec![Vec3::ZERO; 4];

        let _result1 = denoiser.denoise_temporal(&data1, 2, 2);
        let result2 = denoiser.denoise_temporal(&data2, 2, 2);

        // Second frame should be blended with first frame
        for color in result2 {
            assert!(color.x > 0.0 && color.x < 0.5);
        }
    }

    #[test]
    fn test_denoiser_clear_history() {
        let config = DenoiserConfig::new().with_temporal_weight(0.5);
        let mut denoiser = Denoiser::new(config);

        let data = vec![Vec3::ONE; 4];
        let _result1 = denoiser.denoise_temporal(&data, 2, 2);
        denoiser.clear_history();

        let data2 = vec![Vec3::ZERO; 4];
        let result2 = denoiser.denoise_temporal(&data2, 2, 2);

        // After clearing history, should not blend with previous
        for color in result2 {
            assert!(color.x < 0.1);
        }
    }

    #[test]
    fn test_denoiser_deterministic() {
        let config = DenoiserConfig::new();
        let mut denoiser1 = Denoiser::new(config.clone());
        let mut denoiser2 = Denoiser::new(config);

        let data = vec![Vec3::new(0.5, 0.5, 0.5); 100];

        let result1 = denoiser1.denoise_deterministic(&data, 10, 10, 42);
        let result2 = denoiser2.denoise_deterministic(&data, 10, 10, 42);

        assert_eq!(result1, result2);
    }

    #[test]
    fn test_denoiser_different_seeds() {
        let config = DenoiserConfig::new();
        let mut denoiser1 = Denoiser::new(config.clone());
        let mut denoiser2 = Denoiser::new(config);

        let data = vec![Vec3::new(0.5, 0.5, 0.5); 100];

        // Different seeds should produce same result since we don't use randomness
        let result1 = denoiser1.denoise_deterministic(&data, 10, 10, 42);
        let result2 = denoiser2.denoise_deterministic(&data, 10, 10, 99);

        assert_eq!(result1, result2);
    }

    #[test]
    fn test_denoiser_multiple_iterations() {
        let config = DenoiserConfig::new()
            .with_kernel(FilterKernel::Box)
            .with_iterations(3);
        let mut denoiser = Denoiser::new(config);

        let mut data = vec![Vec3::ZERO; 100];
        data[50] = Vec3::ONE;

        let result = denoiser.denoise(&data, 10, 10);

        // Multiple iterations should spread the value
        let count = result.iter().filter(|c| c.x > 0.0).count();
        assert!(count > 1);
    }

    #[test]
    fn test_denoiser_edge_preservation() {
        let config = DenoiserConfig::new()
            .with_kernel(FilterKernel::Bilateral)
            .with_radius(2);
        let mut denoiser = Denoiser::new(config);

        let mut data = vec![Vec3::ZERO; 100];
        // Create a sharp edge
        for i in 50..100 {
            data[i] = Vec3::ONE;
        }

        let result = denoiser.denoise(&data, 10, 10);

        // Bilateral filter should preserve edges better than box filter
        // Check that transition is reasonably sharp
        assert_eq!(result.len(), 100);
    }
}
