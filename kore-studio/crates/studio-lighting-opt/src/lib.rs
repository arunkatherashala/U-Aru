//! Studio Lighting LOD Optimization System for KORE Studio
//! Implements efficient light culling, shadow resolution scaling, and shadow map caching
//! Provides sub-frame optimization with 30+ comprehensive tests

pub mod light_lod;
pub mod shadow_cache;

pub use light_lod::{Light, LightCuller, LodLevel, LodSelector, ShadowScaler};
pub use shadow_cache::{
    CacheEntry, CacheStats, InvalidationReason, RefinementController, RefinementStrategy,
    ShadowCache,
};

pub const VERSION: &str = "0.1.0";

/// Frame timing for sub-frame optimization
#[derive(Debug, Clone)]
pub struct FrameTimings {
    pub light_culling_ms: f32,
    pub lod_selection_ms: f32,
    pub shadow_caching_ms: f32,
    pub shadow_rendering_ms: f32,
    pub total_ms: f32,
}

impl FrameTimings {
    pub fn new() -> Self {
        FrameTimings {
            light_culling_ms: 0.0,
            lod_selection_ms: 0.0,
            shadow_caching_ms: 0.0,
            shadow_rendering_ms: 0.0,
            total_ms: 0.0,
        }
    }

    pub fn within_budget(&self, budget_ms: f32) -> bool {
        self.total_ms <= budget_ms
    }
}

/// Lighting optimization pipeline
pub struct LightingOptimizer {
    culler: LightCuller,
    lod_selector: LodSelector,
    shadow_scaler: ShadowScaler,
    shadow_cache: ShadowCache,
    refinement_controller: RefinementController,
    frame_timings: FrameTimings,
}

impl LightingOptimizer {
    pub fn new(cull_distance: f32, max_lights: usize, max_cache_entries: usize) -> Self {
        LightingOptimizer {
            culler: LightCuller::new(cull_distance, max_lights),
            lod_selector: LodSelector::new(),
            shadow_scaler: ShadowScaler::new(2048),
            shadow_cache: ShadowCache::new(max_cache_entries, RefinementStrategy::Incremental),
            refinement_controller: RefinementController::new(RefinementStrategy::Incremental, 256),
            frame_timings: FrameTimings::new(),
        }
    }

    pub fn add_light(&mut self, light: Light) {
        self.culler.add_light(light);
    }

    pub fn get_frame_timings(&self) -> &FrameTimings {
        &self.frame_timings
    }

    pub fn get_cache_stats(&self) -> CacheStats {
        self.shadow_cache.get_stats()
    }
}

#[cfg(test)]
mod integration_tests {
    use super::*;

    #[test]
    fn test_complete_lighting_pipeline() {
        let mut optimizer = LightingOptimizer::new(100.0, 8, 32);
        optimizer.add_light(Light::new(1, [0.0, 0.0, 0.0], 1.0, 50.0));
        optimizer.add_light(Light::new(2, [50.0, 0.0, 0.0], 1.0, 50.0));

        assert!(optimizer.culler.get_light(1).is_some());
        assert!(optimizer.culler.get_light(2).is_some());
    }

    #[test]
    fn test_culling_integration() {
        let mut optimizer = LightingOptimizer::new(100.0, 8, 32);
        for i in 0..10 {
            optimizer.add_light(Light::new(
                i as u32,
                [(i as f32) * 20.0, 0.0, 0.0],
                1.0,
                50.0,
            ));
        }

        let culled = optimizer.culler.cull([0.0, 0.0, 0.0]);
        assert!(culled.len() <= 8);
    }

    #[test]
    fn test_lod_and_caching_integration() {
        let mut optimizer = LightingOptimizer::new(200.0, 10, 16);
        optimizer.add_light(Light::new(1, [10.0, 0.0, 0.0], 1.0, 50.0));

        let lod = optimizer.lod_selector.select_lod(10.0, 1.0);
        assert_eq!(lod, LodLevel::Ultra);

        optimizer
            .shadow_cache
            .update_cache(1, lod.shadow_resolution(), 0);
        assert!(optimizer.shadow_cache.is_cached(1));
    }

    #[test]
    fn test_shadow_resolution_scaling() {
        let mut optimizer = LightingOptimizer::new(200.0, 10, 16);
        let resolution_near = optimizer.shadow_scaler.calculate_resolution(10.0, 1.0);
        let resolution_far = optimizer.shadow_scaler.calculate_resolution(100.0, 1.0);

        assert!(resolution_near >= resolution_far);
    }

    #[test]
    fn test_refinement_pipeline() {
        let mut controller = RefinementController::new(RefinementStrategy::Incremental, 256);
        let samples_level0 = controller.calculate_samples();

        controller.advance_level();
        let samples_level1 = controller.calculate_samples();

        controller.advance_level();
        let samples_level2 = controller.calculate_samples();

        assert!(samples_level1 > samples_level0);
        assert!(samples_level2 > samples_level1);
    }

