//! Cache file management, versioning, and metadata tracking.

use crate::{CacheError, Result};
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;

pub const CACHE_VERSION: u32 = 1;
pub const CACHE_MAGIC: &[u8; 4] = b"SCCH";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheEntry {
    pub id: String,
    pub frame_count: u32,
    pub fps: f32,
    pub version: u32,
    pub entry_size: u64,
    pub compressed: bool,
}

#[derive(Debug, Clone)]
pub struct CacheConfig {
    pub max_entries: usize,
    pub compress: bool,
    pub verify_checksum: bool,
}

impl Default for CacheConfig {
    fn default() -> Self {
        Self {
            max_entries: 1000,
            compress: true,
            verify_checksum: true,
        }
    }
}

pub struct CacheManager {
    entries: Arc<RwLock<HashMap<String, CacheEntry>>>,
    config: CacheConfig,
    access_count: Arc<RwLock<u64>>,
}

impl CacheManager {
    pub fn new(config: CacheConfig) -> Self {
        Self {
            entries: Arc::new(RwLock::new(HashMap::new())),
            config,
            access_count: Arc::new(RwLock::new(0)),
        }
    }

    pub fn register(&self, id: String, frame_count: u32, fps: f32) -> Result<()> {
        let mut entries = self.entries.write();

        if entries.len() >= self.config.max_entries {
            return Err(CacheError::Io("Cache is full".into()));
        }

        entries.insert(
            id,
            CacheEntry {
                id: id.clone(),
                frame_count,
                fps,
                version: CACHE_VERSION,
                entry_size: 0,
                compressed: self.config.compress,
            },
        );

        Ok(())
    }

    pub fn get(&self, id: &str) -> Result<CacheEntry> {
        let mut access_count = self.access_count.write();
        *access_count += 1;

        self.entries
            .read()
            .get(id)
            .cloned()
            .ok_or_else(|| CacheError::NotFound(id.to_string()))
    }

    pub fn update_size(&self, id: &str, size: u64) -> Result<()> {
        let mut entries = self.entries.write();
        if let Some(entry) = entries.get_mut(id) {
            entry.entry_size = size;
            Ok(())
        } else {
            Err(CacheError::NotFound(id.to_string()))
        }
    }

    pub fn exists(&self, id: &str) -> bool {
        self.entries.read().contains_key(id)
    }

    pub fn list_all(&self) -> Vec<CacheEntry> {
        self.entries.read().values().cloned().collect()
    }

    pub fn remove(&self, id: &str) -> Result<()> {
        let mut entries = self.entries.write();
        entries
            .remove(id)
            .ok_or_else(|| CacheError::NotFound(id.to_string()))?;
        Ok(())
    }

    pub fn clear(&self) {
        self.entries.write().clear();
        *self.access_count.write() = 0;
    }

    pub fn access_count(&self) -> u64 {
        *self.access_count.read()
    }

    pub fn total_size(&self) -> u64 {
        self.entries
            .read()
            .values()
            .map(|e| e.entry_size)
            .sum()
    }

    pub fn validate_version(&self, id: &str) -> Result<()> {
        let entry = self.get(id)?;
        if entry.version != CACHE_VERSION {
            return Err(CacheError::VersionMismatch {
                expected: CACHE_VERSION,
                found: entry.version,
            });
        }
        Ok(())
    }

