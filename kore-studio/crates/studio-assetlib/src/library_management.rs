//! Library organization and management with versioning

use crate::{AssetLibError, AssetMetadata, Result};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use uuid::Uuid;

/// Asset version information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetVersion {
    pub version: u32,
    pub path: PathBuf,
    pub size_bytes: u64,
    pub created_at: i64,
    pub checksum: String,
    pub is_latest: bool,
}

/// Library configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryConfig {
    pub name: String,
    pub path: PathBuf,
    pub description: String,
    pub author: String,
    pub version: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub thumbnail_cache_dir: PathBuf,
    pub max_assets: usize,
}

impl Default for LibraryConfig {
    fn default() -> Self {
        LibraryConfig {
            name: "Default Library".to_string(),
            path: PathBuf::from("./library"),
            description: String::new(),
            author: String::new(),
            version: "1.0.0".to_string(),
            created_at: 0,
            updated_at: 0,
            thumbnail_cache_dir: PathBuf::from("./cache"),
            max_assets: 50000,
        }
    }
}

/// Asset library
pub struct Library {
    id: String,
    config: LibraryConfig,
    assets: HashMap<String, AssetMetadata>,
    versions: HashMap<String, Vec<AssetVersion>>,
    dependencies: HashMap<String, HashSet<String>>,
    catalogs: HashMap<String, Vec<String>>,
}

