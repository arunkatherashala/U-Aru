use glam::{Vec3, Quat};
use std::collections::HashMap;

/// Light type enumeration for different light sources
#[derive(Clone, Debug, PartialEq)]
pub enum LightType {
    Directional,
    Point,
    Spot,
    Area,
    Dome,
}

/// Shadow map settings for physically-based shadows
#[derive(Clone, Debug)]
pub struct ShadowSettings {
    pub enabled: bool,
    pub map_size: u32,
    pub bias: f32,
    pub softness: f32,
    pub max_distance: f32,
    pub sample_count: u32,
}

impl ShadowSettings {
    pub fn new() -> Self {
        Self {
            enabled: true,
            map_size: 2048,
            bias: 0.001,
            softness: 1.0,
            max_distance: 100.0,
            sample_count: 32,
        }
    }

    pub fn with_map_size(mut self, size: u32) -> Self {
        self.map_size = size;
        self
    }

    pub fn with_softness(mut self, softness: f32) -> Self {
        self.softness = softness.max(0.0).min(5.0);
        self
    }

    pub fn validate(&self) -> bool {
        self.map_size >= 512 && self.map_size <= 8192 &&
        self.bias >= 0.0 && self.bias <= 0.1 &&
        self.softness >= 0.0 && self.softness <= 5.0 &&
        self.sample_count >= 1 && self.sample_count <= 128
    }
}

impl Default for ShadowSettings {
    fn default() -> Self {
        Self::new()
    }
}

/// Advanced light source with physical properties
#[derive(Clone, Debug)]
pub struct Light {
    pub name: String,
    pub light_type: LightType,
    pub position: Vec3,
    pub direction: Vec3,
    pub color: Vec3,
    pub intensity: f32,
    pub range: f32,
    pub angle: f32,
    pub falloff: f32,
    pub shadow_settings: ShadowSettings,
    pub visible: bool,
    pub cast_shadows: bool,
    pub energy: f32,
}

impl Light {
    pub fn new(name: String, light_type: LightType) -> Self {
        Self {
            name,
            light_type,
            position: Vec3::ZERO,
            direction: Vec3::Z,
            color: Vec3::ONE,
            intensity: 1.0,
            range: 10.0,
            angle: std::f32::consts::PI / 4.0,
            falloff: 2.0,
            shadow_settings: ShadowSettings::new(),
            visible: true,
            cast_shadows: true,
            energy: 1.0,
        }
    }

    pub fn with_position(mut self, pos: Vec3) -> Self {
        self.position = pos;
        self
    }

    pub fn with_color(mut self, color: Vec3) -> Self {
        self.color = color.clamp(Vec3::ZERO, Vec3::ONE);
        self
    }

    pub fn with_intensity(mut self, intensity: f32) -> Self {
        self.intensity = intensity.max(0.0);
        self
    }

    pub fn with_range(mut self, range: f32) -> Self {
        self.range = range.max(0.1);
        self
    }

    pub fn with_direction(mut self, dir: Vec3) -> Self {
        self.direction = dir.normalize();
        self
    }

    pub fn get_luminous_flux(&self) -> f32 {
        let base_intensity = match self.light_type {
            LightType::Directional => self.intensity * 100.0,
            LightType::Point => self.intensity * 4.0 * std::f32::consts::PI,
            LightType::Spot => self.intensity * 2.0 * std::f32::consts::PI * (1.0 - (self.angle / 2.0).cos()),
            LightType::Area => self.intensity * std::f32::consts::PI,
            LightType::Dome => self.intensity * std::f32::consts::PI * 2.0,
        };
        base_intensity * self.energy
    }

    pub fn calculate_falloff(&self, distance: f32) -> f32 {
        if distance > self.range {
            return 0.0;
        }
        let normalized_dist = (distance / self.range).clamp(0.0, 1.0);
        (1.0 - normalized_dist * normalized_dist).powf(self.falloff / 2.0)
    }

    pub fn calculate_illuminance(&self, position: Vec3) -> f32 {
        match self.light_type {
            LightType::Directional => self.intensity * self.energy,
            LightType::Point | LightType::Spot => {
                let distance = (position - self.position).length();
                let falloff = self.calculate_falloff(distance);
                (self.intensity * self.energy * falloff) / (1.0 + distance * distance)
            }
            LightType::Area | LightType::Dome => {
                let distance = (position - self.position).length();
                self.intensity * self.energy / (1.0 + distance)
            }
        }
    }

