//! Professional color correction and grading operations.

use glam::Vec3;
use crate::comp_editor::{CompNode, PixelValue};

/// Bezier curve for color correction
#[derive(Debug, Clone)]
pub struct Curve {
    points: Vec<(f32, f32)>,
}

impl Curve {
    pub fn linear() -> Self {
        Self {
            points: vec![(0.0, 0.0), (1.0, 1.0)],
        }
    }

    pub fn new() -> Self {
        Self {
            points: Vec::new(),
        }
    }

    pub fn add_point(&mut self, input: f32, output: f32) {
        self.points.push((input.clamp(0.0, 1.0), output.clamp(0.0, 1.0)));
        self.points.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    }

    pub fn evaluate(&self, input: f32) -> f32 {
        if self.points.is_empty() {
            return input;
        }

        let input = input.clamp(0.0, 1.0);

        for i in 0..self.points.len() - 1 {
            let (x0, y0) = self.points[i];
            let (x1, y1) = self.points[i + 1];

            if input >= x0 && input <= x1 {
                if (x1 - x0).abs() < 1e-6 {
                    return y0;
                }
                let t = (input - x0) / (x1 - x0);
                return y0 * (1.0 - t) + y1 * t;
            }
        }

        if input < self.points[0].0 {
            self.points[0].1
        } else {
            self.points[self.points.len() - 1].1
        }
    }

    pub fn points(&self) -> &[(f32, f32)] {
        &self.points
    }

    pub fn clear(&mut self) {
        self.points.clear();
    }
}

impl Default for Curve {
    fn default() -> Self {
        Self::linear()
    }
}

/// Color space conversions for HSV and sRGB.
pub struct ColorSpace;

impl ColorSpace {
    pub fn rgb_to_hsv(rgb: Vec3) -> Vec3 {
        let r = rgb.x;
        let g = rgb.y;
        let b = rgb.z;

        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let delta = max - min;

        let v = max;
        let s = if max > 0.0 { delta / max } else { 0.0 };

        let h = if delta.abs() < 1e-6 {
            0.0
        } else if (max - r).abs() < 1e-6 {
            ((g - b) / delta).rem_euclid(6.0) / 6.0
        } else if (max - g).abs() < 1e-6 {
            ((b - r) / delta + 2.0) / 6.0
        } else {
            ((r - g) / delta + 4.0) / 6.0
        };

        Vec3::new(h, s, v)
    }

    pub fn hsv_to_rgb(hsv: Vec3) -> Vec3 {
        let h = hsv.x * 6.0;
        let s = hsv.y;
        let v = hsv.z;

        let c = v * s;
        let x = c * (1.0 - ((h % 2.0) - 1.0).abs());
        let m = v - c;

        let (r, g, b) = if h < 1.0 {
            (c, x, 0.0)
        } else if h < 2.0 {
            (x, c, 0.0)
        } else if h < 3.0 {
            (0.0, c, x)
        } else if h < 4.0 {
            (0.0, x, c)
        } else if h < 5.0 {
            (x, 0.0, c)
        } else {
            (c, 0.0, x)
        };

        Vec3::new(r + m, g + m, b + m)
    }

    pub fn linear_to_srgb(linear: Vec3) -> Vec3 {
        let gamma = |x: f32| {
            if x <= 0.0031308 {
                12.92 * x
            } else {
                1.055 * x.powf(1.0 / 2.4) - 0.055
            }
        };
        Vec3::new(gamma(linear.x), gamma(linear.y), gamma(linear.z))
    }

    pub fn srgb_to_linear(srgb: Vec3) -> Vec3 {
        let inverse_gamma = |x: f32| {
            if x <= 0.04045 {
                x / 12.92
            } else {
                ((x + 0.055) / 1.055).powf(2.4)
            }
        };
        Vec3::new(
            inverse_gamma(srgb.x),
            inverse_gamma(srgb.y),
            inverse_gamma(srgb.z),
        )
    }
}

/// Curves color correction node
pub struct CurvesNode {
    pub master_curve: Curve,
    pub red_curve: Curve,
    pub green_curve: Curve,
    pub blue_curve: Curve,
    pub luminance_curve: Curve,
}