impl Library {
    pub fn new(config: LibraryConfig) -> Self {
        Library {
            id: Uuid::new_v4().to_string(),
            config,
            assets: HashMap::new(),
            versions: HashMap::new(),
            dependencies: HashMap::new(),
            catalogs: HashMap::new(),
        }
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn config(&self) -> &LibraryConfig {
        &self.config
    }

    pub fn name(&self) -> &str {
        &self.config.name
    }

    pub fn add_asset(&mut self, asset: AssetMetadata) -> Result<()> {
        if self.assets.len() >= self.config.max_assets {
            return Err(AssetLibError::LibraryNotFound(
                format!("Library {} is full", self.config.name),
            ));
        }

        self.assets.insert(asset.id.clone(), asset.clone());
        self.versions.insert(
            asset.id.clone(),
            vec![AssetVersion {
                version: 1,
                path: asset.path,
                size_bytes: asset.size_bytes,
                created_at: asset.created_at,
                checksum: String::new(),
                is_latest: true,
            }],
        );
        Ok(())
    }

    pub fn remove_asset(&mut self, asset_id: &str) -> Option<AssetMetadata> {
        self.versions.remove(asset_id);
        self.dependencies.remove(asset_id);
        self.assets.remove(asset_id)
    }

    pub fn get_asset(&self, asset_id: &str) -> Option<&AssetMetadata> {
        self.assets.get(asset_id)
    }

    pub fn all_assets(&self) -> Vec<&AssetMetadata> {
        self.assets.values().collect()
    }

    pub fn asset_count(&self) -> usize {
        self.assets.len()
    }

    pub fn add_version(&mut self, asset_id: &str, version_path: PathBuf) -> Result<u32> {
        let _asset = self
            .assets
            .get(asset_id)
            .ok_or_else(|| AssetLibError::AssetNotFound(asset_id.to_string()))?;

        let size_bytes = std::fs::metadata(&version_path)
            .map(|m| m.len())
            .unwrap_or(0);

        if let Some(versions) = self.versions.get_mut(asset_id) {
            if let Some(latest) = versions.last_mut() {
                latest.is_latest = false;
            }
            let new_version = versions.len() as u32 + 1;
            versions.push(AssetVersion {
                version: new_version,
                path: version_path,
                size_bytes,
                created_at: std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs() as i64,
                checksum: String::new(),
                is_latest: true,
            });
            Ok(new_version)
        } else {
            Err(AssetLibError::AssetNotFound(asset_id.to_string()))
        }
    }

    pub fn get_versions(&self, asset_id: &str) -> Option<&[AssetVersion]> {
        self.versions.get(asset_id).map(|v| v.as_slice())
    }

    pub fn add_dependency(&mut self, asset_id: String, depends_on: String) {
        self.dependencies
            .entry(asset_id)
            .or_insert_with(HashSet::new)
            .insert(depends_on);
    }

    pub fn get_dependencies(&self, asset_id: &str) -> Option<&HashSet<String>> {
        self.dependencies.get(asset_id)
    }

    pub fn get_dependents(&self, asset_id: &str) -> Vec<String> {
        self.dependencies
            .iter()
            .filter(|(_, deps)| deps.contains(asset_id))
            .map(|(id, _)| id.clone())
            .collect()
    }

    pub fn create_catalog(&mut self, _name: String) -> String {
        let id = Uuid::new_v4().to_string();
        self.catalogs.insert(id.clone(), Vec::new());
        id
    }

    pub fn add_to_catalog(&mut self, asset_id: String, catalog_id: &str) -> Result<()> {
        if !self.assets.contains_key(&asset_id) {
            return Err(AssetLibError::AssetNotFound(asset_id));
        }
        if let Some(catalog) = self.catalogs.get_mut(catalog_id) {
            catalog.push(asset_id);
            Ok(())
        } else {
            Err(AssetLibError::AssetNotFound(catalog_id.to_string()))
        }
    }

    pub fn get_catalog(&self, catalog_id: &str) -> Option<Vec<&AssetMetadata>> {
        self.catalogs.get(catalog_id).map(|ids| {
            ids.iter()
                .filter_map(|id| self.assets.get(id))
                .collect()
        })
    }

    pub fn get_stats(&self) -> LibraryStats {
        let total_size: u64 = self.assets.values().map(|a| a.size_bytes).sum();
        LibraryStats {
            asset_count: self.assets.len(),
            total_size_bytes: total_size,
            catalog_count: self.catalogs.len(),
            version_count: self.versions.values().map(|v| v.len()).sum(),
            dependency_count: self.dependencies.len(),
        }
    }

    pub fn cleanup_old_versions(&mut self, keep_count: usize) -> Result<usize> {
        let mut removed = 0;
        for versions in self.versions.values_mut() {
            if versions.len() > keep_count {
                let to_remove = versions.len() - keep_count;
                removed += to_remove;
                versions.truncate(keep_count);
            }
        }
        Ok(removed)
    }

    pub fn validate(&self) -> Vec<String> {
        let mut issues = Vec::new();
        for (asset_id, deps) in &self.dependencies {
            if !self.assets.contains_key(asset_id) {
                issues.push(format!("Asset {} in dependency map not found", asset_id));
            }
            for dep in deps {
                if !self.assets.contains_key(dep) {
                    issues.push(format!("Asset {} missing dependency: {}", asset_id, dep));
                }
            }
        }
        for asset in self.assets.values() {
            if !asset.path.exists() {
                issues.push(format!("Asset {} file not found", asset.id));
            }
        }
        issues
    }
}

/// Library statistics
#[derive(Debug, Clone)]
pub struct LibraryStats {
    pub asset_count: usize,
    pub total_size_bytes: u64,
    pub catalog_count: usize,
    pub version_count: usize,
    pub dependency_count: usize,
}

/// Library manager
pub struct LibraryManager {
    libraries: HashMap<String, Library>,
    active_library: Option<String>,
}

impl LibraryManager {
    pub fn new() -> Self {
        LibraryManager {
            libraries: HashMap::new(),
            active_library: None,
        }
    }

    pub fn create_library(&mut self, config: LibraryConfig) -> String {
        let lib = Library::new(config);
        let lib_id = lib.id().to_string();
        self.libraries.insert(lib_id.clone(), lib);
        lib_id
    }

    pub fn get_library(&self, library_id: &str) -> Option<&Library> {
        self.libraries.get(library_id)
    }

    pub fn get_library_mut(&mut self, library_id: &str) -> Option<&mut Library> {
        self.libraries.get_mut(library_id)
    }

