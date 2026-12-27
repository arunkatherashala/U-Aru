//! Disk-based cache with persistent storage

use crate::{CacheKey, CacheMetadata, CacheValue};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use thiserror::Error;

#[derive(Error, Debug)]
pub enum DiskCacheError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    #[error("Invalid cache path")]
    InvalidPath,

    #[error("Cache corrupted")]
    CacheCorrupted,
}

/// Configuration for the disk cache
#[derive(Debug, Clone)]
pub struct DiskCacheConfig {
    /// Base directory for cache storage
    pub cache_dir: PathBuf,
    /// Maximum cache size in bytes
    pub max_size: u64,
}

impl DiskCacheConfig {
    pub fn new(cache_dir: impl AsRef<Path>) -> Self {
        Self {
            cache_dir: cache_dir.as_ref().to_path_buf(),
            max_size: 1024 * 1024 * 1024, // 1 GB default
        }
    }
}

#[derive(Serialize, Deserialize)]
struct CacheEntry {
    key: CacheKey,
    data: Vec<u8>,
    metadata: CacheMetadata,
}

/// Disk-based cache with persistent storage
pub struct DiskCache {
    config: DiskCacheConfig,
}

impl DiskCache {
    pub fn new(config: DiskCacheConfig) -> Result<Self, DiskCacheError> {
        fs::create_dir_all(&config.cache_dir)?;
        Ok(Self { config })
    }

    fn get_cache_file(&self, key: &CacheKey) -> Result<PathBuf, DiskCacheError> {
        let namespace_dir = self.config.cache_dir.join(&key.namespace);
        fs::create_dir_all(&namespace_dir)?;

        let filename = format!("{}.cache", hex::encode(&key.key));
        Ok(namespace_dir.join(filename))
    }

    pub fn get(&self, key: &CacheKey) -> Result<Option<CacheValue>, DiskCacheError> {
        let path = self.get_cache_file(key)?;

        if !path.exists() {
            return Ok(None);
        }

        let data = fs::read(&path)?;
        let entry: CacheEntry = serde_json::from_slice(&data)?;

        Ok(Some(CacheValue {
            data: entry.data,
            metadata: entry.metadata,
        }))
    }

    pub fn insert(&self, key: CacheKey, value: CacheValue) -> Result<(), DiskCacheError> {
        let path = self.get_cache_file(&key)?;

        let entry = CacheEntry {
            key,
            data: value.data,
            metadata: value.metadata,
        };

        let serialized = serde_json::to_vec(&entry)?;
        fs::write(&path, serialized)?;

        // Check if we need to prune
        self.prune_if_needed()?;

        Ok(())
    }

    pub fn remove(&self, key: &CacheKey) -> Result<Option<CacheValue>, DiskCacheError> {
        let path = self.get_cache_file(key)?;

        if !path.exists() {
            return Ok(None);
        }

        let data = fs::read(&path)?;
        let entry: CacheEntry = serde_json::from_slice(&data)?;
        fs::remove_file(&path)?;

        Ok(Some(CacheValue {
            data: entry.data,
            metadata: entry.metadata,
        }))
    }

    pub fn clear(&self) -> Result<(), DiskCacheError> {
        if self.config.cache_dir.exists() {
            fs::remove_dir_all(&self.config.cache_dir)?;
            fs::create_dir_all(&self.config.cache_dir)?;
        }
        Ok(())
    }

    fn get_total_size(&self) -> Result<u64, DiskCacheError> {
        let mut total = 0u64;

        if !self.config.cache_dir.exists() {
            return Ok(0);
        }

        for entry in fs::read_dir(&self.config.cache_dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.is_dir() {
                for subentry in fs::read_dir(&path)? {
                    let subentry = subentry?;
                    let metadata = subentry.metadata()?;
                    total += metadata.len();
                }
            }
        }

        Ok(total)
    }

    fn prune_if_needed(&self) -> Result<(), DiskCacheError> {
        let total_size = self.get_total_size()?;

        if total_size > self.config.max_size {
            // Remove oldest files until we're under the limit
            let mut files = Vec::new();

            if let Ok(entries) = fs::read_dir(&self.config.cache_dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.is_dir() {
                        for subentry in fs::read_dir(&path).unwrap_or_else(|_| {
                            fs::read_dir(".").unwrap()
                        }) {
                            if let Ok(subentry) = subentry {
                                let metadata = subentry.metadata().ok();
                                if let Some(meta) = metadata {
                                    files.push((subentry.path(), meta.modified().ok()));
                                }
                            }
                        }
                    }
                }
            }

            // Sort by modification time
            files.sort_by(|a, b| {
                let a_time = a.1.unwrap_or_else(|| std::time::SystemTime::now());
                let b_time = b.1.unwrap_or_else(|| std::time::SystemTime::now());
                a_time.cmp(&b_time)
            });

            // Delete oldest files
            for (path, _) in files.iter().take(files.len() / 4) {
                let _ = fs::remove_file(path);
            }
        }

