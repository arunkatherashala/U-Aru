//! Caching layer for database operations
use std::collections::HashMap;
use parking_lot::RwLock;
use std::sync::Arc;
use chrono::{DateTime, Duration, Utc};

/// Cache entry with TTL
#[derive(Clone)]
pub struct CacheEntry<T: Clone> {
    pub value: T,
    pub created_at: DateTime<Utc>,
    pub ttl: Duration,
}

impl<T: Clone> CacheEntry<T> {
    pub fn new(value: T, ttl_secs: i64) -> Self {
        CacheEntry {
            value,
            created_at: Utc::now(),
            ttl: Duration::seconds(ttl_secs),
        }
    }

    pub fn is_expired(&self) -> bool {
        Utc::now() > self.created_at + self.ttl
    }
}

/// Cache policy
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CachePolicy {
    NoCache,
    WriteThrough,
    WriteBack,
}

/// Query cache for caching query results
pub struct QueryCache {
    cache: Arc<RwLock<HashMap<String, CacheEntry<serde_json::Value>>>>,
    policy: CachePolicy,
    max_entries: usize,
}

impl QueryCache {
    pub fn new(policy: CachePolicy, max_entries: usize) -> Self {
        QueryCache {
            cache: Arc::new(RwLock::new(HashMap::new())),
            policy,
            max_entries,
        }
    }

    pub fn set(&self, key: impl Into<String>, value: serde_json::Value, ttl_secs: i64) {
        let key = key.into();
        let mut cache = self.cache.write();

        // Evict oldest entry if at capacity
        if cache.len() >= self.max_entries && !cache.contains_key(&key) {
            if let Some((oldest_key, _)) = cache
                .iter()
                .min_by_key(|(_, entry)| entry.created_at)
                .map(|(k, v)| (k.clone(), v.clone()))
            {
                cache.remove(&oldest_key);
            }
        }

        cache.insert(key, CacheEntry::new(value, ttl_secs));
    }

    pub fn get(&self, key: &str) -> Option<serde_json::Value> {
        let mut cache = self.cache.write();

        if let Some(entry) = cache.get(key) {
            if entry.is_expired() {
                cache.remove(key);
                None
            } else {
                Some(entry.value.clone())
            }
        } else {
            None
        }
    }

    pub fn invalidate(&self, key: &str) -> bool {
        self.cache.write().remove(key).is_some()
    }

    pub fn invalidate_all(&self) {
        self.cache.write().clear();
    }

    pub fn size(&self) -> usize {
        self.cache.read().len()
    }

    pub fn policy(&self) -> CachePolicy {
        self.policy
    }

    pub fn set_policy(&mut self, policy: CachePolicy) {
        self.policy = policy;
    }
}

impl Clone for QueryCache {
    fn clone(&self) -> Self {
        QueryCache {
            cache: Arc::clone(&self.cache),
            policy: self.policy,
            max_entries: self.max_entries,
        }
    }
}

/// Document cache for frequently accessed documents
pub struct DocumentCache {
    cache: Arc<RwLock<HashMap<String, CacheEntry<serde_json::Value>>>>,
}

