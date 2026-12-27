//! KORE Studio caching system: multi-layer cache management with distribution and invalidation.
//!
//! This crate provides a comprehensive caching solution with four main modules:
//!
//! * [`memory`] - Fast in-memory caching with LRU eviction policy
//! * [`disk`] - Persistent disk-based caching with size management
//! * [`distribution`] - Distributed caching for multi-instance coordination
//! * [`invalidation`] - Cache invalidation strategies and event propagation

pub mod disk;
pub mod distribution;
pub mod invalidation;
pub mod memory;

pub use disk::{DiskCache, DiskCacheConfig, DiskCacheError};
pub use distribution::{DistributedCache, DistributedCacheConfig, DistributionError};
pub use invalidation::{InvalidationEvent, InvalidationStrategy, InvalidationTrigger};
pub use memory::{MemoryCache, MemoryCacheConfig, MemoryCacheStats};

/// A unified cache key type
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CacheKey {
    pub namespace: String,
    pub key: String,
}

impl CacheKey {
    pub fn new(namespace: impl Into<String>, key: impl Into<String>) -> Self {
        Self {
            namespace: namespace.into(),
            key: key.into(),
        }
    }
}

/// Cache value with metadata
#[derive(Debug, Clone)]
pub struct CacheValue {
    pub data: Vec<u8>,
    pub metadata: CacheMetadata,
}

/// Metadata about a cached item
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct CacheMetadata {
    pub created_at: i64,
    pub accessed_at: i64,
    pub size_bytes: usize,
    pub content_hash: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cache_key_creation() {
        let key = CacheKey::new("assets", "model.fbx");
        assert_eq!(key.namespace, "assets");
        assert_eq!(key.key, "model.fbx");
    }

    #[test]
    fn test_cache_key_equality() {
        let key1 = CacheKey::new("assets", "model.fbx");
        let key2 = CacheKey::new("assets", "model.fbx");
        assert_eq!(key1, key2);
    }

    #[test]
    fn test_cache_key_inequality() {
        let key1 = CacheKey::new("assets", "model1.fbx");
        let key2 = CacheKey::new("assets", "model2.fbx");
        assert_ne!(key1, key2);
    }

    #[test]
    fn test_cache_metadata_serialization() {
        let metadata = CacheMetadata {
            created_at: 1000,
            accessed_at: 2000,
            size_bytes: 1024,
            content_hash: "abc123".to_string(),
        };
        let json = serde_json::to_string(&metadata).unwrap();
        let deserialized: CacheMetadata = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.created_at, metadata.created_at);
    }
}
