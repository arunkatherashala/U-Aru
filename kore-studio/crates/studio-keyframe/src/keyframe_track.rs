//! Keyframe track management with insertion, deletion, and tangent control.
//!
//! Provides a core keyframe track that manages keyframe insertion/deletion,
//! tangent mode control, and efficient evaluation of animated values.

use crate::interpolation::{interpolate_value, InterpolationMode};

/// Tangent mode for keyframe interpolation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TangentMode {
    /// Linear interpolation between keyframes.
    Linear,
    /// Smooth cubic interpolation with automatic tangent calculation.
    Smooth,
    /// Stepped interpolation - value holds until next keyframe.
    Stepped,
}

/// A single keyframe with time, value, and tangent mode.
#[derive(Debug, Clone, PartialEq)]
pub struct Keyframe {
    pub time: f32,
    pub value: f32,
    pub tangent_mode: TangentMode,
    pub in_tangent: f32,
    pub out_tangent: f32,
}

impl Keyframe {
    /// Create a new keyframe with automatic tangent calculation.
    pub fn new(time: f32, value: f32, tangent_mode: TangentMode) -> Self {
        Self {
            time,
            value,
            tangent_mode,
            in_tangent: 0.0,
            out_tangent: 0.0,
        }
    }

    /// Set explicit tangent values.
    pub fn with_tangents(mut self, in_tangent: f32, out_tangent: f32) -> Self {
        self.in_tangent = in_tangent;
        self.out_tangent = out_tangent;
        self
    }
}

/// A keyframe animation track containing multiple keyframes.
#[derive(Debug, Clone)]
pub struct KeyframeTrack {
    keyframes: Vec<Keyframe>,
}

impl KeyframeTrack {
    /// Create a new empty keyframe track.
    pub fn new() -> Self {
        Self {
            keyframes: Vec::new(),
        }
    }

    /// Insert a keyframe at the specified time.
    /// If a keyframe exists at that time, it replaces it.
    pub fn insert_keyframe(&mut self, time: f32, value: f32, tangent_mode: TangentMode) {
        let keyframe = Keyframe::new(time, value, tangent_mode);

        // Find insertion point
        match self.keyframes.binary_search_by(|k| k.time.partial_cmp(&time).unwrap()) {
            Ok(idx) => {
                // Replace existing keyframe
                self.keyframes[idx] = keyframe;
            }
            Err(idx) => {
                // Insert at new position
                self.keyframes.insert(idx, keyframe);
            }
        }

        // Update tangents for affected keyframes
        self.update_tangents();
    }

    /// Delete the keyframe at the specified index.
    pub fn delete_keyframe(&mut self, index: usize) {
        if index < self.keyframes.len() {
            self.keyframes.remove(index);
            self.update_tangents();
        }
    }

    /// Delete the keyframe at the specified time (closest match within tolerance).
    pub fn delete_keyframe_at_time(&mut self, time: f32, tolerance: f32) {
        if let Some(idx) = self.keyframes.iter().position(|k| (k.time - time).abs() < tolerance) {
            self.delete_keyframe(idx);
        }
    }

    /// Get the number of keyframes in this track.
    pub fn keyframe_count(&self) -> usize {
        self.keyframes.len()
    }

    /// Get a reference to a keyframe by index.
    pub fn get_keyframe(&self, index: usize) -> Option<&Keyframe> {
        self.keyframes.get(index)
    }

    /// Get a mutable reference to a keyframe by index.
    pub fn get_keyframe_mut(&mut self, index: usize) -> Option<&mut Keyframe> {
        self.keyframes.get_mut(index)
    }

    /// Get all keyframes.
    pub fn keyframes(&self) -> &[Keyframe] {
        &self.keyframes
    }

    /// Find the keyframe indices that bracket the given time.
    fn find_bracketing_keyframes(&self, time: f32) -> Option<(usize, usize)> {
        if self.keyframes.is_empty() {
            return None;
        }

        // Find the first keyframe at or after the given time
        match self.keyframes.binary_search_by(|k| k.time.partial_cmp(&time).unwrap()) {
            Ok(idx) => {
                // Exact match
                if idx > 0 {
                    Some((idx - 1, idx))
                } else {
                    None
                }
            }
            Err(idx) => {
                // Not exact - idx is the insertion point
                if idx > 0 && idx < self.keyframes.len() {
                    Some((idx - 1, idx))
                } else {
                    None
                }
            }
        }
    }

