//! Caching strategies for KORE Studio.
//!
//! Provides various caching mechanisms to improve performance.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// A simple LRU (Least Recently Used) cache.
pub struct LruCache<K: Clone + Eq + std::hash::Hash, V: Clone> {
    capacity: usize,
    cache: Arc<Mutex<HashMap<K, V>>>,
    order: Arc<Mutex<Vec<K>>>,
}

impl<K: Clone + Eq + std::hash::Hash, V: Clone> LruCache<K, V> {
    /// Create a new LRU cache with the given capacity.
    pub fn new(capacity: usize) -> Self {
        assert!(capacity > 0, "Cache capacity must be greater than 0");
        Self {
            capacity,
            cache: Arc::new(Mutex::new(HashMap::new())),
            order: Arc::new(Mutex::new(Vec::new())),
        }
    }

    /// Get a value from the cache.
    pub fn get(&self, key: &K) -> Option<V> {
        let mut cache = self.cache.lock().unwrap();
        cache.get(key).cloned()
    }

    /// Insert a value into the cache.
    pub fn insert(&self, key: K, value: V) {
        let mut cache = self.cache.lock().unwrap();
        let mut order = self.order.lock().unwrap();

        if cache.contains_key(&key) {
            order.retain(|k| k != &key);
        } else if cache.len() >= self.capacity {
            if let Some(lru_key) = order.first().cloned() {
                cache.remove(&lru_key);
                order.remove(0);
            }
        }

        cache.insert(key.clone(), value);
        order.push(key);
    }

    /// Get the current size of the cache.
    pub fn size(&self) -> usize {
        self.cache.lock().unwrap().len()
    }

    /// Check if a key exists in the cache.
    pub fn contains_key(&self, key: &K) -> bool {
        self.cache.lock().unwrap().contains_key(key)
    }

    /// Clear all entries from the cache.
    pub fn clear(&self) {
        self.cache.lock().unwrap().clear();
        self.order.lock().unwrap().clear();
    }
}

impl<K: Clone + Eq + std::hash::Hash, V: Clone> Clone for LruCache<K, V> {
    fn clone(&self) -> Self {
        Self {
            capacity: self.capacity,
            cache: Arc::clone(&self.cache),
            order: Arc::clone(&self.order),
        }
    }
}

/// A multi-level cache hierarchy.
pub struct MultiLevelCache<K: Clone + Eq + std::hash::Hash, V: Clone> {
    l1: LruCache<K, V>,
    l2: LruCache<K, V>,
    l3: LruCache<K, V>,
}

impl<K: Clone + Eq + std::hash::Hash, V: Clone> MultiLevelCache<K, V> {
    /// Create a new multi-level cache.
    pub fn new(l1_cap: usize, l2_cap: usize, l3_cap: usize) -> Self {
        Self {
            l1: LruCache::new(l1_cap),
            l2: LruCache::new(l2_cap),
            l3: LruCache::new(l3_cap),
        }
    }

    /// Get a value from the cache hierarchy.
    pub fn get(&self, key: &K) -> Option<V> {
        // Check L1
        if let Some(value) = self.l1.get(key) {
            return Some(value);
        }

        // Check L2
        if let Some(value) = self.l2.get(key) {
            self.l1.insert(key.clone(), value.clone());
            return Some(value);
        }

        // Check L3
        if let Some(value) = self.l3.get(key) {
            self.l1.insert(key.clone(), value.clone());
            self.l2.insert(key.clone(), value.clone());
            return Some(value);
        }

        None
    }

    /// Insert a value into the cache hierarchy.
    pub fn insert(&self, key: K, value: V) {
        self.l1.insert(key.clone(), value.clone());
        self.l2.insert(key.clone(), value.clone());
        self.l3.insert(key, value);
    }

    /// Clear all cache levels.
    pub fn clear(&self) {
        self.l1.clear();
        self.l2.clear();
        self.l3.clear();
    }
}

impl<K: Clone + Eq + std::hash::Hash, V: Clone> Clone for MultiLevelCache<K, V> {
    fn clone(&self) -> Self {
        Self {
            l1: self.l1.clone(),
            l2: self.l2.clone(),
            l3: self.l3.clone(),
        }
    }
}

/// A write-through cache that propagates changes.
pub struct WriteThroughCache<K: Clone + Eq + std::hash::Hash, V: Clone> {
    memory: Arc<Mutex<HashMap<K, V>>>,
}

