//! Asset library packaging and sharing

use crate::{AssetLibError, AssetMetadata, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use uuid::Uuid;

/// Library package information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryPackage {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub author: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub asset_count: usize,
    pub total_size_bytes: u64,
    pub dependencies: Vec<String>,
    pub thumbnail_path: Option<PathBuf>,
    pub metadata: HashMap<String, String>,
}

impl LibraryPackage {
    pub fn new(name: String, version: String) -> Self {
        LibraryPackage {
            id: Uuid::new_v4().to_string(),
            name,
            version,
            description: String::new(),
            author: String::new(),
            created_at: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs() as i64,
            updated_at: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs() as i64,
            asset_count: 0,
            total_size_bytes: 0,
            dependencies: vec![],
            thumbnail_path: None,
            metadata: HashMap::new(),
        }
    }

    pub fn with_description(mut self, desc: String) -> Self {
        self.description = desc;
        self
    }

    pub fn with_author(mut self, author: String) -> Self {
        self.author = author;
        self
    }

    pub fn with_dependency(mut self, dep: String) -> Self {
        self.dependencies.push(dep);
        self
    }

    pub fn with_metadata(mut self, key: String, value: String) -> Self {
        self.metadata.insert(key, value);
        self
    }
}

/// Package builder
pub struct PackageBuilder {
    package: LibraryPackage,
    assets: Vec<AssetMetadata>,
    output_dir: PathBuf,
}

impl PackageBuilder {
    pub fn new(name: String, version: String, output_dir: PathBuf) -> Self {
        PackageBuilder {
            package: LibraryPackage::new(name, version),
            assets: Vec::new(),
            output_dir,
        }
    }

    pub fn with_description(mut self, desc: String) -> Self {
        self.package.description = desc;
        self
    }

    pub fn with_author(mut self, author: String) -> Self {
        self.package.author = author;
        self
    }

    pub fn add_asset(mut self, asset: AssetMetadata) -> Self {
        self.package.total_size_bytes += asset.size_bytes;
        self.assets.push(asset);
        self
    }

    pub fn add_assets(mut self, assets: Vec<AssetMetadata>) -> Self {
        for asset in assets {
            self.package.total_size_bytes += asset.size_bytes;
            self.assets.push(asset);
        }
        self
    }

    pub fn add_dependency(mut self, dep: String) -> Self {
        self.package.dependencies.push(dep);
        self
    }

    pub fn add_metadata(mut self, key: String, value: String) -> Self {
        self.package.metadata.insert(key, value);
        self
    }

    pub fn build(mut self) -> Result<LibraryPackage> {
        self.package.asset_count = self.assets.len();
        self.package.updated_at = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs() as i64;
        Ok(self.package)
    }

    pub fn build_and_save(self) -> Result<PathBuf> {
        let package = self.build()?;
        let package_dir = self.output_dir.join(&package.id);
        fs::create_dir_all(&package_dir)?;

        let manifest_path = package_dir.join("manifest.json");
        let manifest_json = serde_json::to_string_pretty(&package)?;
        let mut manifest_file = File::create(manifest_path)?;
        manifest_file.write_all(manifest_json.as_bytes())?;

        let assets_path = package_dir.join("assets.json");
        let assets_json = serde_json::to_string_pretty(&self.assets)?;
        let mut assets_file = File::create(assets_path)?;
        assets_file.write_all(assets_json.as_bytes())?;

        let assets_dir = package_dir.join("assets");
        fs::create_dir_all(&assets_dir)?;

        for asset in &self.assets {
            if asset.path.exists() {
                if let Some(filename) = asset.path.file_name() {
                    let dest_path = assets_dir.join(filename);
                    let _ = fs::copy(&asset.path, &dest_path);
                }
            }
        }

        Ok(package_dir)
    }
}

/// Package manager
pub struct PackageManager {
    packages: HashMap<String, LibraryPackage>,
    packages_dir: PathBuf,
}

impl PackageManager {
    pub fn new(packages_dir: PathBuf) -> Self {
        PackageManager {
            packages: HashMap::new(),
            packages_dir,
        }
    }

    pub fn load_package(&mut self, package_dir: &Path) -> Result<String> {
        let manifest_path = package_dir.join("manifest.json");
        let mut manifest_file = File::open(&manifest_path)?;
        let mut manifest_json = String::new();
        manifest_file.read_to_string(&mut manifest_json)?;

        let package: LibraryPackage = serde_json::from_str(&manifest_json)?;
        let package_id = package.id.clone();
        self.packages.insert(package_id.clone(), package);
        Ok(package_id)
    }

    pub fn get_package(&self, package_id: &str) -> Option<&LibraryPackage> {
        self.packages.get(package_id)
    }

    pub fn list_packages(&self) -> Vec<&LibraryPackage> {
        self.packages.values().collect()
    }

