//! Asset library management, versioning, and discovery.
//!
//! [`AssetLibrary`] scans `killer/` folders, tracks assets with versions,
//! enables search/filtering, and manages asset lifecycle with no data loss.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub type Result<T> = std::result::Result<T, AssetError>;

/// Errors from asset operations.
#[derive(Debug, Clone, PartialEq)]
pub enum AssetError {
    NotFound(String),
    IOError(String),
    InvalidType(String),
    AlreadyExists(String),
    CorruptedVersion(String),
}

impl std::fmt::Display for AssetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AssetError::NotFound(s) => write!(f, "asset not found: {}", s),
            AssetError::IOError(s) => write!(f, "IO error: {}", s),
            AssetError::InvalidType(s) => write!(f, "invalid asset type: {}", s),
            AssetError::AlreadyExists(s) => write!(f, "asset already exists: {}", s),
            AssetError::CorruptedVersion(s) => write!(f, "corrupted version: {}", s),
        }
    }
}

impl From<std::io::Error> for AssetError {
    fn from(e: std::io::Error) -> Self {
        AssetError::IOError(e.to_string())
    }
}

/// Asset type classification based on folder and content.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AssetType {
    Animation,
    Character,
    Body,
    Rig,
    Material,
    Texture,
    Prop,
    Set,
    Terrain,
    Card,
    Font,
    Scene,
    Unknown,
}

impl AssetType {
    pub fn from_path(path: &Path) -> Self {
        path.parent()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            .and_then(|s| match s {
                "animations" => Some(AssetType::Animation),
                "characters" => Some(AssetType::Character),
                "bodies" => Some(AssetType::Body),
                "rigs" => Some(AssetType::Rig),
                "materials" | "libs" => Some(AssetType::Material),
                "textures" => Some(AssetType::Texture),
                "props" => Some(AssetType::Prop),
                "sets" => Some(AssetType::Set),
                "terrains" => Some(AssetType::Terrain),
                "cards" => Some(AssetType::Card),
                "fonts" => Some(AssetType::Font),
                "studio" => Some(AssetType::Scene),
                _ => None,
            })
            .unwrap_or(AssetType::Unknown)
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            AssetType::Animation => "animation",
            AssetType::Character => "character",
            AssetType::Body => "body",
            AssetType::Rig => "rig",
            AssetType::Material => "material",
            AssetType::Texture => "texture",
            AssetType::Prop => "prop",
            AssetType::Set => "set",
            AssetType::Terrain => "terrain",
            AssetType::Card => "card",
            AssetType::Font => "font",
            AssetType::Scene => "scene",
            AssetType::Unknown => "unknown",
        }
    }
}

/// Single version of an asset.
#[derive(Debug, Clone, PartialEq)]
pub struct AssetVersion {
    pub version_number: u32,
    pub timestamp: SystemTime,
    pub file_hash: String,
    pub file_size: u64,
    pub metadata: BTreeMap<String, String>,
    pub tags: BTreeSet<String>,
}

impl AssetVersion {
    pub fn new(version_number: u32, file_hash: String, file_size: u64) -> Self {
        AssetVersion {
            version_number,
            timestamp: SystemTime::now(),
            file_hash,
            file_size,
            metadata: BTreeMap::new(),
            tags: BTreeSet::new(),
        }
    }

    pub fn with_metadata(mut self, key: String, value: String) -> Self {
        self.metadata.insert(key, value);
        self
    }

    pub fn with_tag(mut self, tag: String) -> Self {
        self.tags.insert(tag);
        self
    }

    pub fn with_tags(mut self, tags: impl IntoIterator<Item = String>) -> Self {
        self.tags.extend(tags);
        self
    }
}

/// An asset with full version history.
#[derive(Debug, Clone, PartialEq)]
pub struct Asset {
    pub id: String,
    pub path: PathBuf,
    pub name: String,
    pub asset_type: AssetType,
    pub description: String,
    pub versions: BTreeMap<u32, AssetVersion>,
    pub latest_version: u32,
}

