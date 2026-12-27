//! Light Level-of-Detail system with culling and shadow resolution scaling
//! Provides efficient light culling, LOD selection, and shadow resolution optimization

use std::collections::HashMap;

/// Light LOD level enumeration
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum LodLevel {
    Ultra,
    High,
    Medium,
    Low,
    Off,
}

impl LodLevel {
    /// Get shadow resolution for this LOD level (in pixels)
    pub fn shadow_resolution(&self) -> u32 {
        match self {
            LodLevel::Ultra => 4096,
            LodLevel::High => 2048,
            LodLevel::Medium => 1024,
            LodLevel::Low => 512,
            LodLevel::Off => 0,
        }
    }

    /// Get sample count for shadow filtering
    pub fn sample_count(&self) -> u32 {
        match self {
            LodLevel::Ultra => 64,
            LodLevel::High => 32,
            LodLevel::Medium => 16,
            LodLevel::Low => 4,
            LodLevel::Off => 0,
        }
    }
}

/// Light properties for culling and LOD selection
#[derive(Debug, Clone)]
pub struct Light {
    pub id: u32,
    pub position: [f32; 3],
    pub intensity: f32,
    pub radius: f32,
    pub casts_shadow: bool,
}

impl Light {
    pub fn new(id: u32, position: [f32; 3], intensity: f32, radius: f32) -> Self {
        Light {
            id,
            position,
            intensity,
            radius,
            casts_shadow: true,
        }
    }

    /// Calculate distance to a point
    pub fn distance_to(&self, point: [f32; 3]) -> f32 {
        let dx = self.position[0] - point[0];
        let dy = self.position[1] - point[1];
        let dz = self.position[2] - point[2];
        (dx * dx + dy * dy + dz * dz).sqrt()
    }
}

/// Light culling system
pub struct LightCuller {
    lights: Vec<Light>,
    cull_distance: f32,
    max_lights: usize,
}

impl LightCuller {
    pub fn new(cull_distance: f32, max_lights: usize) -> Self {
        LightCuller {
            lights: Vec::new(),
            cull_distance,
            max_lights,
        }
    }

    pub fn add_light(&mut self, light: Light) {
        self.lights.push(light);
    }

    pub fn cull(&self, camera_pos: [f32; 3]) -> Vec<u32> {
        let mut active_lights: Vec<_> = self
            .lights
            .iter()
            .filter(|light| light.distance_to(camera_pos) <= self.cull_distance)
            .collect();

        active_lights.sort_by(|a, b| {
            let dist_a = a.distance_to(camera_pos);
            let dist_b = b.distance_to(camera_pos);
            dist_a.partial_cmp(&dist_b).unwrap()
        });

        active_lights
            .iter()
            .take(self.max_lights)
            .map(|light| light.id)
            .collect()
    }

    pub fn get_light(&self, id: u32) -> Option<&Light> {
        self.lights.iter().find(|light| light.id == id)
    }
}

/// Shadow resolution scaler based on distance and intensity
pub struct ShadowScaler {
    base_resolution: u32,
    distance_coefficients: (f32, f32), // (threshold, scale_factor)
}

impl ShadowScaler {
    pub fn new(base_resolution: u32) -> Self {
        ShadowScaler {
            base_resolution,
            distance_coefficients: (50.0, 0.5),
        }
    }

    /// Calculate shadow resolution based on distance and intensity
    pub fn calculate_resolution(&self, distance: f32, intensity: f32) -> u32 {
        let (threshold, scale_factor) = self.distance_coefficients;

        if distance > threshold {
            let reduction = ((distance - threshold) / threshold).min(1.0) * scale_factor;
            ((self.base_resolution as f32) * (1.0 - reduction)).max(256.0) as u32
        } else {
            self.base_resolution
        }
    }

    pub fn set_distance_coefficients(&mut self, threshold: f32, scale_factor: f32) {
        self.distance_coefficients = (threshold, scale_factor);
    }
}

/// LOD selector for lights
pub struct LodSelector {
    distance_thresholds: Vec<f32>,
    intensity_thresholds: Vec<f32>,
}

impl LodSelector {
    pub fn new() -> Self {
        LodSelector {
            distance_thresholds: vec![10.0, 25.0, 50.0, 100.0],
            intensity_thresholds: vec![0.2, 0.5, 1.0],
        }
    }

    /// Select LOD based on distance and intensity
    pub fn select_lod(&self, distance: f32, intensity: f32) -> LodLevel {
        if intensity < self.intensity_thresholds[0] {
            return LodLevel::Off;
        }

        if distance > self.distance_thresholds[3] {
            LodLevel::Off
        } else if distance > self.distance_thresholds[2] {
            LodLevel::Low
        } else if distance > self.distance_thresholds[1] {
            LodLevel::Medium
        } else if distance > self.distance_thresholds[0] {
            LodLevel::High
        } else {
            LodLevel::Ultra
        }
    }

