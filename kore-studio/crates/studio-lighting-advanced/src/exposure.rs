use glam::Vec3;

/// Tone mapping algorithms for HDR to LDR conversion
#[derive(Clone, Debug, PartialEq)]
pub enum ToneMappingOperator {
    Linear,
    Reinhard,
    ReinhardExtended,
    ACES,
    Filmic,
}

/// Color grading and exposure control
#[derive(Clone, Debug)]
pub struct ExposureSettings {
    pub exposure: f32,
    pub gamma: f32,
    pub white_balance: Vec3,
    pub tone_mapping: ToneMappingOperator,
    pub saturation: f32,
    pub contrast: f32,
    pub highlights: f32,
    pub shadows: f32,
    pub white_point: f32,
    pub black_point: f32,
}

impl ExposureSettings {
    pub fn new() -> Self {
        Self {
            exposure: 0.0,
            gamma: 2.2,
            white_balance: Vec3::ONE,
            tone_mapping: ToneMappingOperator::ACES,
            saturation: 1.0,
            contrast: 1.0,
            highlights: 0.0,
            shadows: 0.0,
            white_point: 1.0,
            black_point: 0.0,
        }
    }

    pub fn with_exposure(mut self, exposure: f32) -> Self {
        self.exposure = exposure.clamp(-2.0, 2.0);
        self
    }

    pub fn with_gamma(mut self, gamma: f32) -> Self {
        self.gamma = gamma.clamp(1.0, 3.0);
        self
    }

    pub fn with_white_balance(mut self, temperature: f32) -> Self {
        self.white_balance = kelvin_to_rgb(temperature);
        self
    }

    pub fn with_tone_mapping(mut self, operator: ToneMappingOperator) -> Self {
        self.tone_mapping = operator;
        self
    }

    pub fn with_saturation(mut self, saturation: f32) -> Self {
        self.saturation = saturation.clamp(0.0, 2.0);
        self
    }

    pub fn with_contrast(mut self, contrast: f32) -> Self {
        self.contrast = contrast.clamp(0.5, 2.0);
        self
    }

    pub fn with_highlights(mut self, highlights: f32) -> Self {
        self.highlights = highlights.clamp(-1.0, 1.0);
        self
    }

    pub fn with_shadows(mut self, shadows: f32) -> Self {
        self.shadows = shadows.clamp(-1.0, 1.0);
        self
    }

    pub fn apply_exposure(&self, color: Vec3) -> Vec3 {
        color * (2.0_f32).powf(self.exposure)
    }

    pub fn apply_gamma_correction(&self, color: Vec3) -> Vec3 {
        let inv_gamma = 1.0 / self.gamma;
        Vec3::new(
            color.x.max(0.0).powf(inv_gamma),
            color.y.max(0.0).powf(inv_gamma),
            color.z.max(0.0).powf(inv_gamma),
        )
    }

    pub fn apply_white_balance(&self, color: Vec3) -> Vec3 {
        color * self.white_balance
    }

    pub fn apply_tone_mapping(&self, color: Vec3) -> Vec3 {
        let mapped = match self.tone_mapping {
            ToneMappingOperator::Linear => color,
            ToneMappingOperator::Reinhard => reinhard_tone_map(color),
            ToneMappingOperator::ReinhardExtended => reinhard_extended_tone_map(color, self.white_point),
            ToneMappingOperator::ACES => aces_tone_map(color),
            ToneMappingOperator::Filmic => filmic_tone_map(color),
        };
        mapped
    }

    pub fn apply_saturation(&self, color: Vec3) -> Vec3 {
        let luminance = color.dot(Vec3::new(0.299, 0.587, 0.114));
        let desaturated = Vec3::splat(luminance);
        desaturated.lerp(color, self.saturation)
    }

    pub fn apply_contrast(&self, color: Vec3) -> Vec3 {
        (color - 0.5) * self.contrast + 0.5
    }

    pub fn apply_highlights(&self, color: Vec3) -> Vec3 {
        let luminance = color.dot(Vec3::new(0.299, 0.587, 0.114));
        let highlight_mask = smoothstep(0.5, 1.0, luminance);
        color + color * self.highlights * highlight_mask
    }

    pub fn apply_shadows(&self, color: Vec3) -> Vec3 {
        let luminance = color.dot(Vec3::new(0.299, 0.587, 0.114));
        let shadow_mask = 1.0 - smoothstep(0.0, 0.5, luminance);
        color + color * self.shadows * shadow_mask
    }

    pub fn apply_levels(&self, color: Vec3) -> Vec3 {
        (color - self.black_point) / (self.white_point - self.black_point)
    }

    pub fn apply_all(&self, color: Vec3) -> Vec3 {
        let mut result = color;

        result = self.apply_exposure(result);
        result = self.apply_white_balance(result);
        result = self.apply_tone_mapping(result);
        result = self.apply_levels(result);
        result = self.apply_saturation(result);
        result = self.apply_contrast(result);
        result = self.apply_highlights(result);
        result = self.apply_shadows(result);
        result = self.apply_gamma_correction(result);

        result.clamp(Vec3::ZERO, Vec3::ONE)
    }