    /// Evaluate the animated value at the specified time.
    pub fn evaluate(&self, time: f32) -> f32 {
        if self.keyframes.is_empty() {
            return 0.0;
        }

        // If before first keyframe, return first value
        if time <= self.keyframes[0].time {
            return self.keyframes[0].value;
        }

        // If after last keyframe, return last value
        if time >= self.keyframes[self.keyframes.len() - 1].time {
            return self.keyframes[self.keyframes.len() - 1].value;
        }

        // Find bracketing keyframes
        if let Some((idx0, idx1)) = self.find_bracketing_keyframes(time) {
            let k0 = &self.keyframes[idx0];
            let k1 = &self.keyframes[idx1];

            let mode = match k0.tangent_mode {
                TangentMode::Linear => InterpolationMode::Linear,
                TangentMode::Smooth => InterpolationMode::Smooth,
                TangentMode::Stepped => InterpolationMode::Stepped,
            };

            let t0 = k0.time;
            let t1 = k1.time;
            let local_t = (time - t0) / (t1 - t0);

            interpolate_value(k0.value, k1.value, local_t, mode, k0.out_tangent, k1.in_tangent)
        } else {
            self.keyframes[0].value
        }
    }

    /// Update tangent values based on neighboring keyframes.
    fn update_tangents(&mut self) {
        let len = self.keyframes.len();

        for i in 0..len {
            match self.keyframes[i].tangent_mode {
                TangentMode::Linear => {
                    // Linear tangents are slopes
                    if i > 0 && i < len - 1 {
                        let k_prev = &self.keyframes[i - 1];
                        let k_curr = &self.keyframes[i];
                        let k_next = &self.keyframes[i + 1];

                        let slope_in = (k_curr.value - k_prev.value) / (k_curr.time - k_prev.time);
                        let slope_out = (k_next.value - k_curr.value) / (k_next.time - k_curr.time);

                        self.keyframes[i].in_tangent = slope_in;
                        self.keyframes[i].out_tangent = slope_out;
                    }
                }
                TangentMode::Smooth => {
                    // Smooth tangents use Catmull-Rom-like averaging
                    if i > 0 && i < len - 1 {
                        let k_prev = &self.keyframes[i - 1];
                        let k_curr = &self.keyframes[i];
                        let k_next = &self.keyframes[i + 1];

                        let slope_in = (k_curr.value - k_prev.value) / (k_curr.time - k_prev.time);
                        let slope_out = (k_next.value - k_curr.value) / (k_next.time - k_curr.time);
                        let avg_slope = (slope_in + slope_out) * 0.5;

                        self.keyframes[i].in_tangent = avg_slope;
                        self.keyframes[i].out_tangent = avg_slope;
                    }
                }
                TangentMode::Stepped => {
                    self.keyframes[i].in_tangent = 0.0;
                    self.keyframes[i].out_tangent = 0.0;
                }
            }
        }
    }

    /// Set tangent mode for a keyframe.
    pub fn set_tangent_mode(&mut self, index: usize, mode: TangentMode) {
        if index < self.keyframes.len() {
            self.keyframes[index].tangent_mode = mode;
            self.update_tangents();
        }
    }

    /// Set explicit tangent values for a keyframe.
    pub fn set_tangents(&mut self, index: usize, in_tangent: f32, out_tangent: f32) {
        if index < self.keyframes.len() {
            self.keyframes[index].in_tangent = in_tangent;
            self.keyframes[index].out_tangent = out_tangent;
        }
    }

    /// Clear all keyframes.
    pub fn clear(&mut self) {
        self.keyframes.clear();
    }

    /// Get the time range [min, max] covered by all keyframes.
    pub fn time_range(&self) -> Option<(f32, f32)> {
        if self.keyframes.is_empty() {
            None
        } else {
            Some((self.keyframes[0].time, self.keyframes[self.keyframes.len() - 1].time))
        }
    }

    /// Get the value range [min, max] of all keyframes.
    pub fn value_range(&self) -> Option<(f32, f32)> {
        if self.keyframes.is_empty() {
            None
        } else {
            let mut min = f32::INFINITY;
            let mut max = f32::NEG_INFINITY;
            for k in &self.keyframes {
                if k.value < min {
                    min = k.value;
                }
                if k.value > max {
                    max = k.value;
                }
            }
            Some((min, max))
        }
    }
}

impl Default for KeyframeTrack {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new_track_is_empty() {
        let track = KeyframeTrack::new();
        assert_eq!(track.keyframe_count(), 0);
    }

    #[test]
    fn test_insert_single_keyframe() {
        let mut track = KeyframeTrack::new();
        track.insert_keyframe(0.0, 50.0, TangentMode::Linear);
        assert_eq!(track.keyframe_count(), 1);
        assert_eq!(track.get_keyframe(0).unwrap().value, 50.0);
    }

    #[test]
    fn test_insert_multiple_keyframes() {
        let mut track = KeyframeTrack::new();
        track.insert_keyframe(0.0, 0.0, TangentMode::Linear);
        track.insert_keyframe(10.0, 100.0, TangentMode::Linear);
        track.insert_keyframe(20.0, 50.0, TangentMode::Linear);
        assert_eq!(track.keyframe_count(), 3);
    }

