//! F-curve editing and evaluation with advanced extrapolation modes.
//!
//! Provides comprehensive F-curve functionality including:
//! - Keyframe management with tangent control
//! - Multiple extrapolation modes (constant, linear, repeat, oscillate)
//! - Advanced curve editing capabilities
//! - Sub-frame accuracy evaluation

use crate::keyframe_track::{KeyframeTrack, TangentMode, Keyframe};
use crate::interpolation::InterpolationMode;

/// Extrapolation mode for values outside the keyframe range.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ExtrapolationMode {
    /// Hold the first/last keyframe value.
    Constant,
    /// Extend the curve linearly based on the first/last segment.
    Linear,
    /// Repeat the keyframe pattern.
    Repeat,
    /// Oscillate between first and last values.
    Oscillate,
}

/// A single F-curve segment between two keyframes.
#[derive(Debug, Clone)]
pub struct FCurveSegment {
    pub start_time: f32,
    pub end_time: f32,
    pub start_value: f32,
    pub end_value: f32,
    pub interpolation: InterpolationMode,
}

impl FCurveSegment {
    /// Evaluate the segment at a local time [0, 1].
    pub fn evaluate(&self, local_t: f32) -> f32 {
        use crate::interpolation::{interpolate_linear, interpolate_smooth, interpolate_stepped};

        match self.interpolation {
            InterpolationMode::Linear => {
                interpolate_linear(self.start_value, self.end_value, local_t)
            }
            InterpolationMode::Smooth => {
                interpolate_smooth(self.start_value, self.end_value, local_t, 0.0, 0.0)
            }
            InterpolationMode::Stepped => {
                interpolate_stepped(self.start_value, self.end_value, local_t)
            }
        }
    }
}

/// A complete F-curve with keyframes and extrapolation behavior.
#[derive(Debug, Clone)]
pub struct FCurve {
    track: KeyframeTrack,
    extrapolation_mode: ExtrapolationMode,
}

impl FCurve {
    /// Create a new empty F-curve.
    pub fn new() -> Self {
        Self {
            track: KeyframeTrack::new(),
            extrapolation_mode: ExtrapolationMode::Constant,
        }
    }

    /// Add a keyframe to the F-curve.
    pub fn add_keyframe(
        &mut self,
        time: f32,
        value: f32,
        tangent_mode: TangentMode,
        in_tangent: f32,
        out_tangent: f32,
    ) {
        self.track.insert_keyframe(time, value, tangent_mode);
        if let Some(kf) = self.track.get_keyframe_mut(
            self.track.keyframes().iter().position(|k| k.time == time).unwrap(),
        ) {
            kf.in_tangent = in_tangent;
            kf.out_tangent = out_tangent;
        }
    }

    /// Remove a keyframe by index.
    pub fn remove_keyframe(&mut self, index: usize) {
        self.track.delete_keyframe(index);
    }

    /// Get the number of keyframes.
    pub fn keyframe_count(&self) -> usize {
        self.track.keyframe_count()
    }

    /// Get a keyframe by index.
    pub fn get_keyframe(&self, index: usize) -> Option<&Keyframe> {
        self.track.get_keyframe(index)
    }

    /// Set the extrapolation mode.
    pub fn set_extrapolation_mode(&mut self, mode: ExtrapolationMode) {
        self.extrapolation_mode = mode;
    }

    /// Get the current extrapolation mode.
    pub fn get_extrapolation_mode(&self) -> ExtrapolationMode {
        self.extrapolation_mode
    }

    /// Evaluate the F-curve at a specific time with extrapolation.
    pub fn evaluate(&self, time: f32) -> f32 {
        if self.track.keyframe_count() == 0 {
            return 0.0;
        }

        let keyframes = self.track.keyframes();
        let first_time = keyframes[0].time;
        let last_time = keyframes[keyframes.len() - 1].time;
        let first_value = keyframes[0].value;
        let last_value = keyframes[keyframes.len() - 1].value;

        // Handle times within the keyframe range
        if time >= first_time && time <= last_time {
            return self.track.evaluate(time);
        }

        // Handle extrapolation before first keyframe
        if time < first_time {
            return self.extrapolate_before(time, first_time, first_value);
        }

        // Handle extrapolation after last keyframe
        if time > last_time {
            return self.extrapolate_after(time, last_time, last_value);
        }

        0.0
    }