        Ok(())
    }

    pub fn contains(&self, key: &CacheKey) -> Result<bool, DiskCacheError> {
        let path = self.get_cache_file(key)?;
        Ok(path.exists())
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
    fn test_disk_cache_insert_and_get() -> Result<(), DiskCacheError> {
        let temp_dir = tempfile::TempDir::new().unwrap();
        let config = DiskCacheConfig::new(temp_dir.path());
        let cache = DiskCache::new(config)?;

        let key = CacheKey::new("test", "key1");
        let value = create_test_value(100);

        cache.insert(key.clone(), value.clone())?;

        let retrieved = cache.get(&key)?;
        assert!(retrieved.is_some());
        assert_eq!(retrieved.unwrap().metadata.size_bytes, 100);

        Ok(())
    }

    #[test]
    fn test_disk_cache_get_nonexistent() -> Result<(), DiskCacheError> {
        let temp_dir = tempfile::TempDir::new().unwrap();
        let config = DiskCacheConfig::new(temp_dir.path());
        let cache = DiskCache::new(config)?;

        let key = CacheKey::new("test", "nonexistent");
        let result = cache.get(&key)?;
        assert!(result.is_none());

        Ok(())
    }

    #[test]
    fn test_disk_cache_remove() -> Result<(), DiskCacheError> {
        let temp_dir = tempfile::TempDir::new().unwrap();
        let config = DiskCacheConfig::new(temp_dir.path());
        let cache = DiskCache::new(config)?;

        let key = CacheKey::new("test", "key1");
        let value = create_test_value(100);

        cache.insert(key.clone(), value)?;
        assert!(cache.contains(&key)?);

        let removed = cache.remove(&key)?;
        assert!(removed.is_some());
        assert!(!cache.contains(&key)?);

        Ok(())
    }

    #[test]
    fn test_disk_cache_clear() -> Result<(), DiskCacheError> {
        let temp_dir = tempfile::TempDir::new().unwrap();
        let config = DiskCacheConfig::new(temp_dir.path());
        let cache = DiskCache::new(config)?;

        for i in 0..10 {
            let key = CacheKey::new("test", format!("key{}", i));
            let value = create_test_value(100);
            cache.insert(key, value)?;
        }

        cache.clear()?;

        let key = CacheKey::new("test", "key0");
        assert!(!cache.contains(&key)?);

        Ok(())
    }

    #[test]
    fn test_disk_cache_multiple_namespaces() -> Result<(), DiskCacheError> {
        let temp_dir = tempfile::TempDir::new().unwrap();
        let config = DiskCacheConfig::new(temp_dir.path());
        let cache = DiskCache::new(config)?;

        for ns in &["assets", "models", "textures"] {
            for i in 0..5 {
                let key = CacheKey::new(*ns, format!("key{}", i));
                let value = create_test_value(50);
                cache.insert(key, value)?;
            }
        }

        let key = CacheKey::new("assets", "key0");
        assert!(cache.contains(&key)?);

        Ok(())
    }

    #[test]
    fn test_disk_cache_contains() -> Result<(), DiskCacheError> {
        let temp_dir = tempfile::TempDir::new().unwrap();
        let config = DiskCacheConfig::new(temp_dir.path());
        let cache = DiskCache::new(config)?;

        let key = CacheKey::new("test", "key1");
        assert!(!cache.contains(&key)?);

        let value = create_test_value(100);
        cache.insert(key.clone(), value)?;

        assert!(cache.contains(&key)?);

        Ok(())
    }

    #[test]
    fn test_disk_cache_remove_nonexistent() -> Result<(), DiskCacheError> {
        let temp_dir = tempfile::TempDir::new().unwrap();
        let config = DiskCacheConfig::new(temp_dir.path());
        let cache = DiskCache::new(config)?;

        let key = CacheKey::new("test", "nonexistent");
        let result = cache.remove(&key)?;
        assert!(result.is_none());

        Ok(())
    }

    #[test]
    fn test_disk_cache_update_existing() -> Result<(), DiskCacheError> {
        let temp_dir = tempfile::TempDir::new().unwrap();
        let config = DiskCacheConfig::new(temp_dir.path());
        let cache = DiskCache::new(config)?;

        let key = CacheKey::new("test", "key1");
        let value1 = create_test_value(100);
        cache.insert(key.clone(), value1)?;

        let value2 = create_test_value(200);
        cache.insert(key.clone(), value2)?;

        let retrieved = cache.get(&key)?;
        assert_eq!(retrieved.unwrap().metadata.size_bytes, 200);

        Ok(())
    }

    #[test]
    fn test_disk_cache_config() {
        let temp_dir = tempfile::TempDir::new().unwrap();
        let config = DiskCacheConfig::new(temp_dir.path());
        assert_eq!(config.max_size, 1024 * 1024 * 1024);
    }
}
