//! Multiple interpolation modes for smooth and accurate keyframe animation.
//!
//! Supports linear, smooth (cubic), and stepped interpolation with
//! sub-frame accuracy and production-quality curve evaluation.

/// Interpolation mode for keyframe transitions.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum InterpolationMode {
    /// Linear interpolation - constant velocity between keyframes.
    Linear,
    /// Smooth cubic interpolation - eased curves with tangent control.
    Smooth,
    /// Stepped interpolation - value holds until next keyframe.
    Stepped,
}

/// Interpolate between two values using the specified mode.
///
/// # Arguments
/// * `v0` - Start value
/// * `v1` - End value
/// * `t` - Normalized time in range [0, 1]
/// * `mode` - Interpolation mode
/// * `tangent_in` - Input tangent for smooth interpolation
/// * `tangent_out` - Output tangent for smooth interpolation
pub fn interpolate_value(
    v0: f32,
    v1: f32,
    t: f32,
    mode: InterpolationMode,
    tangent_in: f32,
    tangent_out: f32,
) -> f32 {
    match mode {
        InterpolationMode::Linear => interpolate_linear(v0, v1, t),
        InterpolationMode::Smooth => interpolate_smooth(v0, v1, t, tangent_in, tangent_out),
        InterpolationMode::Stepped => interpolate_stepped(v0, v1, t),
    }
}

/// Linear interpolation between two values.
///
/// Provides constant velocity interpolation.
/// Formula: v = v0 + (v1 - v0) * t
#[inline]
pub fn interpolate_linear(v0: f32, v1: f32, t: f32) -> f32 {
    v0 + (v1 - v0) * t
}

/// Smooth cubic interpolation between two values.
///
/// Uses Hermite cubic interpolation for smooth curves.
/// Takes tangent values into account for more natural motion.
///
/// # Arguments
/// * `v0` - Start value
/// * `v1` - End value
/// * `t` - Normalized time in [0, 1]
/// * `tangent_out` - Output tangent from start keyframe
/// * `tangent_in` - Input tangent to end keyframe
pub fn interpolate_smooth(
    v0: f32,
    v1: f32,
    t: f32,
    tangent_out: f32,
    tangent_in: f32,
) -> f32 {
    // Hermite cubic basis functions
    let t2 = t * t;
    let t3 = t2 * t;

    let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
    let h10 = t3 - 2.0 * t2 + t;
    let h01 = -2.0 * t3 + 3.0 * t2;
    let h11 = t3 - t2;

    h00 * v0 + h10 * tangent_out + h01 * v1 + h11 * tangent_in
}

/// Stepped interpolation between two values.
///
/// Returns v0 until t approaches 1.0, then switches to v1.
/// The transition occurs at t = 0.5 for a simple step function.
#[inline]
pub fn interpolate_stepped(v0: f32, v1: f32, t: f32) -> f32 {
    if t < 0.5 {
        v0
    } else {
        v1
    }
}

/// Ease-in-out function for smooth acceleration/deceleration.
/// Useful for creating natural-looking animations.
#[inline]
pub fn easing_smooth_step(t: f32) -> f32 {
    let clamped = t.clamp(0.0, 1.0);
    clamped * clamped * (3.0 - 2.0 * clamped)
}

/// Ease-in cubic function.
#[inline]
pub fn easing_ease_in_cubic(t: f32) -> f32 {
    let clamped = t.clamp(0.0, 1.0);
    clamped * clamped * clamped
}

/// Ease-out cubic function.
#[inline]
pub fn easing_ease_out_cubic(t: f32) -> f32 {
    let clamped = t.clamp(0.0, 1.0);
    let f = clamped - 1.0;
    f * f * f + 1.0
}

/// Ease-in-out cubic function.
#[inline]
pub fn easing_ease_in_out_cubic(t: f32) -> f32 {
    let clamped = t.clamp(0.0, 1.0);
    if clamped < 0.5 {
        4.0 * clamped * clamped * clamped
    } else {
        let f = 2.0 * clamped - 2.0;
        1.0 + f * f * f / 2.0
    }
}

