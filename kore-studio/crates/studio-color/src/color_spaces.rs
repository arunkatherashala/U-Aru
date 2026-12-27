//! Color space conversions for professional color workflows.

use std::f32::consts::PI;

/// Color space enumeration
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ColorSpace {
    SRgb,
    Linear,
    AdobeRgb,
    ProPhotoRgb,
    Lab,
    Hsv,
    Hsl,
}

/// RGB color
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RgbColor {
    pub r: f32,
    pub g: f32,
    pub b: f32,
}

impl RgbColor {
    pub fn new(r: f32, g: f32, b: f32) -> Self {
        RgbColor { r, g, b }
    }

    pub fn normalized(r: f32, g: f32, b: f32) -> Self {
        RgbColor { r, g, b }
    }

    pub fn from_u8(r: u8, g: u8, b: u8) -> Self {
        RgbColor {
            r: r as f32 / 255.0,
            g: g as f32 / 255.0,
            b: b as f32 / 255.0,
        }
    }

    pub fn to_u8(&self) -> (u8, u8, u8) {
        (
            (self.r.clamp(0.0, 1.0) * 255.0) as u8,
            (self.g.clamp(0.0, 1.0) * 255.0) as u8,
            (self.b.clamp(0.0, 1.0) * 255.0) as u8,
        )
    }

    pub fn clamp(&self) -> Self {
        RgbColor {
            r: self.r.clamp(0.0, 1.0),
            g: self.g.clamp(0.0, 1.0),
            b: self.b.clamp(0.0, 1.0),
        }
    }
}

/// LAB color space
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LabColor {
    pub l: f32,
    pub a: f32,
    pub b: f32,
}

impl LabColor {
    pub fn new(l: f32, a: f32, b: f32) -> Self {
        LabColor { l, a, b }
    }
}

/// HSV color
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HsvColor {
    pub h: f32,
    pub s: f32,
    pub v: f32,
}

impl HsvColor {
    pub fn new(h: f32, s: f32, v: f32) -> Self {
        HsvColor { h, s, v }
    }
}

/// HSL color
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HslColor {
    pub h: f32,
    pub s: f32,
    pub l: f32,
}

impl HslColor {
    pub fn new(h: f32, s: f32, l: f32) -> Self {
        HslColor { h, s, l }
    }
}

