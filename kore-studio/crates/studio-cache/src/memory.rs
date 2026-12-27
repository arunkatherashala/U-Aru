//! In-memory cache with LRU eviction policy

use crate::{CacheKey, CacheMetadata, CacheValue};
use parking_lot::RwLock;
use std::collections::HashMap;
use std::sync::Arc;

/// Configuration for the memory cache
#[derive(Debug, Clone)]
pub struct MemoryCacheConfig {
    /// Maximum number of items in the cache
    pub max_items: usize,
    /// Maximum total size in bytes
    pub max_bytes: usize,
}

impl Default for MemoryCacheConfig {
    fn default() -> Self {
        Self {
            max_items: 1000,
            max_bytes: 100 * 1024 * 1024, // 100 MB
        }
    }
}

/// Statistics about the memory cache
#[derive(Debug, Clone)]
pub struct MemoryCacheStats {
    pub items_count: usize,
    pub total_bytes: usize,
    pub hits: u64,
    pub misses: u64,
    pub evictions: u64,
}

/// In-memory cache with LRU eviction
pub struct MemoryCache {
    config: MemoryCacheConfig,
    items: Arc<RwLock<HashMap<CacheKey, CacheValue>>>,
    access_order: Arc<RwLock<Vec<CacheKey>>>,
    stats: Arc<RwLock<MemoryCacheStats>>,
}

impl MemoryCache {
    pub fn new(config: MemoryCacheConfig) -> Self {
        Self {
            config,
            items: Arc::new(RwLock::new(HashMap::new())),
            access_order: Arc::new(RwLock::new(Vec::new())),
            stats: Arc::new(RwLock::new(MemoryCacheStats {
                items_count: 0,
                total_bytes: 0,
                hits: 0,
                misses: 0,
                evictions: 0,
            })),
        }
    }

    pub fn get(&self, key: &CacheKey) -> Option<CacheValue> {
        let items = self.items.read();
        if let Some(value) = items.get(key) {
            let mut stats = self.stats.write();
            stats.hits += 1;
            drop(items);

            // Update access order
            let mut order = self.access_order.write();
            if let Some(pos) = order.iter().position(|k| k == key) {
                order.remove(pos);
            }
            order.push(key.clone());

            return Some(value.clone());
        }

        let mut stats = self.stats.write();
        stats.misses += 1;
        None
    }

    pub fn insert(&self, key: CacheKey, value: CacheValue) -> Result<(), String> {
        let mut items = self.items.write();
        let mut order = self.access_order.write();
        let mut stats = self.stats.write();

        let value_size = value.metadata.size_bytes;

        // Check if inserting would exceed capacity
        while items.len() >= self.config.max_items || stats.total_bytes + value_size > self.config.max_bytes {
            if let Some(lru_key) = order.first().cloned() {
                if let Some(evicted) = items.remove(&lru_key) {
                    stats.total_bytes -= evicted.metadata.size_bytes;
                    stats.evictions += 1;
                    order.remove(0);
                } else {
                    break;
                }
            } else {
                break;
            }
        }

        // Insert the new item
        if let Some(old_value) = items.insert(key.clone(), value) {
            stats.total_bytes -= old_value.metadata.size_bytes;
        }

        stats.total_bytes += value_size;
        stats.items_count = items.len();

        // Update access order
        if let Some(pos) = order.iter().position(|k| k == &key) {
            order.remove(pos);
        }
        order.push(key);

        Ok(())
    }

    pub fn remove(&self, key: &CacheKey) -> Option<CacheValue> {
        let mut items = self.items.write();
        let mut order = self.access_order.write();
        let mut stats = self.stats.write();

        if let Some(value) = items.remove(key) {
            stats.total_bytes -= value.metadata.size_bytes;
            stats.items_count = items.len();

            if let Some(pos) = order.iter().position(|k| k == key) {
                order.remove(pos);
            }

            return Some(value);
        }

        None
    }

    pub fn clear(&self) {
        let mut items = self.items.write();
        let mut order = self.access_order.write();
        let mut stats = self.stats.write();

        items.clear();
        order.clear();
        stats.items_count = 0;
        stats.total_bytes = 0;
    }

    pub fn stats(&self) -> MemoryCacheStats {
        self.stats.read().clone()
    }