    pub fn is_valid(&self) -> bool {
        self.intensity >= 0.0 &&
        self.range > 0.0 &&
        self.angle > 0.0 &&
        self.falloff > 0.0 &&
        self.color.cmpge(Vec3::ZERO).all() &&
        self.color.cmple(Vec3::ONE).all() &&
        self.shadow_settings.validate()
    }
}

impl Default for Light {
    fn default() -> Self {
        Self::new("light".to_string(), LightType::Point)
    }
}

/// Light editor managing multiple lights with composition
pub struct LightEditor {
    lights: HashMap<String, Light>,
    global_intensity: f32,
    ambient_color: Vec3,
    ambient_intensity: f32,
}

impl LightEditor {
    pub fn new() -> Self {
        Self {
            lights: HashMap::new(),
            global_intensity: 1.0,
            ambient_color: Vec3::splat(0.1),
            ambient_intensity: 0.5,
        }
    }

    pub fn add_light(&mut self, light: Light) {
        self.lights.insert(light.name.clone(), light);
    }

    pub fn remove_light(&mut self, name: &str) -> Option<Light> {
        self.lights.remove(name)
    }

    pub fn get_light(&self, name: &str) -> Option<&Light> {
        self.lights.get(name)
    }

    pub fn get_light_mut(&mut self, name: &str) -> Option<&mut Light> {
        self.lights.get_mut(name)
    }

    pub fn light_count(&self) -> usize {
        self.lights.len()
    }

    pub fn set_global_intensity(&mut self, intensity: f32) {
        self.global_intensity = intensity.max(0.0);
    }

    pub fn set_ambient(&mut self, color: Vec3, intensity: f32) {
        self.ambient_color = color.clamp(Vec3::ZERO, Vec3::ONE);
        self.ambient_intensity = intensity.max(0.0);
    }

    pub fn get_total_luminous_flux(&self) -> f32 {
        self.lights.values()
            .map(|light| light.get_luminous_flux())
            .sum::<f32>() * self.global_intensity
    }

    pub fn calculate_scene_illuminance(&self, position: Vec3) -> Vec3 {
        let mut illuminance = self.ambient_color * self.ambient_intensity;

        for light in self.lights.values() {
            if light.visible {
                let light_contrib = light.calculate_illuminance(position) * light.color;
                illuminance += light_contrib * self.global_intensity;
            }
        }

        illuminance.clamp(Vec3::ZERO, Vec3::splat(f32::INFINITY))
    }

    pub fn get_all_lights(&self) -> Vec<&Light> {
        self.lights.values().collect()
    }
}

impl Default for LightEditor {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_shadow_settings_creation() {
        let settings = ShadowSettings::new();
        assert!(settings.enabled);
        assert_eq!(settings.map_size, 2048);
        assert_eq!(settings.bias, 0.001);
        assert!(settings.validate());
    }

    #[test]
    fn test_shadow_settings_with_map_size() {
        let settings = ShadowSettings::new().with_map_size(4096);
        assert_eq!(settings.map_size, 4096);
        assert!(settings.validate());
    }

    #[test]
    fn test_shadow_settings_clamp_softness() {
        let settings = ShadowSettings::new().with_softness(10.0);
        assert_eq!(settings.softness, 5.0);
    }

    #[test]
    fn test_shadow_settings_validation() {
        let settings = ShadowSettings {
            enabled: true,
            map_size: 256,
            bias: 0.001,
            softness: 1.0,
            max_distance: 100.0,
            sample_count: 32,
        };
        assert!(!settings.validate());
    }

    #[test]
    fn test_light_creation_directional() {
        let light = Light::new("sun".to_string(), LightType::Directional);
        assert_eq!(light.light_type, LightType::Directional);
        assert_eq!(light.name, "sun");
        assert!(light.visible);
        assert!(light.is_valid());
    }

    #[test]
    fn test_light_creation_point() {
        let light = Light::new("bulb".to_string(), LightType::Point);
        assert_eq!(light.light_type, LightType::Point);
        assert_eq!(light.range, 10.0);
    }

    #[test]
    fn test_light_with_position() {
        let light = Light::new("test".to_string(), LightType::Point)
            .with_position(Vec3::new(1.0, 2.0, 3.0));
        assert_eq!(light.position, Vec3::new(1.0, 2.0, 3.0));
    }

    #[test]
    fn test_light_with_color() {
        let light = Light::new("test".to_string(), LightType::Point)
            .with_color(Vec3::new(1.0, 0.5, 0.2));
        assert_eq!(light.color, Vec3::new(1.0, 0.5, 0.2));
    }