    /// Extrapolate before the first keyframe.
    fn extrapolate_before(&self, time: f32, first_time: f32, first_value: f32) -> f32 {
        match self.extrapolation_mode {
            ExtrapolationMode::Constant => first_value,
            ExtrapolationMode::Linear => {
                let keyframes = self.track.keyframes();
                if keyframes.len() >= 2 {
                    let slope = (keyframes[1].value - keyframes[0].value)
                        / (keyframes[1].time - keyframes[0].time);
                    first_value + slope * (time - first_time)
                } else {
                    first_value
                }
            }
            ExtrapolationMode::Repeat => {
                let keyframes = self.track.keyframes();
                let range = keyframes[keyframes.len() - 1].time - keyframes[0].time;
                if range > 0.0 {
                    let offset = (first_time - time) % range;
                    self.evaluate(first_time - offset)
                } else {
                    first_value
                }
            }
            ExtrapolationMode::Oscillate => {
                let keyframes = self.track.keyframes();
                let range = keyframes[keyframes.len() - 1].time - keyframes[0].time;
                if range > 0.0 {
                    let last_value = keyframes[keyframes.len() - 1].value;
                    let distance = (first_time - time) % (2.0 * range);
                    let reflected_time = if distance < range {
                        first_time - distance
                    } else {
                        keyframes[keyframes.len() - 1].time - (distance - range)
                    };
                    self.evaluate(reflected_time.clamp(first_time, keyframes[keyframes.len() - 1].time))
                } else {
                    first_value
                }
            }
        }
    }

    /// Extrapolate after the last keyframe.
    fn extrapolate_after(&self, time: f32, last_time: f32, last_value: f32) -> f32 {
        match self.extrapolation_mode {
            ExtrapolationMode::Constant => last_value,
            ExtrapolationMode::Linear => {
                let keyframes = self.track.keyframes();
                if keyframes.len() >= 2 {
                    let n = keyframes.len();
                    let slope = (keyframes[n - 1].value - keyframes[n - 2].value)
                        / (keyframes[n - 1].time - keyframes[n - 2].time);
                    last_value + slope * (time - last_time)
                } else {
                    last_value
                }
            }
            ExtrapolationMode::Repeat => {
                let keyframes = self.track.keyframes();
                let first_time = keyframes[0].time;
                let range = last_time - first_time;
                if range > 0.0 {
                    let offset = (time - last_time) % range;
                    self.evaluate(first_time + offset)
                } else {
                    last_value
                }
            }
            ExtrapolationMode::Oscillate => {
                let keyframes = self.track.keyframes();
                let first_time = keyframes[0].time;
                let range = last_time - first_time;
                if range > 0.0 {
                    let distance = (time - last_time) % (2.0 * range);
                    let reflected_time = if distance < range {
                        last_time + distance
                    } else {
                        first_time + (distance - range)
                    };
                    self.evaluate(reflected_time.clamp(first_time, last_time))
                } else {
                    last_value
                }
            }
        }
    }

    /// Get all segments in the curve.
    pub fn get_segments(&self) -> Vec<FCurveSegment> {
        let keyframes = self.track.keyframes();
        let mut segments = Vec::new();

        for i in 0..keyframes.len() - 1 {
            let k0 = &keyframes[i];
            let k1 = &keyframes[i + 1];

            let interpolation = match k0.tangent_mode {
                TangentMode::Linear => InterpolationMode::Linear,
                TangentMode::Smooth => InterpolationMode::Smooth,
                TangentMode::Stepped => InterpolationMode::Stepped,
            };

            segments.push(FCurveSegment {
                start_time: k0.time,
                end_time: k1.time,
                start_value: k0.value,
                end_value: k1.value,
                interpolation,
            });
        }

        segments
    }

    /// Modify a keyframe's value.
    pub fn set_keyframe_value(&mut self, index: usize, value: f32) {
        if let Some(kf) = self.track.get_keyframe_mut(index) {
            kf.value = value;
        }
    }

    /// Modify a keyframe's time.
    pub fn set_keyframe_time(&mut self, index: usize, time: f32) {
        if let Some(kf) = self.track.get_keyframe_mut(index) {
            kf.time = time;
        }
        // Re-sort by removing and re-inserting
        if let Some(kf) = self.track.get_keyframe(index) {
            let (time, value, mode) = (kf.time, kf.value, kf.tangent_mode);
            self.track.delete_keyframe(index);
            self.track.insert_keyframe(time, value, mode);
        }
    }

