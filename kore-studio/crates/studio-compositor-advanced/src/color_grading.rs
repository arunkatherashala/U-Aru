//! Professional color grading with curves, hue-saturation, and color wheels.

use glam::{Vec3, Vec4};

/// A point on a color curve
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CurvePoint {
    pub x: f32, // Input value [0.0, 1.0]
    pub y: f32, // Output value [0.0, 1.0]
}

impl CurvePoint {
    /// Create a new curve point
    pub fn new(x: f32, y: f32) -> Self {
        CurvePoint {
            x: x.clamp(0.0, 1.0),
            y: y.clamp(0.0, 1.0),
        }
    }
}

/// Bezier curve for color mapping
#[derive(Debug, Clone)]
pub struct Curve {
    points: Vec<CurvePoint>,
}

impl Curve {
    /// Create an identity curve (linear passthrough)
    pub fn identity() -> Self {
        let mut curve = Curve {
            points: vec![
                CurvePoint::new(0.0, 0.0),
                CurvePoint::new(1.0, 1.0),
            ],
        };
        curve.points.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap());
        curve
    }

    /// Add a point to the curve
    pub fn add_point(&mut self, point: CurvePoint) {
        self.points.push(point);
        self.points.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap());
    }

    /// Remove a point by index
    pub fn remove_point(&mut self, index: usize) -> bool {
        if index > 0 && index < self.points.len() - 1 {
            self.points.remove(index);
            true
        } else {
            false
        }
    }

    /// Evaluate the curve at a given input
    pub fn evaluate(&self, x: f32) -> f32 {
        let x = x.clamp(0.0, 1.0);

        // Find the two points surrounding x
        let mut lower = 0;
        for i in 0..self.points.len() - 1 {
            if self.points[i].x <= x && x <= self.points[i + 1].x {
                lower = i;
                break;
            }
        }

        let p1 = self.points[lower];
        let p2 = self.points[lower + 1];

        // Linear interpolation between points
        if (p2.x - p1.x).abs() < 1e-6 {
            return p1.y;
        }

        let t = (x - p1.x) / (p2.x - p1.x);
        p1.y + t * (p2.y - p1.y)
    }

    /// Get point count
    pub fn point_count(&self) -> usize {
        self.points.len()
    }

    /// Get a point by index
    pub fn get_point(&self, index: usize) -> Option<CurvePoint> {
        self.points.get(index).copied()
    }
}

impl Default for Curve {
    fn default() -> Self {
        Self::identity()
    }
}

/// Hue-Saturation adjustment
#[derive(Debug, Clone, Copy)]
pub struct HueSaturation {
    pub hue_shift: f32,        // [-1.0, 1.0] wraps hue
    pub saturation: f32,       // [0.0, 2.0] 1.0 = unchanged
    pub lightness: f32,        // [-1.0, 1.0]
    pub master_saturation: f32, // [0.0, 2.0]
}

impl HueSaturation {
    pub fn new() -> Self {
        HueSaturation {
            hue_shift: 0.0,
            saturation: 1.0,
            lightness: 0.0,
            master_saturation: 1.0,
        }
    }

    /// Apply hue-saturation adjustment to a color
    pub fn apply(&self, color: Vec3) -> Vec3 {
        let (h, s, v) = rgb_to_hsv(color);

        let adjusted_h = (h + self.hue_shift).fract();
        let adjusted_s = (s * self.saturation * self.master_saturation).clamp(0.0, 1.0);
        let adjusted_v = (v + self.lightness).clamp(0.0, 1.0);

        hsv_to_rgb(adjusted_h, adjusted_s, adjusted_v)
    }
}

impl Default for HueSaturation {
    fn default() -> Self {
        Self::new()
    }
}

/// Color wheel for shadows, midtones, highlights
#[derive(Debug, Clone, Copy)]
pub struct ColorWheel {
    pub shadow_color: Vec3,    // RGB
    pub shadow_strength: f32,  // [0.0, 1.0]
    pub midtone_color: Vec3,
    pub midtone_strength: f32,
    pub highlight_color: Vec3,
    pub highlight_strength: f32,
}

impl ColorWheel {
    pub fn new() -> Self {
        ColorWheel {
            shadow_color: Vec3::ZERO,
            shadow_strength: 0.0,
            midtone_color: Vec3::ZERO,
            midtone_strength: 0.0,
            highlight_color: Vec3::ZERO,
            highlight_strength: 0.0,
        }
    }

    /// Apply color wheel grading to a color
    pub fn apply(&self, color: Vec3) -> Vec3 {
        let luminance = color.dot(Vec3::new(0.299, 0.587, 0.114));

        let shadow_factor = (1.0 - luminance * 2.0).max(0.0);
        let highlight_factor = (luminance * 2.0 - 1.0).max(0.0);
        let midtone_factor = 1.0 - (shadow_factor + highlight_factor);

        let mut result = color;

        result += self.shadow_color * self.shadow_strength * shadow_factor;
        result += self.midtone_color * self.midtone_strength * midtone_factor;
        result += self.highlight_color * self.highlight_strength * highlight_factor;

        result.clamp(Vec3::ZERO, Vec3::ONE)
    }
}

