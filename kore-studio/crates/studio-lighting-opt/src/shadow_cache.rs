//! Shadow Cache System with progressive refinement

use std::collections::HashMap;

/// Shadow map cache key (light_id, resolution)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ShadowCacheKey {
    pub light_id: u32,
    pub resolution: u32,
}

impl ShadowCacheKey {
    pub fn new(light_id: u32, resolution: u32) -> Self {
        Self { light_id, resolution }
    }
}

/// Progressive refinement stage
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum RefinementStage {
    Initial,
    Coarse,
    Medium,
    Final,
}

impl RefinementStage {
    pub fn quality_level(&self) -> f32 {
        match self {
            RefinementStage::Initial => 0.25,
            RefinementStage::Coarse => 0.5,
            RefinementStage::Medium => 0.75,
            RefinementStage::Final => 1.0,
        }
    }

    pub fn next(&self) -> Option<RefinementStage> {
        match self {
            RefinementStage::Initial => Some(RefinementStage::Coarse),
            RefinementStage::Coarse => Some(RefinementStage::Medium),
            RefinementStage::Medium => Some(RefinementStage::Final),
            RefinementStage::Final => None,
        }
    }

    pub fn previous(&self) -> Option<RefinementStage> {
        match self {
            RefinementStage::Initial => None,
            RefinementStage::Coarse => Some(RefinementStage::Initial),
            RefinementStage::Medium => Some(RefinementStage::Coarse),
            RefinementStage::Final => Some(RefinementStage::Medium),
        }
    }

    pub fn cost_multiplier(&self) -> f32 {
        match self {
            RefinementStage::Initial => 1.0,
            RefinementStage::Coarse => 2.0,
            RefinementStage::Medium => 4.0,
            RefinementStage::Final => 8.0,
        }
    }
}

/// Cached shadow map metadata
#[derive(Debug, Clone)]
pub struct ShadowMapCache {
    pub key: ShadowCacheKey,
    pub stage: RefinementStage,
    pub sample_count: u32,
    pub last_updated_frame: u64,
    pub is_valid: bool,
    pub hit_count: u32,
    pub memory_usage: u32,
}

impl ShadowMapCache {
    pub fn new(key: ShadowCacheKey) -> Self {
        Self {
            key,
            stage: RefinementStage::Initial,
            sample_count: 16,
            last_updated_frame: 0,
            is_valid: false,
            hit_count: 0,
            memory_usage: 0,
        }
    }

    pub fn refine(&mut self) -> bool {
        if let Some(next_stage) = self.stage.next() {
            self.stage = next_stage;
            self.sample_count = (self.sample_count as f32 * 1.5) as u32;
            self.is_valid = false;
            true
        } else {
            false
        }
    }

    pub fn update_frame(&mut self, frame: u64) {
        self.last_updated_frame = frame;
        self.is_valid = true;
        self.hit_count = 0;
    }

    pub fn record_hit(&mut self) {
        self.hit_count += 1;
    }

    pub fn age(&self, current_frame: u64) -> u64 {
        current_frame.saturating_sub(self.last_updated_frame)
    }
}

/// Shadow cache manager with frame-based lifecycle management
pub struct ShadowCacheManager {
    caches: HashMap<ShadowCacheKey, ShadowMapCache>,
    current_frame: u64,
    max_cache_entries: usize,
    cache_hit_count: u64,
    cache_miss_count: u64,
    max_age_frames: u64,
}

impl ShadowCacheManager {
    pub fn new() -> Self {
        Self {
            caches: HashMap::new(),
            current_frame: 0,
            max_cache_entries: 256,
            cache_hit_count: 0,
            cache_miss_count: 0,
            max_age_frames: 60,
        }
    }

    pub fn with_max_entries(mut self, max_entries: usize) -> Self {
        self.max_cache_entries = max_entries;
        self
    }

    pub fn advance_frame(&mut self) {
        self.current_frame += 1;
    }