    /// Modify a keyframe's tangent mode.
    pub fn set_keyframe_tangent_mode(&mut self, index: usize, mode: TangentMode) {
        self.track.set_tangent_mode(index, mode);
    }

    /// Set explicit tangent values for a keyframe.
    pub fn set_keyframe_tangents(&mut self, index: usize, in_t: f32, out_t: f32) {
        self.track.set_tangents(index, in_t, out_t);
    }

    /// Get the time range of the F-curve.
    pub fn time_range(&self) -> Option<(f32, f32)> {
        self.track.time_range()
    }

    /// Get the value range of the F-curve.
    pub fn value_range(&self) -> Option<(f32, f32)> {
        self.track.value_range()
    }

    /// Clear all keyframes from the F-curve.
    pub fn clear(&mut self) {
        self.track.clear();
    }

    /// Sample the curve at regular intervals.
    pub fn sample(&self, start_time: f32, end_time: f32, sample_count: usize) -> Vec<(f32, f32)> {
        let mut samples = Vec::new();
        if sample_count == 0 {
            return samples;
        }

        for i in 0..sample_count {
            let t = start_time + (end_time - start_time) * (i as f32) / (sample_count as f32 - 1.0);
            let v = self.evaluate(t);
            samples.push((t, v));
        }

        samples
    }
}

impl Default for FCurve {
    fn default() -> Self {
        Self::new()
    }
}