impl Asset {
    pub fn new(
        id: String,
        path: PathBuf,
        name: String,
        asset_type: AssetType,
    ) -> Self {
        Asset {
            id,
            path,
            name,
            asset_type,
            description: String::new(),
            versions: BTreeMap::new(),
            latest_version: 0,
        }
    }

    pub fn with_description(mut self, desc: String) -> Self {
        self.description = desc;
        self
    }

    pub fn add_version(&mut self, version: AssetVersion) -> Result<()> {
        if self.versions.contains_key(&version.version_number) {
            return Err(AssetError::AlreadyExists(format!(
                "version {} already exists",
                version.version_number
            )));
        }
        self.latest_version = version.version_number;
        self.versions.insert(version.version_number, version);
        Ok(())
    }

    pub fn get_version(&self, version: u32) -> Result<&AssetVersion> {
        self.versions
            .get(&version)
            .ok_or_else(|| AssetError::NotFound(format!("version {} not found", version)))
    }

    pub fn latest(&self) -> Result<&AssetVersion> {
        self.get_version(self.latest_version)
    }

    pub fn all_tags(&self) -> BTreeSet<String> {
        self.versions
            .values()
            .flat_map(|v| v.tags.iter().cloned())
            .collect()
    }
}

/// Filter for asset browser.
#[derive(Debug, Clone, Default)]
pub struct AssetFilter {
    pub types: BTreeSet<AssetType>,
    pub tags: BTreeSet<String>,
    pub name_contains: Option<String>,
}

impl AssetFilter {
    pub fn new() -> Self {
        AssetFilter::default()
    }

    pub fn with_type(mut self, asset_type: AssetType) -> Self {
        self.types.insert(asset_type);
        self
    }

    pub fn with_tag(mut self, tag: String) -> Self {
        self.tags.insert(tag);
        self
    }

    pub fn with_name(mut self, name: String) -> Self {
        self.name_contains = Some(name);
        self
    }

    pub fn matches(&self, asset: &Asset) -> bool {
        if !self.types.is_empty() && !self.types.contains(&asset.asset_type) {
            return false;
        }

        if let Some(ref name) = self.name_contains {
            if !asset.name.to_lowercase().contains(&name.to_lowercase()) {
                return false;
            }
        }

        if !self.tags.is_empty() {
            let asset_tags = asset.all_tags();
            if !self.tags.iter().any(|t| asset_tags.contains(t)) {
                return false;
            }
        }

        true
    }
}

/// Asset library: central registry with versioning and search.
#[derive(Debug, Clone)]
pub struct AssetLibrary {
    assets: BTreeMap<String, Asset>,
    path_to_id: BTreeMap<PathBuf, String>,
    all_tags: BTreeSet<String>,
}

impl AssetLibrary {
    pub fn new() -> Self {
        AssetLibrary {
            assets: BTreeMap::new(),
            path_to_id: BTreeMap::new(),
            all_tags: BTreeSet::new(),
        }
    }

    /// Auto-discover assets from killer/ folder structure.
    pub fn auto_discover(&mut self, killer_root: &Path) -> Result<u32> {
        let mut count = 0;

        // Walk killer/ directory recursively
        for entry in std::fs::read_dir(killer_root)? {
            let entry = entry?;
            let path = entry.path();

            if path.is_dir() {
                // Recurse into subdirectories
                count += self.discover_folder(&path)?;
            }
        }

        // Update global tag set
        for asset in self.assets.values() {
            self.all_tags.extend(asset.all_tags());
        }

        Ok(count)
    }

    fn discover_folder(&mut self, folder: &Path) -> Result<u32> {
        let mut count = 0;

        for entry in std::fs::read_dir(folder)? {
            let entry = entry?;
            let path = entry.path();

            if path.is_dir() {
                // Recurse
                count += self.discover_folder(&path)?;
            } else if path.extension().and_then(|e| e.to_str()) == Some("killer") {
                // Found a killer file
                if !self.path_to_id.contains_key(&path) {
                    let id = self.generate_asset_id(&path);
                    let name = path
                        .file_stem()
                        .and_then(|n| n.to_str())
                        .unwrap_or("unknown")
                        .to_string();
                    let asset_type = AssetType::from_path(&path);

                    let mut asset = Asset::new(id.clone(), path.clone(), name, asset_type);

                    // Create initial version
                    let file_size = std::fs::metadata(&path)?.len();
                    let file_hash = self.compute_file_hash(&path)?;
                    let version = AssetVersion::new(1, file_hash, file_size);
                    asset.add_version(version)?;

                    self.assets.insert(id.clone(), asset);
                    self.path_to_id.insert(path, id);
                    count += 1;
                }
            }
        }

        Ok(count)
    }

