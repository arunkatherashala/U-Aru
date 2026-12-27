//! Color management: ACES workflow, scene-linear, tone mapping.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorSpace {
    SceneLinearACEScg,
    SRgb,
    LinearSRgb,
    ACEScc,
    ACESlog2,
}

#[derive(Clone, Debug)]
pub struct ColorConfig {
    pub working_space: ColorSpace,
    pub output_space: ColorSpace,
    pub exposure: f32,
    pub tone_curve: f32,
    pub saturation: f32,
}

impl Default for ColorConfig {
    fn default() -> Self {
        ColorConfig {
            working_space: ColorSpace::SceneLinearACEScg,
            output_space: ColorSpace::SRgb,
            exposure: 0.0,
            tone_curve: 1.0,
            saturation: 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct LinearColor {
    pub r: f32,
    pub g: f32,
    pub b: f32,
}

impl LinearColor {
    pub fn new(r: f32, g: f32, b: f32) -> Self {
        LinearColor { r, g, b }
    }

    pub fn from_srgb(r: f32, g: f32, b: f32) -> Self {
        LinearColor {
            r: srgb_to_linear(r),
            g: srgb_to_linear(g),
            b: srgb_to_linear(b),
        }
    }

    pub fn with_exposure(&self, stops: f32) -> LinearColor {
        let scale = 2.0_f32.powf(stops);
        LinearColor {
            r: self.r * scale,
            g: self.g * scale,
            b: self.b * scale,
        }
    }

    pub fn aces_tone_map(&self) -> LinearColor {
        let a = 0.0245786;
        let b = 0.000090537;
        let c = 0.983729;
        let d = 0.4329510;
        let e = 0.238636;
        let tone = |x: f32| -> f32 {
            let x2 = x * x;
            let x3 = x2 * x;
            (x3 + a * x2 + b * x) / (x3 + c * x2 + d * x + e)
        };
        LinearColor {
            r: tone(self.r.max(0.0)),
            g: tone(self.g.max(0.0)),
            b: tone(self.b.max(0.0)),
        }
    }

    pub fn with_saturation(&self, sat: f32) -> LinearColor {
        let lum = 0.2126 * self.r + 0.7152 * self.g + 0.0722 * self.b;
        LinearColor {
            r: lum + sat * (self.r - lum),
            g: lum + sat * (self.g - lum),
            b: lum + sat * (self.b - lum),
        }
    }
}

pub type SceneLinearRGB = [f32; 3];

pub fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

pub fn linear_to_srgb(c: f32) -> f32 {
    if c <= 0.0031308 { 12.92 * c } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 }
}

pub fn srgb_u8_to_linear(c: u8) -> f32 {
    srgb_to_linear(c as f32 / 255.0)
}

pub fn linear_to_srgb_u8(c: f32) -> u8 {
    (linear_to_srgb(c.clamp(0.0, 1.0)) * 255.0).round() as u8
}

pub fn apply_color_pipeline(linear_rgb: SceneLinearRGB, config: &ColorConfig) -> SceneLinearRGB {
    let mut color = LinearColor::new(linear_rgb[0], linear_rgb[1], linear_rgb[2]);
    color = color.with_exposure(config.exposure);
    if config.tone_curve > 0.0 {
        let mapped = color.aces_tone_map();
        color = LinearColor::new(
            color.r + (mapped.r - color.r) * config.tone_curve,
            color.g + (mapped.g - color.g) * config.tone_curve,
            color.b + (mapped.b - color.b) * config.tone_curve,
        );
    }
    color = color.with_saturation(config.saturation);
    match config.output_space {
        ColorSpace::SceneLinearACEScg | ColorSpace::LinearSRgb => [color.r, color.g, color.b],
        ColorSpace::SRgb => {
            let r = linear_to_srgb(color.r);
            let g = linear_to_srgb(color.g);
            let b = linear_to_srgb(color.b);
            [r, g, b]
        }
        _ => [color.r, color.g, color.b],
    }
}

#[derive(Clone, Debug)]
pub struct EXRMetadata {
    pub colorspace: String,
    pub channel_names: Vec<String>,
    pub compression: EXRCompression,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EXRCompression {
    None,
    ZIP,
}

impl Default for EXRMetadata {
    fn default() -> Self {
        EXRMetadata {
            colorspace: "ACEScg".to_string(),
            channel_names: vec!["R".into(), "G".into(), "B".into()],
            compression: EXRCompression::ZIP,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_srgb() {
        let lin = srgb_to_linear(0.5);
        let back = linear_to_srgb(lin);
        assert!((back - 0.5).abs() < 1e-5);
    }

    #[test]
    fn test_color_pipeline() {
        let config = ColorConfig::default();
        let scene_linear = [0.5, 0.5, 0.5];
        let _output = apply_color_pipeline(scene_linear, &config);
    }
}