impl<K: Clone + Eq + std::hash::Hash, V: Clone> WriteThroughCache<K, V> {
    /// Create a new write-through cache.
    pub fn new() -> Self {
        Self {
            memory: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// Read a value from the cache.
    pub fn read(&self, key: &K) -> Option<V> {
        self.memory.lock().unwrap().get(key).cloned()
    }

    /// Write a value through the cache.
    pub fn write(&self, key: K, value: V) {
        self.memory.lock().unwrap().insert(key, value);
    }

    /// Get the size of the cache.
    pub fn size(&self) -> usize {
        self.memory.lock().unwrap().len()
    }
}

impl<K: Clone + Eq + std::hash::Hash, V: Clone> Default for WriteThroughCache<K, V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K: Clone + Eq + std::hash::Hash, V: Clone> Clone for WriteThroughCache<K, V> {
    fn clone(&self) -> Self {
        Self {
            memory: Arc::clone(&self.memory),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lru_cache_creation() {
        let cache: LruCache<u32, String> = LruCache::new(5);
        assert_eq!(cache.size(), 0);
    }

    #[test]
    fn test_lru_cache_insert_and_get() {
        let cache: LruCache<u32, String> = LruCache::new(5);
        cache.insert(1, "one".to_string());
        assert_eq!(cache.get(&1), Some("one".to_string()));
    }

    #[test]
    fn test_lru_cache_capacity() {
        let cache: LruCache<u32, u32> = LruCache::new(3);
        cache.insert(1, 10);
        cache.insert(2, 20);
        cache.insert(3, 30);
        cache.insert(4, 40);

        assert_eq!(cache.size(), 3);
        assert!(cache.get(&1).is_none());
        assert_eq!(cache.get(&2), Some(20));
    }

    #[test]
    fn test_lru_cache_contains_key() {
        let cache: LruCache<u32, u32> = LruCache::new(5);
        cache.insert(1, 10);
        assert!(cache.contains_key(&1));
        assert!(!cache.contains_key(&2));
    }

    #[test]
    fn test_lru_cache_clear() {
        let cache: LruCache<u32, u32> = LruCache::new(5);
        cache.insert(1, 10);
        cache.insert(2, 20);
        assert_eq!(cache.size(), 2);

        cache.clear();
        assert_eq!(cache.size(), 0);
    }

    #[test]
    fn test_lru_cache_clone() {
        let cache: LruCache<u32, u32> = LruCache::new(5);
        cache.insert(1, 10);

        let cloned = cache.clone();
        assert_eq!(cloned.get(&1), Some(10));
        assert_eq!(cloned.size(), 1);
    }

    #[test]
    fn test_lru_cache_duplicate_insert() {
        let cache: LruCache<u32, u32> = LruCache::new(3);
        cache.insert(1, 10);
        cache.insert(2, 20);
        cache.insert(1, 15);
        assert_eq!(cache.size(), 2);
        assert_eq!(cache.get(&1), Some(15));
    }

    #[test]
    fn test_lru_cache_eviction_order() {
        let cache: LruCache<u32, u32> = LruCache::new(2);
        cache.insert(1, 10);
        cache.insert(2, 20);
        cache.insert(3, 30);

        assert!(cache.get(&1).is_none());
        assert_eq!(cache.get(&2), Some(20));
        assert_eq!(cache.get(&3), Some(30));
    }

    #[test]
    fn test_multi_level_cache_creation() {
        let cache: MultiLevelCache<u32, String> = MultiLevelCache::new(2, 3, 5);
        assert!(cache.get(&1).is_none());
    }

    #[test]
    fn test_multi_level_cache_insert_and_get() {
        let cache: MultiLevelCache<u32, u32> = MultiLevelCache::new(2, 2, 2);
        cache.insert(1, 10);
        assert_eq!(cache.get(&1), Some(10));
    }

    #[test]
    fn test_multi_level_cache_clear() {
        let cache: MultiLevelCache<u32, u32> = MultiLevelCache::new(2, 2, 2);
        cache.insert(1, 10);
        cache.insert(2, 20);
        cache.clear();

        assert!(cache.get(&1).is_none());
        assert!(cache.get(&2).is_none());
    }

    #[test]
    fn test_multi_level_cache_multiple_inserts() {
        let cache: MultiLevelCache<u32, u32> = MultiLevelCache::new(1, 1, 1);
        cache.insert(1, 10);
        cache.insert(2, 20);
        cache.insert(3, 30);

        assert_eq!(cache.get(&1), Some(10));
        assert_eq!(cache.get(&2), Some(20));
        assert_eq!(cache.get(&3), Some(30));
    }

    #[test]
    fn test_write_through_cache_creation() {
        let cache: WriteThroughCache<u32, String> = WriteThroughCache::new();
        assert_eq!(cache.size(), 0);
    }

    #[test]
    fn test_write_through_cache_write_and_read() {
        let cache: WriteThroughCache<u32, u32> = WriteThroughCache::new();
        cache.write(1, 10);
        assert_eq!(cache.read(&1), Some(10));
    }

    #[test]
    fn test_write_through_cache_multiple() {
        let cache: WriteThroughCache<u32, u32> = WriteThroughCache::new();
        cache.write(1, 10);
        cache.write(2, 20);
        cache.write(3, 30);

        assert_eq!(cache.size(), 3);
        assert_eq!(cache.read(&1), Some(10));
        assert_eq!(cache.read(&2), Some(20));
        assert_eq!(cache.read(&3), Some(30));
    }

    #[test]
    fn test_write_through_cache_overwrite() {
        let cache: WriteThroughCache<u32, u32> = WriteThroughCache::new();
        cache.write(1, 10);
        cache.write(1, 20);
        assert_eq!(cache.read(&1), Some(20));
    }

    #[test]
    fn test_write_through_cache_default() {
        let cache: WriteThroughCache<u32, u32> = WriteThroughCache::default();
        assert_eq!(cache.size(), 0);
    }

    #[test]
    fn test_write_through_cache_clone() {
        let cache: WriteThroughCache<u32, u32> = WriteThroughCache::new();
        cache.write(1, 10);

        let cloned = cache.clone();
        cloned.write(2, 20);

        assert_eq!(cache.size(), 2);
        assert_eq!(cloned.size(), 2);
    }

    #[test]
    #[should_panic(expected = "Cache capacity must be greater than 0")]
    fn test_lru_cache_zero_capacity() {
        let _cache: LruCache<u32, u32> = LruCache::new(0);
    }
}
