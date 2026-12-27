//! Multiple interpolation modes for smooth and accurate keyframe animation.

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum InterpolationMode { Linear, Smooth, Stepped }

pub fn interpolate_value(v0: f32, v1: f32, t: f32, mode: InterpolationMode, tangent_in: f32, tangent_out: f32) -> f32 {
    match mode {
        InterpolationMode::Linear => interpolate_linear(v0, v1, t),
        InterpolationMode::Smooth => interpolate_smooth(v0, v1, t, tangent_in, tangent_out),
        InterpolationMode::Stepped => interpolate_stepped(v0, v1, t),
    }
}

#[inline]
pub fn interpolate_linear(v0: f32, v1: f32, t: f32) -> f32 { v0 + (v1 - v0) * t }

pub fn interpolate_smooth(v0: f32, v1: f32, t: f32, tangent_out: f32, tangent_in: f32) -> f32 {
    let t2 = t * t; let t3 = t2 * t;
    let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
    let h10 = t3 - 2.0 * t2 + t;
    let h01 = -2.0 * t3 + 3.0 * t2;
    let h11 = t3 - t2;
    h00 * v0 + h10 * tangent_out + h01 * v1 + h11 * tangent_in
}

#[inline]
pub fn interpolate_stepped(v0: f32, v1: f32, t: f32) -> f32 { if t < 0.5 { v0 } else { v1 } }

#[inline]
pub fn easing_smooth_step(t: f32) -> f32 {
    let clamped = t.clamp(0.0, 1.0);
    clamped * clamped * (3.0 - 2.0 * clamped)
}

#[inline]
pub fn easing_ease_in_cubic(t: f32) -> f32 {
    let clamped = t.clamp(0.0, 1.0);
    clamped * clamped * clamped
}

#[inline]
pub fn easing_ease_out_cubic(t: f32) -> f32 {
    let clamped = t.clamp(0.0, 1.0);
    let f = clamped - 1.0;
    f * f * f + 1.0
}

pub fn interpolate_catmull_rom(v_prev: f32, v0: f32, v1: f32, v_next: f32, t: f32) -> f32 {
    let t2 = t * t; let t3 = t2 * t;
    let a0 = -0.5 * v_prev + 1.5 * v0 - 1.5 * v1 + 0.5 * v_next;
    let a1 = v_prev - 2.5 * v0 + 2.0 * v1 - 0.5 * v_next;
    let a2 = -0.5 * v_prev + 0.5 * v1;
    let a3 = v0;
    a0 * t3 + a1 * t2 + a2 * t + a3
}

pub fn interpolate_bspline(v_prev: f32, v0: f32, v1: f32, v_next: f32, t: f32) -> f32 {
    let t2 = t * t; let t3 = t2 * t;
    let mt = 1.0 - t; let mt2 = mt * mt; let mt3 = mt2 * mt;
    let b0 = mt3 / 6.0;
    let b1 = (3.0 * t3 - 6.0 * t2 + 4.0) / 6.0;
    let b2 = (-3.0 * t3 + 3.0 * t2 + 3.0 * t + 1.0) / 6.0;
    let b3 = t3 / 6.0;
    b0 * v_prev + b1 * v0 + b2 * v1 + b3 * v_next
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn test_linear_start() { assert_eq!(interpolate_linear(0.0, 100.0, 0.0), 0.0); }
    #[test] fn test_linear_end() { assert_eq!(interpolate_linear(0.0, 100.0, 1.0), 100.0); }
    #[test] fn test_linear_mid() { assert_eq!(interpolate_linear(0.0, 100.0, 0.5), 50.0); }
    #[test] fn test_linear_quarter() { assert_eq!(interpolate_linear(0.0, 100.0, 0.25), 25.0); }
    #[test] fn test_linear_neg() { assert_eq!(interpolate_linear(-100.0, 100.0, 0.5), 0.0); }
    #[test] fn test_linear_subframe() { let v1 = interpolate_linear(0.0, 100.0, 0.1); let v2 = interpolate_linear(0.0, 100.0, 0.2); assert!(v1 > 0.0); assert!(v2 > v1); }
    #[test] fn test_smooth_start() { assert!((interpolate_smooth(0.0, 100.0, 0.0, 0.0, 0.0) - 0.0).abs() < 0.001); }
    #[test] fn test_smooth_end() { assert!((interpolate_smooth(0.0, 100.0, 1.0, 0.0, 0.0) - 100.0).abs() < 0.001); }
    #[test] fn test_smooth_mid() { assert!((interpolate_smooth(0.0, 100.0, 0.5, 0.0, 0.0) - 50.0).abs() < 0.001); }
    #[test] fn test_smooth_tangent() { let no_t = interpolate_smooth(0.0, 100.0, 0.5, 0.0, 0.0); let with_t = interpolate_smooth(0.0, 100.0, 0.5, 10.0, 10.0); assert!(with_t > no_t); }
    #[test] fn test_stepped_start() { assert_eq!(interpolate_stepped(0.0, 100.0, 0.0), 0.0); }
    #[test] fn test_stepped_mid() { assert_eq!(interpolate_stepped(0.0, 100.0, 0.5), 100.0); }
    #[test] fn test_stepped_end() { assert_eq!(interpolate_stepped(0.0, 100.0, 1.0), 100.0); }
    #[test] fn test_ease_smooth_start() { assert_eq!(easing_smooth_step(0.0), 0.0); }
    #[test] fn test_ease_smooth_end() { assert_eq!(easing_smooth_step(1.0), 1.0); }
    #[test] fn test_ease_in_cubic() { assert_eq!(easing_ease_in_cubic(0.0), 0.0); assert_eq!(easing_ease_in_cubic(1.0), 1.0); }
    #[test] fn test_ease_out_cubic() { assert_eq!(easing_ease_out_cubic(0.0), 0.0); assert_eq!(easing_ease_out_cubic(1.0), 1.0); }
    #[test] fn test_catmull_rom() { let r = interpolate_catmull_rom(0.0, 50.0, 100.0, 150.0, 0.5); assert!(r > 50.0 && r < 100.0); }
    #[test] fn test_bspline() { let r = interpolate_bspline(0.0, 50.0, 100.0, 150.0, 0.5); assert!(r > 50.0 && r < 100.0); }
}
