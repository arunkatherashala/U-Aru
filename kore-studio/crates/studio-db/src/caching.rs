use std::collections::HashMap;
use parking_lot::RwLock;
use std::sync::Arc;
use chrono::{DateTime, Duration, Utc};

#[derive(Clone)]
pub struct CacheEntry<T: Clone> { pub value: T, pub created_at: DateTime<Utc>, pub ttl: Duration, }

impl<T: Clone> CacheEntry<T> {
    pub fn new(value: T, ttl_secs: i64) -> Self { CacheEntry { value, created_at: Utc::now(), ttl: Duration::seconds(ttl_secs), } }
    pub fn is_expired(&self) -> bool { Utc::now() > self.created_at + self.ttl }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CachePolicy { NoCache, WriteThrough, WriteBack, }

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
        if cache.len() >= self.max_entries && !cache.contains_key(&key) {
            if let Some((oldest_key, _)) = cache.iter().min_by_key(|(_, entry)| entry.created_at).map(|(k, v)| (k.clone(), v.clone())) {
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

    pub fn invalidate(&self, key: &str) -> bool { self.cache.write().remove(key).is_some() }
    pub fn invalidate_all(&self) { self.cache.write().clear(); }
    pub fn size(&self) -> usize { self.cache.read().len() }
    pub fn policy(&self) -> CachePolicy { self.policy }
    pub fn set_policy(&mut self, policy: CachePolicy) { self.policy = policy; }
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

pub struct DocumentCache {
    cache: Arc<RwLock<HashMap<String, CacheEntry<serde_json::Value>>>>,
}

impl DocumentCache {
    pub fn new() -> Self { DocumentCache { cache: Arc::new(RwLock::new(HashMap::new())), } }
    pub fn cache_document(&self, id: impl Into<String>, data: serde_json::Value, ttl_secs: i64) {
        let id = id.into();
        self.cache.write().insert(id, CacheEntry::new(data, ttl_secs));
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

    pub fn invalidate_document(&self, id: &str) -> bool { self.cache.write().remove(id).is_some() }
    pub fn invalidate_all_documents(&self) { self.cache.write().clear(); }
    pub fn size(&self) -> usize { self.cache.read().len() }
}

impl Default for DocumentCache {
    fn default() -> Self { Self::new() }
}

impl Clone for DocumentCache {
    fn clone(&self) -> Self { DocumentCache { cache: Arc::clone(&self.cache), } }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn test_entry_new() { let e = CacheEntry::new(serde_json::json!({"k": "v"}), 60); assert!(!e.is_expired()); }
    #[test] fn test_entry_expired() { let e = CacheEntry { value: serde_json::json!({"k": "v"}), created_at: Utc::now() - Duration::seconds(100), ttl: Duration::seconds(60), }; assert!(e.is_expired()); }
    #[test] fn test_query_set_get() { let c = QueryCache::new(CachePolicy::WriteThrough, 100); let v = serde_json::json!({"data": "test"}); c.set("key1", v.clone(), 60); assert_eq!(c.get("key1"), Some(v)); }
    #[test] fn test_query_get_none() { let c = QueryCache::new(CachePolicy::WriteThrough, 100); assert!(c.get("none").is_none()); }
    #[test] fn test_query_invalidate() { let c = QueryCache::new(CachePolicy::WriteThrough, 100); c.set("key1", serde_json::json!({"data": "test"}), 60); assert!(c.invalidate("key1")); assert!(c.get("key1").is_none()); }
    #[test] fn test_query_invalidate_all() { let c = QueryCache::new(CachePolicy::WriteThrough, 100); c.set("k1", serde_json::json!({"d": "t1"}), 60); c.set("k2", serde_json::json!({"d": "t2"}), 60); assert_eq!(c.size(), 2); c.invalidate_all(); assert_eq!(c.size(), 0); }
    #[test] fn test_query_policy() { let c = QueryCache::new(CachePolicy::WriteBack, 100); assert_eq!(c.policy(), CachePolicy::WriteBack); }
    #[test] fn test_query_clone() { let c1 = QueryCache::new(CachePolicy::WriteThrough, 100); c1.set("k1", serde_json::json!({"d": "t"}), 60); let c2 = c1.clone(); assert!(c2.get("k1").is_some()); }
    #[test] fn test_doc_cache_new() { let c = DocumentCache::new(); assert_eq!(c.size(), 0); }
    #[test] fn test_doc_cache_doc() { let c = DocumentCache::new(); let d = serde_json::json!({"name": "test"}); c.cache_document("d1", d.clone(), 60); assert_eq!(c.get_cached("d1"), Some(d)); }
    #[test] fn test_doc_cache_none() { let c = DocumentCache::new(); assert!(c.get_cached("none").is_none()); }
    #[test] fn test_doc_invalidate() { let c = DocumentCache::new(); c.cache_document("d1", serde_json::json!({"name": "test"}), 60); assert!(c.invalidate_document("d1")); assert!(c.get_cached("d1").is_none()); }
    #[test] fn test_doc_invalidate_all() { let c = DocumentCache::new(); c.cache_document("d1", serde_json::json!({"n": "t1"}), 60); c.cache_document("d2", serde_json::json!({"n": "t2"}), 60); assert_eq!(c.size(), 2); c.invalidate_all_documents(); assert_eq!(c.size(), 0); }
    #[test] fn test_doc_clone() { let c1 = DocumentCache::new(); c1.cache_document("d1", serde_json::json!({"n": "test"}), 60); let c2 = c1.clone(); assert!(c2.get_cached("d1").is_some()); }
    #[test] fn test_policy_variations() { let _c1 = QueryCache::new(CachePolicy::NoCache, 100); let _c2 = QueryCache::new(CachePolicy::WriteThrough, 100); let _c3 = QueryCache::new(CachePolicy::WriteBack, 100); }
    #[test] fn test_max_entries_limit() { let c = QueryCache::new(CachePolicy::WriteThrough, 2); c.set("k1", serde_json::json!({"d": "t1"}), 60); c.set("k2", serde_json::json!({"d": "t2"}), 60); c.set("k3", serde_json::json!({"d": "t3"}), 60); assert_eq!(c.size(), 2); }
    #[test] fn test_cache_multiple() { let c = QueryCache::new(CachePolicy::WriteThrough, 100); for i in 0..10 { c.set(format!("k{}", i), serde_json::json!({"n": i}), 60); } assert_eq!(c.size(), 10); }
}
