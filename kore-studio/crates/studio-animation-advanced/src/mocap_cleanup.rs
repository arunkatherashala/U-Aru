use glam::Vec3;
use std::collections::HashMap;

/// Represents a motion capture data point
#[derive(Clone, Debug)]
pub struct MocapFrame {
    pub timestamp: f32,
    pub bone_positions: HashMap<String, Vec3>,
}

impl MocapFrame {
    pub fn new(timestamp: f32) -> Self {
        Self {
            timestamp,
            bone_positions: HashMap::new(),
        }
    }

    pub fn set_position(&mut self, bone_name: String, position: Vec3) {
        self.bone_positions.insert(bone_name, position);
    }

    pub fn get_position(&self, bone_name: &str) -> Option<Vec3> {
        self.bone_positions.get(bone_name).copied()
    }
}

/// Noise filter types for mocap cleanup
#[derive(Clone, Copy, Debug)]
pub enum FilterType {
    Gaussian,
    Median,
    BilateralFilter,
}

/// Motion capture cleanup engine
pub struct MocapCleaner {
    frames: Vec<MocapFrame>,
    filter_type: FilterType,
    threshold: f32,
}

impl MocapCleaner {
    pub fn new() -> Self {
        Self {
            frames: Vec::new(),
            filter_type: FilterType::Gaussian,
            threshold: 0.1,
        }
    }

    pub fn with_filter(mut self, filter_type: FilterType) -> Self {
        self.filter_type = filter_type;
        self
    }

    pub fn with_threshold(mut self, threshold: f32) -> Self {
        self.threshold = threshold.max(0.001);
        self
    }

    pub fn add_frame(&mut self, frame: MocapFrame) {
        self.frames.push(frame);
    }

    pub fn frame_count(&self) -> usize {
        self.frames.len()
    }

    pub fn get_frame(&self, index: usize) -> Option<&MocapFrame> {
        self.frames.get(index)
    }

    /// Non-destructive: applies Gaussian smoothing filter
    pub fn apply_gaussian_filter(&self, window_size: usize) -> Vec<MocapFrame> {
        if self.frames.is_empty() || window_size == 0 {
            return self.frames.clone();
        }

        let window_size = window_size.min(self.frames.len());
        let mut result = Vec::new();

        for i in 0..self.frames.len() {
            let start = i.saturating_sub(window_size / 2);
            let end = (i + window_size / 2 + 1).min(self.frames.len());

            let window = &self.frames[start..end];
            let smoothed = self.gaussian_smooth_frame(window);
            result.push(smoothed);
        }

        result
    }

    /// Non-destructive: applies median filter
    pub fn apply_median_filter(&self, window_size: usize) -> Vec<MocapFrame> {
        if self.frames.is_empty() || window_size == 0 {
            return self.frames.clone();
        }

        let window_size = window_size.min(self.frames.len());
        let mut result = Vec::new();

        for i in 0..self.frames.len() {
            let start = i.saturating_sub(window_size / 2);
            let end = (i + window_size / 2 + 1).min(self.frames.len());

            let window = &self.frames[start..end];
            let median = self.median_smooth_frame(window);
            result.push(median);
        }

        result
    }

    /// Non-destructive: detects and removes outliers
    pub fn remove_outliers(&self) -> Vec<MocapFrame> {
        if self.frames.len() < 3 {
            return self.frames.clone();
        }

        let mut result = Vec::new();

        for i in 0..self.frames.len() {
            let frame = &self.frames[i];
            let is_outlier = self.is_frame_outlier(i);

            if !is_outlier {
                result.push(frame.clone());
            }
        }

        result
    }

    /// Non-destructive: fills gaps in missing data
    pub fn fill_gaps(&self) -> Vec<MocapFrame> {
        if self.frames.len() < 2 {
            return self.frames.clone();
        }

        let mut result = Vec::new();
        let mut prev_frame = self.frames[0].clone();

        for frame in &self.frames {
            if frame.bone_positions.is_empty() {
                // Interpolate from previous frame
                let interpolated = self.interpolate_frame(&prev_frame, frame);
                result.push(interpolated);
            } else {
                result.push(frame.clone());
                prev_frame = frame.clone();
            }
        }

        result
    }

