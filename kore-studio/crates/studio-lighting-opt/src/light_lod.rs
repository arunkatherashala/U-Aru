//! Light LOD (Level of Detail) System
//!
//! Optimizes lighting by dynamically disabling distant lights and scaling shadow map resolutions.
//! Provides sub-frame optimization for real-time rendering performance.

use glam::{Vec3, Vec4};
use std::collections::HashMap;

/// Unique light identifier
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LightId(pub u32);

impl std::fmt::Display for LightId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Light({})", self.0)
    }
}

/// Light type classification
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LightType {
    Directional,
    Point,
    Spot,
}

/// Light source with position, intensity, and falloff
#[derive(Debug, Clone, Copy)]
pub struct Light {
    pub id: LightId,
    pub light_type: LightType,
    pub position: Vec3,
    pub direction: Vec3,
    pub intensity: f32,
    pub radius: f32,
    pub falloff: f32,
}

impl Light {
    pub fn new(id: LightId, light_type: LightType, position: Vec3) -> Self {
        Self {
            id,
            light_type,
            position,
            direction: Vec3::Z,
            intensity: 1.0,
            radius: 10.0,
            falloff: 1.0,
        }
    }

    pub fn with_intensity(mut self, intensity: f32) -> Self {
        self.intensity = intensity;
        self
    }

    pub fn with_radius(mut self, radius: f32) -> Self {
        self.radius = radius;
        self
    }

    pub fn distance_to(&self, point: Vec3) -> f32 {
        (self.position - point).length()
    }
}

/// LOD level configuration
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LodLevel {
    High,       // Full resolution, all lights
    Medium,     // 70% resolution, reduce distant lights
    Low,        // 50% resolution, only key lights
    Minimum,    // 25% resolution, single key light
}

impl LodLevel {
    /// Shadow map resolution multiplier
    pub fn shadow_resolution_scale(&self) -> f32 {
        match self {
            LodLevel::High => 1.0,
            LodLevel::Medium => 0.7,
            LodLevel::Low => 0.5,
            LodLevel::Minimum => 0.25,
        }
    }

    /// Maximum distance for light inclusion at this LOD
    pub fn max_light_distance(&self) -> f32 {
        match self {
            LodLevel::High => f32::INFINITY,
            LodLevel::Medium => 100.0,
            LodLevel::Low => 50.0,
            LodLevel::Minimum => 20.0,
        }
    }

    /// Maximum number of lights at this LOD
    pub fn max_light_count(&self) -> usize {
        match self {
            LodLevel::High => 32,
            LodLevel::Medium => 16,
            LodLevel::Low => 8,
            LodLevel::Minimum => 1,
        }
    }
}

/// Light LOD manager - handles dynamic light culling and optimization
pub struct LightLodManager {
    lights: HashMap<LightId, Light>,
    next_light_id: u32,
    current_lod: LodLevel,
    camera_position: Vec3,
    active_lights: Vec<LightId>,
    lod_history: Vec<LodLevel>,
}

impl LightLodManager {
    pub fn new() -> Self {
        Self {
            lights: HashMap::new(),
            next_light_id: 1,
            current_lod: LodLevel::High,
            camera_position: Vec3::ZERO,
            active_lights: Vec::new(),
            lod_history: Vec::new(),
        }
    }

    pub fn add_light(&mut self, light_type: LightType, position: Vec3) -> LightId {
        let id = LightId(self.next_light_id);
        self.next_light_id += 1;
        let light = Light::new(id, light_type, position);
        self.lights.insert(id, light);
        self.active_lights.push(id);
        id
    }

    pub fn get_light(&self, id: LightId) -> Option<&Light> {
        self.lights.get(&id)
    }

    pub fn get_mut_light(&mut self, id: LightId) -> Option<&mut Light> {
        self.lights.get_mut(&id)
    }

    pub fn set_camera_position(&mut self, position: Vec3) {
        self.camera_position = position;
        self.update_active_lights();
    }

    pub fn set_lod(&mut self, lod: LodLevel) {
        if self.current_lod != lod {
            self.lod_history.push(lod);
            self.current_lod = lod;
            self.update_active_lights();
        }
    }

    pub fn get_lod(&self) -> LodLevel {
        self.current_lod
    }

    /// Auto-select LOD based on camera-light distances
    pub fn auto_select_lod(&mut self) {
        let avg_distance = self.average_light_distance();
        let new_lod = match avg_distance {
            d if d < 25.0 => LodLevel::High,
            d if d < 60.0 => LodLevel::Medium,
            d if d < 100.0 => LodLevel::Low,
            _ => LodLevel::Minimum,
        };
        self.set_lod(new_lod);
    }

