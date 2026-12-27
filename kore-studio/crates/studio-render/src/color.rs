//! Color management: ACES workflow, scene-linear processing, tone mapping, EXR metadata.
//!
//! All rendering works in scene-linear (ACEScg primaries), output transforms to display.

use std::f32::consts::PI;

/// Color spaces supported by the pipeline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorSpace {
    /// Scene-linear ACEScg primaries (working color space inside render engine).
    SceneLinearACEScg,
    /// sRGB with 2.2 gamma (monitor display).
    SRgb,
    /// Linear RGB (no gamma).
    LinearSRgb,
    /// ACEScc for grading (logarithmic).
    ACEScc,
    /// ACESlog2 (alternative log space).
    ACESlog2,
}

/// Rendering color settings.
#[derive(Clone, Debug, PartialEq)]
pub struct ColorConfig {
    /// Working color space (always SceneLinearACEScg internally).
    pub working_space: ColorSpace,
    /// Output color space for display.
    pub output_space: ColorSpace,
    /// Exposure adjustment in stops (EV).
    pub exposure: f32,
    /// Tone curve: 0=linear, 1=ACES RRT.
    pub tone_curve: f32,
    /// Saturation: 1.0=normal.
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

/// A floating-point linear color (working space is scene-linear ACEScg).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LinearColor {
    pub r: f32,
    pub g: f32,
    pub b: f32,
}

impl LinearColor {
    pub fn new(r: f32, g: f32, b: f32) -> Self {
        LinearColor { r, g, b }
    }

    /// Create from sRGB (8-bit or normalized 0-1).
    pub fn from_srgb(r: f32, g: f32, b: f32) -> Self {
        LinearColor {
            r: srgb_to_linear(r),
            g: srgb_to_linear(g),
            b: srgb_to_linear(b),
        }
    }

    /// Convert to sRGB for display.
    pub fn to_srgb(&self) -> (f32, f32, f32) {
        (linear_to_srgb(self.r), linear_to_srgb(self.g), linear_to_srgb(self.b))
    }

    /// Apply exposure adjustment (in stops).
    pub fn with_exposure(&self, stops: f32) -> LinearColor {
        let scale = 2.0_f32.powf(stops);
        LinearColor {
            r: self.r * scale,
            g: self.g * scale,
            b: self.b * scale,
        }
    }

    /// Apply ACES tone curve (RRT: Reference Rendering Transform).
    pub fn aces_tone_map(&self) -> LinearColor {
        let a = 0.0245786;
        let b = 0.000090537;
        let c = 0.983729;
        let d = 0.4329510;
        let e = 0.238636;

        let tone_rgb = |x: f32| -> f32 {
            let x2 = x * x;
            let x3 = x2 * x;
            (x3 + a * x2 + b * x) / (x3 + c * x2 + d * x + e)
        };

        LinearColor {
            r: tone_rgb(self.r.max(0.0)),
            g: tone_rgb(self.g.max(0.0)),
            b: tone_rgb(self.b.max(0.0)),
        }
    }

    /// Adjust saturation: 0=grayscale, 1=normal, >1=supersaturated.
    pub fn with_saturation(&self, sat: f32) -> LinearColor {
        if (sat - 1.0).abs() < 1e-5 {
            return *self;
        }
        // Desaturate toward luminance.
        let lum = 0.2126 * self.r + 0.7152 * self.g + 0.0722 * self.b;
        LinearColor {
            r: lum + sat * (self.r - lum),
            g: lum + sat * (self.g - lum),
            b: lum + sat * (self.b - lum),
        }
    }

    /// Clamp to valid display range [0, 1].
    pub fn clamp_srgb(&self) -> LinearColor {
        LinearColor {
            r: self.r.clamp(0.0, 1.0),
            g: self.g.clamp(0.0, 1.0),
            b: self.b.clamp(0.0, 1.0),
        }
    }
}