    #[test]
    fn test_insert_keyframe_maintains_sorted_order() {
        let mut track = KeyframeTrack::new();
        track.insert_keyframe(10.0, 100.0, TangentMode::Linear);
        track.insert_keyframe(0.0, 0.0, TangentMode::Linear);
        track.insert_keyframe(20.0, 50.0, TangentMode::Linear);

        assert_eq!(track.get_keyframe(0).unwrap().time, 0.0);
        assert_eq!(track.get_keyframe(1).unwrap().time, 10.0);
        assert_eq!(track.get_keyframe(2).unwrap().time, 20.0);
    }

    #[test]
    fn test_replace_existing_keyframe() {
        let mut track = KeyframeTrack::new();
        track.insert_keyframe(0.0, 50.0, TangentMode::Linear);
        track.insert_keyframe(0.0, 75.0, TangentMode::Linear);

        assert_eq!(track.keyframe_count(), 1);
        assert_eq!(track.get_keyframe(0).unwrap().value, 75.0);
    }

    #[test]
    fn test_delete_keyframe_by_index() {
        let mut track = KeyframeTrack::new();
        track.insert_keyframe(0.0, 0.0, TangentMode::Linear);
        track.insert_keyframe(10.0, 100.0, TangentMode::Linear);
        track.insert_keyframe(20.0, 50.0, TangentMode::Linear);

        track.delete_keyframe(1);
        assert_eq!(track.keyframe_count(), 2);
        assert_eq!(track.get_keyframe(1).unwrap().time, 20.0);
    }

    #[test]
    fn test_delete_keyframe_at_time() {
        let mut track = KeyframeTrack::new();
        track.insert_keyframe(0.0, 0.0, TangentMode::Linear);
        track.insert_keyframe(10.0, 100.0, TangentMode::Linear);
        track.insert_keyframe(20.0, 50.0, TangentMode::Linear);

        track.delete_keyframe_at_time(10.0, 0.1);
        assert_eq!(track.keyframe_count(), 2);
    }

    #[test]
    fn test_delete_nonexistent_keyframe() {
        let mut track = KeyframeTrack::new();
        track.insert_keyframe(0.0, 0.0, TangentMode::Linear);
        track.delete_keyframe(10);
        assert_eq!(track.keyframe_count(), 1);
    }

    #[test]
    fn test_evaluate_before_first_keyframe() {
        let mut track = KeyframeTrack::new();
        track.insert_keyframe(10.0, 50.0, TangentMode::Linear);

        assert_eq!(track.evaluate(5.0), 50.0);
    }

    #[test]
    fn test_evaluate_after_last_keyframe() {
        let mut track = KeyframeTrack::new();
        track.insert_keyframe(0.0, 50.0, TangentMode::Linear);

        assert_eq!(track.evaluate(100.0), 50.0);
    }

    #[test]
    fn test_evaluate_at_keyframe_time() {
        let mut track = KeyframeTrack::new();
        track.insert_keyframe(0.0, 0.0, TangentMode::Linear);
        track.insert_keyframe(10.0, 100.0, TangentMode::Linear);

        assert_eq!(track.evaluate(0.0), 0.0);
        assert_eq!(track.evaluate(10.0), 100.0);
    }

    #[test]
    fn test_evaluate_linear_interpolation() {
        let mut track = KeyframeTrack::new();
        track.insert_keyframe(0.0, 0.0, TangentMode::Linear);
        track.insert_keyframe(10.0, 100.0, TangentMode::Linear);

        let v5 = track.evaluate(5.0);
        assert!((v5 - 50.0).abs() < 0.01);
    }

    #[test]
    fn test_evaluate_smooth_interpolation() {
        let mut track = KeyframeTrack::new();
        track.insert_keyframe(0.0, 0.0, TangentMode::Smooth);
        track.insert_keyframe(10.0, 100.0, TangentMode::Smooth);

        let v5 = track.evaluate(5.0);
        // Smooth should produce a value close to but not exactly 50
        assert!(v5 > 40.0 && v5 < 60.0);
    }

    #[test]
    fn test_evaluate_stepped_interpolation() {
        let mut track = KeyframeTrack::new();
        track.insert_keyframe(0.0, 0.0, TangentMode::Stepped);
        track.insert_keyframe(10.0, 100.0, TangentMode::Stepped);

        let v5 = track.evaluate(5.0);
        assert_eq!(v5, 0.0);

        let v10 = track.evaluate(10.0);
        assert_eq!(v10, 100.0);
    }

    #[test]
    fn test_mixed_tangent_modes() {
        let mut track = KeyframeTrack::new();
        track.insert_keyframe(0.0, 0.0, TangentMode::Stepped);
        track.insert_keyframe(10.0, 100.0, TangentMode::Linear);
        track.insert_keyframe(20.0, 50.0, TangentMode::Smooth);

        assert_eq!(track.evaluate(5.0), 0.0);
        assert!((track.evaluate(15.0) - 75.0).abs() < 10.0);
    }