impl CurvesNode {
    pub fn new() -> Self {
        Self {
            master_curve: Curve::linear(),
            red_curve: Curve::linear(),
            green_curve: Curve::linear(),
            blue_curve: Curve::linear(),
            luminance_curve: Curve::linear(),
        }
    }
}

impl CompNode for CurvesNode {
    fn node_type(&self) -> &str { "Curves" }
    fn input_count(&self) -> u32 { 1 }
    fn output_count(&self) -> u32 { 1 }

    fn evaluate(&mut self, inputs: &[Vec<PixelValue>]) -> Vec<Vec<PixelValue>> {
        if inputs.is_empty() || inputs[0].is_empty() {
            return vec![vec![]];
        }

        let mut result = vec![];
        for pixel in &inputs[0] {
            let mut rgb = Vec3::new(pixel.r, pixel.g, pixel.b);
            rgb = Vec3::new(
                self.master_curve.evaluate(rgb.x),
                self.master_curve.evaluate(rgb.y),
                self.master_curve.evaluate(rgb.z),
            );
            rgb = Vec3::new(
                self.red_curve.evaluate(rgb.x),
                self.green_curve.evaluate(rgb.y),
                self.blue_curve.evaluate(rgb.z),
            );
            let luminance = rgb.x * 0.299 + rgb.y * 0.587 + rgb.z * 0.114;
            let new_luminance = self.luminance_curve.evaluate(luminance);
            if luminance > 0.0 {
                rgb = rgb * (new_luminance / luminance);
            }
            result.push(PixelValue::new(rgb.x, rgb.y, rgb.z, pixel.a));
        }
        vec![result]
    }

    fn clone_box(&self) -> Box<dyn CompNode> {
        Box::new(CurvesNode {
            master_curve: self.master_curve.clone(),
            red_curve: self.red_curve.clone(),
            green_curve: self.green_curve.clone(),
            blue_curve: self.blue_curve.clone(),
            luminance_curve: self.luminance_curve.clone(),
        })
    }
}

impl Default for CurvesNode {
    fn default() -> Self {
        Self::new()
    }
}

/// Hue/Saturation/Lightness color correction node.
pub struct HueSaturationNode {
    pub hue_shift: f32,
    pub saturation: f32,
    pub lightness: f32,
}

impl HueSaturationNode {
    pub fn new() -> Self {
        Self {
            hue_shift: 0.0,
            saturation: 1.0,
            lightness: 0.0,
        }
    }
}

impl CompNode for HueSaturationNode {
    fn node_type(&self) -> &str { "HueSaturation" }
    fn input_count(&self) -> u32 { 1 }
    fn output_count(&self) -> u32 { 1 }

    fn evaluate(&mut self, inputs: &[Vec<PixelValue>]) -> Vec<Vec<PixelValue>> {
        if inputs.is_empty() || inputs[0].is_empty() {
            return vec![vec![]];
        }

        let mut result = vec![];
        for pixel in &inputs[0] {
            let rgb = Vec3::new(pixel.r, pixel.g, pixel.b);
            let mut hsv = ColorSpace::rgb_to_hsv(rgb);
            hsv.x = (hsv.x + self.hue_shift).fract();
            hsv.y = (hsv.y * self.saturation).clamp(0.0, 1.0);
            hsv.z = (hsv.z + self.lightness).clamp(0.0, 1.0);
            let new_rgb = ColorSpace::hsv_to_rgb(hsv);
            result.push(PixelValue::new(new_rgb.x, new_rgb.y, new_rgb.z, pixel.a));
        }
        vec![result]
    }

    fn clone_box(&self) -> Box<dyn CompNode> {
        Box::new(HueSaturationNode {
            hue_shift: self.hue_shift,
            saturation: self.saturation,
            lightness: self.lightness,
        })
    }
}

impl Default for HueSaturationNode {
    fn default() -> Self {
        Self::new()
    }
}

/// Levels adjustment node
pub struct LevelsNode {
    pub input_black: f32,
    pub input_white: f32,
    pub output_black: f32,
    pub output_white: f32,
}

