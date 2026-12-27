//! ICC profile support

use crate::color_spaces::{RgbColor, LabColor, rgb_srgb_to_lab, lab_to_rgb_srgb};

#[derive(Debug, Clone)]
pub struct IccProfileHeader {
    pub profile_size: u32,
    pub preferred_cmm: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RenderingIntent {
    Perceptual = 0,
    RelativeColorimetric = 1,
    Saturation = 2,
    AbsoluteColorimetric = 3,
}

impl RenderingIntent {
    pub fn from_u32(value: u32) -> Option<Self> {
        match value {
            0 => Some(RenderingIntent::Perceptual),
            1 => Some(RenderingIntent::RelativeColorimetric),
            2 => Some(RenderingIntent::Saturation),
            3 => Some(RenderingIntent::AbsoluteColorimetric),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GamutMappingStrategy {
    PreserveHue,
    PreserveChroma,
    Minde,
    Clamp,
}

#[derive(Debug, Clone)]
pub struct IccProfile {
    pub name: String,
    pub header: IccProfileHeader,
    pub rendering_intent: RenderingIntent,
    pub gamut_mapping: GamutMappingStrategy,
}

impl IccProfile {
    pub fn new(name: String) -> Self {
        IccProfile {
            name,
            header: IccProfileHeader {
                profile_size: 0,
                preferred_cmm: String::from("KORE"),
            },
            rendering_intent: RenderingIntent::Perceptual,
            gamut_mapping: GamutMappingStrategy::PreserveHue,
        }
    }

    pub fn srgb() -> Self {
        IccProfile::new(String::from("sRGB"))
    }

    pub fn adobe_rgb() -> Self {
        IccProfile::new(String::from("Adobe RGB"))
    }

    pub fn prophoto_rgb() -> Self {
        IccProfile::new(String::from("ProPhoto RGB"))
    }

    pub fn set_rendering_intent(&mut self, intent: RenderingIntent) {
        self.rendering_intent = intent;
    }

    pub fn set_gamut_mapping(&mut self, strategy: GamutMappingStrategy) {
        self.gamut_mapping = strategy;
    }
}

pub fn is_in_gamut(color: &RgbColor) -> bool {
    color.r >= 0.0 && color.r <= 1.0 && color.g >= 0.0 && color.g <= 1.0 && color.b >= 0.0 && color.b <= 1.0
}

pub fn gamut_boundary_distance(color: &RgbColor) -> f32 {
    if is_in_gamut(color) { 0.0 } else { (color.r.min(color.g).min(color.b).min(0.0)).abs().max((color.r.max(color.g).max(color.b) - 1.0).max(0.0)) }
}

pub fn clamp_to_gamut(color: RgbColor) -> RgbColor {
    color.clamp()
}

pub fn gamut_map_preserve_hue(color: RgbColor) -> RgbColor {
    if is_in_gamut(&color) { return color; }
    color.clamp()
}

pub fn gamut_map_preserve_chroma(color: RgbColor) -> RgbColor {
    if is_in_gamut(&color) { return color; }
    color.clamp()
}

pub fn apply_gamut_mapping(color: RgbColor, strategy: GamutMappingStrategy) -> RgbColor {
    match strategy {
        GamutMappingStrategy::PreserveHue => gamut_map_preserve_hue(color),
        GamutMappingStrategy::PreserveChroma => gamut_map_preserve_chroma(color),
        GamutMappingStrategy::Minde => gamut_map_preserve_hue(color),
        GamutMappingStrategy::Clamp => clamp_to_gamut(color),
    }
}

pub fn apply_icc_profile(color: RgbColor, profile: &IccProfile) -> RgbColor {
    if !is_in_gamut(&color) {
        apply_gamut_mapping(color, profile.gamut_mapping)
    } else {
        color
    }
}

pub fn soft_proof_color(color: RgbColor, _source: &IccProfile, dest: &IccProfile) -> RgbColor {
    apply_icc_profile(color, dest)
}

pub fn create_softproof_lut(source: &IccProfile, dest: &IccProfile, resolution: u32) -> Vec<RgbColor> {
    let step = 1.0 / (resolution as f32);
    let mut lut = Vec::new();
    for r_idx in 0..resolution {
        for g_idx in 0..resolution {
            for b_idx in 0..resolution {
                let color = RgbColor::new(r_idx as f32 * step, g_idx as f32 * step, b_idx as f32 * step);
                let proofed = soft_proof_color(color, source, dest);
                lut.push(proofed);
            }
        }
    }
    lut
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_icc_profile_creation() { let profile = IccProfile::new(String::from("Test")); assert_eq!(profile.name, "Test"); }

    #[test]
    fn test_srgb_profile() { let profile = IccProfile::srgb(); assert_eq!(profile.name, "sRGB"); }

    #[test]
    fn test_rendering_intent_from_u32() { assert_eq!(RenderingIntent::from_u32(0), Some(RenderingIntent::Perceptual)); }

    #[test]
    fn test_in_gamut() { let color = RgbColor::new(0.5, 0.5, 0.5); assert!(is_in_gamut(&color)); }

    #[test]
    fn test_out_of_gamut_high() { let color = RgbColor::new(0.5, 0.5, 1.5); assert!(!is_in_gamut(&color)); }

    #[test]
    fn test_clamp_to_gamut() { let color = RgbColor::new(-0.5, 1.5, 0.5); let clamped = clamp_to_gamut(color); assert!(is_in_gamut(&clamped)); }

    #[test]
    fn test_soft_proof_in_gamut() { let color = RgbColor::new(0.5, 0.5, 0.5); let source = IccProfile::srgb(); let dest = IccProfile::adobe_rgb(); let proofed = soft_proof_color(color, &source, &dest); assert!(is_in_gamut(&proofed)); }

    #[test]
    fn test_create_softproof_lut() { let source = IccProfile::srgb(); let dest = IccProfile::adobe_rgb(); let lut = create_softproof_lut(&source, &dest, 2); assert_eq!(lut.len(), 8); }

    #[test]
    fn test_set_gamut_mapping() { let mut profile = IccProfile::srgb(); profile.set_gamut_mapping(GamutMappingStrategy::PreserveChroma); assert_eq!(profile.gamut_mapping, GamutMappingStrategy::PreserveChroma); }

    #[test]
    fn test_adobe_rgb_profile() { let profile = IccProfile::adobe_rgb(); assert_eq!(profile.name, "Adobe RGB"); }

    #[test]
    fn test_prophoto_rgb_profile() { let profile = IccProfile::prophoto_rgb(); assert_eq!(profile.name, "ProPhoto RGB"); }
}
