//! Studio Keyframe Animation System for KORE Studio
//!
//! Provides a production-quality keyframe animation system with:
//! - Keyframe track management with insertion/deletion and tangent control
//! - Multiple interpolation modes (linear, smooth, stepped)
//! - F-curve editing with extrapolation support
//! - Sub-frame accuracy for precise animation control

pub mod keyframe_track;
pub mod interpolation;
pub mod fcurve;

pub use keyframe_track::{Keyframe, KeyframeTrack, TangentMode};
pub use interpolation::{InterpolationMode, interpolate_value, interpolate_smooth, interpolate_linear, interpolate_stepped};
pub use fcurve::{FCurve, FCurveSegment, ExtrapolationMode, fcurve_evaluate};

/// A normalized time value in the range [0, 1] relative to a keyframe interval.
pub type NormalizedTime = f32;

/// An animation value - can be any floating-point scalar.
pub type AnimValue = f32;

#[cfg(test)]
mod integration_tests {
    use super::*;

    #[test]
    fn test_complete_keyframe_animation_workflow() {
        let mut track = KeyframeTrack::new();
        track.insert_keyframe(0.0, 0.0, TangentMode::Linear);
        track.insert_keyframe(10.0, 100.0, TangentMode::Smooth);
        track.insert_keyframe(20.0, 50.0, TangentMode::Linear);

        assert_eq!(track.keyframe_count(), 3);

        let v5 = track.evaluate(5.0);
        assert!(v5 > 0.0 && v5 < 100.0);

        let v15 = track.evaluate(15.0);
        assert!(v15 > 50.0 && v15 < 100.0);
    }

    #[test]
    fn test_fcurve_with_smooth_interpolation() {
        let mut fcurve = FCurve::new();
        fcurve.add_keyframe(0.0, 0.0, TangentMode::Smooth, 0.0, 0.0);
        fcurve.add_keyframe(10.0, 100.0, TangentMode::Smooth, 0.0, 0.0);
        fcurve.add_keyframe(20.0, 50.0, TangentMode::Smooth, 0.0, 0.0);

        let mid = fcurve.evaluate(5.0);
        assert!(mid > 0.0 && mid < 100.0);

        let interpolation_smooth = mid > 20.0;
        assert!(interpolation_smooth, "Smooth interpolation should produce higher values than linear");
    }

    #[test]
    fn test_mixed_tangent_modes() {
        let mut track = KeyframeTrack::new();
        track.insert_keyframe(0.0, 0.0, TangentMode::Stepped);
        track.insert_keyframe(10.0, 100.0, TangentMode::Linear);
        track.insert_keyframe(20.0, 50.0, TangentMode::Smooth);

        let v5 = track.evaluate(5.0);
        assert_eq!(v5, 0.0, "Stepped interpolation should hold value");

        let v15 = track.evaluate(15.0);
        assert!(v15 > 50.0 && v15 < 100.0);
    }

    #[test]
    fn test_keyframe_deletion_maintains_continuity() {
        let mut track = KeyframeTrack::new();
        track.insert_keyframe(0.0, 0.0, TangentMode::Linear);
        track.insert_keyframe(10.0, 100.0, TangentMode::Linear);
        track.insert_keyframe(20.0, 50.0, TangentMode::Linear);
        track.insert_keyframe(30.0, 150.0, TangentMode::Linear);

        track.delete_keyframe(1);
        assert_eq!(track.keyframe_count(), 3);

        let v15 = track.evaluate(15.0);
        assert!(v15 > 50.0);
    }

    #[test]
    fn test_fcurve_extrapolation_modes() {
        let mut fcurve = FCurve::new();
        fcurve.set_extrapolation_mode(ExtrapolationMode::Repeat);
        fcurve.add_keyframe(0.0, 0.0, TangentMode::Linear, 0.0, 0.0);
        fcurve.add_keyframe(10.0, 100.0, TangentMode::Linear, 0.0, 0.0);

        // Before first keyframe
        let before = fcurve.evaluate(-5.0);
        assert!(before >= 0.0);

        // After last keyframe
        let after = fcurve.evaluate(15.0);
        assert!(after >= 0.0);
    }

    #[test]
    fn test_sub_frame_accuracy() {
        let mut track = KeyframeTrack::new();
        track.insert_keyframe(0.0, 0.0, TangentMode::Linear);
        track.insert_keyframe(1.0, 10.0, TangentMode::Linear);

        // Test multiple positions within the frame
        let v0_1 = track.evaluate(0.1);
        let v0_2 = track.evaluate(0.2);
        let v0_3 = track.evaluate(0.3);

        assert!(v0_1 > 0.0);
        assert!(v0_2 > v0_1);
        assert!(v0_3 > v0_2);
        assert!(v0_3 < 10.0);
    }
}