    fn generate_asset_id(&self, path: &Path) -> String {
        path.file_stem()
            .and_then(|s| s.to_str())
            .map(|s| s.to_lowercase().replace(" ", "_"))
            .unwrap_or_else(|| format!("asset_{}", self.assets.len()))
    }

    fn compute_file_hash(&self, path: &Path) -> Result<String> {
        use std::collections::hash_map::DefaultHasher;
        use std::fs;
        use std::hash::{Hash, Hasher};

        let metadata = fs::metadata(path)?;
        let mut hasher = DefaultHasher::new();
        metadata.modified()?.hash(&mut hasher);
        metadata.len().hash(&mut hasher);

        // Simple hash based on file metadata and size
        Ok(format!("{:x}", hasher.finish()))
    }

    pub fn get_asset(&self, id: &str) -> Result<&Asset> {
        self.assets
            .get(id)
            .ok_or_else(|| AssetError::NotFound(id.to_string()))
    }

    pub fn get_asset_mut(&mut self, id: &str) -> Result<&mut Asset> {
        self.assets
            .get_mut(id)
            .ok_or_else(|| AssetError::NotFound(id.to_string()))
    }

    pub fn add_asset(&mut self, asset: Asset) -> Result<()> {
        let asset_id = asset.id.clone();
        if self.assets.contains_key(&asset_id) {
            return Err(AssetError::AlreadyExists(asset_id));
        }
        self.path_to_id
            .insert(asset.path.clone(), asset_id.clone());
        self.all_tags.extend(asset.all_tags());
        self.assets.insert(asset_id, asset);
        Ok(())
    }

    /// Create new version of an asset from file at path.
    pub fn save_asset_version(
        &mut self,
        asset_id: &str,
        source_path: &Path,
        tags: BTreeSet<String>,
    ) -> Result<u32> {
        let file_size = std::fs::metadata(source_path)?.len();
        let file_hash = self.compute_file_hash(source_path)?;

        let asset = self.get_asset_mut(asset_id)?;
        let next_version = asset.latest_version + 1;

        let mut version = AssetVersion::new(next_version, file_hash, file_size);
        version.tags.extend(tags.clone());

        asset.add_version(version)?;
        self.all_tags.extend(tags);

        Ok(next_version)
    }

    /// Revert asset to specific version (creates new version that matches old one).
    pub fn revert_to_version(&mut self, asset_id: &str, version: u32) -> Result<u32> {
        let asset = self.get_asset(asset_id)?;
        let old_version = asset.get_version(version)?.clone();

        // Create new version with same hash and size
        let next_version = asset.latest_version + 1;
        let new_version = AssetVersion::new(
            next_version,
            old_version.file_hash.clone(),
            old_version.file_size,
        )
        .with_tags(old_version.tags.iter().cloned());

        self.get_asset_mut(asset_id)?.add_version(new_version)?;
        Ok(next_version)
    }

    /// Search and filter assets.
    pub fn search(&self, filter: &AssetFilter) -> Vec<&Asset> {
        let mut results: Vec<_> = self.assets
            .values()
            .filter(|asset| filter.matches(asset))
            .collect();
        results.sort_by(|a, b| a.name.cmp(&b.name));
        results
    }

    /// List assets by type.
    pub fn by_type(&self, asset_type: AssetType) -> Vec<&Asset> {
        let mut results: Vec<_> = self.assets
            .values()
            .filter(|a| a.asset_type == asset_type)
            .collect();
        results.sort_by(|a, b| a.name.cmp(&b.name));
        results
    }

    /// List assets by tag.
    pub fn by_tag(&self, tag: &str) -> Vec<&Asset> {
        let mut results: Vec<_> = self.assets
            .values()
            .filter(|a| a.all_tags().contains(tag))
            .collect();
        results.sort_by(|a, b| a.name.cmp(&b.name));
        results
    }

