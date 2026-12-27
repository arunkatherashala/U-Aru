//! Shadow map caching and refinement system
//! Provides efficient shadow map caching with smart invalidation and incremental refinement

use std::collections::HashMap;
use std::time::Instant;

/// Shadow map cache entry
#[derive(Debug, Clone)]
pub struct CacheEntry {
    pub light_id: u32,
    pub resolution: u32,
    pub timestamp: u64,
    pub frame_count: u32,
    pub is_valid: bool,
}

impl CacheEntry {
    pub fn new(light_id: u32, resolution: u32) -> Self {
        CacheEntry {
            light_id,
            resolution,
            timestamp: 0,
            frame_count: 0,
            is_valid: false,
        }
    }
}

/// Invalidation reason enumeration
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvalidationReason {
    LightMoved,
    LightIntensityChanged,
    GeometryChanged,
    CameraChanged,
    ForceUpdate,
    None,
}

/// Shadow refinement strategy
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefinementStrategy {
    Incremental,  // Progressive refinement
    Hierarchical, // Coarse-to-fine
    Cascaded,     // Cascaded shadow maps
    None,
}

/// Shadow cache statistics
#[derive(Debug, Clone)]
pub struct CacheStats {
    pub total_caches: u32,
    pub valid_caches: u32,
    pub hit_count: u32,
    pub miss_count: u32,
    pub hit_rate: f32,
}

/// Main shadow cache system
pub struct ShadowCache {
    cache: HashMap<u32, CacheEntry>,
    invalidation_map: HashMap<u32, InvalidationReason>,
    refinement_strategy: RefinementStrategy,
    max_cache_entries: usize,
    hit_count: u32,
    miss_count: u32,
}

impl ShadowCache {
    pub fn new(max_entries: usize, strategy: RefinementStrategy) -> Self {
        ShadowCache {
            cache: HashMap::new(),
            invalidation_map: HashMap::new(),
            refinement_strategy: strategy,
            max_cache_entries: max_entries,
            hit_count: 0,
            miss_count: 0,
        }
    }

    /// Add or update a shadow map cache entry
    pub fn update_cache(&mut self, light_id: u32, resolution: u32, frame: u32) {
        if self.cache.len() >= self.max_cache_entries {
            self.evict_oldest();
        }

        let entry = CacheEntry {
            light_id,
            resolution,
            timestamp: frame as u64,
            frame_count: frame,
            is_valid: true,
        };

        self.cache.insert(light_id, entry);
        self.invalidation_map.remove(&light_id);
    }

    /// Check if shadow map is cached and valid
    pub fn is_cached(&mut self, light_id: u32) -> bool {
        if let Some(entry) = self.cache.get(&light_id) {
            if entry.is_valid {
                self.hit_count += 1;
                return true;
            }
        }
        self.miss_count += 1;
        false
    }

    /// Mark a shadow map for invalidation
    pub fn invalidate(&mut self, light_id: u32, reason: InvalidationReason) {
        if let Some(entry) = self.cache.get_mut(&light_id) {
            entry.is_valid = false;
        }
        self.invalidation_map.insert(light_id, reason);
    }

    /// Get invalidation reason for a light
    pub fn get_invalidation_reason(&self, light_id: u32) -> InvalidationReason {
        self.invalidation_map
            .get(&light_id)
            .copied()
            .unwrap_or(InvalidationReason::None)
    }

    /// Evict oldest cache entry
    fn evict_oldest(&mut self) {
        if let Some(&light_id) = self
            .cache
            .iter()
            .min_by_key(|(_, entry)| entry.timestamp)
            .map(|(id, _)| id)
        {
            self.cache.remove(&light_id);
            self.invalidation_map.remove(&light_id);
        }
    }

    /// Get cache statistics
    pub fn get_stats(&self) -> CacheStats {
        let valid_count = self.cache.values().filter(|e| e.is_valid).count() as u32;
        let total_count = self.cache.len() as u32;
        let total_checks = self.hit_count + self.miss_count;
        let hit_rate = if total_checks > 0 {
            self.hit_count as f32 / total_checks as f32
        } else {
            0.0
        };

        CacheStats {
            total_caches: total_count,
            valid_caches: valid_count,
            hit_count: self.hit_count,
            miss_count: self.miss_count,
            hit_rate,
        }
    }

    /// Set refinement strategy
    pub fn set_refinement_strategy(&mut self, strategy: RefinementStrategy) {
        self.refinement_strategy = strategy;
    }

    pub fn get_refinement_strategy(&self) -> RefinementStrategy {
        self.refinement_strategy
    }

    /// Clear all caches
    pub fn clear(&mut self) {
        self.cache.clear();
        self.invalidation_map.clear();
    }

    pub fn cache_size(&self) -> usize {
        self.cache.len()
    }
}

/// Refinement controller for progressive shadow improvement
pub struct RefinementController {
    strategy: RefinementStrategy,
    refinement_level: u32,
    max_refinement_levels: u32,
    sample_budget: u32,
}

impl RefinementController {
    pub fn new(strategy: RefinementStrategy, budget: u32) -> Self {
        RefinementController {
            strategy,
            refinement_level: 0,
            max_refinement_levels: 4,
            sample_budget: budget,
        }
    }

    /// Calculate samples for current refinement level
    pub fn calculate_samples(&self) -> u32 {
        match self.strategy {
            RefinementStrategy::Incremental => {
                ((self.sample_budget as f32) * (self.refinement_level as f32 + 1.0) / 4.0) as u32
            }
            RefinementStrategy::Hierarchical => {
                (self.sample_budget as f32 / (2.0_f32.powi(self.max_refinement_levels as i32 - self.refinement_level as i32))) as u32
            }
            RefinementStrategy::Cascaded => self.sample_budget / (self.refinement_level + 1),
            RefinementStrategy::None => self.sample_budget,
        }
    }