impl Default for ColorWheel {
    fn default() -> Self {
        Self::new()
    }
}

/// Professional color grader
pub struct ColorGrader {
    pub red_curve: Curve,
    pub green_curve: Curve,
    pub blue_curve: Curve,
    pub luminance_curve: Curve,
    pub hue_sat: HueSaturation,
    pub color_wheel: ColorWheel,
}

impl ColorGrader {
    pub fn new() -> Self {
        ColorGrader {
            red_curve: Curve::identity(),
            green_curve: Curve::identity(),
            blue_curve: Curve::identity(),
            luminance_curve: Curve::identity(),
            hue_sat: HueSaturation::new(),
            color_wheel: ColorWheel::new(),
        }
    }

    /// Grade a single color
    pub fn grade_color(&self, color: Vec3) -> Vec3 {
        let clamped = color.clamp(Vec3::ZERO, Vec3::ONE);

        // Apply curves
        let r = self.red_curve.evaluate(clamped.x);
        let g = self.green_curve.evaluate(clamped.y);
        let b = self.blue_curve.evaluate(clamped.z);
        let mut result = Vec3::new(r, g, b);

        // Apply luminance curve
        let luma = result.dot(Vec3::new(0.299, 0.587, 0.114));
        let luma_adjusted = self.luminance_curve.evaluate(luma);
        let luma_shift = luma_adjusted - luma;
        result += Vec3::splat(luma_shift) * 0.5;

        // Apply hue-saturation
        result = self.hue_sat.apply(result);

        // Apply color wheel
        result = self.color_wheel.apply(result);

        result.clamp(Vec3::ZERO, Vec3::ONE)
    }

    /// Grade a gradient
    pub fn grade_gradient(&self, start: Vec3, end: Vec3) -> (Vec3, Vec3) {
        (self.grade_color(start), self.grade_color(end))
    }
}

impl Default for ColorGrader {
    fn default() -> Self {
        Self::new()
    }
}

/// Helper: RGB to HSV conversion
fn rgb_to_hsv(rgb: Vec3) -> (f32, f32, f32) {
    let max = rgb.x.max(rgb.y).max(rgb.z);
    let min = rgb.x.min(rgb.y).min(rgb.z);
    let delta = max - min;

    let h = if delta < 1e-6 {
        0.0
    } else if max == rgb.x {
        (((rgb.y - rgb.z) / delta).abs() % 6.0) / 6.0
    } else if max == rgb.y {
        (((rgb.z - rgb.x) / delta) + 2.0) / 6.0
    } else {
        (((rgb.x - rgb.y) / delta) + 4.0) / 6.0
    };

    let s = if max < 1e-6 { 0.0 } else { delta / max };
    let v = max;

    (h.abs(), s, v)
}