    pub fn load_package_assets(&self, package_id: &str) -> Result<Vec<AssetMetadata>> {
        let package = self
            .get_package(package_id)
            .ok_or_else(|| AssetLibError::PackageError(
                format!("Package {} not found", package_id),
            ))?;

        let package_dir = self.packages_dir.join(package_id);
        let assets_path = package_dir.join("assets.json");

        let mut assets_file = File::open(&assets_path)?;
        let mut assets_json = String::new();
        assets_file.read_to_string(&mut assets_json)?;

        let assets: Vec<AssetMetadata> = serde_json::from_str(&assets_json)?;
        Ok(assets)
    }

    pub fn merge_packages(&self, source_id: &str, target_id: &str) -> Result<LibraryPackage> {
        let source = self
            .get_package(source_id)
            .ok_or_else(|| AssetLibError::PackageError(
                format!("Source package {} not found", source_id),
            ))?;

        let target = self
            .get_package(target_id)
            .ok_or_else(|| AssetLibError::PackageError(
                format!("Target package {} not found", target_id),
            ))?;

        let mut merged = LibraryPackage::new(
            format!("{}_merged", target.name),
            format!("{}_merged", target.version),
        );

        merged.asset_count = source.asset_count + target.asset_count;
        merged.total_size_bytes = source.total_size_bytes + target.total_size_bytes;

        let mut all_deps = target.dependencies.clone();
        for dep in &source.dependencies {
            if !all_deps.contains(dep) {
                all_deps.push(dep.clone());
            }
        }
        merged.dependencies = all_deps;
        Ok(merged)
    }

    pub fn validate_package(&self, package_id: &str) -> Result<Vec<String>> {
        let package = self
            .get_package(package_id)
            .ok_or_else(|| AssetLibError::PackageError(
                format!("Package {} not found", package_id),
            ))?;

        let mut issues = Vec::new();
        let package_dir = self.packages_dir.join(package_id);

        if !package_dir.exists() {
            issues.push(format!("Package directory not found: {:?}", package_dir));
        }

        let manifest_path = package_dir.join("manifest.json");
        if !manifest_path.exists() {
            issues.push("Package manifest not found".to_string());
        }

        let assets_path = package_dir.join("assets.json");
        if !assets_path.exists() {
            issues.push("Package assets list not found".to_string());
        }

        let assets_dir = package_dir.join("assets");
        if assets_dir.exists() {
            if let Ok(entries) = fs::read_dir(&assets_dir) {
                let file_count = entries.count();
                if file_count != package.asset_count {
                    issues.push(format!(
                        "Asset count mismatch: expected {}, found {}",
                        package.asset_count, file_count
                    ));
                }
            }
        }

        Ok(issues)
    }

    pub fn get_package_stats(&self, package_id: &str) -> Result<PackageStats> {
        let package = self
            .get_package(package_id)
            .ok_or_else(|| AssetLibError::PackageError(
                format!("Package {} not found", package_id),
            ))?;

        let stats = PackageStats {
            asset_count: package.asset_count,
            total_size_mb: package.total_size_bytes as f64 / (1024.0 * 1024.0),
            dependency_count: package.dependencies.len(),
            created_at: package.created_at,
            updated_at: package.updated_at,
        };

        Ok(stats)
    }
}

/// Package statistics
#[derive(Debug, Clone)]
pub struct PackageStats {
    pub asset_count: usize,
    pub total_size_mb: f64,
    pub dependency_count: usize,
    pub created_at: i64,
    pub updated_at: i64,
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
    fn test_package_creation() {
        let package = LibraryPackage::new("TestLib".to_string(), "1.0.0".to_string());
        assert_eq!(package.name, "TestLib");
        assert_eq!(package.asset_count, 0);
    }

    #[test]
    fn test_package_builder() {
        let package = PackageBuilder::new("TestLib".to_string(), "1.0.0".to_string(), PathBuf::from("./output"))
            .with_author("Test Author".to_string())
            .build()
            .unwrap();

        assert_eq!(package.author, "Test Author");
    }

    #[test]
    fn test_package_builder_add_assets() {
        let asset = sample_asset("1", "m1");
        let package = PackageBuilder::new("TestLib".to_string(), "1.0.0".to_string(), PathBuf::from("./output"))
            .add_asset(asset)
            .build()
            .unwrap();

        assert_eq!(package.asset_count, 1);
    }

    #[test]
    fn test_package_manager() {
        let manager = PackageManager::new(PathBuf::from("./packages"));
        assert_eq!(manager.list_packages().len(), 0);
    }

    #[test]
    fn test_package_stats() {
        let mut package = LibraryPackage::new("TestLib".to_string(), "1.0.0".to_string());
        package.asset_count = 10;
        package.total_size_bytes = 1024 * 1024;

        let manager = PackageManager::new(PathBuf::from("./packages"));
        manager.packages.insert(package.id.clone(), package.clone());

        let stats = manager.get_package_stats(&package.id).ok();
        assert!(stats.is_some());
    }
}
