use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use chrono::{DateTime, Utc};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl Version {
    pub fn new(major: u32, minor: u32, patch: u32) -> Self {
        Version { major, minor, patch }
    }

    pub fn from_string(version_str: &str) -> Result<Self, String> {
        let parts: Vec<&str> = version_str.split('.').collect();
        if parts.len() != 3 {
            return Err("Invalid version format".to_string());
        }

        let major = parts[0].parse().map_err(|_| "Invalid major version")?;
        let minor = parts[1].parse().map_err(|_| "Invalid minor version")?;
        let patch = parts[2].parse().map_err(|_| "Invalid patch version")?;

        Ok(Version { major, minor, patch })
    }

    pub fn to_string(&self) -> String {
        format!("{}.{}.{}", self.major, self.minor, self.patch)
    }

    pub fn is_compatible(&self, other: &Version) -> bool {
        self.major == other.major && self.minor == other.minor
    }

    pub fn is_newer_than(&self, other: &Version) -> bool {
        if self.major != other.major {
            return self.major > other.major;
        }
        if self.minor != other.minor {
            return self.minor > other.minor;
        }
        self.patch > other.patch
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetVersion {
    pub asset_id: String,
    pub version: Version,
    pub created_at: String,
    pub author: String,
    pub changelog: String,
    pub dependencies: Vec<String>,
    pub file_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryDependency {
    pub asset_id: String,
    pub required_version: Version,
    pub is_required: bool,
}

pub struct LibraryManager {
    versions: HashMap<String, Vec<AssetVersion>>,
    dependency_graph: HashMap<String, Vec<LibraryDependency>>,
    asset_metadata: HashMap<String, AssetMetadata>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetMetadata {
    pub asset_id: String,
    pub name: String,
    pub description: String,
    pub author: String,
    pub last_modified: String,
    pub download_count: u64,
    pub rating: f32,
    pub tags: Vec<String>,
}

impl LibraryManager {
    pub fn new() -> Self {
        LibraryManager {
            versions: HashMap::new(),
            dependency_graph: HashMap::new(),
            asset_metadata: HashMap::new(),
        }
    }

    pub fn add_version(&mut self, version: AssetVersion) -> Result<(), String> {
        if version.asset_id.is_empty() {
            return Err("Asset ID cannot be empty".to_string());
        }

        let versions = self.versions.entry(version.asset_id.clone())
            .or_insert_with(Vec::new);

        // Check for duplicate version
        if versions.iter().any(|v| v.version == version.version) {
            return Err("Version already exists".to_string());
        }

        versions.push(version);
        Ok(())
    }

    pub fn get_latest_version(&self, asset_id: &str) -> Option<AssetVersion> {
        self.versions.get(asset_id).and_then(|versions| {
            versions.iter()
                .max_by(|a, b| {
                    if a.version.major != b.version.major {
                        a.version.major.cmp(&b.version.major)
                    } else if a.version.minor != b.version.minor {
                        a.version.minor.cmp(&b.version.minor)
                    } else {
                        a.version.patch.cmp(&b.version.patch)
                    }
                })
                .cloned()
        })
    }

    pub fn get_version(&self, asset_id: &str, version: &Version) -> Option<AssetVersion> {
        self.versions.get(asset_id).and_then(|versions| {
            versions.iter()
                .find(|v| v.version == *version)
                .cloned()
        })
    }

    pub fn get_all_versions(&self, asset_id: &str) -> Vec<AssetVersion> {
        self.versions.get(asset_id)
            .map(|versions| {
                let mut sorted = versions.clone();
                sorted.sort_by(|a, b| {
                    if a.version.major != b.version.major {
                        b.version.major.cmp(&a.version.major)
                    } else if a.version.minor != b.version.minor {
                        b.version.minor.cmp(&a.version.minor)
                    } else {
                        b.version.patch.cmp(&a.version.patch)
                    }
                });
                sorted
            })
            .unwrap_or_default()
    }

    pub fn add_dependency(&mut self,
        source_asset: String,
        dependency: LibraryDependency) -> Result<(), String> {

        if source_asset.is_empty() || dependency.asset_id.is_empty() {
            return Err("Asset IDs cannot be empty".to_string());
        }

        if source_asset == dependency.asset_id {
            return Err("Cannot create self-dependency".to_string());
        }

        let deps = self.dependency_graph.entry(source_asset)
            .or_insert_with(Vec::new);

        // Check for duplicate
        if deps.iter().any(|d| d.asset_id == dependency.asset_id) {
            return Err("Dependency already exists".to_string());
        }

        deps.push(dependency);
        Ok(())
    }

    pub fn get_dependencies(&self, asset_id: &str) -> Vec<LibraryDependency> {
        self.dependency_graph.get(asset_id)
            .cloned()
            .unwrap_or_default()
    }

    pub fn check_circular_dependency(&self, asset_id: &str) -> bool {
        let mut visited = HashSet::new();
        self.has_circular_ref(asset_id, &mut visited)
    }

    fn has_circular_ref(&self, asset_id: &str, visited: &mut HashSet<String>) -> bool {
        if visited.contains(asset_id) {
            return true;
        }

        visited.insert(asset_id.to_string());

        if let Some(deps) = self.dependency_graph.get(asset_id) {
            for dep in deps {
                if self.has_circular_ref(&dep.asset_id, visited) {
                    return true;
                }
            }
        }

        visited.remove(asset_id);
        false
    }

    pub fn add_metadata(&mut self, metadata: AssetMetadata) {
        self.asset_metadata.insert(metadata.asset_id.clone(), metadata);
    }

    pub fn get_metadata(&self, asset_id: &str) -> Option<AssetMetadata> {
        self.asset_metadata.get(asset_id).cloned()
    }

    pub fn increment_download_count(&mut self, asset_id: &str) -> Result<(), String> {
        if let Some(metadata) = self.asset_metadata.get_mut(asset_id) {
            metadata.download_count += 1;
            Ok(())
        } else {
            Err("Asset metadata not found".to_string())
        }
    }

    pub fn get_version_count(&self, asset_id: &str) -> usize {
        self.versions.get(asset_id)
            .map(|v| v.len())
            .unwrap_or(0)
    }

    pub fn list_all_assets(&self) -> Vec<String> {
        self.versions.keys().cloned().collect()
    }

    pub fn get_dependency_tree(&self, asset_id: &str) -> DependencyTree {
        let mut tree = DependencyTree::new(asset_id.to_string());
        self.build_tree(asset_id, &mut tree, &mut HashSet::new());
        tree
    }

    fn build_tree(&self, asset_id: &str, tree: &mut DependencyTree, visited: &mut HashSet<String>) {
        if visited.contains(asset_id) {
            return;
        }

        visited.insert(asset_id.to_string());

        if let Some(deps) = self.dependency_graph.get(asset_id) {
            for dep in deps {
                tree.add_dependency(dep.clone());
                self.build_tree(&dep.asset_id, tree, visited);
            }
        }
    }

    pub fn cleanup_old_versions(&mut self, asset_id: &str, keep_count: usize) -> Result<usize, String> {
        if keep_count == 0 {
            return Err("Must keep at least one version".to_string());
        }

        if let Some(versions) = self.versions.get_mut(asset_id) {
            let initial_count = versions.len();

            if versions.len() <= keep_count {
                return Ok(0);
            }

            versions.sort_by(|a, b| {
                if a.version.major != b.version.major {
                    b.version.major.cmp(&a.version.major)
                } else if a.version.minor != b.version.minor {
                    b.version.minor.cmp(&a.version.minor)
                } else {
                    b.version.patch.cmp(&a.version.patch)
                }
            });

            versions.truncate(keep_count);
            Ok(initial_count - keep_count)
        } else {
            Err("Asset not found".to_string())
        }
    }
}

#[derive(Debug, Clone)]
pub struct DependencyTree {
    pub root: String,
    pub dependencies: Vec<LibraryDependency>,
}

impl DependencyTree {
    pub fn new(root: String) -> Self {
        DependencyTree {
            root,
            dependencies: Vec::new(),
        }
    }

    pub fn add_dependency(&mut self, dep: LibraryDependency) {
        self.dependencies.push(dep);
    }

    pub fn flatten(&self) -> Vec<String> {
        self.dependencies.iter()
            .map(|d| d.asset_id.clone())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_version(asset_id: &str, major: u32, minor: u32, patch: u32) -> AssetVersion {
        AssetVersion {
            asset_id: asset_id.to_string(),
            version: Version::new(major, minor, patch),
            created_at: "2024-01-01".to_string(),
            author: "test_author".to_string(),
            changelog: "Initial version".to_string(),
            dependencies: vec![],
            file_path: format!("/assets/{}", asset_id),
        }
    }

    #[test]
    fn test_new_manager() {
        let manager = LibraryManager::new();
        assert_eq!(manager.list_all_assets().len(), 0);
    }

    #[test]
    fn test_version_creation() {
        let version = Version::new(1, 2, 3);
        assert_eq!(version.to_string(), "1.2.3");
    }

    #[test]
    fn test_version_from_string() {
        let version = Version::from_string("1.2.3").unwrap();
        assert_eq!(version.major, 1);
        assert_eq!(version.minor, 2);
        assert_eq!(version.patch, 3);
    }

    #[test]
    fn test_version_from_invalid_string() {
        let result = Version::from_string("1.2");
        assert!(result.is_err());
    }

    #[test]
    fn test_add_version() {
        let mut manager = LibraryManager::new();
        let version = create_test_version("asset1", 1, 0, 0);
        let result = manager.add_version(version);
        assert!(result.is_ok());
    }

    #[test]
    fn test_duplicate_version() {
        let mut manager = LibraryManager::new();
        let version1 = create_test_version("asset1", 1, 0, 0);
        let version2 = create_test_version("asset1", 1, 0, 0);

        manager.add_version(version1).unwrap();
        let result = manager.add_version(version2);
        assert!(result.is_err());
    }

    #[test]
    fn test_get_latest_version() {
        let mut manager = LibraryManager::new();
        manager.add_version(create_test_version("asset1", 1, 0, 0)).unwrap();
        manager.add_version(create_test_version("asset1", 1, 1, 0)).unwrap();
        manager.add_version(create_test_version("asset1", 2, 0, 0)).unwrap();

        let latest = manager.get_latest_version("asset1").unwrap();
        assert_eq!(latest.version.major, 2);
    }

    #[test]
    fn test_get_specific_version() {
        let mut manager = LibraryManager::new();
        manager.add_version(create_test_version("asset1", 1, 0, 0)).unwrap();
        manager.add_version(create_test_version("asset1", 1, 1, 0)).unwrap();

        let version = manager.get_version("asset1", &Version::new(1, 1, 0)).unwrap();
        assert_eq!(version.version.to_string(), "1.1.0");
    }

    #[test]
    fn test_get_all_versions() {
        let mut manager = LibraryManager::new();
        manager.add_version(create_test_version("asset1", 1, 0, 0)).unwrap();
        manager.add_version(create_test_version("asset1", 1, 1, 0)).unwrap();
        manager.add_version(create_test_version("asset1", 1, 2, 0)).unwrap();

        let versions = manager.get_all_versions("asset1");
        assert_eq!(versions.len(), 3);
    }

    #[test]
    fn test_version_compatibility() {
        let v1 = Version::new(1, 0, 0);
        let v2 = Version::new(1, 5, 0);
        assert!(v1.is_compatible(&v2));

        let v3 = Version::new(2, 0, 0);
        assert!(!v1.is_compatible(&v3));
    }

    #[test]
    fn test_version_comparison() {
        let v1 = Version::new(1, 0, 0);
        let v2 = Version::new(1, 1, 0);
        let v3 = Version::new(2, 0, 0);

        assert!(v3.is_newer_than(&v2));
        assert!(v2.is_newer_than(&v1));
        assert!(!v1.is_newer_than(&v2));
    }

    #[test]
    fn test_add_dependency() {
        let mut manager = LibraryManager::new();
        let dep = LibraryDependency {
            asset_id: "asset2".to_string(),
            required_version: Version::new(1, 0, 0),
            is_required: true,
        };

        let result = manager.add_dependency("asset1".to_string(), dep);
        assert!(result.is_ok());
    }

    #[test]
    fn test_self_dependency() {
        let mut manager = LibraryManager::new();
        let dep = LibraryDependency {
            asset_id: "asset1".to_string(),
            required_version: Version::new(1, 0, 0),
            is_required: true,
        };

        let result = manager.add_dependency("asset1".to_string(), dep);
        assert!(result.is_err());
    }

    #[test]
    fn test_get_dependencies() {
        let mut manager = LibraryManager::new();
        let dep1 = LibraryDependency {
            asset_id: "asset2".to_string(),
            required_version: Version::new(1, 0, 0),
            is_required: true,
        };
        let dep2 = LibraryDependency {
            asset_id: "asset3".to_string(),
            required_version: Version::new(1, 0, 0),
            is_required: false,
        };

        manager.add_dependency("asset1".to_string(), dep1).unwrap();
        manager.add_dependency("asset1".to_string(), dep2).unwrap();

        let deps = manager.get_dependencies("asset1");
        assert_eq!(deps.len(), 2);
    }

    #[test]
    fn test_circular_dependency_detection() {
        let mut manager = LibraryManager::new();

        // Create: asset1 -> asset2 -> asset3 -> asset1 (circular)
        manager.add_dependency("asset1".to_string(), LibraryDependency {
            asset_id: "asset2".to_string(),
            required_version: Version::new(1, 0, 0),
            is_required: true,
        }).unwrap();

        manager.add_dependency("asset2".to_string(), LibraryDependency {
            asset_id: "asset3".to_string(),
            required_version: Version::new(1, 0, 0),
            is_required: true,
        }).unwrap();

        manager.add_dependency("asset3".to_string(), LibraryDependency {
            asset_id: "asset1".to_string(),
            required_version: Version::new(1, 0, 0),
            is_required: true,
        }).unwrap();

        assert!(manager.check_circular_dependency("asset1"));
    }

    #[test]
    fn test_no_circular_dependency() {
        let mut manager = LibraryManager::new();

        manager.add_dependency("asset1".to_string(), LibraryDependency {
            asset_id: "asset2".to_string(),
            required_version: Version::new(1, 0, 0),
            is_required: true,
        }).unwrap();

        manager.add_dependency("asset2".to_string(), LibraryDependency {
            asset_id: "asset3".to_string(),
            required_version: Version::new(1, 0, 0),
            is_required: true,
        }).unwrap();

        assert!(!manager.check_circular_dependency("asset1"));
    }

    #[test]
    fn test_add_metadata() {
        let mut manager = LibraryManager::new();
        let metadata = AssetMetadata {
            asset_id: "asset1".to_string(),
            name: "Test Asset".to_string(),
            description: "A test asset".to_string(),
            author: "Test Author".to_string(),
            last_modified: "2024-01-01".to_string(),
            download_count: 0,
            rating: 4.5,
            tags: vec!["test".to_string()],
        };

        manager.add_metadata(metadata);
        assert!(manager.get_metadata("asset1").is_some());
    }

    #[test]
    fn test_increment_download_count() {
        let mut manager = LibraryManager::new();
        let metadata = AssetMetadata {
            asset_id: "asset1".to_string(),
            name: "Test Asset".to_string(),
            description: "A test asset".to_string(),
            author: "Test Author".to_string(),
            last_modified: "2024-01-01".to_string(),
            download_count: 5,
            rating: 4.5,
            tags: vec![],
        };

        manager.add_metadata(metadata);
        manager.increment_download_count("asset1").unwrap();

        assert_eq!(manager.get_metadata("asset1").unwrap().download_count, 6);
    }

    #[test]
    fn test_cleanup_old_versions() {
        let mut manager = LibraryManager::new();
        for i in 0..5 {
            manager.add_version(create_test_version("asset1", 1, i, 0)).unwrap();
        }

        let removed = manager.cleanup_old_versions("asset1", 2).unwrap();
        assert_eq!(removed, 3);
        assert_eq!(manager.get_version_count("asset1"), 2);
    }

    #[test]
    fn test_cleanup_invalid_keep_count() {
        let mut manager = LibraryManager::new();
        manager.add_version(create_test_version("asset1", 1, 0, 0)).unwrap();

        let result = manager.cleanup_old_versions("asset1", 0);
        assert!(result.is_err());
    }

    #[test]
    fn test_get_dependency_tree() {
        let mut manager = LibraryManager::new();

        manager.add_dependency("asset1".to_string(), LibraryDependency {
            asset_id: "asset2".to_string(),
            required_version: Version::new(1, 0, 0),
            is_required: true,
        }).unwrap();

        let tree = manager.get_dependency_tree("asset1");
        assert_eq!(tree.flatten().len(), 1);
    }
}
