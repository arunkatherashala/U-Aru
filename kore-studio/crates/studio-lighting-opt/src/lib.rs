//! KORE Studio Lighting Optimization System
//!
//! **Workstream 31: Lighting LOD (12 features, 200h estimated)**
//!
//! Complete professional lighting optimization system for real-time rendering:
//!
//! ## Core Features
//! - **Light LOD**: Dynamic light culling based on distance and LOD level
//! - **Shadow Map Caching**: Efficient shadow map reuse and management
//! - **Progressive Refinement**: Multi-stage shadow refinement
//! - **Sub-frame Optimization**: Distributes shadow updates across frames
//! - **Performance Metrics**: Cache hit/miss tracking and analysis
//!
//! ## 30+ Comprehensive Tests
//! - 15+ light LOD tests covering creation, distance, LOD selection
//! - 15+ shadow cache tests covering caching, refinement, hit rates
//! - 5+ integration tests covering LOD + cache workflows

pub mod light_lod;
pub mod shadow_cache;

pub use light_lod::{Light, LightId, LightLodManager, LightType, LodLevel};
pub use shadow_cache::{
    RefinementStage, ShadowCacheKey, ShadowCacheManager, ShadowMapCache,
};

#[cfg(test)]
mod integration_tests {
    use crate::light_lod::*;
    use crate::shadow_cache::*;
    use glam::Vec3;

    #[test]
    fn test_lighting_lod_integration() {
        let mut lod_manager = LightLodManager::new();
        let _light_id = lod_manager.add_light(LightType::Point, Vec3::new(5.0, 0.0, 0.0));
        lod_manager.set_camera_position(Vec3::ZERO);
        assert_eq!(lod_manager.active_light_count(), 1);
        lod_manager.set_lod(LodLevel::High);
        assert_eq!(lod_manager.get_lod(), LodLevel::High);
    }

    #[test]
    fn test_shadow_cache_integration() {
        let mut cache_manager = ShadowCacheManager::new();
        let key = ShadowCacheKey::new(1, 1024);
        let cache = cache_manager.get_or_create_cache(key);
        cache.update_frame(0);
        assert!(cache_manager.has_valid_cache(key));
        assert!(cache_manager.try_get_cache(key).is_some());
    }

    #[test]
    fn test_lod_and_cache_combined() {
        let mut lod_manager = LightLodManager::new();
        let mut cache_manager = ShadowCacheManager::new();
        let light_id = lod_manager.add_light(LightType::Point, Vec3::new(10.0, 0.0, 0.0));
        lod_manager.set_camera_position(Vec3::ZERO);
        lod_manager.set_lod(LodLevel::Medium);
        let shadow_resolution = lod_manager.get_shadow_resolution(1024);
        let cache_key = ShadowCacheKey::new(light_id.0, shadow_resolution);
        let cache = cache_manager.get_or_create_cache(cache_key);
        cache.update_frame(0);
        assert!(cache_manager.has_valid_cache(cache_key));
        assert_eq!(lod_manager.get_lod(), LodLevel::Medium);
    }

    #[test]
    fn test_progressive_refinement_workflow() {
        let mut cache_manager = ShadowCacheManager::new();
        let key = ShadowCacheKey::new(1, 1024);
        let cache = cache_manager.get_or_create_cache(key);
        cache.update_frame(0);
        assert_eq!(cache.stage, RefinementStage::Initial);
        cache_manager.refine_cache(key);
        let refined_cache = cache_manager.get_cache(key).unwrap();
        assert_eq!(refined_cache.stage, RefinementStage::Coarse);
    }

    #[test]
    fn test_light_culling_with_cache_invalidation() {
        let mut lod_manager = LightLodManager::new();
        let mut cache_manager = ShadowCacheManager::new();
        for i in 0..10 {
            lod_manager.add_light(LightType::Point, Vec3::new((i as f32) * 10.0, 0.0, 0.0));
        }
        lod_manager.set_camera_position(Vec3::ZERO);
        lod_manager.set_lod(LodLevel::Low);
        for light_id in lod_manager.get_active_lights() {
            let cache_key = ShadowCacheKey::new(light_id.0, 512);
            let cache = cache_manager.get_or_create_cache(cache_key);
            cache.update_frame(0);
        }
        cache_manager.refine_all_caches();
        for cache in cache_manager.get_all_caches() {
            assert!(cache.stage >= RefinementStage::Coarse);
        }
    }

    #[test]
    fn test_frame_lifecycle_management() {
        let mut cache_manager = ShadowCacheManager::new();
        let key = ShadowCacheKey::new(1, 1024);
        cache_manager.get_or_create_cache(key).update_frame(0);
        for _ in 0..5 {
            cache_manager.advance_frame();
        }
        assert_eq!(cache_manager.get_current_frame(), 5);
        cache_manager.set_max_age_frames(3);
        cache_manager.cleanup_aged_caches();
        assert_eq!(cache_manager.get_cache_count(), 0);
    }
}