impl DocumentCache {
    pub fn new() -> Self {
        DocumentCache {
            cache: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub fn cache_document(&self, id: impl Into<String>, data: serde_json::Value, ttl_secs: i64) {
        let id = id.into();
        self.cache
            .write()
            .insert(id, CacheEntry::new(data, ttl_secs));
    }

    pub fn get_cached(&self, id: &str) -> Option<serde_json::Value> {
        let mut cache = self.cache.write();

        if let Some(entry) = cache.get(id) {
            if entry.is_expired() {
                cache.remove(id);
                None
            } else {
                Some(entry.value.clone())
            }
        } else {
            None
        }
    }

    pub fn invalidate_document(&self, id: &str) -> bool {
        self.cache.write().remove(id).is_some()
    }

    pub fn invalidate_all_documents(&self) {
        self.cache.write().clear();
    }

    pub fn size(&self) -> usize {
        self.cache.read().len()
    }
}

impl Default for DocumentCache {
    fn default() -> Self {
        Self::new()
    }
}

impl Clone for DocumentCache {
    fn clone(&self) -> Self {
        DocumentCache {
            cache: Arc::clone(&self.cache),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cache_entry_new() {
        let entry = CacheEntry::new(serde_json::json!({"key": "value"}), 60);
        assert!(!entry.is_expired());
    }

    #[test]
    fn test_cache_entry_expired() {
        let entry = CacheEntry {
            value: serde_json::json!({"key": "value"}),
            created_at: Utc::now() - Duration::seconds(100),
            ttl: Duration::seconds(60),
        };
        assert!(entry.is_expired());
    }

    #[test]
    fn test_query_cache_set_and_get() {
        let cache = QueryCache::new(CachePolicy::WriteThrough, 100);
        let value = serde_json::json!({"data": "test"});
        cache.set("key1", value.clone(), 60);

        let retrieved = cache.get("key1");
        assert!(retrieved.is_some());
        assert_eq!(retrieved.unwrap(), value);
    }

    #[test]
    fn test_query_cache_get_nonexistent() {
        let cache = QueryCache::new(CachePolicy::WriteThrough, 100);
        let retrieved = cache.get("nonexistent");
        assert!(retrieved.is_none());
    }

    #[test]
    fn test_query_cache_invalidate() {
        let cache = QueryCache::new(CachePolicy::WriteThrough, 100);
        cache.set("key1", serde_json::json!({"data": "test"}), 60);

        let invalidated = cache.invalidate("key1");
        assert!(invalidated);
        assert!(cache.get("key1").is_none());
    }

    #[test]
    fn test_query_cache_invalidate_nonexistent() {
        let cache = QueryCache::new(CachePolicy::WriteThrough, 100);
        let invalidated = cache.invalidate("nonexistent");
        assert!(!invalidated);
    }

    #[test]
    fn test_query_cache_invalidate_all() {
        let cache = QueryCache::new(CachePolicy::WriteThrough, 100);
        cache.set("key1", serde_json::json!({"data": "test1"}), 60);
        cache.set("key2", serde_json::json!({"data": "test2"}), 60);

        assert_eq!(cache.size(), 2);
        cache.invalidate_all();
        assert_eq!(cache.size(), 0);
    }

    #[test]
    fn test_query_cache_size() {
        let cache = QueryCache::new(CachePolicy::WriteThrough, 100);
        assert_eq!(cache.size(), 0);

        cache.set("key1", serde_json::json!({"data": "test1"}), 60);
        assert_eq!(cache.size(), 1);

        cache.set("key2", serde_json::json!({"data": "test2"}), 60);
        assert_eq!(cache.size(), 2);
    }

    #[test]
    fn test_query_cache_policy() {
        let cache = QueryCache::new(CachePolicy::WriteBack, 100);
        assert_eq!(cache.policy(), CachePolicy::WriteBack);
    }

    #[test]
    fn test_query_cache_max_entries_eviction() {
        let cache = QueryCache::new(CachePolicy::WriteThrough, 2);
        cache.set("key1", serde_json::json!({"data": "test1"}), 60);
        cache.set("key2", serde_json::json!({"data": "test2"}), 60);

        // Adding a third key should evict the oldest
        cache.set("key3", serde_json::json!({"data": "test3"}), 60);
        assert_eq!(cache.size(), 2);
    }

    #[test]
    fn test_query_cache_clone() {
        let cache1 = QueryCache::new(CachePolicy::WriteThrough, 100);
        cache1.set("key1", serde_json::json!({"data": "test"}), 60);

        let cache2 = cache1.clone();
        let retrieved = cache2.get("key1");
        assert!(retrieved.is_some());
    }

    #[test]
    fn test_document_cache_new() {
        let cache = DocumentCache::new();
        assert_eq!(cache.size(), 0);
    }

    #[test]
    fn test_document_cache_document() {
        let cache = DocumentCache::new();
        let data = serde_json::json!({"name": "test"});
        cache.cache_document("doc1", data.clone(), 60);

        let retrieved = cache.get_cached("doc1");
        assert!(retrieved.is_some());
        assert_eq!(retrieved.unwrap(), data);
    }

    #[test]
    fn test_document_cache_get_nonexistent() {
        let cache = DocumentCache::new();
        let retrieved = cache.get_cached("nonexistent");
        assert!(retrieved.is_none());
    }

    #[test]
    fn test_document_cache_invalidate() {
        let cache = DocumentCache::new();
        cache.cache_document("doc1", serde_json::json!({"name": "test"}), 60);

        let invalidated = cache.invalidate_document("doc1");
        assert!(invalidated);
        assert!(cache.get_cached("doc1").is_none());
    }

    #[test]
    fn test_document_cache_invalidate_nonexistent() {
        let cache = DocumentCache::new();
        let invalidated = cache.invalidate_document("nonexistent");
        assert!(!invalidated);
    }

    #[test]
    fn test_document_cache_invalidate_all() {
        let cache = DocumentCache::new();
        cache.cache_document("doc1", serde_json::json!({"name": "test1"}), 60);
        cache.cache_document("doc2", serde_json::json!({"name": "test2"}), 60);

        assert_eq!(cache.size(), 2);
        cache.invalidate_all_documents();
        assert_eq!(cache.size(), 0);
    }

    #[test]
    fn test_document_cache_size() {
        let cache = DocumentCache::new();
        assert_eq!(cache.size(), 0);

        cache.cache_document("doc1", serde_json::json!({"name": "test1"}), 60);
        assert_eq!(cache.size(), 1);

        cache.cache_document("doc2", serde_json::json!({"name": "test2"}), 60);
        assert_eq!(cache.size(), 2);
    }

    #[test]
    fn test_document_cache_clone() {
        let cache1 = DocumentCache::new();
        cache1.cache_document("doc1", serde_json::json!({"name": "test"}), 60);

        let cache2 = cache1.clone();
        let retrieved = cache2.get_cached("doc1");
        assert!(retrieved.is_some());
    }

    #[test]
    fn test_cache_policy_no_cache() {
        let cache = QueryCache::new(CachePolicy::NoCache, 100);
        assert_eq!(cache.policy(), CachePolicy::NoCache);
    }

    #[test]
    fn test_cache_entry_value() {
        let value = serde_json::json!({"test": "data"});
        let entry = CacheEntry::new(value.clone(), 60);
        assert_eq!(entry.value, value);
    }
}