/// Evaluate an F-curve at a given time.
pub fn fcurve_evaluate(curve: &FCurve, time: f32) -> f32 {
    curve.evaluate(time)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new_fcurve() {
        let fcurve = FCurve::new();
        assert_eq!(fcurve.keyframe_count(), 0);
    }

    #[test]
    fn test_add_keyframe() {
        let mut fcurve = FCurve::new();
        fcurve.add_keyframe(0.0, 50.0, TangentMode::Linear, 0.0, 0.0);
        assert_eq!(fcurve.keyframe_count(), 1);
    }

    #[test]
    fn test_add_multiple_keyframes() {
        let mut fcurve = FCurve::new();
        fcurve.add_keyframe(0.0, 0.0, TangentMode::Linear, 0.0, 0.0);
        fcurve.add_keyframe(10.0, 100.0, TangentMode::Linear, 0.0, 0.0);
        fcurve.add_keyframe(20.0, 50.0, TangentMode::Linear, 0.0, 0.0);
        assert_eq!(fcurve.keyframe_count(), 3);
    }

    #[test]
    fn test_remove_keyframe() {
        let mut fcurve = FCurve::new();
        fcurve.add_keyframe(0.0, 0.0, TangentMode::Linear, 0.0, 0.0);
        fcurve.add_keyframe(10.0, 100.0, TangentMode::Linear, 0.0, 0.0);
        fcurve.remove_keyframe(0);
        assert_eq!(fcurve.keyframe_count(), 1);
    }

    #[test]
    fn test_evaluate_empty_curve() {
        let fcurve = FCurve::new();
        assert_eq!(fcurve.evaluate(5.0), 0.0);
    }

    #[test]
    fn test_evaluate_single_keyframe() {
        let mut fcurve = FCurve::new();
        fcurve.add_keyframe(0.0, 50.0, TangentMode::Linear, 0.0, 0.0);
        assert_eq!(fcurve.evaluate(5.0), 50.0);
    }

    #[test]
    fn test_evaluate_between_keyframes() {
        let mut fcurve = FCurve::new();
        fcurve.add_keyframe(0.0, 0.0, TangentMode::Linear, 0.0, 0.0);
        fcurve.add_keyframe(10.0, 100.0, TangentMode::Linear, 0.0, 0.0);

        let v5 = fcurve.evaluate(5.0);
        assert!((v5 - 50.0).abs() < 0.01);
    }

    #[test]
    fn test_extrapolation_constant_before() {
        let mut fcurve = FCurve::new();
        fcurve.set_extrapolation_mode(ExtrapolationMode::Constant);
        fcurve.add_keyframe(10.0, 50.0, TangentMode::Linear, 0.0, 0.0);

        assert_eq!(fcurve.evaluate(5.0), 50.0);
    }

    #[test]
    fn test_extrapolation_constant_after() {
        let mut fcurve = FCurve::new();
        fcurve.set_extrapolation_mode(ExtrapolationMode::Constant);
        fcurve.add_keyframe(0.0, 50.0, TangentMode::Linear, 0.0, 0.0);

        assert_eq!(fcurve.evaluate(100.0), 50.0);
    }

    #[test]
    fn test_extrapolation_linear_before() {
        let mut fcurve = FCurve::new();
        fcurve.set_extrapolation_mode(ExtrapolationMode::Linear);
        fcurve.add_keyframe(0.0, 0.0, TangentMode::Linear, 0.0, 0.0);
        fcurve.add_keyframe(10.0, 100.0, TangentMode::Linear, 0.0, 0.0);

        let v_before = fcurve.evaluate(-5.0);
        assert!(v_before < 0.0);
    }

    #[test]
    fn test_extrapolation_linear_after() {
        let mut fcurve = FCurve::new();
        fcurve.set_extrapolation_mode(ExtrapolationMode::Linear);
        fcurve.add_keyframe(0.0, 0.0, TangentMode::Linear, 0.0, 0.0);
        fcurve.add_keyframe(10.0, 100.0, TangentMode::Linear, 0.0, 0.0);

        let v_after = fcurve.evaluate(15.0);
        assert!(v_after > 100.0);
    }

    #[test]
    fn test_extrapolation_repeat() {
        let mut fcurve = FCurve::new();
        fcurve.set_extrapolation_mode(ExtrapolationMode::Repeat);
        fcurve.add_keyframe(0.0, 0.0, TangentMode::Linear, 0.0, 0.0);
        fcurve.add_keyframe(10.0, 100.0, TangentMode::Linear, 0.0, 0.0);

        let v_repeat = fcurve.evaluate(20.0);
        assert!(v_repeat >= 0.0 && v_repeat <= 100.0);
    }

    #[test]
    fn test_extrapolation_oscillate() {
        let mut fcurve = FCurve::new();
        fcurve.set_extrapolation_mode(ExtrapolationMode::Oscillate);
        fcurve.add_keyframe(0.0, 0.0, TangentMode::Linear, 0.0, 0.0);
        fcurve.add_keyframe(10.0, 100.0, TangentMode::Linear, 0.0, 0.0);

        let v_oscillate = fcurve.evaluate(20.0);
        assert!(v_oscillate >= 0.0 && v_oscillate <= 100.0);
    }

    #[test]
    fn test_set_keyframe_value() {
        let mut fcurve = FCurve::new();
        fcurve.add_keyframe(0.0, 50.0, TangentMode::Linear, 0.0, 0.0);
        fcurve.set_keyframe_value(0, 100.0);

        assert_eq!(fcurve.get_keyframe(0).unwrap().value, 100.0);
    }

    #[test]
    fn test_set_keyframe_tangent_mode() {
        let mut fcurve = FCurve::new();
        fcurve.add_keyframe(0.0, 50.0, TangentMode::Linear, 0.0, 0.0);
        fcurve.set_keyframe_tangent_mode(0, TangentMode::Smooth);

        assert_eq!(fcurve.get_keyframe(0).unwrap().tangent_mode, TangentMode::Smooth);
    }

    #[test]
    fn test_set_keyframe_tangents() {
        let mut fcurve = FCurve::new();
        fcurve.add_keyframe(0.0, 50.0, TangentMode::Linear, 0.0, 0.0);
        fcurve.set_keyframe_tangents(0, 1.5, 2.5);

        assert_eq!(fcurve.get_keyframe(0).unwrap().in_tangent, 1.5);
        assert_eq!(fcurve.get_keyframe(0).unwrap().out_tangent, 2.5);
    }

    #[test]
    fn test_get_segments() {
        let mut fcurve = FCurve::new();
        fcurve.add_keyframe(0.0, 0.0, TangentMode::Linear, 0.0, 0.0);
        fcurve.add_keyframe(10.0, 100.0, TangentMode::Linear, 0.0, 0.0);

        let segments = fcurve.get_segments();
        assert_eq!(segments.len(), 1);
        assert_eq!(segments[0].start_value, 0.0);
        assert_eq!(segments[0].end_value, 100.0);
    }

    #[test]
    fn test_time_range() {
        let mut fcurve = FCurve::new();
        fcurve.add_keyframe(5.0, 50.0, TangentMode::Linear, 0.0, 0.0);
        fcurve.add_keyframe(15.0, 100.0, TangentMode::Linear, 0.0, 0.0);

        let (min_time, max_time) = fcurve.time_range().unwrap();
        assert_eq!(min_time, 5.0);
        assert_eq!(max_time, 15.0);
    }

    #[test]
    fn test_value_range() {
        let mut fcurve = FCurve::new();
        fcurve.add_keyframe(0.0, 25.0, TangentMode::Linear, 0.0, 0.0);
        fcurve.add_keyframe(10.0, 150.0, TangentMode::Linear, 0.0, 0.0);

        let (min_val, max_val) = fcurve.value_range().unwrap();
        assert_eq!(min_val, 25.0);
        assert_eq!(max_val, 150.0);
    }

    #[test]
    fn test_clear() {
        let mut fcurve = FCurve::new();
        fcurve.add_keyframe(0.0, 50.0, TangentMode::Linear, 0.0, 0.0);
        fcurve.clear();

        assert_eq!(fcurve.keyframe_count(), 0);
    }

    #[test]
    fn test_sample() {
        let mut fcurve = FCurve::new();
        fcurve.add_keyframe(0.0, 0.0, TangentMode::Linear, 0.0, 0.0);
        fcurve.add_keyframe(10.0, 100.0, TangentMode::Linear, 0.0, 0.0);

        let samples = fcurve.sample(0.0, 10.0, 11);
        assert_eq!(samples.len(), 11);
        assert!((samples[0].1 - 0.0).abs() < 0.01);
        assert!((samples[10].1 - 100.0).abs() < 0.01);
    }

    #[test]
    fn test_mixed_tangent_modes() {
        let mut fcurve = FCurve::new();
        fcurve.add_keyframe(0.0, 0.0, TangentMode::Stepped, 0.0, 0.0);
        fcurve.add_keyframe(10.0, 100.0, TangentMode::Linear, 0.0, 0.0);
        fcurve.add_keyframe(20.0, 50.0, TangentMode::Smooth, 0.0, 0.0);

        assert_eq!(fcurve.evaluate(5.0), 0.0);
        assert!((fcurve.evaluate(15.0) - 75.0).abs() < 10.0);
    }

    #[test]
    fn test_fcurve_evaluate_function() {
        let mut fcurve = FCurve::new();
        fcurve.add_keyframe(0.0, 0.0, TangentMode::Linear, 0.0, 0.0);
        fcurve.add_keyframe(10.0, 100.0, TangentMode::Linear, 0.0, 0.0);

        let result = fcurve_evaluate(&fcurve, 5.0);
        assert!((result - 50.0).abs() < 0.01);
    }

    #[test]
    fn test_negative_times() {
        let mut fcurve = FCurve::new();
        fcurve.set_extrapolation_mode(ExtrapolationMode::Linear);
        fcurve.add_keyframe(-10.0, 0.0, TangentMode::Linear, 0.0, 0.0);
        fcurve.add_keyframe(0.0, 100.0, TangentMode::Linear, 0.0, 0.0);

        let v_neg = fcurve.evaluate(-15.0);
        assert!(v_neg < 0.0);
    }

    #[test]
    fn test_large_time_values() {
        let mut fcurve = FCurve::new();
        fcurve.add_keyframe(1000.0, 0.0, TangentMode::Linear, 0.0, 0.0);
        fcurve.add_keyframe(2000.0, 100.0, TangentMode::Linear, 0.0, 0.0);

        let v_mid = fcurve.evaluate(1500.0);
        assert!((v_mid - 50.0).abs() < 0.01);
    }

    #[test]
    fn test_decimal_precision() {
        let mut fcurve = FCurve::new();
        fcurve.add_keyframe(0.0, 0.1, TangentMode::Linear, 0.0, 0.0);
        fcurve.add_keyframe(1.0, 0.9, TangentMode::Linear, 0.0, 0.0);

        let v_mid = fcurve.evaluate(0.5);
        assert!((v_mid - 0.5).abs() < 0.01);
    }
}