/// Single precision float, scene-linear. Used internally by the renderer.
pub type SceneLinearRGB = [f32; 3];

/// 8-bit sRGB color for display.
pub type SRgbColor = [u8; 3];

/// Convert sRGB (0-1 normalized) to linear.
pub fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Convert linear to sRGB (0-1 normalized).
pub fn linear_to_srgb(c: f32) -> f32 {
    if c <= 0.0031308 {
        12.92 * c
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// Convert sRGB u8 (0-255) to linear f32 (0-1).
pub fn srgb_u8_to_linear(c: u8) -> f32 {
    srgb_to_linear(c as f32 / 255.0)
}

/// Convert linear f32 (0-1) to sRGB u8 (0-255), with clamping.
pub fn linear_to_srgb_u8(c: f32) -> u8 {
    (linear_to_srgb(c.clamp(0.0, 1.0)) * 255.0).round() as u8
}

/// Full rendering pipeline: scene-linear input → tone map → output color space.
pub fn apply_color_pipeline(
    linear_rgb: SceneLinearRGB,
    config: &ColorConfig,
) -> SceneLinearRGB {
    let mut color = LinearColor::new(linear_rgb[0], linear_rgb[1], linear_rgb[2]);

    // 1. Apply exposure.
    color = color.with_exposure(config.exposure);

    // 2. Apply tone curve.
    if config.tone_curve > 0.0 {
        let tone_mapped = color.aces_tone_map();
        color = LinearColor::new(
            color.r + (tone_mapped.r - color.r) * config.tone_curve,
            color.g + (tone_mapped.g - color.g) * config.tone_curve,
            color.b + (tone_mapped.b - color.b) * config.tone_curve,
        );
    }

    // 3. Apply saturation.
    color = color.with_saturation(config.saturation);

    // 4. Convert to output space.
    match config.output_space {
        ColorSpace::SceneLinearACEScg | ColorSpace::LinearSRgb => {
            [color.r, color.g, color.b]
        }
        ColorSpace::SRgb => {
            let (r, g, b) = color.to_srgb();
            [r, g, b]
        }
        ColorSpace::ACEScc => {
            // ACEScc = log2 encoding of ACEScg.
            let acescc_encode = |x: f32| -> f32 {
                if x <= 0.0 {
                    -16.0
                } else {
                    (x + 9.72).log2()
                }
            };
            [acescc_encode(color.r), acescc_encode(color.g), acescc_encode(color.b)]
        }
        ColorSpace::ACESlog2 => {
            // ACESlog2 = alternative log encoding.
            let aceslog2_encode = |x: f32| -> f32 {
                if x <= 0.0 {
                    -15.0
                } else {
                    (x.max(2e-4) + 10.0).log2()
                }
            };
            [aceslog2_encode(color.r), aceslog2_encode(color.g), aceslog2_encode(color.b)]
        }
    }
}

/// Metadata for EXR files (OpenEXR format).
#[derive(Clone, Debug)]
pub struct EXRMetadata {
    pub colorspace: String,
    pub white_point: (f32, f32),
    pub channel_names: Vec<String>,
    pub compression: EXRCompression,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EXRCompression {
    None,
    RLE,
    ZIP,
    ZIPS,
}

impl Default for EXRMetadata {
    fn default() -> Self {
        EXRMetadata {
            colorspace: "ACEScg".to_string(),
            white_point: (0.3127, 0.3290), // D65.
            channel_names: vec!["R".to_string(), "G".to_string(), "B".to_string()],
            compression: EXRCompression::ZIP,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_srgb_to_linear() {
        // Black.
        assert_eq!(srgb_to_linear(0.0), 0.0);
        // White.
        assert!((srgb_to_linear(1.0) - 1.0).abs() < 1e-5);
        // Mid gray (sRGB 0.5 -> ~0.214 linear).
        assert!((srgb_to_linear(0.5) - 0.2140411).abs() < 1e-5);
    }

    #[test]
    fn test_linear_to_srgb() {
        // Round trip.
        for c_srgb in &[0.0, 0.25, 0.5, 0.75, 1.0] {
            let lin = srgb_to_linear(*c_srgb);
            let back = linear_to_srgb(lin);
            assert!((back - c_srgb).abs() < 1e-5);
        }
    }

    #[test]
    fn test_linear_color_exposure() {
        let col = LinearColor::new(1.0, 1.0, 1.0);
        let bright = col.with_exposure(1.0); // +1 stop = 2x.
        assert!((bright.r - 2.0).abs() < 1e-5);

        let dark = col.with_exposure(-1.0); // -1 stop = 0.5x.
        assert!((dark.r - 0.5).abs() < 1e-5);
    }

    #[test]
    fn test_linear_color_saturation() {
        let col = LinearColor::new(1.0, 0.5, 0.25);
        let lum = 0.2126 * col.r + 0.7152 * col.g + 0.0722 * col.b;

        // Desaturate.
        let desat = col.with_saturation(0.0);
        assert!((desat.r - lum).abs() < 1e-5);
        assert!((desat.g - lum).abs() < 1e-5);
        assert!((desat.b - lum).abs() < 1e-5);

        // Normal saturation should be unchanged.
        let normal = col.with_saturation(1.0);
        assert!((normal.r - col.r).abs() < 1e-5);
    }

    #[test]
    fn test_aces_tone_map() {
        let col = LinearColor::new(1.0, 1.0, 1.0);
        let mapped = col.aces_tone_map();

        // Should be clamped to [0, 1].
        assert!(mapped.r >= 0.0 && mapped.r <= 1.0);
        assert!(mapped.g >= 0.0 && mapped.g <= 1.0);
        assert!(mapped.b >= 0.0 && mapped.b <= 1.0);

        // Should produce a reasonable output (not pure white).
        assert!(mapped.r < 1.0 || mapped.g < 1.0 || mapped.b < 1.0);
    }

    #[test]
    fn test_color_pipeline() {
        let config = ColorConfig {
            working_space: ColorSpace::SceneLinearACEScg,
            output_space: ColorSpace::SRgb,
            exposure: 0.0,
            tone_curve: 1.0,
            saturation: 1.0,
        };

        let scene_linear = [0.5, 0.5, 0.5];
        let output = apply_color_pipeline(scene_linear, &config);

        // Output should be in sRGB range.
        for c in &output {
            assert!(*c >= 0.0 && *c <= 1.0, "color {} out of range", c);
        }
    }

    #[test]
    fn test_color_config_default() {
        let config = ColorConfig::default();
        assert_eq!(config.working_space, ColorSpace::SceneLinearACEScg);
        assert_eq!(config.output_space, ColorSpace::SRgb);
        assert_eq!(config.exposure, 0.0);
        assert_eq!(config.tone_curve, 1.0);
        assert_eq!(config.saturation, 1.0);
    }

    #[test]
    fn test_exr_metadata_default() {
        let meta = EXRMetadata::default();
        assert_eq!(meta.colorspace, "ACEScg");
        assert_eq!(meta.compression, EXRCompression::ZIP);
        assert_eq!(meta.channel_names.len(), 3);
    }

    #[test]
    fn test_srgb_u8_roundtrip() {
        for c_u8 in &[0, 128, 255] {
            let lin = srgb_u8_to_linear(*c_u8);
            let back = linear_to_srgb_u8(lin);
            assert!((back as i32 - *c_u8 as i32).abs() <= 1); // Allow ±1 rounding.
        }
    }

    #[test]
    fn test_color_space_enum() {
        let spaces = vec![
            ColorSpace::SceneLinearACEScg,
            ColorSpace::SRgb,
            ColorSpace::LinearSRgb,
            ColorSpace::ACEScc,
            ColorSpace::ACESlog2,
        ];
        assert_eq!(spaces.len(), 5);
    }
}
