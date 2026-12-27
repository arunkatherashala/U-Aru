use crate::light_editor::{Light, LightType, ShadowSettings};
use glam::Vec3;

/// Preset lighting configurations for different scenes
#[derive(Clone, Debug, PartialEq)]
pub enum PresetType {
    ThreePoint,
    Studio,
    Cinematic,
    NaturalDay,
    NaturalNight,
    Custom(String),
}

/// A lighting preset with multiple lights and configuration
pub struct LightingPreset {
    pub name: String,
    pub preset_type: PresetType,
    pub lights: Vec<Light>,
    pub description: String,
}

impl LightingPreset {
    pub fn new(name: String, preset_type: PresetType) -> Self {
        Self {
            name,
            preset_type,
            lights: Vec::new(),
            description: String::new(),
        }
    }

    pub fn with_description(mut self, desc: String) -> Self {
        self.description = desc;
        self
    }

    pub fn add_light(&mut self, light: Light) {
        self.lights.push(light);
    }

    pub fn get_lights(&self) -> &[Light] {
        &self.lights
    }

    pub fn get_lights_mut(&mut self) -> &mut Vec<Light> {
        &mut self.lights
    }

    pub fn light_count(&self) -> usize {
        self.lights.len()
    }

    pub fn total_intensity(&self) -> f32 {
        self.lights.iter().map(|l| l.intensity).sum()
    }

    pub fn total_luminous_flux(&self) -> f32 {
        self.lights.iter().map(|l| l.get_luminous_flux()).sum()
    }

    pub fn is_valid(&self) -> bool {
        !self.lights.is_empty() && self.lights.iter().all(|l| l.is_valid())
    }
}

impl Default for LightingPreset {
    fn default() -> Self {
        Self::new("default".to_string(), PresetType::Custom("default".to_string()))
    }
}

/// Three-point lighting preset (key, fill, back)
pub fn create_three_point_lighting() -> LightingPreset {
    let mut preset = LightingPreset::new(
        "three_point".to_string(),
        PresetType::ThreePoint,
    ).with_description("Professional three-point lighting setup".to_string());

    // Key light
    let mut shadow_settings = ShadowSettings::new();
    shadow_settings.map_size = 2048;
    shadow_settings.softness = 1.5;

    let key_light = Light::new("key".to_string(), LightType::Spot)
        .with_position(Vec3::new(3.0, 2.0, 2.0))
        .with_direction(Vec3::new(-1.0, -0.5, -1.0))
        .with_color(Vec3::new(1.0, 0.95, 0.9))
        .with_intensity(1.5)
        .with_range(20.0);

    // Fill light
    let fill_light = Light::new("fill".to_string(), LightType::Spot)
        .with_position(Vec3::new(-2.0, 1.5, 1.0))
        .with_direction(Vec3::new(1.0, -0.3, -1.0))
        .with_color(Vec3::new(0.9, 0.95, 1.0))
        .with_intensity(0.5)
        .with_range(15.0);

    // Back light
    let back_light = Light::new("back".to_string(), LightType::Spot)
        .with_position(Vec3::new(0.0, 2.5, -3.0))
        .with_direction(Vec3::new(0.0, -0.8, 1.0))
        .with_color(Vec3::new(1.0, 1.0, 0.9))
        .with_intensity(1.0)
        .with_range(15.0);

    preset.add_light(key_light);
    preset.add_light(fill_light);
    preset.add_light(back_light);

    preset
}

/// Studio lighting preset (even, controlled lighting)
pub fn create_studio_lighting() -> LightingPreset {
    let mut preset = LightingPreset::new(
        "studio".to_string(),
        PresetType::Studio,
    ).with_description("Studio lighting with softboxes and reflectors".to_string());

    // Main softbox light
    let main_light = Light::new("main_softbox".to_string(), LightType::Area)
        .with_position(Vec3::new(2.0, 1.5, 1.5))
        .with_color(Vec3::new(0.95, 0.95, 1.0))
        .with_intensity(2.0)
        .with_range(25.0);

    // Fill reflector (simulated as light)
    let fill_light = Light::new("fill_reflector".to_string(), LightType::Area)
        .with_position(Vec3::new(-1.5, 1.0, 1.5))
        .with_color(Vec3::new(1.0, 1.0, 0.95))
        .with_intensity(0.8)
        .with_range(20.0);

    // Overhead fill light
    let overhead_light = Light::new("overhead".to_string(), LightType::Area)
        .with_position(Vec3::new(0.0, 3.0, 0.0))
        .with_color(Vec3::new(0.9, 0.95, 1.0))
        .with_intensity(0.5)
        .with_range(30.0);

    // Background light
    let background_light = Light::new("background".to_string(), LightType::Area)
        .with_position(Vec3::new(0.0, 0.5, -2.5))
        .with_color(Vec3::new(1.0, 1.0, 1.0))
        .with_intensity(1.0)
        .with_range(20.0);

    preset.add_light(main_light);
    preset.add_light(fill_light);
    preset.add_light(overhead_light);
    preset.add_light(background_light);

    preset
}