    pub fn compact(&self) -> Result<()> {
        let mut entries = self.entries.write();
        entries.retain(|_, e| e.entry_size > 0);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_register_cache_entry() {
        let manager = CacheManager::new(CacheConfig::default());
        let result = manager.register("test_cache".into(), 300, 30.0);
        assert!(result.is_ok());
        assert!(manager.exists("test_cache"));
    }

    #[test]
    fn test_get_nonexistent_entry() {
        let manager = CacheManager::new(CacheConfig::default());
        let result = manager.get("nonexistent");
        assert!(result.is_err());
    }

    #[test]
    fn test_get_existing_entry() {
        let manager = CacheManager::new(CacheConfig::default());
        manager.register("test".into(), 100, 24.0).unwrap();
        let entry = manager.get("test").unwrap();
        assert_eq!(entry.frame_count, 100);
        assert_eq!(entry.fps, 24.0);
        assert_eq!(entry.version, CACHE_VERSION);
    }

    #[test]
    fn test_update_size() {
        let manager = CacheManager::new(CacheConfig::default());
        manager.register("test".into(), 100, 24.0).unwrap();
        let result = manager.update_size("test", 1024 * 1024);
        assert!(result.is_ok());
        let entry = manager.get("test").unwrap();
        assert_eq!(entry.entry_size, 1024 * 1024);
    }

    #[test]
    fn test_remove_entry() {
        let manager = CacheManager::new(CacheConfig::default());
        manager.register("test".into(), 100, 24.0).unwrap();
        assert!(manager.exists("test"));
        manager.remove("test").unwrap();
        assert!(!manager.exists("test"));
    }

    #[test]
    fn test_remove_nonexistent_entry() {
        let manager = CacheManager::new(CacheConfig::default());
        let result = manager.remove("nonexistent");
        assert!(result.is_err());
    }

    #[test]
    fn test_list_all_entries() {
        let manager = CacheManager::new(CacheConfig::default());
        manager.register("cache1".into(), 100, 24.0).unwrap();
        manager.register("cache2".into(), 200, 30.0).unwrap();
        let all = manager.list_all();
        assert_eq!(all.len(), 2);
    }

    #[test]
    fn test_clear_all() {
        let manager = CacheManager::new(CacheConfig::default());
        manager.register("cache1".into(), 100, 24.0).unwrap();
        manager.register("cache2".into(), 200, 30.0).unwrap();
        manager.clear();
        assert_eq!(manager.list_all().len(), 0);
    }

    #[test]
    fn test_access_count() {
        let manager = CacheManager::new(CacheConfig::default());
        manager.register("test".into(), 100, 24.0).unwrap();
        let initial = manager.access_count();
        manager.get("test").unwrap();
        manager.get("test").unwrap();
        let final_count = manager.access_count();
        assert_eq!(final_count - initial, 2);
    }

    #[test]
    fn test_total_size() {
        let manager = CacheManager::new(CacheConfig::default());
        manager.register("cache1".into(), 100, 24.0).unwrap();
        manager.register("cache2".into(), 200, 30.0).unwrap();
        manager.update_size("cache1", 512).unwrap();
        manager.update_size("cache2", 1024).unwrap();
        assert_eq!(manager.total_size(), 1536);
    }

    #[test]
    fn test_max_entries_limit() {
        let config = CacheConfig {
            max_entries: 2,
            ..Default::default()
        };
        let manager = CacheManager::new(config);
        manager.register("cache1".into(), 100, 24.0).unwrap();
        manager.register("cache2".into(), 200, 30.0).unwrap();
        let result = manager.register("cache3".into(), 300, 30.0);
        assert!(result.is_err());
    }

    #[test]
    fn test_version_validation() {
        let manager = CacheManager::new(CacheConfig::default());
        manager.register("test".into(), 100, 24.0).unwrap();
        let result = manager.validate_version("test");
        assert!(result.is_ok());
    }

    #[test]
    fn test_version_mismatch() {
        let manager = CacheManager::new(CacheConfig::default());
        manager.register("test".into(), 100, 24.0).unwrap();
        let mut entries = manager.entries.write();
        if let Some(entry) = entries.get_mut("test") {
            entry.version = 999;
        }
        drop(entries);
        let result = manager.validate_version("test");
        assert!(result.is_err());
    }

    #[test]
    fn test_compact_removes_empty_entries() {
        let manager = CacheManager::new(CacheConfig::default());
        manager.register("cache1".into(), 100, 24.0).unwrap();
        manager.register("cache2".into(), 200, 30.0).unwrap();
        manager.update_size("cache1", 0).unwrap();
        manager.compact().unwrap();
        assert_eq!(manager.list_all().len(), 1);
    }

    #[test]
    fn test_config_compression_flag() {
        let config = CacheConfig {
            compress: true,
            ..Default::default()
        };
        let manager = CacheManager::new(config);
        manager.register("test".into(), 100, 24.0).unwrap();
        let entry = manager.get("test").unwrap();
        assert!(entry.compressed);
    }

    #[test]
    fn test_concurrent_access() {
        let manager = Arc::new(CacheManager::new(CacheConfig::default()));
        manager.register("test".into(), 100, 24.0).unwrap();

        let handles: Vec<_> = (0..10)
            .map(|_| {
                let m = manager.clone();
                std::thread::spawn(move || {
                    for _ in 0..10 {
                        let _ = m.get("test");
                    }
                })
            })
            .collect();

        for h in handles {
            h.join().unwrap();
        }

        assert_eq!(manager.access_count(), 100);
    }
}