    /// Update active lights based on current LOD
    fn update_active_lights(&mut self) {
        let max_distance = self.current_lod.max_light_distance();
        let max_count = self.current_lod.max_light_count();

        let mut lights_by_distance: Vec<(LightId, f32)> = self
            .lights
            .iter()
            .map(|(id, light)| (*id, light.distance_to(self.camera_position)))
            .collect();

        lights_by_distance.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));

        self.active_lights.clear();
        for (id, distance) in lights_by_distance.iter().take(max_count) {
            if *distance <= max_distance {
                self.active_lights.push(*id);
            }
        }
    }

    pub fn get_active_lights(&self) -> &[LightId] {
        &self.active_lights
    }

    pub fn active_light_count(&self) -> usize {
        self.active_lights.len()
    }

    pub fn total_light_count(&self) -> usize {
        self.lights.len()
    }

    pub fn get_shadow_resolution(&self, base_resolution: u32) -> u32 {
        ((base_resolution as f32) * self.current_lod.shadow_resolution_scale()) as u32
    }

    pub fn average_light_distance(&self) -> f32 {
        if self.lights.is_empty() {
            return 0.0;
        }
        let sum: f32 = self.lights.values().map(|l| l.distance_to(self.camera_position)).sum();
        sum / self.lights.len() as f32
    }

    pub fn should_disable_light(&self, id: LightId) -> bool {
        !self.active_lights.contains(&id)
    }

    pub fn get_lod_history(&self) -> &[LodLevel] {
        &self.lod_history
    }

    pub fn clear_lod_history(&mut self) {
        self.lod_history.clear();
    }

    pub fn remove_light(&mut self, id: LightId) -> bool {
        if self.lights.remove(&id).is_some() {
            self.active_lights.retain(|&lid| lid != id);
            true
        } else {
            false
        }
    }
}