    #[test]
    fn test_set_tangent_mode() {
        let mut track = KeyframeTrack::new();
        track.insert_keyframe(0.0, 0.0, TangentMode::Linear);
        track.insert_keyframe(10.0, 100.0, TangentMode::Linear);

        track.set_tangent_mode(0, TangentMode::Smooth);
        assert_eq!(track.get_keyframe(0).unwrap().tangent_mode, TangentMode::Smooth);
    }

    #[test]
    fn test_set_custom_tangents() {
        let mut track = KeyframeTrack::new();
        track.insert_keyframe(0.0, 0.0, TangentMode::Linear);

        track.set_tangents(0, 1.5, 2.5);
        assert_eq!(track.get_keyframe(0).unwrap().in_tangent, 1.5);
        assert_eq!(track.get_keyframe(0).unwrap().out_tangent, 2.5);
    }

    #[test]
    fn test_clear_all_keyframes() {
        let mut track = KeyframeTrack::new();
        track.insert_keyframe(0.0, 0.0, TangentMode::Linear);
        track.insert_keyframe(10.0, 100.0, TangentMode::Linear);

        track.clear();
        assert_eq!(track.keyframe_count(), 0);
    }

    #[test]
    fn test_time_range() {
        let mut track = KeyframeTrack::new();
        track.insert_keyframe(5.0, 50.0, TangentMode::Linear);
        track.insert_keyframe(15.0, 100.0, TangentMode::Linear);

        let (min_time, max_time) = track.time_range().unwrap();
        assert_eq!(min_time, 5.0);
        assert_eq!(max_time, 15.0);
    }

    #[test]
    fn test_time_range_empty_track() {
        let track = KeyframeTrack::new();
        assert!(track.time_range().is_none());
    }

    #[test]
    fn test_value_range() {
        let mut track = KeyframeTrack::new();
        track.insert_keyframe(0.0, 25.0, TangentMode::Linear);
        track.insert_keyframe(10.0, 150.0, TangentMode::Linear);
        track.insert_keyframe(20.0, 75.0, TangentMode::Linear);

        let (min_val, max_val) = track.value_range().unwrap();
        assert_eq!(min_val, 25.0);
        assert_eq!(max_val, 150.0);
    }

    #[test]
    fn test_value_range_empty_track() {
        let track = KeyframeTrack::new();
        assert!(track.value_range().is_none());
    }

    #[test]
    fn test_keyframe_access() {
        let mut track = KeyframeTrack::new();
        track.insert_keyframe(0.0, 0.0, TangentMode::Linear);
        track.insert_keyframe(10.0, 100.0, TangentMode::Linear);

        assert!(track.get_keyframe(0).is_some());
        assert!(track.get_keyframe(1).is_some());
        assert!(track.get_keyframe(2).is_none());
    }

    #[test]
    fn test_keyframe_mut_access() {
        let mut track = KeyframeTrack::new();
        track.insert_keyframe(0.0, 0.0, TangentMode::Linear);

        if let Some(kf) = track.get_keyframe_mut(0) {
            kf.value = 50.0;
        }

        assert_eq!(track.get_keyframe(0).unwrap().value, 50.0);
    }

    #[test]
    fn test_keyframes_slice_access() {
        let mut track = KeyframeTrack::new();
        track.insert_keyframe(0.0, 0.0, TangentMode::Linear);
        track.insert_keyframe(10.0, 100.0, TangentMode::Linear);

        let kfs = track.keyframes();
        assert_eq!(kfs.len(), 2);
        assert_eq!(kfs[0].value, 0.0);
        assert_eq!(kfs[1].value, 100.0);
    }

    #[test]
    fn test_negative_time_values() {
        let mut track = KeyframeTrack::new();
        track.insert_keyframe(-10.0, 0.0, TangentMode::Linear);
        track.insert_keyframe(0.0, 50.0, TangentMode::Linear);
        track.insert_keyframe(10.0, 100.0, TangentMode::Linear);

        assert_eq!(track.evaluate(-10.0), 0.0);
        assert!((track.evaluate(-5.0) - 25.0).abs() < 0.01);
    }

    #[test]
    fn test_duplicate_time_values() {
        let mut track = KeyframeTrack::new();
        track.insert_keyframe(0.0, 0.0, TangentMode::Linear);
        track.insert_keyframe(10.0, 100.0, TangentMode::Linear);
        track.insert_keyframe(10.0, 150.0, TangentMode::Linear);

        assert_eq!(track.keyframe_count(), 2);
        assert_eq!(track.get_keyframe(1).unwrap().value, 150.0);
    }
}