    pub fn contains(&self, key: &CacheKey) -> bool {
        self.items.read().contains_key(key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_value(size: usize) -> CacheValue {
        CacheValue {
            data: vec![0u8; size],
            metadata: CacheMetadata {
                created_at: chrono::Local::now().timestamp(),
                accessed_at: chrono::Local::now().timestamp(),
                size_bytes: size,
                content_hash: "test".to_string(),
            },
        }
    }

    #[test]
    fn test_memory_cache_insert_and_get() {
        let cache = MemoryCache::new(MemoryCacheConfig::default());
        let key = CacheKey::new("test", "key1");
        let value = create_test_value(100);

        cache.insert(key.clone(), value.clone()).unwrap();
        let retrieved = cache.get(&key).unwrap();
        assert_eq!(retrieved.metadata.size_bytes, 100);
    }

    #[test]
    fn test_memory_cache_get_nonexistent() {
        let cache = MemoryCache::new(MemoryCacheConfig::default());
        let key = CacheKey::new("test", "nonexistent");
        assert!(cache.get(&key).is_none());
    }

    #[test]
    fn test_memory_cache_remove() {
        let cache = MemoryCache::new(MemoryCacheConfig::default());
        let key = CacheKey::new("test", "key1");
        let value = create_test_value(100);

        cache.insert(key.clone(), value).unwrap();
        assert!(cache.contains(&key));

        let removed = cache.remove(&key);
        assert!(removed.is_some());
        assert!(!cache.contains(&key));
    }

    #[test]
    fn test_memory_cache_clear() {
        let cache = MemoryCache::new(MemoryCacheConfig::default());

        for i in 0..10 {
            let key = CacheKey::new("test", format!("key{}", i));
            let value = create_test_value(100);
            cache.insert(key, value).unwrap();
        }

        let stats = cache.stats();
        assert_eq!(stats.items_count, 10);

        cache.clear();
        let stats = cache.stats();
        assert_eq!(stats.items_count, 0);
        assert_eq!(stats.total_bytes, 0);
    }

    #[test]
    fn test_memory_cache_lru_eviction() {
        let config = MemoryCacheConfig {
            max_items: 3,
            max_bytes: 1024 * 1024,
        };
        let cache = MemoryCache::new(config);

        for i in 0..3 {
            let key = CacheKey::new("test", format!("key{}", i));
            let value = create_test_value(100);
            cache.insert(key, value).unwrap();
        }

        let stats = cache.stats();
        assert_eq!(stats.items_count, 3);

        // Insert one more, should evict the first one
        let key = CacheKey::new("test", "key3");
        let value = create_test_value(100);
        cache.insert(key, value).unwrap();

        let stats = cache.stats();
        assert_eq!(stats.items_count, 3);
        assert_eq!(stats.evictions, 1);
        assert!(!cache.contains(&CacheKey::new("test", "key0")));
    }

    #[test]
    fn test_memory_cache_size_limit() {
        let config = MemoryCacheConfig {
            max_items: 1000,
            max_bytes: 500,
        };
        let cache = MemoryCache::new(config);

        // Insert items until we exceed size limit
        for i in 0..10 {
            let key = CacheKey::new("test", format!("key{}", i));
            let value = create_test_value(100);
            cache.insert(key, value).ok();
        }

        let stats = cache.stats();
        assert!(stats.total_bytes <= 500 + 100); // Allow some overflow due to last insert
    }

    #[test]
    fn test_memory_cache_stats_hits_misses() {
        let cache = MemoryCache::new(MemoryCacheConfig::default());
        let key = CacheKey::new("test", "key1");
        let value = create_test_value(100);

        cache.insert(key.clone(), value).unwrap();

        // Hit
        cache.get(&key);
        let stats = cache.stats();
        assert_eq!(stats.hits, 1);
        assert_eq!(stats.misses, 0);

        // Miss
        cache.get(&CacheKey::new("test", "nonexistent"));
        let stats = cache.stats();
        assert_eq!(stats.hits, 1);
        assert_eq!(stats.misses, 1);
    }

    #[test]
    fn test_memory_cache_multiple_namespaces() {
        let cache = MemoryCache::new(MemoryCacheConfig::default());

        for ns in &["assets", "models", "textures"] {
            for i in 0..5 {
                let key = CacheKey::new(*ns, format!("key{}", i));
                let value = create_test_value(50);
                cache.insert(key, value).unwrap();
            }
        }

        let stats = cache.stats();
        assert_eq!(stats.items_count, 15);
    }

    #[test]
    fn test_memory_cache_lru_access_order() {
        let config = MemoryCacheConfig {
            max_items: 3,
            max_bytes: 1024 * 1024,
        };
        let cache = MemoryCache::new(config);

        for i in 0..3 {
            let key = CacheKey::new("test", format!("key{}", i));
            let value = create_test_value(100);
            cache.insert(key, value).unwrap();
        }

        // Access key0 to make it recently used
        let key0 = CacheKey::new("test", "key0");
        cache.get(&key0);

        // Insert new item, should evict key1 (not key0 which was just accessed)
        let key3 = CacheKey::new("test", "key3");
        let value = create_test_value(100);
        cache.insert(key3, value).unwrap();

        assert!(cache.contains(&key0));
        assert!(!cache.contains(&CacheKey::new("test", "key1")));
    }

    #[test]
    fn test_memory_cache_config_defaults() {
        let config = MemoryCacheConfig::default();
        assert_eq!(config.max_items, 1000);
        assert_eq!(config.max_bytes, 100 * 1024 * 1024);
    }

    #[test]
    fn test_memory_cache_remove_nonexistent() {
        let cache = MemoryCache::new(MemoryCacheConfig::default());
        let key = CacheKey::new("test", "nonexistent");
        assert!(cache.remove(&key).is_none());
    }

    #[test]
    fn test_memory_cache_contains() {
        let cache = MemoryCache::new(MemoryCacheConfig::default());
        let key = CacheKey::new("test", "key1");

        assert!(!cache.contains(&key));

        let value = create_test_value(100);
        cache.insert(key.clone(), value).unwrap();

        assert!(cache.contains(&key));
    }

    #[test]
    fn test_memory_cache_update_existing() {
        let cache = MemoryCache::new(MemoryCacheConfig::default());
        let key = CacheKey::new("test", "key1");

        let value1 = create_test_value(100);
        cache.insert(key.clone(), value1).unwrap();

        let stats = cache.stats();
        assert_eq!(stats.total_bytes, 100);

        let value2 = create_test_value(200);
        cache.insert(key, value2).unwrap();

        let stats = cache.stats();
        assert_eq!(stats.total_bytes, 200);
        assert_eq!(stats.items_count, 1);
    }
}
