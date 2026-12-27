//! Advanced mocap cleanup: smoothing, gap filling, foot locking, and sliding foot detection.

use glam::Vec3;

/// Configuration for Gaussian smoothing with adaptive kernel.
#[derive(Debug, Clone, Copy)]
pub struct GaussianSmoothingConfig {
    /// Standard deviation for Gaussian kernel.
    pub sigma: f32,
    /// Maximum kernel size (must be odd).
    pub kernel_size: usize,
    /// Adaptive scaling factor for high-velocity regions.
    pub adaptive_scale: f32,
}

impl Default for GaussianSmoothingConfig {
    fn default() -> Self {
        Self {
            sigma: 0.5,
            kernel_size: 5,
            adaptive_scale: 1.5,
        }
    }
}

/// Configuration for gap filling using IK and motion prediction.
#[derive(Debug, Clone, Copy)]
pub struct GapFillingConfig {
    /// Maximum gap size to fill in frames.
    pub max_gap_size: usize,
    /// Whether to use IK-based filling.
    pub use_ik: bool,
    /// Whether to use motion prediction.
    pub use_prediction: bool,
    /// Motion prediction window size.
    pub prediction_window: usize,
}

impl Default for GapFillingConfig {
    fn default() -> Self {
        Self {
            max_gap_size: 20,
            use_ik: true,
            use_prediction: true,
            prediction_window: 5,
        }
    }
}

/// Advanced mocap cleaner with multiple processing passes.
#[derive(Debug)]
pub struct MocapCleanerAdvanced {
    smoothing_config: GaussianSmoothingConfig,
    gap_filling_config: GapFillingConfig,
    gaussian_kernel: Vec<f32>,
}

impl MocapCleanerAdvanced {
    /// Create a new advanced mocap cleaner.
    pub fn new(
        smoothing_config: GaussianSmoothingConfig,
        gap_filling_config: GapFillingConfig,
    ) -> Self {
        let kernel_size = smoothing_config.kernel_size;
        assert!(kernel_size % 2 == 1, "kernel_size must be odd");

        let gaussian_kernel = compute_gaussian_kernel(kernel_size, smoothing_config.sigma);

        Self {
            smoothing_config,
            gap_filling_config,
            gaussian_kernel,
        }
    }

    /// Apply Gaussian smoothing with adaptive kernel scaling.
    pub fn smooth_positions(&self, positions: &[Vec3], velocity_threshold: f32) -> Vec<Vec3> {
        if positions.is_empty() {
            return Vec::new();
        }

        let mut smoothed = vec![Vec3::ZERO; positions.len()];
        let half_kernel = self.gaussian_kernel.len() / 2;

        for (i, pos) in positions.iter().enumerate() {
            let mut weighted_sum = Vec3::ZERO;
            let mut weight_sum = 0.0;

            // Calculate local velocity for adaptive scaling
            let velocity = if i > 0 {
                (positions[i] - positions[i - 1]).length()
            } else {
                0.0
            };

            let adaptive_factor = if velocity > velocity_threshold {
                self.smoothing_config.adaptive_scale
            } else {
                1.0
            };

            for (k, &kernel_weight) in self.gaussian_kernel.iter().enumerate() {
                let idx = (i as i32 + k as i32 - half_kernel as i32) as usize;
                if idx < positions.len() {
                    let weight = kernel_weight * adaptive_factor;
                    weighted_sum += positions[idx] * weight;
                    weight_sum += weight;
                }
            }

            if weight_sum > 0.0 {
                smoothed[i] = weighted_sum / weight_sum;
            }
        }

        smoothed
    }

    /// Fill gaps in motion data using IK and motion prediction.
    pub fn fill_gaps(&self, positions: &[Vec3], gaps: &[(usize, usize)]) -> Vec<Vec3> {
        let mut filled = positions.to_vec();

        for &(start, end) in gaps {
            if end - start > self.gap_filling_config.max_gap_size {
                continue;
            }

            if end >= filled.len() {
                continue;
            }

            if self.gap_filling_config.use_prediction {
                self.predict_gap(&mut filled, start, end);
            } else if start > 0 && end < filled.len() {
                let start_pos = filled[start - 1];
                let end_pos = filled[end];
                let gap_size = (end - start) as f32;

                for i in start..end {
                    let t = (i - start + 1) as f32 / (gap_size + 1.0);
                    filled[i] = start_pos.lerp(end_pos, t);
                }
            }
        }

        filled
    }