impl LevelsNode {
    pub fn new() -> Self {
        Self {
            input_black: 0.0,
            input_white: 1.0,
            output_black: 0.0,
            output_white: 1.0,
        }
    }
}

impl CompNode for LevelsNode {
    fn node_type(&self) -> &str { "Levels" }
    fn input_count(&self) -> u32 { 1 }
    fn output_count(&self) -> u32 { 1 }

    fn evaluate(&mut self, inputs: &[Vec<PixelValue>]) -> Vec<Vec<PixelValue>> {
        if inputs.is_empty() || inputs[0].is_empty() {
            return vec![vec![]];
        }

        let range = self.input_white - self.input_black;
        let output_range = self.output_white - self.output_black;

        let mut result = vec![];
        for pixel in &inputs[0] {
            let r = ((pixel.r - self.input_black) / range).clamp(0.0, 1.0);
            let g = ((pixel.g - self.input_black) / range).clamp(0.0, 1.0);
            let b = ((pixel.b - self.input_black) / range).clamp(0.0, 1.0);

            let new_r = r * output_range + self.output_black;
            let new_g = g * output_range + self.output_black;
            let new_b = b * output_range + self.output_black;

            result.push(PixelValue::new(new_r, new_g, new_b, pixel.a));
        }
        vec![result]
    }

    fn clone_box(&self) -> Box<dyn CompNode> {
        Box::new(LevelsNode {
            input_black: self.input_black,
            input_white: self.input_white,
            output_black: self.output_black,
            output_white: self.output_white,
        })
    }
}

impl Default for LevelsNode {
    fn default() -> Self {
        Self::new()
    }
}

/// Brightness and contrast adjustment.
pub struct BrightnessContrastNode {
    pub brightness: f32,
    pub contrast: f32,
}

impl BrightnessContrastNode {
    pub fn new() -> Self {
        Self {
            brightness: 0.0,
            contrast: 1.0,
        }
    }
}

impl CompNode for BrightnessContrastNode {
    fn node_type(&self) -> &str { "BrightnessContrast" }
    fn input_count(&self) -> u32 { 1 }
    fn output_count(&self) -> u32 { 1 }

    fn evaluate(&mut self, inputs: &[Vec<PixelValue>]) -> Vec<Vec<PixelValue>> {
        if inputs.is_empty() || inputs[0].is_empty() {
            return vec![vec![]];
        }

        let mut result = vec![];
        for pixel in &inputs[0] {
            let r = (pixel.r + self.brightness - 0.5) * self.contrast + 0.5;
            let g = (pixel.g + self.brightness - 0.5) * self.contrast + 0.5;
            let b = (pixel.b + self.brightness - 0.5) * self.contrast + 0.5;

            result.push(PixelValue::new(
                r.clamp(0.0, 1.0),
                g.clamp(0.0, 1.0),
                b.clamp(0.0, 1.0),
                pixel.a,
            ));
        }
        vec![result]
    }

    fn clone_box(&self) -> Box<dyn CompNode> {
        Box::new(BrightnessContrastNode {
            brightness: self.brightness,
            contrast: self.contrast,
        })
    }
}

impl Default for BrightnessContrastNode {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_curve_linear() {
        let curve = Curve::linear();
        assert_eq!(curve.evaluate(0.0), 0.0);
        assert_eq!(curve.evaluate(0.5), 0.5);
        assert_eq!(curve.evaluate(1.0), 1.0);
    }

    #[test]
    fn test_color_space_roundtrip() {
        let original = Vec3::new(0.5, 0.75, 0.25);
        let hsv = ColorSpace::rgb_to_hsv(original);
        let back = ColorSpace::hsv_to_rgb(hsv);
        assert!((back.x - original.x).abs() < 0.01);
    }

    #[test]
    fn test_curves_node() {
        let mut node = CurvesNode::new();
        let pixel = PixelValue::new(0.5, 0.5, 0.5, 1.0);
        let result = node.evaluate(&[vec![pixel]]);
        assert_eq!(result.len(), 1);
    }
}