pub fn srgb_to_linear(value: f32) -> f32 {
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

pub fn linear_to_srgb(value: f32) -> f32 {
    if value <= 0.0031308 {
        value * 12.92
    } else {
        1.055 * value.powf(1.0 / 2.4) - 0.055
    }
}

pub fn rgb_srgb_to_linear(color: RgbColor) -> RgbColor {
    RgbColor {
        r: srgb_to_linear(color.r),
        g: srgb_to_linear(color.g),
        b: srgb_to_linear(color.b),
    }
}

pub fn rgb_linear_to_srgb(color: RgbColor) -> RgbColor {
    RgbColor {
        r: linear_to_srgb(color.r),
        g: linear_to_srgb(color.g),
        b: linear_to_srgb(color.b),
    }
}

pub fn rgb_linear_to_adobe(color: RgbColor) -> RgbColor {
    RgbColor {
        r: color.r.powf(1.0 / 2.2),
        g: color.g.powf(1.0 / 2.2),
        b: color.b.powf(1.0 / 2.2),
    }
}

pub fn rgb_adobe_to_linear(color: RgbColor) -> RgbColor {
    RgbColor {
        r: color.r.powf(2.2),
        g: color.g.powf(2.2),
        b: color.b.powf(2.2),
    }
}

pub fn rgb_prophoto_to_linear(color: RgbColor) -> RgbColor {
    RgbColor {
        r: color.r.powf(1.8),
        g: color.g.powf(1.8),
        b: color.b.powf(1.8),
    }
}

pub fn rgb_linear_to_prophoto(color: RgbColor) -> RgbColor {
    RgbColor {
        r: color.r.powf(1.0 / 1.8),
        g: color.g.powf(1.0 / 1.8),
        b: color.b.powf(1.0 / 1.8),
    }
}

const D65_X: f32 = 0.95047;
const D65_Y: f32 = 1.00000;
const D65_Z: f32 = 1.08883;

const LAB_DELTA: f32 = 6.0 / 29.0;
const LAB_DELTA_SQ: f32 = LAB_DELTA * LAB_DELTA;
const LAB_DELTA_CU: f32 = LAB_DELTA * LAB_DELTA * LAB_DELTA;

fn xyz_to_lab(x: f32, y: f32, z: f32) -> LabColor {
    let xn = x / D65_X;
    let yn = y / D65_Y;
    let zn = z / D65_Z;

    let f_x = if xn > LAB_DELTA_CU {
        xn.powf(1.0 / 3.0)
    } else {
        xn / (3.0 * LAB_DELTA_SQ) + (4.0 / 29.0)
    };

    let f_y = if yn > LAB_DELTA_CU {
        yn.powf(1.0 / 3.0)
    } else {
        yn / (3.0 * LAB_DELTA_SQ) + (4.0 / 29.0)
    };

    let f_z = if zn > LAB_DELTA_CU {
        zn.powf(1.0 / 3.0)
    } else {
        zn / (3.0 * LAB_DELTA_SQ) + (4.0 / 29.0)
    };

    LabColor {
        l: 116.0 * f_y - 16.0,
        a: 500.0 * (f_x - f_y),
        b: 200.0 * (f_y - f_z),
    }
}

fn lab_to_xyz(lab: LabColor) -> (f32, f32, f32) {
    let fy = (lab.l + 16.0) / 116.0;
    let fx = lab.a / 500.0 + fy;
    let fz = fy - lab.b / 200.0;

    let xr = if fx.powi(3) > LAB_DELTA_CU {
        fx.powi(3)
    } else {
        (3.0 * LAB_DELTA_SQ) * (fx - 4.0 / 29.0)
    };

    let yr = if lab.l > 8.0 * LAB_DELTA_SQ {
        ((lab.l + 16.0) / 116.0).powi(3)
    } else {
        lab.l / (3.0 * LAB_DELTA_SQ)
    };

    let zr = if fz.powi(3) > LAB_DELTA_CU {
        fz.powi(3)
    } else {
        (3.0 * LAB_DELTA_SQ) * (fz - 4.0 / 29.0)
    };

    (xr * D65_X, yr * D65_Y, zr * D65_Z)
}

fn rgb_linear_to_xyz(color: RgbColor) -> (f32, f32, f32) {
    let r = color.r;
    let g = color.g;
    let b = color.b;

    let x = r * 0.4124564 + g * 0.3575761 + b * 0.1804375;
    let y = r * 0.2126729 + g * 0.7151522 + b * 0.0721750;
    let z = r * 0.0193339 + g * 0.1191920 + b * 0.9503041;

    (x, y, z)
}

fn xyz_to_rgb_linear(x: f32, y: f32, z: f32) -> RgbColor {
    let r = x * 3.2404542 + y * (-1.5371385) + z * (-0.4985314);
    let g = x * (-0.9692660) + y * 1.8760108 + z * 0.0415560;
    let b = x * 0.0556434 + y * (-0.2040259) + z * 1.0572252;

    RgbColor { r, g, b }
}

pub fn rgb_srgb_to_lab(color: RgbColor) -> LabColor {
    let linear = rgb_srgb_to_linear(color);
    let (x, y, z) = rgb_linear_to_xyz(linear);
    xyz_to_lab(x, y, z)
}

pub fn lab_to_rgb_srgb(lab: LabColor) -> RgbColor {
    let (x, y, z) = lab_to_xyz(lab);
    let linear = xyz_to_rgb_linear(x, y, z);
    rgb_linear_to_srgb(linear)
}

pub fn rgb_to_hsv(color: RgbColor) -> HsvColor {
    let max = color.r.max(color.g).max(color.b);
    let min = color.r.min(color.g).min(color.b);
    let delta = max - min;

    let h = if delta == 0.0 {
        0.0
    } else if max == color.r {
        60.0 * (((color.g - color.b) / delta) % 6.0)
    } else if max == color.g {
        60.0 * ((color.b - color.r) / delta + 2.0)
    } else {
        60.0 * ((color.r - color.g) / delta + 4.0)
    };

    let s = if max == 0.0 { 0.0 } else { delta / max };
    let v = max;

    HsvColor {
        h: h.rem_euclid(360.0),
        s,
        v,
    }
}

pub fn hsv_to_rgb(hsv: HsvColor) -> RgbColor {
    let h = hsv.h % 360.0;
    let c = hsv.v * hsv.s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = hsv.v - c;

    let (r, g, b) = if h < 60.0 {
        (c, x, 0.0)
    } else if h < 120.0 {
        (x, c, 0.0)
    } else if h < 180.0 {
        (0.0, c, x)
    } else if h < 240.0 {
        (0.0, x, c)
    } else if h < 300.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };

    RgbColor {
        r: (r + m).clamp(0.0, 1.0),
        g: (g + m).clamp(0.0, 1.0),
        b: (b + m).clamp(0.0, 1.0),
    }
}

pub fn rgb_to_hsl(color: RgbColor) -> HslColor {
    let max = color.r.max(color.g).max(color.b);
    let min = color.r.min(color.g).min(color.b);
    let delta = max - min;
    let l = (max + min) / 2.0;

    let h = if delta == 0.0 {
        0.0
    } else if max == color.r {
        60.0 * (((color.g - color.b) / delta) % 6.0)
    } else if max == color.g {
        60.0 * ((color.b - color.r) / delta + 2.0)
    } else {
        60.0 * ((color.r - color.g) / delta + 4.0)
    };

    let s = if delta == 0.0 {
        0.0
    } else {
        delta / (1.0 - (2.0 * l - 1.0).abs())
    };

    HslColor {
        h: h.rem_euclid(360.0),
        s: s.clamp(0.0, 1.0),
        l: l.clamp(0.0, 1.0),
    }
}

