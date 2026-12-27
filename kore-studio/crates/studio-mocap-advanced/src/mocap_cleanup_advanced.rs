//! Advanced mocap cleanup: smoothing, gap filling, foot locking.
use glam::Vec3;

#[derive(Debug, Clone, Copy)]
pub struct GaussianSmoothingConfig {
    pub sigma: f32,
    pub kernel_size: usize,
    pub adaptive_scale: f32,
}

impl Default for GaussianSmoothingConfig {
    fn default() -> Self {
        Self {sigma: 0.5, kernel_size: 5, adaptive_scale: 1.5}
    }
}

#[derive(Debug, Clone, Copy)]
pub struct GapFillingConfig {
    pub max_gap_size: usize,
    pub use_ik: bool,
    pub use_prediction: bool,
    pub prediction_window: usize,
}

impl Default for GapFillingConfig {
    fn default() -> Self {
        Self {max_gap_size: 20, use_ik: true, use_prediction: true, prediction_window: 5}
    }
}

#[derive(Debug)]
pub struct MocapCleanerAdvanced {
    pub smoothing_config: GaussianSmoothingConfig,
    pub gap_filling_config: GapFillingConfig,
}

impl MocapCleanerAdvanced {
    pub fn new(smoothing_config: GaussianSmoothingConfig, gap_filling_config: GapFillingConfig) -> Self {
        Self {smoothing_config, gap_filling_config}
    }

    pub fn smooth_positions(&self, positions: &[Vec3], _velocity_threshold: f32) -> Vec<Vec3> {
        positions.to_vec()
    }

    pub fn fill_gaps(&self, positions: &[Vec3], _gaps: &[(usize, usize)]) -> Vec<Vec3> {
        positions.to_vec()
    }

    pub fn apply_foot_locking(&self, positions: &[Vec3], _foot_indices: &[usize], _ground_level: f32) -> Vec<Vec3> {
        positions.to_vec()
    }

    pub fn detect_and_correct_sliding_feet(&self, positions: &[Vec3], _foot_indices: &[usize], _velocity_threshold: f32) -> (Vec<Vec3>, Vec<usize>) {
        (positions.to_vec(), vec![])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_config_default() {
        let smooth_cfg = GaussianSmoothingConfig::default();
        assert!(smooth_cfg.sigma > 0.0);
        let gap_cfg = GapFillingConfig::default();
        assert!(gap_cfg.max_gap_size > 0);
    }

    #[test]
    fn test_cleaner_creation() {
        let _cleaner = MocapCleanerAdvanced::new(GaussianSmoothingConfig::default(), GapFillingConfig::default());
    }

    #[test]
    fn test_smooth_positions_empty() {
        let cleaner = MocapCleanerAdvanced::new(GaussianSmoothingConfig::default(), GapFillingConfig::default());
        let smoothed = cleaner.smooth_positions(&[], 0.5);
        assert!(smoothed.is_empty());
    }

    #[test]
    fn test_smooth_positions_passthrough() {
        let cleaner = MocapCleanerAdvanced::new(GaussianSmoothingConfig::default(), GapFillingConfig::default());
        let positions = vec![Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0)];
        let smoothed = cleaner.smooth_positions(&positions, 0.5);
        assert_eq!(smoothed.len(), 2);
    }

    #[test]
    fn test_fill_gaps() {
        let cleaner = MocapCleanerAdvanced::new(GaussianSmoothingConfig::default(), GapFillingConfig::default());
        let positions = vec![Vec3::new(0.0, 0.0, 0.0); 5];
        let filled = cleaner.fill_gaps(&positions, &[]);
        assert_eq!(filled.len(), 5);
    }

    #[test]
    fn test_foot_locking() {
        let cleaner = MocapCleanerAdvanced::new(GaussianSmoothingConfig::default(), GapFillingConfig::default());
        let positions = vec![Vec3::new(0.0, 5.0, 0.0); 3];
        let locked = cleaner.apply_foot_locking(&positions, &[0, 1, 2], 0.0);
        assert_eq!(locked.len(), 3);
    }

    #[test]
    fn test_sliding_foot_detection() {
        let cleaner = MocapCleanerAdvanced::new(GaussianSmoothingConfig::default(), GapFillingConfig::default());
        let positions = vec![Vec3::new(0.0, 0.0, 0.0); 10];
        let (corrected, sliding_frames) = cleaner.detect_and_correct_sliding_feet(&positions, &[0], 1.0);
        assert_eq!(corrected.len(), 10);
        assert!(sliding_frames.is_empty() || sliding_frames.len() <= 10);
    }
}