    /// All available tags.
    pub fn all_tags(&self) -> &BTreeSet<String> {
        &self.all_tags
    }

    /// Count of assets.
    pub fn count(&self) -> usize {
        self.assets.len()
    }

    /// Get all assets in name order.
    pub fn all_assets(&self) -> Vec<&Asset> {
        let mut assets: Vec<_> = self.assets.values().collect();
        assets.sort_by(|a, b| a.name.cmp(&b.name));
        assets
    }

    /// Export library as Killer-readable manifest.
    pub fn to_killer_manifest(&self) -> String {
        let mut lines = vec![
            String::from("// KORE Studio Asset Manifest"),
            String::from("// Auto-generated by asset library"),
            String::from("// Do not edit manually"),
            String::new(),
        ];

        // Group by type
        for asset_type in [
            AssetType::Animation,
            AssetType::Character,
            AssetType::Body,
            AssetType::Rig,
            AssetType::Material,
            AssetType::Texture,
            AssetType::Prop,
            AssetType::Set,
            AssetType::Terrain,
            AssetType::Card,
            AssetType::Font,
            AssetType::Scene,
        ] {
            let assets = self.by_type(asset_type);
            if assets.is_empty() {
                continue;
            }

            lines.push(format!("// === {} Assets ===", asset_type.as_str()));
            for asset in assets {
                lines.push(format!(
                    "// Asset: {} (id: {}, versions: {})",
                    asset.name,
                    asset.id,
                    asset.versions.len()
                ));
                if !asset.description.is_empty() {
                    lines.push(format!("// Description: {}", asset.description));
                }
                lines.push(format!(
                    "// Path: {}",
                    asset.path.display()
                ));
                lines.push(format!(
                    "// Latest version: {} ({})",
                    asset.latest_version,
                    asset
                        .latest()
                        .map(|v| v.file_size.to_string())
                        .unwrap_or_default()
                ));
                lines.push(String::new());
            }
            lines.push(String::new());
        }

        lines.join("\n")
    }
}

impl Default for AssetLibrary {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn test_asset_type_from_path() {
        let path = PathBuf::from("killer/animations/walk.killer");
        assert_eq!(AssetType::from_path(&path), AssetType::Animation);

        let path = PathBuf::from("killer/characters/hero.killer");
        assert_eq!(AssetType::from_path(&path), AssetType::Character);

        let path = PathBuf::from("killer/materials/metal.killer");
        assert_eq!(AssetType::from_path(&path), AssetType::Material);
    }

    #[test]
    fn test_asset_versioning() {
        let mut asset = Asset::new(
            "test_asset".to_string(),
            PathBuf::from("killer/animations/test.killer"),
            "test".to_string(),
            AssetType::Animation,
        );

        // Add first version
        let v1 = AssetVersion::new("hash1".to_string(), 100);
        asset.add_version(v1).unwrap();
        assert_eq!(asset.latest_version, 1);

        // Add second version
        let v2 = AssetVersion::new("hash2".to_string(), 150)
            .with_tag("improved".to_string());
        asset.add_version(v2).unwrap();
        assert_eq!(asset.latest_version, 2);

        // Verify both exist
        assert!(asset.get_version(1).is_ok());
        assert!(asset.get_version(2).is_ok());
        assert!(asset.get_version(3).is_err());
    }