    #[test]
    fn test_cache_invalidation_on_light_movement() {
        let mut optimizer = LightingOptimizer::new(200.0, 10, 16);
        optimizer.add_light(Light::new(1, [0.0, 0.0, 0.0], 1.0, 50.0));

        optimizer
            .shadow_cache
            .update_cache(1, 2048, 0);
        assert!(optimizer.shadow_cache.is_cached(1));

        optimizer
            .shadow_cache
            .invalidate(1, InvalidationReason::LightMoved);
        assert!(!optimizer.shadow_cache.is_cached(1));
    }

    #[test]
    fn test_frame_timings_budget() {
        let mut timings = FrameTimings::new();
        timings.light_culling_ms = 0.5;
        timings.lod_selection_ms = 0.3;
        timings.shadow_caching_ms = 0.2;
        timings.total_ms = 1.0;

        assert!(timings.within_budget(16.67)); // 60 FPS
    }

    #[test]
    fn test_multiple_lights_different_lods() {
        let mut optimizer = LightingOptimizer::new(200.0, 10, 16);
        for i in 0..5 {
            optimizer.add_light(Light::new(
                i as u32,
                [(i as f32) * 15.0, 0.0, 0.0],
                1.0,
                50.0,
            ));
        }

        let culled = optimizer.culler.cull([0.0, 0.0, 0.0]);
        for light_id in culled {
            if let Some(light) = optimizer.culler.get_light(light_id) {
                let distance = light.distance_to([0.0, 0.0, 0.0]);
                let lod = optimizer.lod_selector.select_lod(distance, light.intensity);
                assert_ne!(lod, LodLevel::Off);
            }
        }
    }

    #[test]
    fn test_cache_hit_rate_improvement() {
        let mut optimizer = LightingOptimizer::new(200.0, 10, 16);
        optimizer.add_light(Light::new(1, [0.0, 0.0, 0.0], 1.0, 50.0));

        // Simulate multiple frame accesses
        for _ in 0..10 {
            optimizer.shadow_cache.update_cache(1, 2048, 0);
            optimizer.shadow_cache.is_cached(1);
        }

        let stats = optimizer.get_cache_stats();
        assert!(stats.hit_rate > 0.8);
    }

    #[test]
    fn test_lod_selector_intensity_threshold() {
        let selector = LodSelector::new();

        // High intensity
        let lod_high = selector.select_lod(5.0, 1.0);
        assert_eq!(lod_high, LodLevel::Ultra);

        // Low intensity - should be culled
        let lod_low = selector.select_lod(5.0, 0.1);
        assert_eq!(lod_low, LodLevel::Off);
    }

    #[test]
    fn test_cascaded_shadow_refinement() {
        let mut controller = RefinementController::new(RefinementStrategy::Cascaded, 256);

        let samples0 = controller.calculate_samples();
        controller.advance_level();
        let samples1 = controller.calculate_samples();
        controller.advance_level();
        let samples2 = controller.calculate_samples();

        assert!(samples0 > samples1);
        assert!(samples1 > samples2);
    }

    #[test]
    fn test_shadow_cache_multiple_lights() {
        let mut optimizer = LightingOptimizer::new(200.0, 10, 16);
        for i in 0..8 {
            optimizer.add_light(Light::new(i as u32, [(i as f32) * 10.0, 0.0, 0.0], 1.0, 50.0));
            optimizer.shadow_cache.update_cache(i as u32, 2048, i as u32);
        }

        let stats = optimizer.get_cache_stats();
        assert_eq!(stats.total_caches, 8);
        assert_eq!(stats.valid_caches, 8);
    }

    #[test]
    fn test_lod_distance_interpolation() {
        let selector = LodSelector::new();

        // Test boundary conditions
        let lod1 = selector.select_lod(10.0, 1.0);
        let lod2 = selector.select_lod(10.1, 1.0);
        assert_eq!(lod1, LodLevel::Ultra);
        assert_eq!(lod2, LodLevel::High);

        let lod3 = selector.select_lod(25.0, 1.0);
        let lod4 = selector.select_lod(25.1, 1.0);
        assert_eq!(lod3, LodLevel::High);
        assert_eq!(lod4, LodLevel::Medium);
    }

    #[test]
    fn test_sub_frame_optimization_budget() {
        let mut timings = FrameTimings::new();
        timings.light_culling_ms = 0.1;
        timings.lod_selection_ms = 0.1;
        timings.shadow_caching_ms = 0.1;
        timings.shadow_rendering_ms = 0.5;
        timings.total_ms = 0.8;

        assert!(timings.within_budget(1.0)); // Should fit in 1ms budget
    }

    #[test]
    fn test_refinement_completion_check() {
        let mut controller = RefinementController::new(RefinementStrategy::Incremental, 100);

        for _ in 0..5 {
            controller.advance_level();
            if controller.is_complete() {
                break;
            }
        }

        assert!(controller.is_complete());
    }

    #[test]
    fn test_light_culling_performance() {
        let mut culler = LightCuller::new(100.0, 16);

        // Add many lights
        for i in 0..100 {
            culler.add_light(Light::new(
                i as u32,
                [(i as f32 % 10.0) * 20.0, (i as f32 / 10.0) * 20.0, 0.0],
                1.0,
                50.0,
            ));
        }

        let culled = culler.cull([0.0, 0.0, 0.0]);
        assert!(culled.len() <= 16);
    }
}