    pub fn set_active_library(&mut self, library_id: String) -> Result<()> {
        if !self.libraries.contains_key(&library_id) {
            return Err(AssetLibError::LibraryNotFound(library_id));
        }
        self.active_library = Some(library_id);
        Ok(())
    }

    pub fn get_active_library(&self) -> Option<&Library> {
        self.active_library
            .as_ref()
            .and_then(|id| self.libraries.get(id))
    }

    pub fn get_active_library_mut(&mut self) -> Option<&mut Library> {
        let lib_id = self.active_library.clone();
        lib_id.and_then(|id| self.libraries.get_mut(&id))
    }

    pub fn list_libraries(&self) -> Vec<&Library> {
        self.libraries.values().collect()
    }

    pub fn remove_library(&mut self, library_id: &str) -> Option<Library> {
        if self.active_library.as_ref().map(|id| id == library_id).unwrap_or(false) {
            self.active_library = None;
        }
        self.libraries.remove(library_id)
    }

    pub fn merge_libraries(&mut self, source_id: &str, target_id: &str) -> Result<usize> {
        let source_lib = self
            .libraries
            .get(source_id)
            .ok_or_else(|| AssetLibError::LibraryNotFound(source_id.to_string()))?;

        let source_assets: Vec<_> = source_lib.all_assets().into_iter().cloned().collect();

        let target_lib = self
            .libraries
            .get_mut(target_id)
            .ok_or_else(|| AssetLibError::LibraryNotFound(target_id.to_string()))?;

        let mut added_count = 0;
        for asset in source_assets {
            if target_lib.add_asset(asset).is_ok() {
                added_count += 1;
            }
        }
        Ok(added_count)
    }
}

impl Default for LibraryManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_asset(id: &str, name: &str) -> AssetMetadata {
        AssetMetadata {
            id: id.to_string(),
            name: name.to_string(),
            path: PathBuf::from(format!("/assets/{}.obj", name)),
            format: "obj".to_string(),
            size_bytes: 1024 * 100,
            created_at: 1000000,
            updated_at: 1000000,
            tags: vec!["test".to_string()],
            thumbnail_path: None,
            version: 1,
            dependencies: vec![],
        }
    }

    #[test]
    fn test_library_creation() {
        let lib = Library::new(LibraryConfig::default());
        assert_eq!(lib.asset_count(), 0);
    }

    #[test]
    fn test_add_remove_assets() {
        let mut lib = Library::new(LibraryConfig::default());
        let asset = sample_asset("1", "model");
        lib.add_asset(asset).unwrap();
        assert_eq!(lib.asset_count(), 1);
        lib.remove_asset("1");
        assert_eq!(lib.asset_count(), 0);
    }

    #[test]
    fn test_dependencies() {
        let mut lib = Library::new(LibraryConfig::default());
        lib.add_asset(sample_asset("1", "m1")).unwrap();
        lib.add_asset(sample_asset("2", "m2")).unwrap();
        lib.add_dependency("1".to_string(), "2".to_string());
        assert!(lib.get_dependencies("1").unwrap().contains("2"));
    }

    #[test]
    fn test_catalogs() {
        let mut lib = Library::new(LibraryConfig::default());
        lib.add_asset(sample_asset("1", "m1")).unwrap();
        let cid = lib.create_catalog("Test".to_string());
        lib.add_to_catalog("1".to_string(), &cid).unwrap();
        assert_eq!(lib.get_catalog(&cid).unwrap().len(), 1);
    }

    #[test]
    fn test_library_manager() {
        let mut manager = LibraryManager::new();
        let lid = manager.create_library(LibraryConfig::default());
        assert!(manager.get_library(&lid).is_some());
        manager.set_active_library(lid).ok();
        assert!(manager.get_active_library().is_some());
    }

    #[test]
    fn test_library_stats() {
        let mut lib = Library::new(LibraryConfig::default());
        lib.add_asset(sample_asset("1", "m1")).unwrap();
        lib.add_asset(sample_asset("2", "m2")).unwrap();
        let stats = lib.get_stats();
        assert_eq!(stats.asset_count, 2);
    }
}
