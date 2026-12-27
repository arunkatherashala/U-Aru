//! Studio Color Management System for KORE Studio
pub mod color_spaces;
pub mod icc_profiles;
pub mod lut_system;

pub use color_spaces::{ColorSpace, RgbColor, LabColor, HsvColor, HslColor, srgb_to_linear, linear_to_srgb, rgb_srgb_to_linear, rgb_linear_to_srgb, rgb_linear_to_adobe, rgb_adobe_to_linear, rgb_prophoto_to_linear, rgb_linear_to_prophoto, rgb_srgb_to_lab, lab_to_rgb_srgb, rgb_to_hsv, hsv_to_rgb, rgb_to_hsl, hsl_to_rgb, delta_e_2000};
pub use icc_profiles::{IccProfile, IccProfileHeader, RenderingIntent, GamutMappingStrategy, is_in_gamut, gamut_boundary_distance, clamp_to_gamut, gamut_map_preserve_hue, gamut_map_preserve_chroma, apply_gamut_mapping, apply_icc_profile, soft_proof_color, create_softproof_lut};
pub use lut_system::{Lut3D, generate_lut_from_function, generate_gamma_lut, generate_hue_shift_lut, generate_saturation_lut, generate_temperature_lut, compose_luts, merge_luts};

#[cfg(test)]
mod integration_tests {
    use super::*;
    #[test]
    fn test_complete_workflow_srgb_to_lab() { let srgb = RgbColor::new(1.0, 0.5, 0.0); let lab = rgb_srgb_to_lab(srgb); let back = lab_to_rgb_srgb(lab); assert!((back.r - srgb.r).abs() < 0.01); }
    #[test]
    fn test_complete_workflow_hsv_adjustment() { let orig = RgbColor::new(0.8, 0.2, 0.3); let mut hsv = rgb_to_hsv(orig); hsv.h = (hsv.h + 60.0) % 360.0; assert!(is_in_gamut(&hsv_to_rgb(hsv))); }
    #[test]
    fn test_complete_workflow_icc_soft_proof() { let proofed = soft_proof_color(RgbColor::new(0.9, 0.8, 0.7), &IccProfile::srgb(), &IccProfile::adobe_rgb()); assert!(is_in_gamut(&proofed)); }
    #[test]
    fn test_complete_workflow_lut_color_grading() { let lut = generate_temperature_lut(4, 0.3); let warmed = lut.lookup(RgbColor::new(0.6, 0.4, 0.5)); assert!(is_in_gamut(&warmed)); }
    #[test]
    fn test_complete_workflow_lut_composition() { let gamma_lut = generate_gamma_lut(4, 2.2); let sat_lut = generate_saturation_lut(4, 1.5); let result = compose_luts(&gamma_lut, &sat_lut).lookup(RgbColor::new(0.5, 0.5, 0.5)); assert!(is_in_gamut(&result)); }
    #[test]
    fn test_color_space_roundtrips() { let orig = RgbColor::new(0.7, 0.3, 0.9); assert!(is_in_gamut(&rgb_linear_to_srgb(rgb_srgb_to_linear(orig)))); assert!(is_in_gamut(&lab_to_rgb_srgb(rgb_srgb_to_lab(orig)))); assert!(is_in_gamut(&hsv_to_rgb(rgb_to_hsv(orig)))); }
    #[test]
    fn test_batch_lut_processing() { let colors = vec![RgbColor::new(1.0, 0.0, 0.0), RgbColor::new(0.0, 1.0, 0.0), RgbColor::new(0.0, 0.0, 1.0)]; let lut = generate_hue_shift_lut(4, 120.0); let results = lut.apply_batch(&colors); assert_eq!(results.len(), 3); }
    #[test]
    fn test_gamut_mapping_strategies() { let oob = RgbColor::new(1.5, 0.3, 0.7); assert!(is_in_gamut(&apply_gamut_mapping(oob, GamutMappingStrategy::Clamp))); assert!(is_in_gamut(&apply_gamut_mapping(oob, GamutMappingStrategy::PreserveHue))); }
}