pub fn hsl_to_rgb(hsl: HslColor) -> RgbColor {
    let h = hsl.h % 360.0;
    let c = (1.0 - (2.0 * hsl.l - 1.0).abs()) * hsl.s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = hsl.l - c / 2.0;

    let (r, g, b) = if h < 60.0 {
        (c, x, 0.0)
    } else if h < 120.0 {
        (x, c, 0.0)
    } else if h < 180.0 {
        (0.0, c, x)
    } else if h < 240.0 {
        (0.0, x, c)
    } else if h < 300.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };

    RgbColor {
        r: (r + m).clamp(0.0, 1.0),
        g: (g + m).clamp(0.0, 1.0),
        b: (b + m).clamp(0.0, 1.0),
    }
}

pub fn delta_e_2000(lab1: LabColor, lab2: LabColor) -> f32 {
    let dl = lab2.l - lab1.l;
    let l_mean = (lab1.l + lab2.l) / 2.0;

    let c1 = (lab1.a * lab1.a + lab1.b * lab1.b).sqrt();
    let c2 = (lab2.a * lab2.a + lab2.b * lab2.b).sqrt();
    let c_mean = (c1 + c2) / 2.0;

    let g = 0.5 * (1.0 - ((c_mean.powi(7)) / (c_mean.powi(7) + 25.0_f32.powi(7))).sqrt());

    let a1_p = lab1.a * (1.0 + g);
    let a2_p = lab2.a * (1.0 + g);

    let c1_p = (a1_p * a1_p + lab1.b * lab1.b).sqrt();
    let c2_p = (a2_p * a2_p + lab2.b * lab2.b).sqrt();
    let dc_p = c2_p - c1_p;
    let c_mean_p = (c1_p + c2_p) / 2.0;

    let sl = 1.0 + 0.015 * (l_mean - 50.0).powi(2) / (20.0 + (l_mean - 50.0).powi(2)).sqrt();
    let sc = 1.0 + 0.045 * c_mean_p;
    let sh = 1.0 + 0.015 * c_mean_p;

    let de_l = dl / sl;
    let de_c = dc_p / sc;

    (de_l * de_l + de_c * de_c).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rgb_creation() { let color = RgbColor::new(0.5, 0.7, 0.9); assert_eq!(color.r, 0.5); }

    #[test]
    fn test_srgb_to_linear_white() { let linear = srgb_to_linear(1.0); assert!((linear - 1.0).abs() < 0.001); }

    #[test]
    fn test_linear_to_srgb_roundtrip() { let linear = srgb_to_linear(0.5); let back = linear_to_srgb(linear); assert!((back - 0.5).abs() < 0.001); }

    #[test]
    fn test_rgb_srgb_to_linear() { let srgb = RgbColor::new(0.5, 0.5, 0.5); let linear = rgb_srgb_to_linear(srgb); assert!(linear.r < 0.5); }

    #[test]
    fn test_rgb_linear_to_srgb() { let linear = RgbColor::new(0.5, 0.5, 0.5); let srgb = rgb_linear_to_srgb(linear); assert!(srgb.r > 0.5); }

    #[test]
    fn test_rgb_to_hsv_red() { let red = RgbColor::new(1.0, 0.0, 0.0); let hsv = rgb_to_hsv(red); assert!((hsv.h - 0.0).abs() < 1.0); assert!((hsv.s - 1.0).abs() < 0.001); assert!((hsv.v - 1.0).abs() < 0.001); }

    #[test]
    fn test_hsv_to_rgb_roundtrip() { let original = RgbColor::new(0.3, 0.6, 0.9); let hsv = rgb_to_hsv(original); let back = hsv_to_rgb(hsv); assert!((back.r - original.r).abs() < 0.001); }

    #[test]
    fn test_rgb_srgb_to_lab() { let srgb = RgbColor::new(1.0, 0.0, 0.0); let lab = rgb_srgb_to_lab(srgb); assert!(lab.l > 0.0 && lab.l < 100.0); }

    #[test]
    fn test_lab_to_rgb_srgb_roundtrip() { let original = RgbColor::new(0.5, 0.3, 0.7); let lab = rgb_srgb_to_lab(original); let back = lab_to_rgb_srgb(lab); assert!((back.r - original.r).abs() < 0.01); }

    #[test]
    fn test_delta_e_2000_identical() { let lab1 = LabColor::new(50.0, 10.0, 20.0); let lab2 = LabColor::new(50.0, 10.0, 20.0); let de = delta_e_2000(lab1, lab2); assert!((de - 0.0).abs() < 0.001); }

    #[test]
    fn test_clamping() { let color = RgbColor::new(-0.5, 1.5, 0.5); let clamped = color.clamp(); assert_eq!(clamped.r, 0.0); }

    #[test]
    fn test_rgb_to_hsl_red() { let red = RgbColor::new(1.0, 0.0, 0.0); let hsl = rgb_to_hsl(red); assert!((hsl.l - 0.5).abs() < 0.001); }

    #[test]
    fn test_adobe_rgb_gamma() { let linear = RgbColor::new(0.5, 0.5, 0.5); let adobe = rgb_linear_to_adobe(linear); assert!(adobe.r > 0.5); }
}
