use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use chrono::{DateTime, Utc};
use uuid::Uuid;

/// Asset version metadata
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AssetVersion {
    pub version_id: String,
    pub asset_id: String,
    pub version_number: u32,
    pub created_at: DateTime<Utc>,
    pub author: String,
    pub description: String,
    pub file_size_bytes: u64,
    pub checksum: String,
    pub tags: Vec<String>,
}

impl AssetVersion {
    pub fn new(
        asset_id: String,
        version_number: u32,
        author: String,
        description: String,
        file_size_bytes: u64,
        checksum: String,
    ) -> Self {
        Self {
            version_id: Uuid::new_v4().to_string(),
            asset_id,
            version_number,
            created_at: Utc::now(),
            author,
            description,
            file_size_bytes,
            checksum,
            tags: Vec::new(),
        }
    }

    pub fn add_tag(&mut self, tag: String) {
        if !self.tags.contains(&tag) {
            self.tags.push(tag);
        }
    }

    pub fn has_tag(&self, tag: &str) -> bool {
        self.tags.iter().any(|t| t == tag)
    }
}

/// Asset metadata and information
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AssetMetadata {
    pub asset_id: String,
    pub name: String,
    pub asset_type: AssetType,
    pub path: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub owner: String,
    pub current_version: u32,
    pub versions: Vec<AssetVersion>,
    pub metadata: HashMap<String, String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum AssetType {
    Character,
    Prop,
    Environment,
    Animation,
    Audio,
    Material,
    Texture,
    Rig,
    Particle,
    Unknown(String),
}

impl AssetMetadata {
    pub fn new(name: String, asset_type: AssetType, path: String, owner: String) -> Self {
        let asset_id = Uuid::new_v4().to_string();
        Self {
            asset_id,
            name,
            asset_type,
            path,
            created_at: Utc::now(),
            updated_at: Utc::now(),
            owner,
            current_version: 0,
            versions: Vec::new(),
            metadata: HashMap::new(),
        }
    }

    pub fn add_version(&mut self, version: AssetVersion) -> Result<(), String> {
        if self.versions.iter().any(|v| v.version_number == version.version_number) {
            return Err(format!("Version {} already exists", version.version_number));
        }
        self.versions.push(version);
        self.current_version = self.versions.len() as u32;
        self.updated_at = Utc::now();
        Ok(())
    }

    pub fn get_version(&self, version_number: u32) -> Option<&AssetVersion> {
        self.versions.iter().find(|v| v.version_number == version_number)
    }

    pub fn get_latest_version(&self) -> Option<&AssetVersion> {
        self.versions.last()
    }

    pub fn set_metadata(&mut self, key: String, value: String) {
        self.metadata.insert(key, value);
        self.updated_at = Utc::now();
    }

    pub fn get_metadata(&self, key: &str) -> Option<&String> {
        self.metadata.get(key)
    }

    pub fn version_count(&self) -> usize {
        self.versions.len()
    }
}

/// Asset management system for handling large asset collections
pub struct AssetManager {
    assets: HashMap<String, AssetMetadata>,
    asset_index: HashMap<String, String>, // name -> asset_id mapping
}

impl AssetManager {
    pub fn new() -> Self {
        Self {
            assets: HashMap::new(),
            asset_index: HashMap::new(),
        }
    }

    pub fn register_asset(&mut self, metadata: AssetMetadata) -> Result<String, String> {
        if self.asset_index.contains_key(&metadata.name) {
            return Err(format!("Asset '{}' already registered", metadata.name));
        }
        let asset_id = metadata.asset_id.clone();
        self.assets.insert(asset_id.clone(), metadata.clone());
        self.asset_index.insert(metadata.name, asset_id.clone());
        Ok(asset_id)
    }

    pub fn get_asset(&self, asset_id: &str) -> Option<&AssetMetadata> {
        self.assets.get(asset_id)
    }

    pub fn get_asset_by_name(&self, name: &str) -> Option<&AssetMetadata> {
        self.asset_index.get(name).and_then(|id| self.assets.get(id))
    }

    pub fn update_asset(&mut self, asset_id: &str, metadata: AssetMetadata) -> Result<(), String> {
        if !self.assets.contains_key(asset_id) {
            return Err(format!("Asset {} not found", asset_id));
        }
        self.assets.insert(asset_id.to_string(), metadata);
        Ok(())
    }

    pub fn list_assets(&self) -> Vec<&AssetMetadata> {
        self.assets.values().collect()
    }

    pub fn list_assets_by_type(&self, asset_type: &AssetType) -> Vec<&AssetMetadata> {
        self.assets
            .values()
            .filter(|a| a.asset_type == *asset_type)
            .collect()
    }

    pub fn asset_count(&self) -> usize {
        self.assets.len()
    }

    pub fn search_assets(&self, query: &str) -> Vec<&AssetMetadata> {
        self.assets
            .values()
            .filter(|a| {
                a.name.contains(query)
                    || a.path.contains(query)
                    || a.owner.contains(query)
            })
            .collect()
    }

    pub fn delete_asset(&mut self, asset_id: &str) -> Result<(), String> {
        if let Some(asset) = self.assets.remove(asset_id) {
            self.asset_index.remove(&asset.name);
            Ok(())
        } else {
            Err(format!("Asset {} not found", asset_id))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_asset_version_creation() {
        let version = AssetVersion::new(
            "asset1".to_string(),
            1,
            "artist1".to_string(),
            "Initial version".to_string(),
            1024,
            "abc123".to_string(),
        );
        assert_eq!(version.asset_id, "asset1");
        assert_eq!(version.version_number, 1);
        assert_eq!(version.author, "artist1");
        assert_eq!(version.file_size_bytes, 1024);
    }

    #[test]
    fn test_asset_version_tags() {
        let mut version = AssetVersion::new(
            "asset1".to_string(),
            1,
            "artist1".to_string(),
            "v1".to_string(),
            1024,
            "abc123".to_string(),
        );
        version.add_tag("rigged".to_string());
        version.add_tag("animated".to_string());
        assert!(version.has_tag("rigged"));
        assert!(version.has_tag("animated"));
        assert!(!version.has_tag("broken"));
    }

    #[test]
    fn test_asset_version_no_duplicate_tags() {
        let mut version = AssetVersion::new(
            "asset1".to_string(),
            1,
            "artist1".to_string(),
            "v1".to_string(),
            1024,
            "abc123".to_string(),
        );
        version.add_tag("rigged".to_string());
        version.add_tag("rigged".to_string());
        assert_eq!(version.tags.len(), 1);
    }

    #[test]
    fn test_asset_metadata_creation() {
        let metadata = AssetMetadata::new(
            "character_hero".to_string(),
            AssetType::Character,
            "/assets/characters/hero".to_string(),
            "artist".to_string(),
        );
        assert_eq!(metadata.name, "character_hero");
        assert_eq!(metadata.asset_type, AssetType::Character);
        assert_eq!(metadata.owner, "artist");
        assert_eq!(metadata.current_version, 0);
    }

    #[test]
    fn test_asset_metadata_add_version() {
        let mut metadata = AssetMetadata::new(
            "character_hero".to_string(),
            AssetType::Character,
            "/assets/characters/hero".to_string(),
            "artist".to_string(),
        );

        let version1 = AssetVersion::new(
            metadata.asset_id.clone(),
            1,
            "artist".to_string(),
            "v1".to_string(),
            2048,
            "hash1".to_string(),
        );

        metadata.add_version(version1).unwrap();
        assert_eq!(metadata.current_version, 1);
        assert!(metadata.get_version(1).is_some());
    }

    #[test]
    fn test_asset_metadata_duplicate_version_error() {
        let mut metadata = AssetMetadata::new(
            "character_hero".to_string(),
            AssetType::Character,
            "/assets/characters/hero".to_string(),
            "artist".to_string(),
        );

        let version1 = AssetVersion::new(
            metadata.asset_id.clone(),
            1,
            "artist".to_string(),
            "v1".to_string(),
            2048,
            "hash1".to_string(),
        );

        metadata.add_version(version1).unwrap();

        let version2 = AssetVersion::new(
            metadata.asset_id.clone(),
            1,
            "artist".to_string(),
            "v1_duplicate".to_string(),
            2048,
            "hash2".to_string(),
        );

        let result = metadata.add_version(version2);
        assert!(result.is_err());
    }

    #[test]
    fn test_asset_metadata_get_latest_version() {
        let mut metadata = AssetMetadata::new(
            "character_hero".to_string(),
            AssetType::Character,
            "/assets/characters/hero".to_string(),
            "artist".to_string(),
        );

        let v1 = AssetVersion::new(
            metadata.asset_id.clone(),
            1,
            "artist".to_string(),
            "v1".to_string(),
            2048,
            "hash1".to_string(),
        );
        let v2 = AssetVersion::new(
            metadata.asset_id.clone(),
            2,
            "artist".to_string(),
            "v2".to_string(),
            3072,
            "hash2".to_string(),
        );

        metadata.add_version(v1).unwrap();
        metadata.add_version(v2).unwrap();

        let latest = metadata.get_latest_version().unwrap();
        assert_eq!(latest.version_number, 2);
    }

    #[test]
    fn test_asset_metadata_custom_metadata() {
        let mut metadata = AssetMetadata::new(
            "character_hero".to_string(),
            AssetType::Character,
            "/assets/characters/hero".to_string(),
            "artist".to_string(),
        );

        metadata.set_metadata("rig_type".to_string(), "biped".to_string());
        metadata.set_metadata("bone_count".to_string(), "120".to_string());

        assert_eq!(metadata.get_metadata("rig_type"), Some(&"biped".to_string()));
        assert_eq!(metadata.get_metadata("bone_count"), Some(&"120".to_string()));
        assert_eq!(metadata.get_metadata("missing"), None);
    }

    #[test]
    fn test_asset_manager_register_asset() {
        let mut manager = AssetManager::new();
        let asset = AssetMetadata::new(
            "hero".to_string(),
            AssetType::Character,
            "/assets/characters/hero".to_string(),
            "artist".to_string(),
        );

        let result = manager.register_asset(asset);
        assert!(result.is_ok());
        assert_eq!(manager.asset_count(), 1);
    }

    #[test]
    fn test_asset_manager_duplicate_asset_error() {
        let mut manager = AssetManager::new();
        let asset1 = AssetMetadata::new(
            "hero".to_string(),
            AssetType::Character,
            "/assets/characters/hero".to_string(),
            "artist".to_string(),
        );
        let asset2 = AssetMetadata::new(
            "hero".to_string(),
            AssetType::Character,
            "/assets/characters/hero2".to_string(),
            "artist".to_string(),
        );

        manager.register_asset(asset1).unwrap();
        let result = manager.register_asset(asset2);
        assert!(result.is_err());
    }

    #[test]
    fn test_asset_manager_get_asset() {
        let mut manager = AssetManager::new();
        let asset = AssetMetadata::new(
            "hero".to_string(),
            AssetType::Character,
            "/assets/characters/hero".to_string(),
            "artist".to_string(),
        );
        let asset_id = asset.asset_id.clone();

        manager.register_asset(asset).unwrap();
        let retrieved = manager.get_asset(&asset_id);
        assert!(retrieved.is_some());
        assert_eq!(retrieved.unwrap().name, "hero");
    }

    #[test]
    fn test_asset_manager_get_asset_by_name() {
        let mut manager = AssetManager::new();
        let asset = AssetMetadata::new(
            "hero".to_string(),
            AssetType::Character,
            "/assets/characters/hero".to_string(),
            "artist".to_string(),
        );

        manager.register_asset(asset).unwrap();
        let retrieved = manager.get_asset_by_name("hero");
        assert!(retrieved.is_some());
        assert_eq!(retrieved.unwrap().asset_type, AssetType::Character);
    }

    #[test]
    fn test_asset_manager_list_assets() {
        let mut manager = AssetManager::new();
        for i in 0..5 {
            let asset = AssetMetadata::new(
                format!("asset_{}", i),
                AssetType::Character,
                format!("/assets/char{}", i),
                "artist".to_string(),
            );
            manager.register_asset(asset).unwrap();
        }

        assert_eq!(manager.list_assets().len(), 5);
    }

    #[test]
    fn test_asset_manager_list_assets_by_type() {
        let mut manager = AssetManager::new();

        for i in 0..3 {
            let asset = AssetMetadata::new(
                format!("character_{}", i),
                AssetType::Character,
                format!("/assets/char{}", i),
                "artist".to_string(),
            );
            manager.register_asset(asset).unwrap();
        }

        for i in 0..2 {
            let asset = AssetMetadata::new(
                format!("prop_{}", i),
                AssetType::Prop,
                format!("/assets/prop{}", i),
                "artist".to_string(),
            );
            manager.register_asset(asset).unwrap();
        }

        let characters = manager.list_assets_by_type(&AssetType::Character);
        let props = manager.list_assets_by_type(&AssetType::Prop);

        assert_eq!(characters.len(), 3);
        assert_eq!(props.len(), 2);
    }

    #[test]
    fn test_asset_manager_search_assets() {
        let mut manager = AssetManager::new();

        let asset1 = AssetMetadata::new(
            "character_hero".to_string(),
            AssetType::Character,
            "/assets/characters/hero".to_string(),
            "alice".to_string(),
        );
        let asset2 = AssetMetadata::new(
            "character_villain".to_string(),
            AssetType::Character,
            "/assets/characters/villain".to_string(),
            "bob".to_string(),
        );

        manager.register_asset(asset1).unwrap();
        manager.register_asset(asset2).unwrap();

        let results = manager.search_assets("hero");
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].name, "character_hero");

        let alice_assets = manager.search_assets("alice");
        assert_eq!(alice_assets.len(), 1);
    }

    #[test]
    fn test_asset_manager_delete_asset() {
        let mut manager = AssetManager::new();
        let asset = AssetMetadata::new(
            "hero".to_string(),
            AssetType::Character,
            "/assets/characters/hero".to_string(),
            "artist".to_string(),
        );
        let asset_id = asset.asset_id.clone();

        manager.register_asset(asset).unwrap();
        assert_eq!(manager.asset_count(), 1);

        let result = manager.delete_asset(&asset_id);
        assert!(result.is_ok());
        assert_eq!(manager.asset_count(), 0);
    }

    #[test]
    fn test_asset_manager_delete_nonexistent() {
        let mut manager = AssetManager::new();
        let result = manager.delete_asset("nonexistent");
        assert!(result.is_err());
    }

    #[test]
    fn test_large_asset_collection() {
        let mut manager = AssetManager::new();

        // Register 50K assets
        for i in 0..50000 {
            let asset_type = match i % 9 {
                0 => AssetType::Character,
                1 => AssetType::Prop,
                2 => AssetType::Environment,
                3 => AssetType::Animation,
                4 => AssetType::Audio,
                5 => AssetType::Material,
                6 => AssetType::Texture,
                7 => AssetType::Rig,
                _ => AssetType::Particle,
            };

            let asset = AssetMetadata::new(
                format!("asset_{:06}", i),
                asset_type,
                format!("/assets/asset_{:06}", i),
                format!("artist_{}", i % 100),
            );
            manager.register_asset(asset).unwrap();
        }

        assert_eq!(manager.asset_count(), 50000);
    }

    #[test]
    fn test_asset_type_variants() {
        assert_eq!(AssetType::Character, AssetType::Character);
        assert_ne!(AssetType::Character, AssetType::Prop);

        let unknown = AssetType::Unknown("custom_type".to_string());
        assert_eq!(unknown, AssetType::Unknown("custom_type".to_string()));
    }
}