    pub fn is_valid(&self) -> bool {
        self.gamma >= 1.0 && self.gamma <= 3.0 &&
        self.saturation >= 0.0 && self.saturation <= 2.0 &&
        self.contrast >= 0.5 && self.contrast <= 2.0 &&
        self.white_point > self.black_point
    }
}

impl Default for ExposureSettings {
    fn default() -> Self {
        Self::new()
    }
}

/// Reinhard tone mapping operator
fn reinhard_tone_map(color: Vec3) -> Vec3 {
    let luminance = color.dot(Vec3::new(0.299, 0.587, 0.114));
    let tone_mapped = luminance / (1.0 + luminance);
    color * (tone_mapped / (luminance + 0.0001))
}

/// Extended Reinhard with controllable white point
fn reinhard_extended_tone_map(color: Vec3, white_point: f32) -> Vec3 {
    let luminance = color.dot(Vec3::new(0.299, 0.587, 0.114));
    let white_lum = white_point * white_point;
    let tone_mapped = (luminance * (1.0 + luminance / white_lum)) / (1.0 + luminance);
    color * (tone_mapped / (luminance + 0.0001))
}

/// ACES tone mapping (Academy Color Encoding System)
fn aces_tone_map(color: Vec3) -> Vec3 {
    let a = 2.51;
    let b = 0.03;
    let c = 2.43;
    let d = 0.59;
    let e = 0.14;

    (color * (a * color + Vec3::splat(b))) /
    (color * (c * color + Vec3::splat(d)) + Vec3::splat(e))
}

/// Filmic tone mapping
fn filmic_tone_map(color: Vec3) -> Vec3 {
    let x = color * 0.6;
    let numerator = x * (Vec3::splat(6.2) * x + Vec3::splat(0.5));
    let denominator = x * (Vec3::splat(6.2) * x + Vec3::splat(1.7)) + Vec3::splat(0.06);
    numerator / (denominator + 0.0001)
}

/// Convert color temperature in Kelvin to RGB
pub fn kelvin_to_rgb(temperature: f32) -> Vec3 {
    let temp = (temperature / 100.0).clamp(10.0, 100.0);

    let red = if temp <= 66.0 {
        1.0
    } else {
        let r = temp - 60.0;
        (329.698727446 * (r).powf(-0.1332047592)).clamp(0.0, 255.0) / 255.0
    };

    let green = if temp <= 66.0 {
        ((99.4708025861 * (temp).ln()) - 161.1195681661).clamp(0.0, 255.0) / 255.0
    } else {
        let g = temp - 60.0;
        (288.1221695283 * (g).powf(-0.0755148492)).clamp(0.0, 255.0) / 255.0
    };

    let blue = if temp >= 66.0 {
        1.0
    } else {
        if temp <= 19.0 {
            0.0
        } else {
            let b = temp - 10.0;
            ((138.5177312231 * (b).ln()) - 305.0447927307).clamp(0.0, 255.0) / 255.0
        }
    };

    Vec3::new(red, green, blue).clamp(Vec3::ZERO, Vec3::ONE)
}

/// Smooth step function for blending
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// White balance preset
#[derive(Clone, Debug)]
pub struct WhiteBalancePreset {
    pub name: String,
    pub temperature: f32,
    pub tint: f32,
}

impl WhiteBalancePreset {
    pub fn daylight() -> Self {
        Self {
            name: "daylight".to_string(),
            temperature: 5500.0,
            tint: 0.0,
        }
    }

    pub fn cloudy() -> Self {
        Self {
            name: "cloudy".to_string(),
            temperature: 6500.0,
            tint: 0.0,
        }
    }

    pub fn tungsten() -> Self {
        Self {
            name: "tungsten".to_string(),
            temperature: 3200.0,
            tint: 0.0,
        }
    }

    pub fn fluorescent() -> Self {
        Self {
            name: "fluorescent".to_string(),
            temperature: 4200.0,
            tint: 10.0,
        }
    }