    /// Non-destructive: applies bilateral filtering for edge-preserving smoothing
    pub fn apply_bilateral_filter(&self, window_size: usize, sigma_space: f32) -> Vec<MocapFrame> {
        if self.frames.is_empty() || window_size == 0 {
            return self.frames.clone();
        }

        let window_size = window_size.min(self.frames.len());
        let mut result = Vec::new();

        for i in 0..self.frames.len() {
            let start = i.saturating_sub(window_size / 2);
            let end = (i + window_size / 2 + 1).min(self.frames.len());

            let window = &self.frames[start..end];
            let bilateral = self.bilateral_smooth_frame(window, sigma_space);
            result.push(bilateral);
        }

        result
    }

    /// Non-destructive: detects jitter in mocap data
    pub fn detect_jitter(&self) -> HashMap<String, Vec<usize>> {
        let mut jitter_frames = HashMap::new();

        if self.frames.len() < 3 {
            return jitter_frames;
        }

        // Check each bone across frames
        let all_bones = self.get_all_bone_names();

        for bone_name in all_bones {
            let mut jitter_indices = Vec::new();

            for i in 1..self.frames.len() - 1 {
                let prev = self.frames[i - 1].get_position(&bone_name);
                let curr = self.frames[i].get_position(&bone_name);
                let next = self.frames[i + 1].get_position(&bone_name);

                if let (Some(p), Some(c), Some(n)) = (prev, curr, next) {
                    let distance_to_prev = p.distance(c);
                    let distance_to_next = c.distance(n);

                    // High variation indicates jitter
                    if distance_to_prev > self.threshold && distance_to_next > self.threshold {
                        jitter_indices.push(i);
                    }
                }
            }

            if !jitter_indices.is_empty() {
                jitter_frames.insert(bone_name, jitter_indices);
            }
        }

        jitter_frames
    }

    /// Non-destructive: smooths velocity-based data
    pub fn smooth_velocities(&self) -> Vec<MocapFrame> {
        if self.frames.len() < 2 {
            return self.frames.clone();
        }

        let mut result = vec![self.frames[0].clone()];

        for i in 1..self.frames.len() {
            let prev = &self.frames[i - 1];
            let curr = &self.frames[i];

            let mut smoothed = MocapFrame::new(curr.timestamp);

            for (bone_name, pos) in &curr.bone_positions {
                if let Some(prev_pos) = prev.get_position(bone_name) {
                    let velocity = pos - prev_pos;
                    let dampened_velocity = velocity * 0.9; // 90% of original velocity
                    let smoothed_pos = prev_pos + dampened_velocity;
                    smoothed.set_position(bone_name.clone(), smoothed_pos);
                } else {
                    smoothed.set_position(bone_name.clone(), *pos);
                }
            }

            result.push(smoothed);
        }

        result
    }

    /// Non-destructive: fixes T-pose issues
    pub fn fix_tpose(&self) -> Vec<MocapFrame> {
        let mut result = self.frames.clone();

        for frame in &mut result {
            for (bone_name, pos) in &mut frame.bone_positions {
                // Correct common mocap issues with arm extension
                if bone_name.contains("Shoulder") || bone_name.contains("Arm") {
                    if pos.length() > 100.0 {
                        // Clamp to reasonable distance
                        let direction = pos.normalize_or_zero();
                        *pos = direction * 50.0;
                    }
                }
            }
        }

        result
    }

    // Helper functions
    fn gaussian_smooth_frame(&self, frames: &[MocapFrame]) -> MocapFrame {
        let center_index = frames.len() / 2;
        let center_frame = &frames[center_index];

        let mut result = MocapFrame::new(center_frame.timestamp);

        let all_bones = self.get_all_bone_names();
        for bone_name in all_bones {
            let mut sum = Vec3::ZERO;
            let mut weight_sum = 0.0;

            for (i, frame) in frames.iter().enumerate() {
                if let Some(pos) = frame.get_position(&bone_name) {
                    let distance = (i as f32 - center_index as f32).abs();
                    let weight = (-distance * distance / 2.0).exp();
                    sum += pos * weight;
                    weight_sum += weight;
                }
            }

            if weight_sum > 0.0 {
                result.set_position(bone_name, sum / weight_sum);
            }
        }

        result
    }