impl Default for LightLodManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_light_creation() {
        let light = Light::new(LightId(1), LightType::Point, Vec3::new(0.0, 0.0, 10.0));
        assert_eq!(light.id, LightId(1));
        assert_eq!(light.light_type, LightType::Point);
        assert_eq!(light.intensity, 1.0);
    }

    #[test]
    fn test_light_distance() {
        let light = Light::new(LightId(1), LightType::Point, Vec3::new(10.0, 0.0, 0.0));
        let point = Vec3::new(0.0, 0.0, 0.0);
        assert!((light.distance_to(point) - 10.0).abs() < 0.001);
    }

    #[test]
    fn test_light_builder() {
        let light = Light::new(LightId(1), LightType::Point, Vec3::ZERO)
            .with_intensity(2.0)
            .with_radius(20.0);
        assert_eq!(light.intensity, 2.0);
        assert_eq!(light.radius, 20.0);
    }

    #[test]
    fn test_lod_level_resolution_scale() {
        assert_eq!(LodLevel::High.shadow_resolution_scale(), 1.0);
        assert_eq!(LodLevel::Medium.shadow_resolution_scale(), 0.7);
        assert_eq!(LodLevel::Low.shadow_resolution_scale(), 0.5);
        assert_eq!(LodLevel::Minimum.shadow_resolution_scale(), 0.25);
    }

    #[test]
    fn test_lod_level_max_distance() {
        assert_eq!(LodLevel::Medium.max_light_distance(), 100.0);
        assert_eq!(LodLevel::Low.max_light_distance(), 50.0);
        assert_eq!(LodLevel::Minimum.max_light_distance(), 20.0);
    }

    #[test]
    fn test_lod_level_max_light_count() {
        assert_eq!(LodLevel::High.max_light_count(), 32);
        assert_eq!(LodLevel::Medium.max_light_count(), 16);
        assert_eq!(LodLevel::Low.max_light_count(), 8);
        assert_eq!(LodLevel::Minimum.max_light_count(), 1);
    }

    #[test]
    fn test_light_lod_manager_creation() {
        let manager = LightLodManager::new();
        assert_eq!(manager.total_light_count(), 0);
        assert_eq!(manager.active_light_count(), 0);
        assert_eq!(manager.current_lod, LodLevel::High);
    }

    #[test]
    fn test_add_light() {
        let mut manager = LightLodManager::new();
        let id1 = manager.add_light(LightType::Point, Vec3::ZERO);
        let id2 = manager.add_light(LightType::Directional, Vec3::new(10.0, 10.0, 10.0));
        assert_eq!(manager.total_light_count(), 2);
        assert!(manager.get_light(id1).is_some());
        assert!(manager.get_light(id2).is_some());
    }

    #[test]
    fn test_set_camera_position() {
        let mut manager = LightLodManager::new();
        manager.add_light(LightType::Point, Vec3::new(0.0, 0.0, 10.0));
        manager.set_camera_position(Vec3::new(5.0, 0.0, 0.0));
        assert_eq!(manager.camera_position, Vec3::new(5.0, 0.0, 0.0));
    }

    #[test]
    fn test_set_lod() {
        let mut manager = LightLodManager::new();
        assert_eq!(manager.current_lod, LodLevel::High);
        manager.set_lod(LodLevel::Low);
        assert_eq!(manager.current_lod, LodLevel::Low);
        assert_eq!(manager.lod_history.len(), 1);
    }

    #[test]
    fn test_should_disable_light() {
        let mut manager = LightLodManager::new();
        let light_id = manager.add_light(LightType::Point, Vec3::new(100.0, 0.0, 0.0));
        manager.set_camera_position(Vec3::ZERO);
        manager.set_lod(LodLevel::Minimum);
        assert!(manager.should_disable_light(light_id));
    }

    #[test]
    fn test_active_lights_lod_filtering() {
        let mut manager = LightLodManager::new();
        for i in 0..20 {
            manager.add_light(LightType::Point, Vec3::new((i as f32) * 5.0, 0.0, 0.0));
        }
        manager.set_camera_position(Vec3::ZERO);
        manager.set_lod(LodLevel::Medium);
        assert!(manager.active_light_count() <= LodLevel::Medium.max_light_count());
    }

    #[test]
    fn test_remove_light() {
        let mut manager = LightLodManager::new();
        let id = manager.add_light(LightType::Point, Vec3::ZERO);
        assert_eq!(manager.total_light_count(), 1);
        assert!(manager.remove_light(id));
        assert_eq!(manager.total_light_count(), 0);
        assert!(!manager.remove_light(id));
    }

    #[test]
    fn test_get_shadow_resolution() {
        let mut manager = LightLodManager::new();
        manager.set_lod(LodLevel::High);
        assert_eq!(manager.get_shadow_resolution(1024), 1024);
        manager.set_lod(LodLevel::Medium);
        assert_eq!(manager.get_shadow_resolution(1024), 716); // ~0.7 * 1024
        manager.set_lod(LodLevel::Low);
        assert_eq!(manager.get_shadow_resolution(1024), 512); // 0.5 * 1024
    }

    #[test]
    fn test_average_light_distance() {
        let mut manager = LightLodManager::new();
        manager.add_light(LightType::Point, Vec3::new(10.0, 0.0, 0.0));
        manager.add_light(LightType::Point, Vec3::new(20.0, 0.0, 0.0));
        manager.set_camera_position(Vec3::ZERO);
        let avg_dist = manager.average_light_distance();
        assert!((avg_dist - 15.0).abs() < 0.001);
    }

    #[test]
    fn test_auto_select_lod_high() {
        let mut manager = LightLodManager::new();
        manager.add_light(LightType::Point, Vec3::new(10.0, 0.0, 0.0));
        manager.set_camera_position(Vec3::ZERO);
        manager.auto_select_lod();
        assert_eq!(manager.current_lod, LodLevel::High);
    }

    #[test]
    fn test_auto_select_lod_medium() {
        let mut manager = LightLodManager::new();
        manager.add_light(LightType::Point, Vec3::new(40.0, 0.0, 0.0));
        manager.set_camera_position(Vec3::ZERO);
        manager.auto_select_lod();
        assert_eq!(manager.current_lod, LodLevel::Medium);
    }

    #[test]
    fn test_lod_history() {
        let mut manager = LightLodManager::new();
        manager.set_lod(LodLevel::Medium);
        manager.set_lod(LodLevel::Low);
        manager.set_lod(LodLevel::Minimum);
        assert_eq!(manager.get_lod_history().len(), 3);
        manager.clear_lod_history();
        assert_eq!(manager.get_lod_history().len(), 0);
    }

    #[test]
    fn test_get_mut_light() {
        let mut manager = LightLodManager::new();
        let id = manager.add_light(LightType::Point, Vec3::ZERO);
        if let Some(light) = manager.get_mut_light(id) {
            light.intensity = 5.0;
        }
        assert_eq!(manager.get_light(id).unwrap().intensity, 5.0);
    }
}
