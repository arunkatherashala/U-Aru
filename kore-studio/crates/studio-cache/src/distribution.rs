//! Distributed cache management for multi-instance coordination

use crate::{CacheKey, CacheValue};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use thiserror::Error;
use tokio::sync::RwLock;
use uuid::Uuid;

#[derive(Error, Debug)]
pub enum DistributionError {
    #[error("Node not found: {0}")]
    NodeNotFound(String),

    #[error("Failed to sync with node: {0}")]
    SyncFailed(String),

    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
}

/// Configuration for distributed cache
#[derive(Debug, Clone)]
pub struct DistributedCacheConfig {
    /// Node ID for this instance
    pub node_id: String,
    /// Maximum replicas per key
    pub replication_factor: usize,
    /// Sync interval in seconds
    pub sync_interval_secs: u64,
}

impl Default for DistributedCacheConfig {
    fn default() -> Self {
        Self {
            node_id: Uuid::new_v4().to_string(),
            replication_factor: 3,
            sync_interval_secs: 30,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplicatedKey {
    pub key: CacheKey,
    pub replicas: Vec<String>, // node IDs
    pub version: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncMessage {
    pub from_node: String,
    pub timestamp: i64,
    pub keys: Vec<ReplicatedKey>,
}

/// Distributed cache manager
pub struct DistributedCache {
    config: DistributedCacheConfig,
    // Map of key -> replicated metadata
    replicas: Arc<RwLock<HashMap<CacheKey, ReplicatedKey>>>,
    // Map of node_id -> last sync timestamp
    peer_states: Arc<RwLock<HashMap<String, i64>>>,
    // Local node state version
    state_version: Arc<RwLock<u64>>,
}

impl DistributedCache {
    pub fn new(config: DistributedCacheConfig) -> Self {
        Self {
            config,
            replicas: Arc::new(RwLock::new(HashMap::new())),
            peer_states: Arc::new(RwLock::new(HashMap::new())),
            state_version: Arc::new(RwLock::new(0)),
        }
    }

    pub fn node_id(&self) -> &str {
        &self.config.node_id
    }

    pub async fn register_key(&self, key: CacheKey, replicas: Vec<String>) -> Result<(), DistributionError> {
        let mut reps = self.replicas.write().await;
        let version = {
            let mut v = self.state_version.write().await;
            *v += 1;
            *v
        };

        reps.insert(
            key.clone(),
            ReplicatedKey {
                key,
                replicas,
                version,
            },
        );

        Ok(())
    }

    pub async fn get_replicas(&self, key: &CacheKey) -> Result<Vec<String>, DistributionError> {
        let reps = self.replicas.read().await;

        match reps.get(key) {
            Some(rep_key) => Ok(rep_key.replicas.clone()),
            None => Err(DistributionError::NodeNotFound(format!("No replicas for key: {:?}", key))),
        }
    }

    pub async fn sync_with_peer(&self, peer_id: &str) -> Result<(), DistributionError> {
        let mut states = self.peer_states.write().await;
        let now = chrono::Local::now().timestamp();
        states.insert(peer_id.to_string(), now);
        Ok(())
    }

    pub async fn get_state_version(&self) -> u64 {
        *self.state_version.read().await
    }

    pub async fn get_peer_states(&self) -> HashMap<String, i64> {
        self.peer_states.read().await.clone()
    }

    pub async fn create_sync_message(&self) -> SyncMessage {
        let reps = self.replicas.read().await;
        let keys = reps.values().cloned().collect();

        SyncMessage {
            from_node: self.config.node_id.clone(),
            timestamp: chrono::Local::now().timestamp(),
            keys,
        }
    }

    pub async fn apply_sync_message(&self, message: SyncMessage) -> Result<(), DistributionError> {
        let mut reps = self.replicas.write().await;

        for key in message.keys {
            reps.insert(key.key, key);
        }

        self.sync_with_peer(&message.from_node).await?;
        Ok(())
    }

    pub async fn list_keys(&self) -> Vec<CacheKey> {
        let reps = self.replicas.read().await;
        reps.keys().cloned().collect()
    }

    pub async fn remove_key(&self, key: &CacheKey) -> Result<(), DistributionError> {
        let mut reps = self.replicas.write().await;
        reps.remove(key);
        Ok(())
    }

    pub async fn replica_count(&self) -> usize {
        self.replicas.read().await.len()
    }
}

impl Clone for DistributedCache {
    fn clone(&self) -> Self {
        Self {
            config: self.config.clone(),
            replicas: Arc::clone(&self.replicas),
            peer_states: Arc::clone(&self.peer_states),
            state_version: Arc::clone(&self.state_version),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_distributed_cache_creation() {
        let config = DistributedCacheConfig::default();
        let cache = DistributedCache::new(config);
        assert!(!cache.node_id().is_empty());
    }

    #[tokio::test]
    async fn test_distributed_cache_register_key() {
        let config = DistributedCacheConfig::default();
        let cache = DistributedCache::new(config);

        let key = CacheKey::new("assets", "model.fbx");
        let replicas = vec!["node1".to_string(), "node2".to_string(), "node3".to_string()];

        cache.register_key(key.clone(), replicas).await.unwrap();

        let retrieved = cache.get_replicas(&key).await.unwrap();
        assert_eq!(retrieved.len(), 3);
    }

    #[tokio::test]
    async fn test_distributed_cache_get_replicas() {
        let config = DistributedCacheConfig::default();
        let cache = DistributedCache::new(config);

        let key = CacheKey::new("assets", "model.fbx");
        let replicas = vec!["node1".to_string(), "node2".to_string()];

        cache.register_key(key.clone(), replicas.clone()).await.unwrap();

        let retrieved = cache.get_replicas(&key).await.unwrap();
        assert_eq!(retrieved, replicas);
    }

    #[tokio::test]
    async fn test_distributed_cache_nonexistent_key() {
        let config = DistributedCacheConfig::default();
        let cache = DistributedCache::new(config);

        let key = CacheKey::new("assets", "nonexistent");
        let result = cache.get_replicas(&key).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_distributed_cache_sync_with_peer() {
        let config = DistributedCacheConfig::default();
        let cache = DistributedCache::new(config);

        cache.sync_with_peer("node1").await.unwrap();

        let states = cache.get_peer_states().await;
        assert!(states.contains_key("node1"));
    }

    #[tokio::test]
    async fn test_distributed_cache_state_version() {
        let config = DistributedCacheConfig::default();
        let cache = DistributedCache::new(config);

        let version1 = cache.get_state_version().await;
        assert_eq!(version1, 0);

        let key = CacheKey::new("assets", "model1.fbx");
        cache.register_key(key, vec!["node1".to_string()]).await.unwrap();

        let version2 = cache.get_state_version().await;
        assert!(version2 > version1);
    }

    #[tokio::test]
    async fn test_distributed_cache_create_sync_message() {
        let config = DistributedCacheConfig::default();
        let cache = DistributedCache::new(config);

        let key1 = CacheKey::new("assets", "model1.fbx");
        let key2 = CacheKey::new("assets", "model2.fbx");

        cache.register_key(key1, vec!["node1".to_string()]).await.unwrap();
        cache.register_key(key2, vec!["node2".to_string()]).await.unwrap();

        let message = cache.create_sync_message().await;
        assert_eq!(message.keys.len(), 2);
        assert_eq!(message.from_node, cache.node_id());
    }

    #[tokio::test]
    async fn test_distributed_cache_apply_sync_message() {
        let config1 = DistributedCacheConfig::default();
        let cache1 = DistributedCache::new(config1);

        let mut config2 = DistributedCacheConfig::default();
        config2.node_id = "node2".to_string();
        let cache2 = DistributedCache::new(config2);

        // Cache1 has some keys
        let key1 = CacheKey::new("assets", "model1.fbx");
        cache1.register_key(key1.clone(), vec!["node1".to_string()]).await.unwrap();

        // Create sync message from cache1
        let message = cache1.create_sync_message().await;

        // Apply to cache2
        cache2.apply_sync_message(message).await.unwrap();

        // Verify cache2 has the same keys
        let keys = cache2.list_keys().await;
        assert_eq!(keys.len(), 1);
        assert_eq!(keys[0], key1);
    }

    #[tokio::test]
    async fn test_distributed_cache_list_keys() {
        let config = DistributedCacheConfig::default();
        let cache = DistributedCache::new(config);

        for i in 0..5 {
            let key = CacheKey::new("assets", format!("model{}.fbx", i));
            cache.register_key(key, vec!["node1".to_string()]).await.unwrap();
        }

        let keys = cache.list_keys().await;
        assert_eq!(keys.len(), 5);
    }

    #[tokio::test]
    async fn test_distributed_cache_remove_key() {
        let config = DistributedCacheConfig::default();
        let cache = DistributedCache::new(config);

        let key = CacheKey::new("assets", "model.fbx");
        cache.register_key(key.clone(), vec!["node1".to_string()]).await.unwrap();

        assert_eq!(cache.replica_count().await, 1);

        cache.remove_key(&key).await.unwrap();
        assert_eq!(cache.replica_count().await, 0);
    }

    #[tokio::test]
    async fn test_distributed_cache_replica_count() {
        let config = DistributedCacheConfig::default();
        let cache = DistributedCache::new(config);

        for i in 0..10 {
            let key = CacheKey::new("assets", format!("model{}.fbx", i));
            cache.register_key(key, vec!["node1".to_string()]).await.unwrap();
        }

        assert_eq!(cache.replica_count().await, 10);
    }

    #[tokio::test]
    async fn test_distributed_cache_clone() {
        let config = DistributedCacheConfig::default();
        let cache = DistributedCache::new(config);

        let key = CacheKey::new("assets", "model.fbx");
        cache.register_key(key.clone(), vec!["node1".to_string()]).await.unwrap();

        let cloned = cache.clone();

        let replicas = cloned.get_replicas(&key).await.unwrap();
        assert_eq!(replicas.len(), 1);
    }

    #[tokio::test]
    async fn test_distributed_cache_multiple_registrations() {
        let config = DistributedCacheConfig::default();
        let cache = DistributedCache::new(config);

        let key = CacheKey::new("assets", "model.fbx");

        // First registration
        cache.register_key(key.clone(), vec!["node1".to_string()]).await.unwrap();

        // Second registration (should update)
        cache.register_key(key.clone(), vec!["node2".to_string(), "node3".to_string()]).await.unwrap();

        let replicas = cache.get_replicas(&key).await.unwrap();
        assert_eq!(replicas.len(), 2);
    }

    #[test]
    fn test_distributed_cache_config_defaults() {
        let config = DistributedCacheConfig::default();
        assert_eq!(config.replication_factor, 3);
        assert_eq!(config.sync_interval_secs, 30);
        assert!(!config.node_id.is_empty());
    }

    #[test]
    fn test_sync_message_serialization() {
        let key = CacheKey::new("test", "key1");
        let replicated = ReplicatedKey {
            key,
            replicas: vec!["node1".to_string()],
            version: 1,
        };

        let message = SyncMessage {
            from_node: "node0".to_string(),
            timestamp: chrono::Local::now().timestamp(),
            keys: vec![replicated],
        };

        let json = serde_json::to_string(&message).unwrap();
        let deserialized: SyncMessage = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.from_node, "node0");
    }

    #[tokio::test]
    async fn test_distributed_cache_concurrent_access() {
        let config = DistributedCacheConfig::default();
        let cache = DistributedCache::new(config);

        let handles: Vec<_> = (0..10)
            .map(|i| {
                let cache = cache.clone();
                tokio::spawn(async move {
                    let key = CacheKey::new("assets", format!("model{}.fbx", i));
                    cache.register_key(key, vec!["node1".to_string()]).await.unwrap();
                })
            })
            .collect();

        for handle in handles {
            handle.await.unwrap();
        }

        assert_eq!(cache.replica_count().await, 10);
    }
}