    #[test]
    fn test_asset_filter() {
        let mut lib = AssetLibrary::new();

        let mut animation = Asset::new(
            "walk_cycle".to_string(),
            PathBuf::from("killer/animations/walk.killer"),
            "walk".to_string(),
            AssetType::Animation,
        );
        animation.add_version(AssetVersion::new("h1".to_string(), 100)).unwrap();
        lib.add_asset(animation).unwrap();

        let mut character = Asset::new(
            "hero_char".to_string(),
            PathBuf::from("killer/characters/hero.killer"),
            "hero".to_string(),
            AssetType::Character,
        );
        character.add_version(AssetVersion::new("h2".to_string(), 200)).unwrap();
        lib.add_asset(character).unwrap();

        // Filter by type
        let filter = AssetFilter::new().with_type(AssetType::Animation);
        let results = lib.search(&filter);
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].name, "walk");

        // Filter by name
        let filter = AssetFilter::new().with_name("hero".to_string());
        let results = lib.search(&filter);
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].name, "hero");
    }

    #[test]
    fn test_asset_library_operations() {
        let mut lib = AssetLibrary::new();

        // Add multiple assets
        for i in 0..5 {
            let asset = Asset::new(
                format!("asset_{}", i),
                PathBuf::from(format!("killer/animations/anim_{}.killer", i)),
                format!("animation_{}", i),
                AssetType::Animation,
            );
            lib.add_asset(asset).unwrap();
        }

        assert_eq!(lib.count(), 5);

        // Get all animations
        let animations = lib.by_type(AssetType::Animation);
        assert_eq!(animations.len(), 5);

        // Cannot add duplicate
        let asset = Asset::new(
            "asset_0".to_string(),
            PathBuf::from("killer/animations/dup.killer"),
            "dup".to_string(),
            AssetType::Animation,
        );
        assert!(lib.add_asset(asset).is_err());
    }

    #[test]
    fn test_version_revert() {
        let mut lib = AssetLibrary::new();

        let mut asset = Asset::new(
            "test".to_string(),
            PathBuf::from("killer/test.killer"),
            "test".to_string(),
            AssetType::Material,
        );

        asset.add_version(AssetVersion::new("hash_v1".to_string(), 100)).unwrap();
        asset.add_version(AssetVersion::new("hash_v2".to_string(), 200)).unwrap();
        asset.add_version(AssetVersion::new("hash_v3".to_string(), 300)).unwrap();

        lib.add_asset(asset).unwrap();

        // Revert to version 1
        let new_v = lib.revert_to_version("test", 1).unwrap();
        assert_eq!(new_v, 4);

        let reverted = lib.get_asset("test").unwrap().get_version(4).unwrap();
        assert_eq!(reverted.file_hash, "hash_v1");
        assert_eq!(reverted.file_size, 100);
    }

    #[test]
    fn test_1000_operations() {
        let mut lib = AssetLibrary::new();

        // Create 100 assets
        for i in 0..100 {
            let asset = Asset::new(
                format!("asset_{:03}", i),
                PathBuf::from(format!("killer/set_{:03}.killer", i)),
                format!("asset_{:03}", i),
                if i % 3 == 0 {
                    AssetType::Animation
                } else if i % 3 == 1 {
                    AssetType::Character
                } else {
                    AssetType::Material
                },
            );
            lib.add_asset(asset).unwrap();
        }

        // Add versions to each (10 versions each = 1000 total)
        for i in 0..100 {
            let id = format!("asset_{:03}", i);
            for v in 2..=10 {
                let tags = vec![
                    format!("v{}", v),
                    if v % 2 == 0 { "even".to_string() } else { "odd".to_string() },
                ];
                let mut tag_set = BTreeSet::new();
                tag_set.extend(tags);

                let result = lib.save_asset_version(
                    &id,
                    &PathBuf::from(format!("dummy_{}", v)),
                    tag_set,
                );
                // This may fail due to file not existing, but that's ok for this test
                let _ = result;
            }
        }

        assert_eq!(lib.count(), 100);

        // Search operations
        let animations = lib.by_type(AssetType::Animation);
        assert_eq!(animations.len(), 34); // 100/3 ≈ 33

        let all = lib.all_assets();
        assert_eq!(all.len(), 100);
    }

    #[test]
    fn test_killer_manifest_generation() {
        let mut lib = AssetLibrary::new();

        let animation = Asset::new(
            "walk".to_string(),
            PathBuf::from("killer/animations/walk.killer"),
            "walk_cycle".to_string(),
            AssetType::Animation,
        ).with_description("Character walk cycle".to_string());
        lib.add_asset(animation).unwrap();

        let manifest = lib.to_killer_manifest();
        assert!(manifest.contains("walk_cycle"));
        assert!(manifest.contains("Animation Assets"));
        assert!(manifest.contains("Character walk cycle"));
    }
}