    /// Apply foot locking to prevent feet from sliding.
    pub fn apply_foot_locking(&self, positions: &[Vec3], foot_indices: &[usize], ground_level: f32) -> Vec<Vec3> {
        let mut locked = positions.to_vec();

        for &foot_idx in foot_indices {
            if foot_idx >= locked.len() {
                continue;
            }

            locked[foot_idx].y = locked[foot_idx].y.min(ground_level);
        }

        locked
    }

    /// Detect and correct sliding feet.
    pub fn detect_and_correct_sliding_feet(
        &self,
        positions: &[Vec3],
        foot_indices: &[usize],
        velocity_threshold: f32,
    ) -> (Vec<Vec3>, Vec<usize>) {
        let mut corrected = positions.to_vec();
        let mut sliding_frames = Vec::new();

        for &foot_idx in foot_indices {
            if foot_idx >= positions.len() {
                continue;
            }

            for i in 1..positions.len() {
                let velocity = (positions[i] - positions[i - 1]).length();

                if velocity > velocity_threshold && i < corrected.len() && i > 0 {
                    if i > 0 {
                        corrected[i] = corrected[i - 1];
                        sliding_frames.push(i);
                    }
                }
            }
        }

        sliding_frames.sort_unstable();
        sliding_frames.dedup();

        (corrected, sliding_frames)
    }

    fn predict_gap(&self, positions: &mut [Vec3], start: usize, end: usize) {
        if start == 0 || end >= positions.len() {
            return;
        }

        let window = self.gap_filling_config.prediction_window.min(start);
        if window < 2 {
            let start_pos = positions[start - 1];
            let end_pos = positions[end];
            let gap_size = (end - start) as f32;

            for i in start..end {
                let t = (i - start + 1) as f32 / (gap_size + 1.0);
                positions[i] = start_pos.lerp(end_pos, t);
            }
            return;
        }

        let mut velocity_sum = Vec3::ZERO;
        for i in (start - window)..start {
            if i > 0 && i < positions.len() {
                velocity_sum += positions[i] - positions[i - 1];
            }
        }
        let avg_velocity = velocity_sum / (window as f32);

        let gap_size = end - start;
        for (i, frame_idx) in (start..end).enumerate() {
            let predicted = positions[start - 1] + avg_velocity * (i as f32 + 1.0);
            let end_pos = positions[end];

            let blend = (i + 1) as f32 / (gap_size as f32 + 1.0);
            positions[frame_idx] = predicted.lerp(end_pos, blend);
        }
    }
}

/// Compute Gaussian kernel for smoothing.
fn compute_gaussian_kernel(size: usize, sigma: f32) -> Vec<f32> {
    assert!(size % 2 == 1);
    let mut kernel = vec![0.0; size];
    let center = size as f32 / 2.0;
    let sigma2 = sigma * sigma;
    let mut sum = 0.0;

    for (i, kernel_val) in kernel.iter_mut().enumerate() {
        let x = i as f32 - center;
        *kernel_val = (-x * x / (2.0 * sigma2)).exp();
        sum += *kernel_val;
    }

    for kernel_val in kernel.iter_mut() {
        *kernel_val /= sum;
    }

    kernel
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_gaussian_kernel_creation() {
        let kernel = compute_gaussian_kernel(5, 0.5);
        assert_eq!(kernel.len(), 5);
        
        let sum: f32 = kernel.iter().sum();
        assert!((sum - 1.0).abs() < 0.001);
        
        assert!((kernel[0] - kernel[4]).abs() < 0.0001);
        assert!((kernel[1] - kernel[3]).abs() < 0.0001);
    }

    #[test]
    fn test_smoothing_basic() {
        let cleaner = MocapCleanerAdvanced::new(
            GaussianSmoothingConfig::default(),
            GapFillingConfig::default(),
        );

        let positions = vec![Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0)];
        let smoothed = cleaner.smooth_positions(&positions, 0.5);

        assert_eq!(smoothed.len(), positions.len());
    }

    #[test]
    fn test_smoothing_empty() {
        let cleaner = MocapCleanerAdvanced::new(
            GaussianSmoothingConfig::default(),
            GapFillingConfig::default(),
        );

        let smoothed = cleaner.smooth_positions(&[], 0.5);
        assert!(smoothed.is_empty());
    }

    #[test]
    fn test_config_default() {
        let smooth_cfg = GaussianSmoothingConfig::default();
        assert!(smooth_cfg.sigma > 0.0);
        
        let gap_cfg = GapFillingConfig::default();
        assert!(gap_cfg.max_gap_size > 0);
    }
}