    /// Advance to next refinement level
    pub fn advance_level(&mut self) {
        if self.refinement_level < self.max_refinement_levels {
            self.refinement_level += 1;
        }
    }

    /// Reset refinement
    pub fn reset(&mut self) {
        self.refinement_level = 0;
    }

    pub fn get_level(&self) -> u32 {
        self.refinement_level
    }

    pub fn is_complete(&self) -> bool {
        self.refinement_level >= self.max_refinement_levels
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cache_entry_creation() {
        let entry = CacheEntry::new(1, 2048);
        assert_eq!(entry.light_id, 1);
        assert_eq!(entry.resolution, 2048);
        assert!(!entry.is_valid);
    }

    #[test]
    fn test_shadow_cache_basic_operations() {
        let mut cache = ShadowCache::new(10, RefinementStrategy::Incremental);
        cache.update_cache(1, 2048, 0);
        assert!(cache.is_cached(1));
    }

    #[test]
    fn test_shadow_cache_miss() {
        let mut cache = ShadowCache::new(10, RefinementStrategy::Incremental);
        assert!(!cache.is_cached(1));
    }

    #[test]
    fn test_shadow_cache_invalidation() {
        let mut cache = ShadowCache::new(10, RefinementStrategy::Incremental);
        cache.update_cache(1, 2048, 0);
        assert!(cache.is_cached(1));

        cache.invalidate(1, InvalidationReason::LightMoved);
        assert!(!cache.is_cached(1));
    }

    #[test]
    fn test_shadow_cache_invalidation_reason() {
        let mut cache = ShadowCache::new(10, RefinementStrategy::Incremental);
        cache.invalidate(1, InvalidationReason::LightMoved);
        assert_eq!(
            cache.get_invalidation_reason(1),
            InvalidationReason::LightMoved
        );
    }

    #[test]
    fn test_shadow_cache_eviction() {
        let mut cache = ShadowCache::new(2, RefinementStrategy::Incremental);
        cache.update_cache(1, 2048, 0);
        cache.update_cache(2, 2048, 1);
        cache.update_cache(3, 2048, 2); // Should evict entry 1

        assert_eq!(cache.cache_size(), 2);
        assert!(!cache.is_cached(1));
        assert!(cache.is_cached(2));
        assert!(cache.is_cached(3));
    }

    #[test]
    fn test_shadow_cache_statistics() {
        let mut cache = ShadowCache::new(10, RefinementStrategy::Incremental);
        cache.update_cache(1, 2048, 0);

        cache.is_cached(1); // hit
        cache.is_cached(2); // miss

        let stats = cache.get_stats();
        assert_eq!(stats.valid_caches, 1);
        assert_eq!(stats.hit_count, 1);
        assert_eq!(stats.miss_count, 1);
    }

    #[test]
    fn test_shadow_cache_hit_rate() {
        let mut cache = ShadowCache::new(10, RefinementStrategy::Incremental);
        cache.update_cache(1, 2048, 0);

        for _ in 0..10 {
            cache.is_cached(1);
        }

        let stats = cache.get_stats();
        assert!((stats.hit_rate - 1.0).abs() < 0.001);
    }

    #[test]
    fn test_shadow_cache_clear() {
        let mut cache = ShadowCache::new(10, RefinementStrategy::Incremental);
        cache.update_cache(1, 2048, 0);
        cache.update_cache(2, 2048, 1);

        cache.clear();
        assert_eq!(cache.cache_size(), 0);
    }

    #[test]
    fn test_refinement_strategy_incremental() {
        let controller = RefinementController::new(RefinementStrategy::Incremental, 100);
        assert_eq!(controller.calculate_samples(), 25);
    }

    #[test]
    fn test_refinement_strategy_hierarchical() {
        let controller = RefinementController::new(RefinementStrategy::Hierarchical, 100);
        let samples = controller.calculate_samples();
        assert!(samples > 0);
        assert!(samples <= 100);
    }

    #[test]
    fn test_refinement_strategy_cascaded() {
        let controller = RefinementController::new(RefinementStrategy::Cascaded, 100);
        assert_eq!(controller.calculate_samples(), 100);
    }

    #[test]
    fn test_refinement_level_advancement() {
        let mut controller = RefinementController::new(RefinementStrategy::Incremental, 100);
        assert_eq!(controller.get_level(), 0);

        controller.advance_level();
        assert_eq!(controller.get_level(), 1);
    }

    #[test]
    fn test_refinement_level_max() {
        let mut controller = RefinementController::new(RefinementStrategy::Incremental, 100);
        for _ in 0..10 {
            controller.advance_level();
        }
        assert_eq!(controller.get_level(), 4);
    }

    #[test]
    fn test_refinement_completion() {
        let mut controller = RefinementController::new(RefinementStrategy::Incremental, 100);
        assert!(!controller.is_complete());

        for _ in 0..4 {
            controller.advance_level();
        }
        assert!(controller.is_complete());
    }

    #[test]
    fn test_refinement_reset() {
        let mut controller = RefinementController::new(RefinementStrategy::Incremental, 100);
        controller.advance_level();
        controller.advance_level();

        controller.reset();
        assert_eq!(controller.get_level(), 0);
        assert!(!controller.is_complete());
    }

    #[test]
    fn test_refinement_samples_progression() {
        let mut controller = RefinementController::new(RefinementStrategy::Incremental, 100);
        let level0_samples = controller.calculate_samples();

        controller.advance_level();
        let level1_samples = controller.calculate_samples();

        assert!(level1_samples > level0_samples);
    }
}