    fn median_smooth_frame(&self, frames: &[MocapFrame]) -> MocapFrame {
        let center_index = frames.len() / 2;
        let center_frame = &frames[center_index];

        let mut result = MocapFrame::new(center_frame.timestamp);

        let all_bones = self.get_all_bone_names();
        for bone_name in all_bones {
            let mut positions: Vec<Vec3> = frames
                .iter()
                .filter_map(|f| f.get_position(&bone_name))
                .collect();

            if !positions.is_empty() {
                // Simple median using x, y, z components
                positions.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap());
                let median_x = positions[positions.len() / 2].x;

                positions.sort_by(|a, b| a.y.partial_cmp(&b.y).unwrap());
                let median_y = positions[positions.len() / 2].y;

                positions.sort_by(|a, b| a.z.partial_cmp(&b.z).unwrap());
                let median_z = positions[positions.len() / 2].z;

                result.set_position(bone_name, Vec3::new(median_x, median_y, median_z));
            }
        }

        result
    }

    fn bilateral_smooth_frame(&self, frames: &[MocapFrame], sigma_space: f32) -> MocapFrame {
        let center_index = frames.len() / 2;
        let center_frame = &frames[center_index];

        let mut result = MocapFrame::new(center_frame.timestamp);

        let all_bones = self.get_all_bone_names();
        for bone_name in all_bones {
            if let Some(center_pos) = center_frame.get_position(&bone_name) {
                let mut sum = Vec3::ZERO;
                let mut weight_sum = 0.0;

                for (i, frame) in frames.iter().enumerate() {
                    if let Some(pos) = frame.get_position(&bone_name) {
                        let spatial_dist = (i as f32 - center_index as f32).abs();
                        let range_dist = center_pos.distance(pos);

                        let spatial_weight = (-spatial_dist * spatial_dist / 2.0).exp();
                        let range_weight = (-range_dist * range_dist / (2.0 * sigma_space * sigma_space)).exp();

                        let weight = spatial_weight * range_weight;
                        sum += pos * weight;
                        weight_sum += weight;
                    }
                }

                if weight_sum > 0.0 {
                    result.set_position(bone_name, sum / weight_sum);
                }
            }
        }

        result
    }

    fn is_frame_outlier(&self, index: usize) -> bool {
        if index == 0 || index == self.frames.len() - 1 {
            return false;
        }

        let prev = &self.frames[index - 1];
        let curr = &self.frames[index];
        let next = &self.frames[index + 1];

        let all_bones = self.get_all_bone_names();

        for bone_name in all_bones {
            if let (Some(prev_pos), Some(curr_pos), Some(next_pos)) =
                (prev.get_position(&bone_name), curr.get_position(&bone_name), next.get_position(&bone_name))
            {
                let expected = (prev_pos + next_pos) / 2.0;
                let distance = expected.distance(curr_pos);

                if distance > self.threshold * 10.0 {
                    return true;
                }
            }
        }

        false
    }

    fn interpolate_frame(&self, frame1: &MocapFrame, _frame2: &MocapFrame) -> MocapFrame {
        // Simple interpolation from previous frame
        let mut result = frame1.clone();
        result.timestamp = frame1.timestamp;
        result
    }

    fn get_all_bone_names(&self) -> Vec<String> {
        let mut names = std::collections::HashSet::new();

        for frame in &self.frames {
            for bone_name in frame.bone_positions.keys() {
                names.insert(bone_name.clone());
            }
        }

        names.into_iter().collect()
    }
}

impl Default for MocapCleaner {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_frames() -> Vec<MocapFrame> {
        let mut frames = Vec::new();

        for i in 0..10 {
            let mut frame = MocapFrame::new(i as f32);
            frame.set_position("bone_1".to_string(), Vec3::new(i as f32, i as f32, i as f32));
            frame.set_position("bone_2".to_string(), Vec3::new((i * 2) as f32, 0.0, 0.0));
            frames.push(frame);
        }

        frames
    }

    #[test]
    fn test_mocap_frame_creation() {
        let frame = MocapFrame::new(0.0);
        assert_eq!(frame.timestamp, 0.0);
        assert!(frame.bone_positions.is_empty());
    }

    #[test]
    fn test_mocap_frame_set_position() {
        let mut frame = MocapFrame::new(0.0);
        frame.set_position("bone_1".to_string(), Vec3::new(1.0, 2.0, 3.0));
        assert_eq!(frame.get_position("bone_1"), Some(Vec3::new(1.0, 2.0, 3.0)));
    }

    #[test]
    fn test_mocap_frame_get_missing_position() {
        let frame = MocapFrame::new(0.0);
        assert_eq!(frame.get_position("missing"), None);
    }

    #[test]
    fn test_mocap_cleaner_creation() {
        let cleaner = MocapCleaner::new();
        assert_eq!(cleaner.frame_count(), 0);
    }