/// Cinematic lighting preset (dramatic, moody)
pub fn create_cinematic_lighting() -> LightingPreset {
    let mut preset = LightingPreset::new(
        "cinematic".to_string(),
        PresetType::Cinematic,
    ).with_description("Cinematic lighting with dramatic shadows".to_string());

    // Key light - warm and dramatic
    let mut key_shadow = ShadowSettings::new();
    key_shadow.map_size = 4096;
    key_shadow.softness = 2.0;

    let key_light = Light::new("key".to_string(), LightType::Spot)
        .with_position(Vec3::new(4.0, 3.0, 2.5))
        .with_direction(Vec3::new(-1.0, -0.6, -0.8))
        .with_color(Vec3::new(1.0, 0.85, 0.7))
        .with_intensity(2.0)
        .with_range(25.0);

    // Fill light - cool and subtle
    let fill_light = Light::new("fill".to_string(), LightType::Spot)
        .with_position(Vec3::new(-3.0, 1.5, 1.0))
        .with_direction(Vec3::new(1.0, -0.2, -0.8))
        .with_color(Vec3::new(0.85, 0.9, 1.0))
        .with_intensity(0.3)
        .with_range(20.0);

    // Practical light (practical fixture)
    let practical_light = Light::new("practical".to_string(), LightType::Point)
        .with_position(Vec3::new(-2.0, 2.0, 0.0))
        .with_color(Vec3::new(1.0, 0.8, 0.5))
        .with_intensity(0.5)
        .with_range(15.0);

    // Rim light
    let rim_light = Light::new("rim".to_string(), LightType::Spot)
        .with_position(Vec3::new(1.0, 2.5, -4.0))
        .with_direction(Vec3::new(0.0, -0.6, 1.0))
        .with_color(Vec3::new(1.0, 0.95, 1.0))
        .with_intensity(1.2)
        .with_range(18.0);

    preset.add_light(key_light);
    preset.add_light(fill_light);
    preset.add_light(practical_light);
    preset.add_light(rim_light);

    preset
}

/// Natural day lighting preset
pub fn create_natural_day_lighting() -> LightingPreset {
    let mut preset = LightingPreset::new(
        "natural_day".to_string(),
        PresetType::NaturalDay,
    ).with_description("Natural daylight simulation".to_string());

    // Sun (directional light)
    let sun = Light::new("sun".to_string(), LightType::Directional)
        .with_direction(Vec3::new(-0.3, -0.8, -0.5))
        .with_color(Vec3::new(1.0, 0.95, 0.9))
        .with_intensity(1.5)
        .with_range(100.0);

    // Sky dome
    let sky = Light::new("sky".to_string(), LightType::Dome)
        .with_color(Vec3::new(0.5, 0.7, 1.0))
        .with_intensity(0.8)
        .with_range(100.0);

    // Ground reflection
    let ground = Light::new("ground".to_string(), LightType::Area)
        .with_position(Vec3::new(0.0, -5.0, 0.0))
        .with_color(Vec3::new(0.8, 0.75, 0.7))
        .with_intensity(0.4)
        .with_range(50.0);

    preset.add_light(sun);
    preset.add_light(sky);
    preset.add_light(ground);

    preset
}

/// Natural night lighting preset
pub fn create_natural_night_lighting() -> LightingPreset {
    let mut preset = LightingPreset::new(
        "natural_night".to_string(),
        PresetType::NaturalNight,
    ).with_description("Natural night environment with moon".to_string());

    // Moon
    let moon = Light::new("moon".to_string(), LightType::Directional)
        .with_direction(Vec3::new(0.2, -0.7, -0.3))
        .with_color(Vec3::new(0.8, 0.9, 1.0))
        .with_intensity(0.3)
        .with_range(100.0);

    // Night sky
    let night_sky = Light::new("night_sky".to_string(), LightType::Dome)
        .with_color(Vec3::new(0.1, 0.15, 0.3))
        .with_intensity(0.1)
        .with_range(100.0);

    // Ambient city glow
    let city_glow = Light::new("city_glow".to_string(), LightType::Dome)
        .with_color(Vec3::new(0.4, 0.3, 0.2))
        .with_intensity(0.05)
        .with_range(100.0);

    preset.add_light(moon);
    preset.add_light(night_sky);
    preset.add_light(city_glow);

    preset
}

/// Lighting preset manager
pub struct PresetManager {
    presets: std::collections::HashMap<String, LightingPreset>,
}

impl PresetManager {
    pub fn new() -> Self {
        let mut manager = Self {
            presets: std::collections::HashMap::new(),
        };

        // Load built-in presets
        manager.register_preset(create_three_point_lighting());
        manager.register_preset(create_studio_lighting());
        manager.register_preset(create_cinematic_lighting());
        manager.register_preset(create_natural_day_lighting());
        manager.register_preset(create_natural_night_lighting());

        manager
    }

