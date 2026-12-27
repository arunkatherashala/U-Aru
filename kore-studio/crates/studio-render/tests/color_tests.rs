use studio_core::glam::Vec3;
use studio_render::{
    ACESTransform, ColorGrading, ColorLUT3D, ColorMatrix, ColorSpace,
    GammaCorrection, OCIOConverter,
};

#[test]
fn test_complete_aces_workflow() {
    let scene_color = Vec3::new(0.47, 0.25, 0.18);
    let aces = ACESTransform::new();
    let tone_mapped = aces.apply_rrt(scene_color);
    let display_color = aces.apply_odt(tone_mapped, ColorSpace::SRGB);
    let final_color = GammaCorrection::srgb_encode(display_color);
    
    assert!(final_color.x >= 0.0 && final_color.x <= 1.0);
    assert!(final_color.y >= 0.0 && final_color.y <= 1.0);
    assert!(final_color.z >= 0.0 && final_color.z <= 1.0);
}

#[test]
fn test_ocio_colorspace_pipeline() {
    let converter = OCIOConverter::new();
    let original = Vec3::new(0.5, 0.3, 0.2);
    
    let to_aces = converter.convert(original, ColorSpace::SRGB, ColorSpace::ACESData);
    let to_p3 = converter.convert(to_aces, ColorSpace::ACESData, ColorSpace::DisplayP3);
    let back_to_srgb = converter.convert(to_p3, ColorSpace::DisplayP3, ColorSpace::SRGB);
    
    let error = (back_to_srgb - original).length();
    assert!(error < 0.05, "Roundtrip error too large: {}", error);
}

#[test]
fn test_3d_lut_performance() {
    let mut lut = ColorLUT3D::new(32);
    
    lut.generate_from_function(|color| {
        Vec3::new(
            color.x.powf(0.95),
            color.y.powf(0.95),
            color.z.powf(0.95),
        )
    });
    
    let test_colors = vec![
        Vec3::new(0.1, 0.1, 0.1),
        Vec3::new(0.5, 0.5, 0.5),
        Vec3::new(0.9, 0.9, 0.9),
    ];
    
    for color in test_colors {
        let result = lut.apply(color);
        
        let expected = Vec3::new(
            color.x.powf(0.95),
            color.y.powf(0.95),
            color.z.powf(0.95),
        );
        
        let error = (result - expected).length();
        assert!(error < 0.02, "LUT interpolation error: {}", error);
    }
}

#[test]
fn test_color_grading_complete_adjustment() {
    let grading = ColorGrading {
        saturation: 1.3,
        contrast: 1.2,
        brightness: 0.05,
        hue_shift: 0.2,
        temperature: 0.3,
    };
    
    let original = Vec3::new(0.6, 0.4, 0.2);
    let graded = grading.apply(original);
    
    assert!(graded.x.is_finite() && graded.y.is_finite() && graded.z.is_finite());
    
    assert!(graded.x >= 0.0 && graded.x <= 1.0);
    assert!(graded.y >= 0.0 && graded.y <= 1.0);
    assert!(graded.z >= 0.0 && graded.z <= 1.0);
}

#[test]
fn test_hdr_to_sdr_pipeline() {
    let aces = ACESTransform::new();
    
    let hdr_input = Vec3::new(2.0, 1.5, 1.2);
    
    let tone_mapped = aces.apply_rrt(hdr_input);
    let display = aces.apply_odt(tone_mapped, ColorSpace::SRGB);
    let final_color = GammaCorrection::srgb_encode(display);
    
    assert!(final_color.x >= 0.0 && final_color.x <= 1.0);
    assert!(final_color.y >= 0.0 && final_color.y <= 1.0);
    assert!(final_color.z >= 0.0 && final_color.z <= 1.0);
}

#[test]
fn test_color_matrix_chain_operations() {
    let m1 = ColorMatrix::linear_rgb_to_xyz(ColorSpace::SRGB);
    let m2 = ColorMatrix::xyz_to_linear_rgb(ColorSpace::DisplayP3);
    
    let combined = m2.multiply(&m1);
    
    let test_color = Vec3::new(0.5, 0.3, 0.2);
    let result = combined.transform(test_color);
    
    assert!(result.x.is_finite() && result.y.is_finite() && result.z.is_finite());
}

#[test]
fn test_lut_different_sizes() {
    let test_color = Vec3::new(0.5, 0.3, 0.2);
    let sizes = vec![8, 16, 32];
    
    for size in sizes {
        let mut lut = ColorLUT3D::new(size);
        
        lut.generate_from_function(|color| color * 0.75);
        
        let result = lut.apply(test_color);
        let expected = test_color * 0.75;
        
        let error = (result - expected).length();
        assert!(error < 0.05, "Error at size {}: {}", size, error);
    }
}

#[test]
fn test_complete_rendering_pipeline() {
    let scene_color = Vec3::new(0.47, 0.25, 0.18);
    
    let aces = ACESTransform::new();
    let tone_mapped = aces.apply_rrt(scene_color);
    
    let grading = ColorGrading {
        saturation: 1.1,
        contrast: 1.05,
        brightness: 0.02,
        ..Default::default()
    };
    let graded = grading.apply(tone_mapped);
    
    let display_linear = aces.apply_odt(graded, ColorSpace::SRGB);
    
    let mut lut = ColorLUT3D::new(16);
    lut.generate_from_function(|color| {
        (color - Vec3::splat(0.5)) * 1.1 + Vec3::splat(0.5)
    });
    let lut_applied = lut.apply(display_linear);
    
    let final_color = GammaCorrection::srgb_encode(lut_applied);
    
    assert!(final_color.x >= 0.0 && final_color.x <= 1.0);
    assert!(final_color.y >= 0.0 && final_color.y <= 1.0);
    assert!(final_color.z >= 0.0 && final_color.z <= 1.0);
}

#[test]
fn test_all_colorspaces_connectivity() {
    let converter = OCIOConverter::new();
    let test_color = Vec3::new(0.5, 0.5, 0.5);
    
    let spaces = vec![
        ColorSpace::ACESData,
        ColorSpace::ACESCc,
        ColorSpace::ACESCct,
        ColorSpace::SRGB,
        ColorSpace::DisplayP3,
        ColorSpace::Rec2020,
        ColorSpace::XYZ,
    ];
    
    for space in &spaces {
        let converted = converter.convert(test_color, ColorSpace::SRGB, *space);
        assert!(converted.x.is_finite() && converted.y.is_finite() && converted.z.is_finite());
    }
}