/// Helper: HSV to RGB conversion
fn hsv_to_rgb(h: f32, s: f32, v: f32) -> Vec3 {
    let h = h.abs() % 1.0;
    let c = v * s;
    let hp = h * 6.0;
    let x = c * (1.0 - ((hp % 2.0) - 1.0).abs());
    let m = v - c;

    let (r1, g1, b1) = match hp as i32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };

    Vec3::new(r1 + m, g1 + m, b1 + m).clamp(Vec3::ZERO, Vec3::ONE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_curve_point_clamping() {
        let p = CurvePoint::new(1.5, -0.5);
        assert_eq!(p.x, 1.0);
        assert_eq!(p.y, 0.0);
    }

    #[test]
    fn test_identity_curve() {
        let curve = Curve::identity();
        assert_eq!(curve.evaluate(0.0), 0.0);
        assert_eq!(curve.evaluate(0.5), 0.5);
        assert_eq!(curve.evaluate(1.0), 1.0);
    }

    #[test]
    fn test_curve_add_point() {
        let mut curve = Curve::identity();
        curve.add_point(CurvePoint::new(0.5, 0.75));
        assert_eq!(curve.point_count(), 3);
        assert!(curve.evaluate(0.5) > 0.5);
    }

    #[test]
    fn test_curve_remove_point() {
        let mut curve = Curve::identity();
        curve.add_point(CurvePoint::new(0.5, 0.75));
        assert!(curve.remove_point(1));
        assert_eq!(curve.point_count(), 2);
    }

    #[test]
    fn test_curve_evaluation() {
        let mut curve = Curve::identity();
        curve.add_point(CurvePoint::new(0.5, 1.0)); // Lift midtones
        let val = curve.evaluate(0.5);
        assert!(val > 0.5);
    }

    #[test]
    fn test_hue_saturation_identity() {
        let hs = HueSaturation::new();
        let color = Vec3::new(0.5, 0.3, 0.2);
        let result = hs.apply(color);
        assert!((result.x - color.x).abs() < 0.01);
    }

    #[test]
    fn test_hue_saturation_hue_shift() {
        let mut hs = HueSaturation::new();
        hs.hue_shift = 0.5; // Shift by 180 degrees
        let red = Vec3::new(1.0, 0.0, 0.0);
        let result = hs.apply(red);
        // Red shifted by 180 should approach cyan-ish
        assert!(result.x < result.z);
    }

    #[test]
    fn test_hue_saturation_desaturation() {
        let mut hs = HueSaturation::new();
        hs.saturation = 0.0; // Full desaturation
        let color = Vec3::new(0.8, 0.2, 0.3);
        let result = hs.apply(color);
        // All channels should be similar (grayscale)
        assert!((result.x - result.y).abs() < 0.1);
    }

    #[test]
    fn test_color_wheel_no_grading() {
        let wheel = ColorWheel::new();
        let color = Vec3::new(0.5, 0.5, 0.5);
        let result = wheel.apply(color);
        assert!((result - color).length() < 0.01);
    }

    #[test]
    fn test_color_wheel_shadows() {
        let mut wheel = ColorWheel::new();
        wheel.shadow_color = Vec3::new(0.1, 0.0, 0.0); // Red in shadows
        wheel.shadow_strength = 0.5;

        let dark_color = Vec3::new(0.1, 0.1, 0.1);
        let result = wheel.apply(dark_color);
        // Shadows should shift toward red
        assert!(result.x > dark_color.x);
    }

    #[test]
    fn test_color_wheel_highlights() {
        let mut wheel = ColorWheel::new();
        wheel.highlight_color = Vec3::new(0.0, 0.1, 0.0); // Green in highlights
        wheel.highlight_strength = 0.5;

        let bright_color = Vec3::new(0.9, 0.9, 0.9);
        let result = wheel.apply(bright_color);
        // Highlights should shift toward green
        assert!(result.y > bright_color.y);
    }

    #[test]
    fn test_color_grader_identity() {
        let grader = ColorGrader::new();
        let color = Vec3::new(0.5, 0.5, 0.5);
        let result = grader.grade_color(color);
        assert!((result - color).length() < 0.01);
    }

    #[test]
    fn test_color_grader_clamping() {
        let grader = ColorGrader::new();
        let color = Vec3::new(2.0, -1.0, 0.5);
        let result = grader.grade_color(color);
        assert!(result.x >= 0.0 && result.x <= 1.0);
        assert!(result.y >= 0.0 && result.y <= 1.0);
        assert!(result.z >= 0.0 && result.z <= 1.0);
    }

    #[test]
    fn test_color_grader_red_curve() {
        let mut grader = ColorGrader::new();
        grader.red_curve.add_point(CurvePoint::new(0.5, 0.0)); // Kill reds in midtones
        let color = Vec3::new(0.5, 0.5, 0.5);
        let result = grader.grade_color(color);
        assert!(result.x < color.x);
    }

    #[test]
    fn test_color_grader_gradient() {
        let grader = ColorGrader::new();
        let start = Vec3::new(0.0, 0.0, 0.0);
        let end = Vec3::new(1.0, 1.0, 1.0);
        let (s, e) = grader.grade_gradient(start, end);
        assert_eq!(s, start);
        assert_eq!(e, end);
    }

    #[test]
    fn test_rgb_hsv_roundtrip() {
        let original = Vec3::new(0.8, 0.2, 0.5);
        let (h, s, v) = rgb_to_hsv(original);
        let result = hsv_to_rgb(h, s, v);
        assert!((result - original).length() < 0.01);
    }

    #[test]
    fn test_hsv_pure_red() {
        let (h, s, v) = rgb_to_hsv(Vec3::new(1.0, 0.0, 0.0));
        assert!(s > 0.9);
        assert!(v > 0.9);
    }

    #[test]
    fn test_hsv_pure_white() {
        let (_, s, v) = rgb_to_hsv(Vec3::new(1.0, 1.0, 1.0));
        assert!(s < 0.1);
        assert!(v > 0.9);
    }

    #[test]
    fn test_hsv_pure_black() {
        let (_, _, v) = rgb_to_hsv(Vec3::new(0.0, 0.0, 0.0));
        assert!(v < 0.1);
    }

    #[test]
    fn test_color_grader_multiple_adjustments() {
        let mut grader = ColorGrader::new();
        grader.red_curve.add_point(CurvePoint::new(0.5, 0.75));
        grader.hue_sat.saturation = 1.5;
        grader.color_wheel.midtone_color = Vec3::new(0.1, 0.0, 0.0);
        grader.color_wheel.midtone_strength = 0.3;

        let color = Vec3::new(0.5, 0.5, 0.5);
        let result = grader.grade_color(color);
        assert!(result.x >= 0.0 && result.x <= 1.0);
    }
}