    pub fn register_preset(&mut self, preset: LightingPreset) {
        self.presets.insert(preset.name.clone(), preset);
    }

    pub fn get_preset(&self, name: &str) -> Option<&LightingPreset> {
        self.presets.get(name)
    }

    pub fn get_preset_mut(&mut self, name: &str) -> Option<&mut LightingPreset> {
        self.presets.get_mut(name)
    }

    pub fn list_presets(&self) -> Vec<String> {
        self.presets.keys().cloned().collect()
    }

    pub fn preset_count(&self) -> usize {
        self.presets.len()
    }

    pub fn get_all_presets(&self) -> Vec<&LightingPreset> {
        self.presets.values().collect()
    }
}

impl Default for PresetManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lighting_preset_creation() {
        let preset = LightingPreset::new("test".to_string(), PresetType::Custom("test".to_string()));
        assert_eq!(preset.name, "test");
        assert_eq!(preset.light_count(), 0);
    }

    #[test]
    fn test_lighting_preset_with_description() {
        let preset = LightingPreset::new("test".to_string(), PresetType::Custom("test".to_string()))
            .with_description("Test preset".to_string());
        assert_eq!(preset.description, "Test preset");
    }

    #[test]
    fn test_three_point_lighting() {
        let preset = create_three_point_lighting();
        assert_eq!(preset.light_count(), 3);
        assert!(preset.is_valid());
        assert!(preset.total_intensity() > 0.0);
    }

    #[test]
    fn test_three_point_lighting_names() {
        let preset = create_three_point_lighting();
        let names: Vec<String> = preset.lights.iter().map(|l| l.name.clone()).collect();
        assert!(names.contains(&"key".to_string()));
        assert!(names.contains(&"fill".to_string()));
        assert!(names.contains(&"back".to_string()));
    }

    #[test]
    fn test_studio_lighting() {
        let preset = create_studio_lighting();
        assert_eq!(preset.light_count(), 4);
        assert!(preset.is_valid());
        assert!(preset.total_intensity() > 0.0);
    }

    #[test]
    fn test_cinematic_lighting() {
        let preset = create_cinematic_lighting();
        assert_eq!(preset.light_count(), 4);
        assert!(preset.is_valid());
        assert!(preset.total_luminous_flux() > 0.0);
    }

    #[test]
    fn test_natural_day_lighting() {
        let preset = create_natural_day_lighting();
        assert_eq!(preset.light_count(), 3);
        assert!(preset.is_valid());
    }

    #[test]
    fn test_natural_night_lighting() {
        let preset = create_natural_night_lighting();
        assert_eq!(preset.light_count(), 3);
        assert!(preset.is_valid());
    }

    #[test]
    fn test_preset_manager_creation() {
        let manager = PresetManager::new();
        assert_eq!(manager.preset_count(), 5);
    }

    #[test]
    fn test_preset_manager_get_preset() {
        let manager = PresetManager::new();
        assert!(manager.get_preset("three_point").is_some());
        assert!(manager.get_preset("studio").is_some());
        assert!(manager.get_preset("cinematic").is_some());
    }

    #[test]
    fn test_preset_manager_list_presets() {
        let manager = PresetManager::new();
        let presets = manager.list_presets();
        assert_eq!(presets.len(), 5);
        assert!(presets.contains(&"three_point".to_string()));
    }

    #[test]
    fn test_preset_manager_register_custom() {
        let mut manager = PresetManager::new();
        let custom = LightingPreset::new("custom".to_string(), PresetType::Custom("custom".to_string()));
        manager.register_preset(custom);
        assert_eq!(manager.preset_count(), 6);
        assert!(manager.get_preset("custom").is_some());
    }

    #[test]
    fn test_lighting_preset_add_light() {
        let mut preset = LightingPreset::default();
        let light = Light::new("test".to_string(), LightType::Point);
        preset.add_light(light);
        assert_eq!(preset.light_count(), 1);
    }

    #[test]
    fn test_lighting_preset_total_intensity() {
        let mut preset = LightingPreset::default();
        let light1 = Light::new("light1".to_string(), LightType::Point).with_intensity(1.0);
        let light2 = Light::new("light2".to_string(), LightType::Point).with_intensity(2.0);
        preset.add_light(light1);
        preset.add_light(light2);
        assert!((preset.total_intensity() - 3.0).abs() < 0.01);
    }

    #[test]
    fn test_preset_type_equality() {
        assert_eq!(PresetType::ThreePoint, PresetType::ThreePoint);
        assert_ne!(PresetType::ThreePoint, PresetType::Studio);
    }

    #[test]
    fn test_preset_lights_mut() {
        let mut preset = create_three_point_lighting();
        let lights = preset.get_lights_mut();
        assert_eq!(lights.len(), 3);
        lights[0].intensity = 2.0;
        assert_eq!(preset.lights[0].intensity, 2.0);
    }
}
