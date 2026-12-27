use glam::Vec3;
use serde::{Deserialize, Serialize};
use std::f32::consts::PI;

/// Color metadata for preserving color information
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct ColorMetadata {
    pub color_space: ColorSpace,
    pub gamma: f32,
    pub white_point: WhitePoint,
    pub hdr_enabled: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub enum ColorSpace {
    ACESData, ACESCc, ACESCct, SRGB, DisplayP3, Rec2020, XYZ,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub enum WhitePoint {
    D55, D60, D65,
}

impl Default for ColorMetadata {
    fn default() -> Self {
        Self {
            color_space: ColorSpace::SRGB,
            gamma: 2.2,
            white_point: WhitePoint::D65,
            hdr_enabled: false,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct ColorMatrix {
    pub m: [[f32; 3]; 3],
}

impl ColorMatrix {
    pub fn identity() -> Self {
        Self {
            m: [
                [1.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
                [0.0, 0.0, 1.0],
            ],
        }
    }

    pub fn linear_rgb_to_xyz(color_space: ColorSpace) -> Self {
        match color_space {
            ColorSpace::SRGB => {
                Self {
                    m: [
                        [0.4124564, 0.3575761, 0.1804375],
                        [0.2126729, 0.7151522, 0.0721750],
                        [0.0193339, 0.1191920, 0.9503041],
                    ],
                }
            }
            ColorSpace::DisplayP3 => {
                Self {
                    m: [
                        [0.4865906, 0.2656677, 0.1983482],
                        [0.2289734, 0.6917385, 0.0792881],
                        [0.0, 0.0280727, 1.0609851],
                    ],
                }
            }
            ColorSpace::Rec2020 => {
                Self {
                    m: [
                        [0.6369580, 0.1446169, 0.1688810],
                        [0.2627002, 0.6779981, 0.0593017],
                        [0.0, 0.0280727, 1.0609851],
                    ],
                }
            }
            ColorSpace::ACESData => {
                Self {
                    m: [
                        [0.9525523, 0.0, 0.0000936],
                        [0.3439664, 0.6361903, 0.0198433],
                        [0.0, 0.0, 1.0882518],
                    ],
                }
            }
            _ => Self::identity(),
        }
    }

    pub fn xyz_to_linear_rgb(color_space: ColorSpace) -> Self {
        match color_space {
            ColorSpace::SRGB => {
                Self {
                    m: [
                        [3.2404542, -1.5371385, -0.4985314],
                        [-0.9692660, 1.8760108, 0.0415560],
                        [0.0556434, -0.2040259, 1.0572252],
                    ],
                }
            }
            ColorSpace::DisplayP3 => {
                Self {
                    m: [
                        [2.0045689, -0.9965425, -0.0809476],
                        [-0.3657296, 1.8830620, -0.0173412],
                        [0.0, -0.1461876, 0.9438375],
                    ],
                }
            }
            ColorSpace::Rec2020 => {
                Self {
                    m: [
                        [1.7166511, -0.3556708, -0.2533663],
                        [-0.6666844, 1.6164812, 0.0157685],
                        [0.0, -0.0427706, 0.9421031],
                    ],
                }
            }
            ColorSpace::ACESData => {
                Self {
                    m: [
                        [1.0498110, 0.0, -0.0000974],
                        [-0.4959030, 1.3733130, 0.0982400],
                        [0.0, 0.0, 0.9912520],
                    ],
                }
            }
            _ => Self::identity(),
        }
    }

    pub fn multiply(&self, other: &ColorMatrix) -> Self {
        let mut result = [[0.0; 3]; 3];
        for i in 0..3 {
            for j in 0..3 {
                for k in 0..3 {
                    result[i][j] += self.m[i][k] * other.m[k][j];
                }
            }
        }
        Self { m: result }
    }

    pub fn transform(&self, color: Vec3) -> Vec3 {
        Vec3::new(
            self.m[0][0] * color.x + self.m[0][1] * color.y + self.m[0][2] * color.z,
            self.m[1][0] * color.x + self.m[1][1] * color.y + self.m[1][2] * color.z,
            self.m[2][0] * color.x + self.m[2][1] * color.y + self.m[2][2] * color.z,
        )
    }
}

pub struct ACESTransform {
    metadata: ColorMetadata,
    tone_curve_lut: Vec<f32>,
}

impl ACESTransform {
    pub fn new() -> Self {
        Self {
            metadata: ColorMetadata {
                color_space: ColorSpace::ACESData,
                gamma: 1.0,
                white_point: WhitePoint::D60,
                hdr_enabled: false,
            },
            tone_curve_lut: Self::build_tone_curve_lut(),
        }
    }

    fn build_tone_curve_lut() -> Vec<f32> {
        let mut lut = Vec::with_capacity(1024);
        for i in 0..1024 {
            let x = i as f32 / 1023.0 * 10.0;
            lut.push(Self::aces_tone_curve(x));
        }
        lut
    }

    fn aces_tone_curve(x: f32) -> f32 {
        const A: f32 = 2.70e-2;
        const B: f32 = 1.47e-1;
        const C: f32 = 1.69e-1;
        const D: f32 = 2.72e-2;
        const E: f32 = 5.00e-2;

        (x * (A * x + B)) / (x * (C * x + D) + E)
    }

    pub fn apply_rrt(&self, color: Vec3) -> Vec3 {
        let x = color.length();
        let idx = ((x.min(10.0) / 10.0) * 1023.0) as usize;
        let idx = idx.min(1022);
        
        let tone_mapped = self.tone_curve_lut[idx];
        
        if x > 0.0 {
            color.normalize() * tone_mapped
        } else {
            Vec3::ZERO
        }
    }

    pub fn apply_odt(&self, color: Vec3, target_space: ColorSpace) -> Vec3 {
        let aces_to_xyz = ColorMatrix::linear_rgb_to_xyz(ColorSpace::ACESData);
        let xyz_color = aces_to_xyz.transform(color);
        
        let adapted = match target_space {
            ColorSpace::SRGB | ColorSpace::DisplayP3 | ColorSpace::Rec2020 => {
                Self::adapt_white_point(xyz_color, WhitePoint::D60, WhitePoint::D65)
            }
            _ => xyz_color,
        };
        
        let xyz_to_target = ColorMatrix::xyz_to_linear_rgb(target_space);
        xyz_to_target.transform(adapted)
    }

    fn adapt_white_point(color: Vec3, from: WhitePoint, to: WhitePoint) -> Vec3 {
        if from == to {
            return color;
        }

        if from == WhitePoint::D60 && to == WhitePoint::D65 {
            let adapted = Vec3::new(
                0.9904476 * color.x - 0.0071683 * color.y - 0.0116156 * color.z,
                -0.0123046 * color.x + 1.0155180 * color.y + 0.0067982 * color.z,
                0.0051374 * color.x - 0.0050888 * color.y + 0.9956399 * color.z,
            );
            return adapted;
        }

        color
    }

    pub fn metadata(&self) -> &ColorMetadata {
        &self.metadata
    }
}

impl Default for ACESTransform {
    fn default() -> Self {
        Self::new()
    }
}

pub struct OCIOConverter {
    transforms: std::collections::HashMap<(ColorSpace, ColorSpace), ColorMatrix>,
}

impl OCIOConverter {
    pub fn new() -> Self {
        let mut converter = Self {
            transforms: std::collections::HashMap::new(),
        };
        converter.precompute_transforms();
        converter
    }

    fn precompute_transforms(&mut self) {
        let spaces = [
            ColorSpace::ACESData,
            ColorSpace::SRGB,
            ColorSpace::DisplayP3,
            ColorSpace::Rec2020,
            ColorSpace::XYZ,
        ];

        for from in &spaces {
            for to in &spaces {
                if from == to {
                    self.transforms.insert((*from, *to), ColorMatrix::identity());
                    continue;
                }

                let to_xyz = ColorMatrix::linear_rgb_to_xyz(*from);
                let from_xyz = ColorMatrix::xyz_to_linear_rgb(*to);
                let combined = from_xyz.multiply(&to_xyz);
                self.transforms.insert((*from, *to), combined);
            }
        }
    }

    pub fn convert(&self, color: Vec3, from: ColorSpace, to: ColorSpace) -> Vec3 {
        if from == to {
            return color;
        }

        if let Some(matrix) = self.transforms.get(&(from, to)) {
            matrix.transform(color)
        } else {
            color
        }
    }

    pub fn delta_e(&self, color1: Vec3, color2: Vec3) -> f32 {
        let diff = color1 - color2;
        diff.length()
    }

    pub fn delta_e_2000(&self, color1: Vec3, color2: Vec3) -> f32 {
        let lab1 = xyz_to_lab(color1);
        let lab2 = xyz_to_lab(color2);
        
        let dl = lab1.x - lab2.x;
        let da = lab1.y - lab2.y;
        let db = lab1.z - lab2.z;
        
        (dl * dl + da * da + db * db).sqrt()
    }
}

impl Default for OCIOConverter {
    fn default() -> Self {
        Self::new()
    }
}

pub struct ColorLUT3D {
    size: usize,
    data: Vec<Vec3>,
}

impl ColorLUT3D {
    pub fn new(size: usize) -> Self {
        Self {
            size,
            data: vec![Vec3::ZERO; size * size * size],
        }
    }

    pub fn generate_from_function<F>(&mut self, transform: F)
    where
        F: Fn(Vec3) -> Vec3,
    {
        for r in 0..self.size {
            for g in 0..self.size {
                for b in 0..self.size {
                    let input = Vec3::new(
                        r as f32 / (self.size - 1) as f32,
                        g as f32 / (self.size - 1) as f32,
                        b as f32 / (self.size - 1) as f32,
                    );
                    let output = transform(input);
                    let idx = r * self.size * self.size + g * self.size + b;
                    self.data[idx] = output;
                }
            }
        }
    }

    pub fn apply(&self, color: Vec3) -> Vec3 {
        let clamped = color.clamp(Vec3::ZERO, Vec3::ONE);
        let scaled = clamped * ((self.size - 1) as f32);

        let r_idx = scaled.x.floor() as usize;
        let g_idx = scaled.y.floor() as usize;
        let b_idx = scaled.z.floor() as usize;

        let r_frac = scaled.x - r_idx as f32;
        let g_frac = scaled.y - g_idx as f32;
        let b_frac = scaled.z - b_idx as f32;

        let r_next = (r_idx + 1).min(self.size - 1);
        let g_next = (g_idx + 1).min(self.size - 1);
        let b_next = (b_idx + 1).min(self.size - 1);

        let c000 = self.get(r_idx, g_idx, b_idx);
        let c001 = self.get(r_idx, g_idx, b_next);
        let c010 = self.get(r_idx, g_next, b_idx);
        let c011 = self.get(r_idx, g_next, b_next);
        let c100 = self.get(r_next, g_idx, b_idx);
        let c101 = self.get(r_next, g_idx, b_next);
        let c110 = self.get(r_next, g_next, b_idx);
        let c111 = self.get(r_next, g_next, b_next);

        let c00 = c000.lerp(c001, b_frac);
        let c01 = c010.lerp(c011, b_frac);
        let c10 = c100.lerp(c101, b_frac);
        let c11 = c110.lerp(c111, b_frac);

        let c0 = c00.lerp(c01, g_frac);
        let c1 = c10.lerp(c11, g_frac);

        c0.lerp(c1, r_frac)
    }

    fn get(&self, r: usize, g: usize, b: usize) -> Vec3 {
        let idx = r * self.size * self.size + g * self.size + b;
        self.data[idx]
    }
}

pub struct GammaCorrection;

impl GammaCorrection {
    pub fn encode(color: Vec3, gamma: f32) -> Vec3 {
        Vec3::new(
            color.x.powf(1.0 / gamma),
            color.y.powf(1.0 / gamma),
            color.z.powf(1.0 / gamma),
        )
    }

    pub fn decode(color: Vec3, gamma: f32) -> Vec3 {
        Vec3::new(
            color.x.powf(gamma),
            color.y.powf(gamma),
            color.z.powf(gamma),
        )
    }

    pub fn srgb_encode(color: Vec3) -> Vec3 {
        let threshold = 0.0031308;
        let scale = 12.92;
        let exp = 2.4;
        let constant = 0.055;

        Vec3::new(
            if color.x <= threshold {
                color.x * scale
            } else {
                (1.0 + constant) * color.x.powf(1.0 / exp) - constant
            },
            if color.y <= threshold {
                color.y * scale
            } else {
                (1.0 + constant) * color.y.powf(1.0 / exp) - constant
            },
            if color.z <= threshold {
                color.z * scale
            } else {
                (1.0 + constant) * color.z.powf(1.0 / exp) - constant
            },
        )
    }

    pub fn srgb_decode(color: Vec3) -> Vec3 {
        let threshold = 0.04045;
        let scale = 1.0 / 12.92;
        let exp = 2.4;
        let constant = 0.055;

        Vec3::new(
            if color.x <= threshold {
                color.x * scale
            } else {
                ((color.x + constant) / (1.0 + constant)).powf(exp)
            },
            if color.y <= threshold {
                color.y * scale
            } else {
                ((color.y + constant) / (1.0 + constant)).powf(exp)
            },
            if color.z <= threshold {
                color.z * scale
            } else {
                ((color.z + constant) / (1.0 + constant)).powf(exp)
            },
        )
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct ColorGrading {
    pub saturation: f32,
    pub contrast: f32,
    pub brightness: f32,
    pub hue_shift: f32,
    pub temperature: f32,
}

impl Default for ColorGrading {
    fn default() -> Self {
        Self {
            saturation: 1.0,
            contrast: 1.0,
            brightness: 0.0,
            hue_shift: 0.0,
            temperature: 0.0,
        }
    }
}

impl ColorGrading {
    pub fn apply(&self, color: Vec3) -> Vec3 {
        let mut result = color + Vec3::ONE * self.brightness;

        result = (result - Vec3::splat(0.5)) * self.contrast + Vec3::splat(0.5);

        let (h, s, v) = rgb_to_hsv(result);

        let s_adjusted = (s * self.saturation).clamp(0.0, 1.0);

        let h_adjusted = (h + self.hue_shift) % (2.0 * PI);

        let mut temp_adjusted = hsv_to_rgb(h_adjusted, s_adjusted, v);
        if self.temperature > 0.0 {
            temp_adjusted.x += self.temperature * 0.1;
            temp_adjusted.z -= self.temperature * 0.05;
        } else {
            temp_adjusted.x -= (-self.temperature) * 0.05;
            temp_adjusted.z += (-self.temperature) * 0.1;
        }

        temp_adjusted.clamp(Vec3::ZERO, Vec3::ONE)
    }
}

fn rgb_to_hsv(rgb: Vec3) -> (f32, f32, f32) {
    let max = rgb.x.max(rgb.y).max(rgb.z);
    let min = rgb.x.min(rgb.y).min(rgb.z);
    let delta = max - min;

    let h = if delta == 0.0 {
        0.0
    } else if max == rgb.x {
        ((rgb.y - rgb.z) / delta) % 6.0
    } else if max == rgb.y {
        (rgb.z - rgb.x) / delta + 2.0
    } else {
        (rgb.x - rgb.y) / delta + 4.0
    } * PI / 3.0;

    let s = if max == 0.0 { 0.0 } else { delta / max };
    let v = max;

    (h, s, v)
}

fn hsv_to_rgb(h: f32, s: f32, v: f32) -> Vec3 {
    let c = v * s;
    let hp = h / (PI / 3.0);
    let x = c * (1.0 - ((hp % 2.0) - 1.0).abs());

    let (r1, g1, b1) = if hp < 1.0 {
        (c, x, 0.0)
    } else if hp < 2.0 {
        (x, c, 0.0)
    } else if hp < 3.0 {
        (0.0, c, x)
    } else if hp < 4.0 {
        (0.0, x, c)
    } else if hp < 5.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };

    let m = v - c;
    Vec3::new(r1 + m, g1 + m, b1 + m)
}

fn xyz_to_lab(xyz: Vec3) -> Vec3 {
    let xn = 0.95047;
    let yn = 1.00000;
    let zn = 1.08883;

    let x = xyz.x / xn;
    let y = xyz.y / yn;
    let z = xyz.z / zn;

    let fx = if x > 0.008856 { x.cbrt() } else { (7.787 * x) + (16.0 / 116.0) };
    let fy = if y > 0.008856 { y.cbrt() } else { (7.787 * y) + (16.0 / 116.0) };
    let fz = if z > 0.008856 { z.cbrt() } else { (7.787 * z) + (16.0 / 116.0) };

    let l = (116.0 * fy) - 16.0;
    let a = 500.0 * (fx - fy);
    let b = 200.0 * (fy - fz);

    Vec3::new(l, a, b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_color_matrix_identity() {
        let identity = ColorMatrix::identity();
        let color = Vec3::new(0.5, 0.3, 0.2);
        let result = identity.transform(color);
        assert!((result - color).length() < 1e-5);
    }

    #[test]
    fn test_aces_transform_basic() {
        let aces = ACESTransform::new();
        let color = Vec3::new(0.5, 0.3, 0.2);
        let tone_mapped = aces.apply_rrt(color);
        assert!(tone_mapped.x.is_finite());
    }

    #[test]
    fn test_ocio_converter_identity() {
        let converter = OCIOConverter::new();
        let color = Vec3::new(0.5, 0.3, 0.2);
        let result = converter.convert(color, ColorSpace::SRGB, ColorSpace::SRGB);
        assert!((result - color).length() < 1e-5);
    }

    #[test]
    fn test_lut_3d_basic() {
        let mut lut = ColorLUT3D::new(16);
        lut.generate_from_function(|color| color);
        let test_color = Vec3::new(0.5, 0.3, 0.2);
        let result = lut.apply(test_color);
        assert!((result - test_color).length() < 0.02);
    }

    #[test]
    fn test_gamma_encode_decode() {
        let color = Vec3::new(0.5, 0.3, 0.2);
        let gamma = 2.2;
        let encoded = GammaCorrection::encode(color, gamma);
        let decoded = GammaCorrection::decode(encoded, gamma);
        assert!((decoded - color).length() < 1e-5);
    }

    #[test]
    fn test_color_grading_basic() {
        let grading = ColorGrading::default();
        let color = Vec3::new(0.5, 0.4, 0.3);
        let result = grading.apply(color);
        assert!(result.x.is_finite());
    }

    #[test]
    fn test_complete_workflow() {
        let aces = ACESTransform::new();
        let aces_input = Vec3::new(0.5, 0.3, 0.2);
        let tone_mapped = aces.apply_rrt(aces_input);
        let display_referred = aces.apply_odt(tone_mapped, ColorSpace::SRGB);
        let final_color = GammaCorrection::srgb_encode(display_referred);
        assert!(final_color.x >= 0.0 && final_color.x <= 1.0);
    }
}