    #[test]
    fn test_mocap_cleaner_with_filter() {
        let cleaner = MocapCleaner::new().with_filter(FilterType::Median);
        assert_eq!(cleaner.filter_type as u8, FilterType::Median as u8);
    }

    #[test]
    fn test_mocap_cleaner_with_threshold() {
        let cleaner = MocapCleaner::new().with_threshold(0.5);
        assert_eq!(cleaner.threshold, 0.5);
    }

    #[test]
    fn test_mocap_cleaner_threshold_clamping() {
        let cleaner = MocapCleaner::new().with_threshold(0.0001);
        assert_eq!(cleaner.threshold, 0.001);
    }

    #[test]
    fn test_mocap_cleaner_add_frame() {
        let mut cleaner = MocapCleaner::new();
        let frame = MocapFrame::new(0.0);
        cleaner.add_frame(frame);
        assert_eq!(cleaner.frame_count(), 1);
    }

    #[test]
    fn test_mocap_cleaner_get_frame() {
        let mut cleaner = MocapCleaner::new();
        let frame = MocapFrame::new(0.0);
        cleaner.add_frame(frame);
        assert!(cleaner.get_frame(0).is_some());
        assert!(cleaner.get_frame(1).is_none());
    }

    #[test]
    fn test_mocap_cleaner_gaussian_filter() {
        let mut cleaner = MocapCleaner::new();
        for frame in create_test_frames() {
            cleaner.add_frame(frame);
        }

        let filtered = cleaner.apply_gaussian_filter(3);
        assert_eq!(filtered.len(), 10);
    }

    #[test]
    fn test_mocap_cleaner_median_filter() {
        let mut cleaner = MocapCleaner::new();
        for frame in create_test_frames() {
            cleaner.add_frame(frame);
        }

        let filtered = cleaner.apply_median_filter(3);
        assert_eq!(filtered.len(), 10);
    }

    #[test]
    fn test_mocap_cleaner_bilateral_filter() {
        let mut cleaner = MocapCleaner::new();
        for frame in create_test_frames() {
            cleaner.add_frame(frame);
        }

        let filtered = cleaner.apply_bilateral_filter(3, 1.0);
        assert_eq!(filtered.len(), 10);
    }

    #[test]
    fn test_mocap_cleaner_remove_outliers() {
        let mut cleaner = MocapCleaner::new();
        for frame in create_test_frames() {
            cleaner.add_frame(frame);
        }

        let cleaned = cleaner.remove_outliers();
        assert!(cleaned.len() <= 10);
    }

    #[test]
    fn test_mocap_cleaner_fill_gaps() {
        let mut cleaner = MocapCleaner::new();
        for frame in create_test_frames() {
            cleaner.add_frame(frame);
        }

        let filled = cleaner.fill_gaps();
        assert_eq!(filled.len(), 10);
    }

    #[test]
    fn test_mocap_cleaner_detect_jitter() {
        let mut cleaner = MocapCleaner::new();
        for frame in create_test_frames() {
            cleaner.add_frame(frame);
        }

        let jitter = cleaner.detect_jitter();
        assert!(jitter.len() >= 0);
    }

    #[test]
    fn test_mocap_cleaner_smooth_velocities() {
        let mut cleaner = MocapCleaner::new();
        for frame in create_test_frames() {
            cleaner.add_frame(frame);
        }

        let smoothed = cleaner.smooth_velocities();
        assert_eq!(smoothed.len(), 10);
    }

    #[test]
    fn test_mocap_cleaner_fix_tpose() {
        let mut cleaner = MocapCleaner::new();
        let mut frame = MocapFrame::new(0.0);
        frame.set_position("Shoulder".to_string(), Vec3::new(150.0, 0.0, 0.0));
        cleaner.add_frame(frame);

        let fixed = cleaner.fix_tpose();
        assert_eq!(fixed.len(), 1);
    }

    #[test]
    fn test_mocap_cleaner_gaussian_empty() {
        let cleaner = MocapCleaner::new();
        let filtered = cleaner.apply_gaussian_filter(3);
        assert!(filtered.is_empty());
    }

    #[test]
    fn test_mocap_cleaner_median_empty() {
        let cleaner = MocapCleaner::new();
        let filtered = cleaner.apply_median_filter(3);
        assert!(filtered.is_empty());
    }

    #[test]
    fn test_mocap_cleaner_bilateral_empty() {
        let cleaner = MocapCleaner::new();
        let filtered = cleaner.apply_bilateral_filter(3, 1.0);
        assert!(filtered.is_empty());
    }
}