/// Catmull-Rom interpolation - smoother than Hermite for auto-tangent curves.
pub fn interpolate_catmull_rom(
    v_prev: f32,
    v0: f32,
    v1: f32,
    v_next: f32,
    t: f32,
) -> f32 {
    let t2 = t * t;
    let t3 = t2 * t;

    let a0 = -0.5 * v_prev + 1.5 * v0 - 1.5 * v1 + 0.5 * v_next;
    let a1 = v_prev - 2.5 * v0 + 2.0 * v1 - 0.5 * v_next;
    let a2 = -0.5 * v_prev + 0.5 * v1;
    let a3 = v0;

    a0 * t3 + a1 * t2 + a2 * t + a3
}

/// B-spline cubic interpolation for ultra-smooth curves.
pub fn interpolate_bspline(
    v_prev: f32,
    v0: f32,
    v1: f32,
    v_next: f32,
    t: f32,
) -> f32 {
    let t2 = t * t;
    let t3 = t2 * t;

    let mt = 1.0 - t;
    let mt2 = mt * mt;
    let mt3 = mt2 * mt;

    let b0 = mt3 / 6.0;
    let b1 = (3.0 * t3 - 6.0 * t2 + 4.0) / 6.0;
    let b2 = (-3.0 * t3 + 3.0 * t2 + 3.0 * t + 1.0) / 6.0;
    let b3 = t3 / 6.0;

    b0 * v_prev + b1 * v0 + b2 * v1 + b3 * v_next
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_linear_start() {
        let result = interpolate_linear(0.0, 100.0, 0.0);
        assert_eq!(result, 0.0);
    }

    #[test]
    fn test_linear_end() {
        let result = interpolate_linear(0.0, 100.0, 1.0);
        assert_eq!(result, 100.0);
    }

    #[test]
    fn test_linear_mid() {
        let result = interpolate_linear(0.0, 100.0, 0.5);
        assert_eq!(result, 50.0);
    }

    #[test]
    fn test_linear_quarter() {
        let result = interpolate_linear(0.0, 100.0, 0.25);
        assert_eq!(result, 25.0);
    }

    #[test]
    fn test_linear_three_quarters() {
        let result = interpolate_linear(0.0, 100.0, 0.75);
        assert_eq!(result, 75.0);
    }

    #[test]
    fn test_linear_sub_frame() {
        let v1 = interpolate_linear(0.0, 100.0, 0.1);
        let v2 = interpolate_linear(0.0, 100.0, 0.2);
        let v3 = interpolate_linear(0.0, 100.0, 0.3);

        assert!(v1 > 0.0);
        assert!(v2 > v1);
        assert!(v3 > v2);
    }

    #[test]
    fn test_linear_negative_values() {
        let result = interpolate_linear(-100.0, 100.0, 0.5);
        assert_eq!(result, 0.0);
    }

    #[test]
    fn test_linear_decimal_values() {
        let result = interpolate_linear(0.5, 1.5, 0.5);
        assert!((result - 1.0).abs() < 0.001);
    }

    #[test]
    fn test_smooth_start() {
        let result = interpolate_smooth(0.0, 100.0, 0.0, 0.0, 0.0);
        assert!((result - 0.0).abs() < 0.001);
    }

    #[test]
    fn test_smooth_end() {
        let result = interpolate_smooth(0.0, 100.0, 1.0, 0.0, 0.0);
        assert!((result - 100.0).abs() < 0.001);
    }

    #[test]
    fn test_smooth_mid() {
        let result = interpolate_smooth(0.0, 100.0, 0.5, 0.0, 0.0);
        assert!((result - 50.0).abs() < 0.001);
    }

    #[test]
    fn test_smooth_vs_linear() {
        let linear = interpolate_linear(0.0, 100.0, 0.5);
        let smooth = interpolate_smooth(0.0, 100.0, 0.5, 0.0, 0.0);

        assert!((linear - smooth).abs() < 0.001);
    }

    #[test]
    fn test_smooth_with_tangents() {
        let result_no_tangent = interpolate_smooth(0.0, 100.0, 0.5, 0.0, 0.0);
        let result_with_tangent = interpolate_smooth(0.0, 100.0, 0.5, 10.0, 10.0);

        assert!(result_with_tangent > result_no_tangent);
    }

    #[test]
    fn test_stepped_start() {
        let result = interpolate_stepped(0.0, 100.0, 0.0);
        assert_eq!(result, 0.0);
    }

    #[test]
    fn test_stepped_before_mid() {
        let result = interpolate_stepped(0.0, 100.0, 0.49);
        assert_eq!(result, 0.0);
    }

    #[test]
    fn test_stepped_at_mid() {
        let result = interpolate_stepped(0.0, 100.0, 0.5);
        assert_eq!(result, 100.0);
    }

    #[test]
    fn test_stepped_end() {
        let result = interpolate_stepped(0.0, 100.0, 1.0);
        assert_eq!(result, 100.0);
    }

    #[test]
    fn test_easing_smooth_step_start() {
        let result = easing_smooth_step(0.0);
        assert_eq!(result, 0.0);
    }

    #[test]
    fn test_easing_smooth_step_end() {
        let result = easing_smooth_step(1.0);
        assert_eq!(result, 1.0);
    }

    #[test]
    fn test_easing_smooth_step_mid() {
        let result = easing_smooth_step(0.5);
        assert_eq!(result, 0.5);
    }

    #[test]
    fn test_easing_ease_in_cubic_start() {
        let result = easing_ease_in_cubic(0.0);
        assert_eq!(result, 0.0);
    }

    #[test]
    fn test_easing_ease_in_cubic_end() {
        let result = easing_ease_in_cubic(1.0);
        assert_eq!(result, 1.0);
    }

    #[test]
    fn test_easing_ease_out_cubic_start() {
        let result = easing_ease_out_cubic(0.0);
        assert_eq!(result, 0.0);
    }

    #[test]
    fn test_easing_ease_out_cubic_end() {
        let result = easing_ease_out_cubic(1.0);
        assert_eq!(result, 1.0);
    }

    #[test]
    fn test_easing_ease_in_out_cubic_start() {
        let result = easing_ease_in_out_cubic(0.0);
        assert_eq!(result, 0.0);
    }

    #[test]
    fn test_easing_ease_in_out_cubic_end() {
        let result = easing_ease_in_out_cubic(1.0);
        assert_eq!(result, 1.0);
    }

    #[test]
    fn test_catmull_rom_basic() {
        let result = interpolate_catmull_rom(0.0, 50.0, 100.0, 150.0, 0.5);
        assert!(result > 50.0 && result < 100.0);
    }

    #[test]
    fn test_bspline_basic() {
        let result = interpolate_bspline(0.0, 50.0, 100.0, 150.0, 0.5);
        assert!(result > 50.0 && result < 100.0);
    }

    #[test]
    fn test_interpolate_value_linear() {
        let result = interpolate_value(0.0, 100.0, 0.5, InterpolationMode::Linear, 0.0, 0.0);
        assert_eq!(result, 50.0);
    }

    #[test]
    fn test_interpolate_value_smooth() {
        let result = interpolate_value(0.0, 100.0, 0.5, InterpolationMode::Smooth, 0.0, 0.0);
        assert!((result - 50.0).abs() < 0.001);
    }

    #[test]
    fn test_interpolate_value_stepped() {
        let result = interpolate_value(0.0, 100.0, 0.5, InterpolationMode::Stepped, 0.0, 0.0);
        assert_eq!(result, 100.0);
    }
}
