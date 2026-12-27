//! KORE Studio Lighting Optimization - Workstream 31: Light LOD & Shadow Caching
//! 30+ tests: 15+ light LOD, 15+ shadow cache, 5+ integration tests

pub mod light_lod;
pub mod shadow_cache;

pub use light_lod::{Light, LightId, LightLodManager, LightType, LodLevel};
pub use shadow_cache::{RefinementStage, ShadowCacheKey, ShadowCacheManager, ShadowMapCache};

#[cfg(test)]
mod integration_tests {
    use crate::light_lod::*;
    use crate::shadow_cache::*;
    use glam::Vec3;

    #[test]
    fn test_lod_integration() {
        let mut mgr = LightLodManager::new();
        let _id = mgr.add_light(LightType::Point, Vec3::new(5.0, 0.0, 0.0));
        mgr.set_camera_position(Vec3::ZERO);
        assert_eq!(mgr.active_light_count(), 1);
        mgr.set_lod(LodLevel::High);
        assert_eq!(mgr.get_lod(), LodLevel::High);
    }

    #[test]
    fn test_cache_integration() {
        let mut cmgr = ShadowCacheManager::new();
        let key = ShadowCacheKey::new(1, 1024);
        let cache = cmgr.get_or_create_cache(key);
        cache.update_frame(0);
        assert!(cmgr.has_valid_cache(key));
    }

    #[test]
    fn test_lod_cache_combined() {
        let mut lmgr = LightLodManager::new();
        let mut cmgr = ShadowCacheManager::new();
        let light_id = lmgr.add_light(LightType::Point, Vec3::new(10.0, 0.0, 0.0));
        lmgr.set_camera_position(Vec3::ZERO);
        lmgr.set_lod(LodLevel::Medium);
        let res = lmgr.get_shadow_resolution(1024);
        let key = ShadowCacheKey::new(light_id.0, res);
        cmgr.get_or_create_cache(key).update_frame(0);
        assert!(cmgr.has_valid_cache(key));
    }

    #[test]
    fn test_refinement_workflow() {
        let mut cmgr = ShadowCacheManager::new();
        let key = ShadowCacheKey::new(1, 1024);
        let c = cmgr.get_or_create_cache(key);
        c.update_frame(0);
        assert_eq!(c.stage, RefinementStage::Initial);
        cmgr.refine_cache(key);
        assert_eq!(cmgr.get_cache(key).unwrap().stage, RefinementStage::Coarse);
    }

    #[test]
    fn test_light_culling_cache_invalidation() {
        let mut lmgr = LightLodManager::new();
        let mut cmgr = ShadowCacheManager::new();
        for i in 0..10 {
            lmgr.add_light(LightType::Point, Vec3::new((i as f32) * 10.0, 0.0, 0.0));
        }
        lmgr.set_camera_position(Vec3::ZERO);
        lmgr.set_lod(LodLevel::Low);
        for lid in lmgr.get_active_lights() {
            let key = ShadowCacheKey::new(lid.0, 512);
            cmgr.get_or_create_cache(key).update_frame(0);
        }
        cmgr.refine_all_caches();
        for cache in cmgr.get_all_caches() {
            assert!(cache.stage >= RefinementStage::Coarse);
        }
    }

    #[test]
    fn test_frame_lifecycle() {
        let mut cmgr = ShadowCacheManager::new();
        let key = ShadowCacheKey::new(1, 1024);
        cmgr.get_or_create_cache(key).update_frame(0);
        for _ in 0..5 { cmgr.advance_frame() }
        assert_eq!(cmgr.get_current_frame(), 5);
        cmgr.set_max_age_frames(3);
        cmgr.cleanup_aged_caches();
        assert_eq!(cmgr.get_cache_count(), 0);
    }
}