    pub fn get_rgb(&self) -> Vec3 {
        kelvin_to_rgb(self.temperature)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_exposure_settings_creation() {
        let settings = ExposureSettings::new();
        assert_eq!(settings.exposure, 0.0);
        assert_eq!(settings.gamma, 2.2);
        assert!(settings.is_valid());
    }

    #[test]
    fn test_exposure_settings_with_exposure() {
        let settings = ExposureSettings::new().with_exposure(1.0);
        assert_eq!(settings.exposure, 1.0);
    }

    #[test]
    fn test_exposure_clamping() {
        let settings = ExposureSettings::new().with_exposure(5.0);
        assert_eq!(settings.exposure, 2.0);
    }

    #[test]
    fn test_gamma_correction() {
        let settings = ExposureSettings::new().with_gamma(2.2);
        let color = Vec3::new(0.5, 0.5, 0.5);
        let corrected = settings.apply_gamma_correction(color);
        assert!(corrected.x > color.x);
    }

    #[test]
    fn test_exposure_application() {
        let settings = ExposureSettings::new().with_exposure(1.0);
        let color = Vec3::ONE;
        let exposed = settings.apply_exposure(color);
        assert!(exposed.x > color.x);
    }

    #[test]
    fn test_white_balance_application() {
        let settings = ExposureSettings::new().with_white_balance(5500.0);
        let color = Vec3::ONE;
        let balanced = settings.apply_white_balance(color);
        assert!(balanced.x >= 0.0);
    }

    #[test]
    fn test_saturation_application() {
        let settings = ExposureSettings::new().with_saturation(0.5);
        let color = Vec3::new(1.0, 0.0, 0.0);
        let desaturated = settings.apply_saturation(color);
        assert!(desaturated.x < 1.0);
    }

    #[test]
    fn test_contrast_application() {
        let settings = ExposureSettings::new().with_contrast(1.5);
        let color = Vec3::ONE * 0.5;
        let contrasted = settings.apply_contrast(color);
        assert!(contrasted.x < 0.5);
    }

    #[test]
    fn test_reinhard_tone_mapping() {
        let settings = ExposureSettings::new().with_tone_mapping(ToneMappingOperator::Reinhard);
        let hdr_color = Vec3::ONE * 10.0;
        let mapped = settings.apply_tone_mapping(hdr_color);
        assert!(mapped.x <= 1.0 + 0.1);
    }

    #[test]
    fn test_aces_tone_mapping() {
        let settings = ExposureSettings::new().with_tone_mapping(ToneMappingOperator::ACES);
        let hdr_color = Vec3::ONE * 5.0;
        let mapped = settings.apply_tone_mapping(hdr_color);
        assert!(mapped.x <= 2.0);
    }

    #[test]
    fn test_filmic_tone_mapping() {
        let settings = ExposureSettings::new().with_tone_mapping(ToneMappingOperator::Filmic);
        let hdr_color = Vec3::ONE * 5.0;
        let mapped = settings.apply_tone_mapping(hdr_color);
        assert!(mapped.x >= 0.0);
    }

    #[test]
    fn test_highlights_adjustment() {
        let settings = ExposureSettings::new().with_highlights(0.2);
        let bright_color = Vec3::ONE * 0.8;
        let adjusted = settings.apply_highlights(bright_color);
        assert!(adjusted.x >= bright_color.x);
    }

    #[test]
    fn test_shadows_adjustment() {
        let settings = ExposureSettings::new().with_shadows(0.2);
        let dark_color = Vec3::ONE * 0.2;
        let adjusted = settings.apply_shadows(dark_color);
        assert!(adjusted.x >= dark_color.x);
    }

    #[test]
    fn test_apply_all() {
        let settings = ExposureSettings::new()
            .with_exposure(0.5)
            .with_saturation(1.2)
            .with_contrast(1.1);
        let color = Vec3::ONE * 0.5;
        let result = settings.apply_all(color);
        assert!(result.x >= 0.0 && result.x <= 1.0);
    }

    #[test]
    fn test_kelvin_to_rgb_daylight() {
        let rgb = kelvin_to_rgb(5500.0);
        assert!(rgb.x >= 0.0 && rgb.x <= 1.0);
        assert!(rgb.y >= 0.0 && rgb.y <= 1.0);
        assert!(rgb.z >= 0.0 && rgb.z <= 1.0);
    }

    #[test]
    fn test_kelvin_to_rgb_warm() {
        let rgb_warm = kelvin_to_rgb(3200.0);
        let rgb_cool = kelvin_to_rgb(6500.0);
        assert!(rgb_warm.x > rgb_cool.x);
    }

    #[test]
    fn test_white_balance_presets() {
        let daylight = WhiteBalancePreset::daylight();
        let tungsten = WhiteBalancePreset::tungsten();
        assert_eq!(daylight.name, "daylight");
        assert!(daylight.temperature > tungsten.temperature);
    }

    #[test]
    fn test_white_balance_preset_rgb() {
        let preset = WhiteBalancePreset::daylight();
        let rgb = preset.get_rgb();
        assert!(rgb.x >= 0.0 && rgb.x <= 1.0);
    }

    #[test]
    fn test_exposure_validation() {
        let settings = ExposureSettings::new()
            .with_gamma(2.2)
            .with_saturation(1.0)
            .with_contrast(1.0);
        assert!(settings.is_valid());
    }

    #[test]
    fn test_tone_mapping_operator_equality() {
        assert_eq!(ToneMappingOperator::ACES, ToneMappingOperator::ACES);
        assert_ne!(ToneMappingOperator::ACES, ToneMappingOperator::Reinhard);
    }

    #[test]
    fn test_levels_adjustment() {
        let settings = ExposureSettings {
            white_point: 1.0,
            black_point: 0.0,
            ..Default::default()
        };
        let color = Vec3::ONE * 0.5;
        let adjusted = settings.apply_levels(color);
        assert!((adjusted - color).length() < 0.01);
    }
}