    pub fn set_distance_thresholds(&mut self, thresholds: Vec<f32>) {
        self.distance_thresholds = thresholds;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lod_level_shadow_resolution() {
        assert_eq!(LodLevel::Ultra.shadow_resolution(), 4096);
        assert_eq!(LodLevel::High.shadow_resolution(), 2048);
        assert_eq!(LodLevel::Medium.shadow_resolution(), 1024);
        assert_eq!(LodLevel::Low.shadow_resolution(), 512);
        assert_eq!(LodLevel::Off.shadow_resolution(), 0);
    }

    #[test]
    fn test_lod_level_sample_count() {
        assert_eq!(LodLevel::Ultra.sample_count(), 64);
        assert_eq!(LodLevel::High.sample_count(), 32);
        assert_eq!(LodLevel::Medium.sample_count(), 16);
        assert_eq!(LodLevel::Low.sample_count(), 4);
        assert_eq!(LodLevel::Off.sample_count(), 0);
    }

    #[test]
    fn test_light_creation() {
        let light = Light::new(1, [10.0, 20.0, 30.0], 1.0, 50.0);
        assert_eq!(light.id, 1);
        assert_eq!(light.position, [10.0, 20.0, 30.0]);
        assert_eq!(light.intensity, 1.0);
        assert_eq!(light.radius, 50.0);
    }

    #[test]
    fn test_light_distance_calculation() {
        let light = Light::new(1, [0.0, 0.0, 0.0], 1.0, 50.0);
        let distance = light.distance_to([3.0, 4.0, 0.0]);
        assert!((distance - 5.0).abs() < 0.001);
    }

    #[test]
    fn test_light_distance_3d() {
        let light = Light::new(1, [0.0, 0.0, 0.0], 1.0, 50.0);
        let distance = light.distance_to([1.0, 1.0, 1.0]);
        let expected = (3.0_f32).sqrt();
        assert!((distance - expected).abs() < 0.001);
    }

    #[test]
    fn test_light_culler_basic() {
        let mut culler = LightCuller::new(100.0, 10);
        culler.add_light(Light::new(1, [0.0, 0.0, 0.0], 1.0, 50.0));
        culler.add_light(Light::new(2, [50.0, 0.0, 0.0], 1.0, 50.0));

        let culled = culler.cull([0.0, 0.0, 0.0]);
        assert_eq!(culled.len(), 2);
        assert_eq!(culled[0], 1);
    }

    #[test]
    fn test_light_culler_distance_filtering() {
        let mut culler = LightCuller::new(50.0, 10);
        culler.add_light(Light::new(1, [0.0, 0.0, 0.0], 1.0, 50.0));
        culler.add_light(Light::new(2, [100.0, 0.0, 0.0], 1.0, 50.0));

        let culled = culler.cull([0.0, 0.0, 0.0]);
        assert_eq!(culled.len(), 1);
        assert_eq!(culled[0], 1);
    }

    #[test]
    fn test_light_culler_max_lights() {
        let mut culler = LightCuller::new(1000.0, 2);
        for i in 0..5 {
            culler.add_light(Light::new(i as u32, [(i as f32) * 10.0, 0.0, 0.0], 1.0, 50.0));
        }

        let culled = culler.cull([0.0, 0.0, 0.0]);
        assert_eq!(culled.len(), 2);
    }

    #[test]
    fn test_light_culler_sorting() {
        let mut culler = LightCuller::new(1000.0, 10);
        culler.add_light(Light::new(1, [100.0, 0.0, 0.0], 1.0, 50.0));
        culler.add_light(Light::new(2, [10.0, 0.0, 0.0], 1.0, 50.0));
        culler.add_light(Light::new(3, [50.0, 0.0, 0.0], 1.0, 50.0));

        let culled = culler.cull([0.0, 0.0, 0.0]);
        assert_eq!(culled[0], 2);
        assert_eq!(culled[1], 3);
        assert_eq!(culled[2], 1);
    }

    #[test]
    fn test_shadow_scaler_base_resolution() {
        let scaler = ShadowScaler::new(2048);
        let resolution = scaler.calculate_resolution(0.0, 1.0);
        assert_eq!(resolution, 2048);
    }

    #[test]
    fn test_shadow_scaler_distance_reduction() {
        let scaler = ShadowScaler::new(2048);
        let resolution = scaler.calculate_resolution(100.0, 1.0);
        assert!(resolution < 2048);
        assert!(resolution >= 256);
    }

    #[test]
    fn test_shadow_scaler_min_resolution() {
        let scaler = ShadowScaler::new(512);
        let resolution = scaler.calculate_resolution(1000.0, 1.0);
        assert!(resolution >= 256);
    }

    #[test]
    fn test_shadow_scaler_coefficients() {
        let mut scaler = ShadowScaler::new(2048);
        scaler.set_distance_coefficients(100.0, 0.75);
        let resolution = scaler.calculate_resolution(150.0, 1.0);
        assert!(resolution < 2048);
    }

    #[test]
    fn test_lod_selector_ultra() {
        let selector = LodSelector::new();
        let lod = selector.select_lod(5.0, 1.0);
        assert_eq!(lod, LodLevel::Ultra);
    }

    #[test]
    fn test_lod_selector_high() {
        let selector = LodSelector::new();
        let lod = selector.select_lod(20.0, 1.0);
        assert_eq!(lod, LodLevel::High);
    }

    #[test]
    fn test_lod_selector_medium() {
        let selector = LodSelector::new();
        let lod = selector.select_lod(40.0, 1.0);
        assert_eq!(lod, LodLevel::Medium);
    }

    #[test]
    fn test_lod_selector_low() {
        let selector = LodSelector::new();
        let lod = selector.select_lod(75.0, 1.0);
        assert_eq!(lod, LodLevel::Low);
    }

    #[test]
    fn test_lod_selector_off_distance() {
        let selector = LodSelector::new();
        let lod = selector.select_lod(150.0, 1.0);
        assert_eq!(lod, LodLevel::Off);
    }

    #[test]
    fn test_lod_selector_off_intensity() {
        let selector = LodSelector::new();
        let lod = selector.select_lod(5.0, 0.1);
        assert_eq!(lod, LodLevel::Off);
    }

    #[test]
    fn test_lod_selector_custom_thresholds() {
        let mut selector = LodSelector::new();
        selector.set_distance_thresholds(vec![5.0, 15.0, 25.0, 50.0]);
        let lod = selector.select_lod(20.0, 1.0);
        assert_eq!(lod, LodLevel::Medium);
    }
}