    #[test]
    fn test_light_color_clamping() {
        let light = Light::new("test".to_string(), LightType::Point)
            .with_color(Vec3::new(2.0, 1.5, 0.5));
        assert!(light.color.cmple(Vec3::ONE).all());
    }

    #[test]
    fn test_light_with_intensity() {
        let light = Light::new("test".to_string(), LightType::Point)
            .with_intensity(5.0);
        assert_eq!(light.intensity, 5.0);
    }

    #[test]
    fn test_light_with_range() {
        let light = Light::new("test".to_string(), LightType::Point)
            .with_range(50.0);
        assert_eq!(light.range, 50.0);
    }

    #[test]
    fn test_light_with_direction() {
        let dir = Vec3::new(1.0, 1.0, 1.0);
        let light = Light::new("test".to_string(), LightType::Directional)
            .with_direction(dir);
        assert!((light.direction - dir.normalize()).length() < 0.0001);
    }

    #[test]
    fn test_luminous_flux_directional() {
        let light = Light::new("sun".to_string(), LightType::Directional)
            .with_intensity(1.0);
        let flux = light.get_luminous_flux();
        assert!(flux > 0.0);
    }

    #[test]
    fn test_luminous_flux_point() {
        let light = Light::new("bulb".to_string(), LightType::Point)
            .with_intensity(1.0);
        let flux = light.get_luminous_flux();
        assert!(flux > 0.0);
    }

    #[test]
    fn test_falloff_calculation() {
        let light = Light::new("test".to_string(), LightType::Point)
            .with_range(10.0);
        let falloff_at_0 = light.calculate_falloff(0.0);
        let falloff_at_5 = light.calculate_falloff(5.0);
        let falloff_at_10 = light.calculate_falloff(10.0);
        assert!(falloff_at_0 >= falloff_at_5);
        assert!(falloff_at_5 >= falloff_at_10);
        assert_eq!(falloff_at_10, 0.0);
    }

    #[test]
    fn test_illuminance_calculation() {
        let light = Light::new("test".to_string(), LightType::Point)
            .with_position(Vec3::ZERO)
            .with_intensity(1.0);
        let illum = light.calculate_illuminance(Vec3::new(1.0, 0.0, 0.0));
        assert!(illum > 0.0);
    }

    #[test]
    fn test_light_editor_add_remove() {
        let mut editor = LightEditor::new();
        let light = Light::new("test".to_string(), LightType::Point);
        editor.add_light(light);
        assert_eq!(editor.light_count(), 1);
        let removed = editor.remove_light("test");
        assert!(removed.is_some());
        assert_eq!(editor.light_count(), 0);
    }

    #[test]
    fn test_light_editor_get_light() {
        let mut editor = LightEditor::new();
        let light = Light::new("test".to_string(), LightType::Point);
        editor.add_light(light);
        assert!(editor.get_light("test").is_some());
        assert!(editor.get_light("nonexistent").is_none());
    }

    #[test]
    fn test_light_editor_global_intensity() {
        let mut editor = LightEditor::new();
        editor.set_global_intensity(2.0);
        assert_eq!(editor.global_intensity, 2.0);
    }

    #[test]
    fn test_light_editor_ambient() {
        let mut editor = LightEditor::new();
        editor.set_ambient(Vec3::new(0.5, 0.5, 0.5), 0.3);
        assert_eq!(editor.ambient_color, Vec3::new(0.5, 0.5, 0.5));
        assert_eq!(editor.ambient_intensity, 0.3);
    }

    #[test]
    fn test_light_editor_total_flux() {
        let mut editor = LightEditor::new();
        let light1 = Light::new("light1".to_string(), LightType::Point).with_intensity(1.0);
        let light2 = Light::new("light2".to_string(), LightType::Point).with_intensity(2.0);
        editor.add_light(light1);
        editor.add_light(light2);
        let flux = editor.get_total_luminous_flux();
        assert!(flux > 0.0);
    }

    #[test]
    fn test_light_editor_scene_illuminance() {
        let mut editor = LightEditor::new();
        let light = Light::new("test".to_string(), LightType::Point)
            .with_position(Vec3::ZERO)
            .with_color(Vec3::ONE);
        editor.add_light(light);
        let illum = editor.calculate_scene_illuminance(Vec3::new(1.0, 0.0, 0.0));
        assert!(illum.x > 0.0 || illum.y > 0.0 || illum.z > 0.0);
    }
}