    pub fn get_or_create_cache(&mut self, key: ShadowCacheKey) -> &mut ShadowMapCache {
        if !self.caches.contains_key(&key) {
            if self.caches.len() >= self.max_cache_entries {
                self.evict_oldest_cache();
            }
            self.caches.insert(key, ShadowMapCache::new(key));
        }
        self.caches.get_mut(&key).unwrap()
    }

    pub fn get_cache(&self, key: ShadowCacheKey) -> Option<&ShadowMapCache> {
        self.caches.get(&key)
    }

    pub fn get_mut_cache(&mut self, key: ShadowCacheKey) -> Option<&mut ShadowMapCache> {
        self.caches.get_mut(&key)
    }

    pub fn has_valid_cache(&self, key: ShadowCacheKey) -> bool {
        self.caches.get(&key).map_or(false, |c| c.is_valid)
    }

    pub fn try_get_cache(&mut self, key: ShadowCacheKey) -> Option<&mut ShadowMapCache> {
        if let Some(cache) = self.caches.get_mut(&key) {
            if cache.is_valid {
                self.cache_hit_count += 1;
                cache.record_hit();
                return Some(cache);
            }
        }
        self.cache_miss_count += 1;
        None
    }

    pub fn invalidate_cache(&mut self, key: ShadowCacheKey) {
        if let Some(cache) = self.caches.get_mut(&key) {
            cache.is_valid = false;
        }
    }

    pub fn refine_cache(&mut self, key: ShadowCacheKey) -> bool {
        self.caches.get_mut(&key).map_or(false, |c| c.refine())
    }

    pub fn refine_all_caches(&mut self) {
        for cache in self.caches.values_mut() {
            let _ = cache.refine();
        }
    }

    pub fn update_cache_stage(&mut self, key: ShadowCacheKey, frame: u64) {
        if let Some(cache) = self.caches.get_mut(&key) {
            cache.update_frame(frame);
        }
    }

    pub fn cleanup_aged_caches(&mut self) {
        self.caches.retain(|_, cache| cache.age(self.current_frame) <= self.max_age_frames);
    }

    pub fn cleanup_unused_caches(&mut self, min_hit_threshold: u32) {
        self.caches.retain(|_, cache| cache.hit_count >= min_hit_threshold || !cache.is_valid);
    }

    pub fn evict_oldest_cache(&mut self) {
        if let Some(oldest_key) = self
            .caches
            .iter()
            .min_by_key(|(_, cache)| cache.last_updated_frame)
            .map(|(key, _)| *key)
        {
            self.caches.remove(&oldest_key);
        }
    }

    pub fn clear_all(&mut self) {
        self.caches.clear();
        self.cache_hit_count = 0;
        self.cache_miss_count = 0;
    }

    pub fn get_cache_count(&self) -> usize {
        self.caches.len()
    }

    pub fn get_current_frame(&self) -> u64 {
        self.current_frame
    }

    pub fn get_cache_hit_rate(&self) -> f32 {
        let total = self.cache_hit_count + self.cache_miss_count;
        if total == 0 {
            0.0
        } else {
            (self.cache_hit_count as f32) / (total as f32)
        }
    }

    pub fn get_cache_hit_count(&self) -> u64 {
        self.cache_hit_count
    }

    pub fn get_cache_miss_count(&self) -> u64 {
        self.cache_miss_count
    }

    pub fn set_max_age_frames(&mut self, max_age: u64) {
        self.max_age_frames = max_age;
    }

    pub fn get_all_caches(&self) -> impl Iterator<Item = &ShadowMapCache> {
        self.caches.values()
    }

    pub fn get_all_caches_mut(&mut self) -> impl Iterator<Item = &mut ShadowMapCache> {
        self.caches.values_mut()
    }
}

impl Default for ShadowCacheManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_shadow_cache_key() {
        let key1 = ShadowCacheKey::new(1, 1024);
        let key2 = ShadowCacheKey::new(1, 1024);
        let key3 = ShadowCacheKey::new(2, 1024);
        assert_eq!(key1, key2);
        assert_ne!(key1, key3);
    }

    #[test]
    fn test_refinement_stage_quality() {
        assert_eq!(RefinementStage::Initial.quality_level(), 0.25);
        assert_eq!(RefinementStage::Coarse.quality_level(), 0.5);
        assert_eq!(RefinementStage::Medium.quality_level(), 0.75);
        assert_eq!(RefinementStage::Final.quality_level(), 1.0);
    }

    #[test]
    fn test_refinement_stage_next() {
        assert_eq!(RefinementStage::Initial.next(), Some(RefinementStage::Coarse));
        assert_eq!(RefinementStage::Final.next(), None);
    }

    #[test]
    fn test_refinement_stage_previous() {
        assert_eq!(RefinementStage::Initial.previous(), None);
        assert_eq!(RefinementStage::Final.previous(), Some(RefinementStage::Medium));
    }

    #[test]
    fn test_refinement_stage_cost() {
        assert_eq!(RefinementStage::Initial.cost_multiplier(), 1.0);
        assert_eq!(RefinementStage::Coarse.cost_multiplier(), 2.0);
        assert_eq!(RefinementStage::Medium.cost_multiplier(), 4.0);
        assert_eq!(RefinementStage::Final.cost_multiplier(), 8.0);
    }

    #[test]
    fn test_shadow_map_cache_creation() {
        let key = ShadowCacheKey::new(1, 1024);
        let cache = ShadowMapCache::new(key);
        assert_eq!(cache.key, key);
        assert_eq!(cache.stage, RefinementStage::Initial);
        assert!(!cache.is_valid);
    }

    #[test]
    fn test_shadow_map_cache_refine() {
        let key = ShadowCacheKey::new(1, 1024);
        let mut cache = ShadowMapCache::new(key);
        assert!(cache.refine());
        assert_eq!(cache.stage, RefinementStage::Coarse);
    }

    #[test]
    fn test_shadow_map_cache_refine_to_final() {
        let key = ShadowCacheKey::new(1, 1024);
        let mut cache = ShadowMapCache::new(key);
        assert!(cache.refine());
        assert!(cache.refine());
        assert!(cache.refine());
        assert!(!cache.refine());
        assert_eq!(cache.stage, RefinementStage::Final);
    }

    #[test]
    fn test_shadow_map_cache_update_frame() {
        let key = ShadowCacheKey::new(1, 1024);
        let mut cache = ShadowMapCache::new(key);
        cache.update_frame(10);
        assert_eq!(cache.last_updated_frame, 10);
        assert!(cache.is_valid);
    }

    #[test]
    fn test_shadow_map_cache_record_hit() {
        let key = ShadowCacheKey::new(1, 1024);
        let mut cache = ShadowMapCache::new(key);
        cache.record_hit();
        cache.record_hit();
        assert_eq!(cache.hit_count, 2);
    }

    #[test]
    fn test_shadow_cache_manager_creation() {
        let manager = ShadowCacheManager::new();
        assert_eq!(manager.get_cache_count(), 0);
        assert_eq!(manager.get_current_frame(), 0);
    }

    #[test]
    fn test_shadow_cache_manager_get_or_create() {
        let mut manager = ShadowCacheManager::new();
        let key = ShadowCacheKey::new(1, 1024);
        manager.get_or_create_cache(key);
        assert_eq!(manager.get_cache_count(), 1);
    }

    #[test]
    fn test_shadow_cache_manager_has_valid_cache() {
        let mut manager = ShadowCacheManager::new();
        let key = ShadowCacheKey::new(1, 1024);
        assert!(!manager.has_valid_cache(key));
        let cache = manager.get_or_create_cache(key);
        cache.is_valid = true;
        assert!(manager.has_valid_cache(key));
    }

    #[test]
    fn test_shadow_cache_manager_try_get_cache_hit() {
        let mut manager = ShadowCacheManager::new();
        let key = ShadowCacheKey::new(1, 1024);
        let cache = manager.get_or_create_cache(key);
        cache.is_valid = true;
        assert!(manager.try_get_cache(key).is_some());
        assert_eq!(manager.get_cache_hit_count(), 1);
    }

    #[test]
    fn test_shadow_cache_manager_try_get_cache_miss() {
        let mut manager = ShadowCacheManager::new();
        let key = ShadowCacheKey::new(1, 1024);
        assert!(manager.try_get_cache(key).is_none());
        assert_eq!(manager.get_cache_miss_count(), 1);
    }

    #[test]
    fn test_shadow_cache_manager_invalidate() {
        let mut manager = ShadowCacheManager::new();
        let key = ShadowCacheKey::new(1, 1024);
        let cache = manager.get_or_create_cache(key);
        cache.is_valid = true;
        manager.invalidate_cache(key);
        assert!(!manager.has_valid_cache(key));
    }

    #[test]
    fn test_shadow_cache_manager_refine_cache() {
        let mut manager = ShadowCacheManager::new();
        let key = ShadowCacheKey::new(1, 1024);
        manager.get_or_create_cache(key);
        assert!(manager.refine_cache(key));
        assert_eq!(manager.get_cache(key).unwrap().stage, RefinementStage::Coarse);
    }

    #[test]
    fn test_shadow_cache_manager_refine_all_caches() {
        let mut manager = ShadowCacheManager::new();
        let key1 = ShadowCacheKey::new(1, 1024);
        let key2 = ShadowCacheKey::new(2, 1024);
        manager.get_or_create_cache(key1);
        manager.get_or_create_cache(key2);
        manager.refine_all_caches();
        assert_eq!(manager.get_cache(key1).unwrap().stage, RefinementStage::Coarse);
        assert_eq!(manager.get_cache(key2).unwrap().stage, RefinementStage::Coarse);
    }

    #[test]
    fn test_shadow_cache_manager_clear_all() {
        let mut manager = ShadowCacheManager::new();
        manager.get_or_create_cache(ShadowCacheKey::new(1, 1024));
        manager.get_or_create_cache(ShadowCacheKey::new(2, 1024));
        manager.clear_all();
        assert_eq!(manager.get_cache_count(), 0);
    }

    #[test]
    fn test_shadow_cache_manager_hit_rate() {
        let mut manager = ShadowCacheManager::new();
        let key = ShadowCacheKey::new(1, 1024);
        let cache = manager.get_or_create_cache(key);
        cache.is_valid = true;
        manager.try_get_cache(key);
        manager.try_get_cache(key);
        manager.try_get_cache(ShadowCacheKey::new(2, 1024));
        let hit_rate = manager.get_cache_hit_rate();
        assert!((hit_rate - 2.0 / 3.0).abs() < 0.001);
    }

    #[test]
    fn test_shadow_cache_manager_advance_frame() {
        let mut manager = ShadowCacheManager::new();
        manager.advance_frame();
        manager.advance_frame();
        assert_eq!(manager.get_current_frame(), 2);
    }

    #[test]
    fn test_shadow_cache_manager_evict_oldest() {
        let mut manager = ShadowCacheManager::new().with_max_entries(2);
        manager.get_or_create_cache(ShadowCacheKey::new(1, 1024)).update_frame(1);
        manager.get_or_create_cache(ShadowCacheKey::new(2, 1024)).update_frame(2);
        manager.get_or_create_cache(ShadowCacheKey::new(3, 1024));
        assert_eq!(manager.get_cache_count(), 2);
        assert!(manager.get_cache(ShadowCacheKey::new(1, 1024)).is_none());
    }

    #[test]
    fn test_shadow_cache_manager_cleanup_aged() {
        let mut manager = ShadowCacheManager::new();
        manager.set_max_age_frames(5);
        manager.get_or_create_cache(ShadowCacheKey::new(1, 1024)).update_frame(0);
        for _ in 0..6 {
            manager.advance_frame();
        }
        manager.cleanup_aged_caches();
        assert_eq!(manager.get_cache_count(), 0);
    }
}
