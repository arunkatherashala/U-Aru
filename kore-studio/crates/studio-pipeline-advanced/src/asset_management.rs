use serde::{Deserialize, Serialize};
use chrono::{DateTime, Utc};
use uuid::Uuid;
use std::collections::HashMap;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AssetVersion {
    pub version_id: String, pub asset_id: String, pub version_number: u32,
    pub created_at: DateTime<Utc>, pub author: String, pub description: String,
    pub file_size_bytes: u64, pub checksum: String, pub tags: Vec<String>,
}

impl AssetVersion {
    pub fn new(asset_id: String, version_number: u32, author: String, description: String, file_size_bytes: u64, checksum: String) -> Self {
        Self {
            version_id: Uuid::new_v4().to_string(), asset_id, version_number, created_at: Utc::now(),
            author, description, file_size_bytes, checksum, tags: Vec::new(),
        }
    }

    pub fn add_tag(&mut self, tag: String) {
        if !self.tags.contains(&tag) { self.tags.push(tag); }
    }

    pub fn has_tag(&self, tag: &str) -> bool {
        self.tags.iter().any(|t| t == tag)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AssetMetadata {
    pub asset_id: String, pub name: String, pub asset_type: AssetType,
    pub path: String, pub created_at: DateTime<Utc>, pub updated_at: DateTime<Utc>,
    pub owner: String, pub current_version: u32, pub versions: Vec<AssetVersion>,
    pub metadata: HashMap<String, String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum AssetType {
    Character, Prop, Environment, Animation, Audio, Material, Texture, Rig, Particle, Unknown(String),
}

impl AssetMetadata {
    pub fn new(name: String, asset_type: AssetType, path: String, owner: String) -> Self {
        Self {
            asset_id: Uuid::new_v4().to_string(), name, asset_type, path,
            created_at: Utc::now(), updated_at: Utc::now(), owner,
            current_version: 0, versions: Vec::new(), metadata: HashMap::new(),
        }
    }

    pub fn add_version(&mut self, version: AssetVersion) -> Result<(), String> {
        if self.versions.iter().any(|v| v.version_number == version.version_number) {
            return Err(format!("Version exists"));
        }
        self.versions.push(version);
        self.current_version = self.versions.len() as u32;
        self.updated_at = Utc::now();
        Ok(())
    }

    pub fn get_latest_version(&self) -> Option<&AssetVersion> {
        self.versions.last()
    }

    pub fn version_count(&self) -> usize {
        self.versions.len()
    }
}

pub struct AssetManager {
    assets: HashMap<String, AssetMetadata>,
    asset_index: HashMap<String, String>,
}

impl AssetManager {
    pub fn new() -> Self {
        Self { assets: HashMap::new(), asset_index: HashMap::new() }
    }

    pub fn register_asset(&mut self, metadata: AssetMetadata) -> Result<String, String> {
        if self.asset_index.contains_key(&metadata.name) {
            return Err(format!("Asset exists"));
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

    pub fn list_assets(&self) -> Vec<&AssetMetadata> {
        self.assets.values().collect()
    }

    pub fn list_assets_by_type(&self, asset_type: &AssetType) -> Vec<&AssetMetadata> {
        self.assets.values().filter(|a| a.asset_type == *asset_type).collect()
    }

    pub fn asset_count(&self) -> usize {
        self.assets.len()
    }

    pub fn search_assets(&self, query: &str) -> Vec<&AssetMetadata> {
        self.assets.values().filter(|a| a.name.contains(query)).collect()
    }

    pub fn delete_asset(&mut self, asset_id: &str) -> Result<(), String> {
        if let Some(asset) = self.assets.remove(asset_id) {
            self.asset_index.remove(&asset.name);
            Ok(())
        } else {
            Err(format!("Not found"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_asset_version_creation() {
        let v = AssetVersion::new("a1".to_string(), 1, "artist".to_string(), "v1".to_string(), 1024, "abc");
        assert_eq!(v.version_number, 1);
    }

    #[test]
    fn test_asset_version_tags() {
        let mut v = AssetVersion::new("a1".to_string(), 1, "art".to_string(), "v1".to_string(), 1024, "abc");
        v.add_tag("tag1".to_string());
        assert!(v.has_tag("tag1"));
    }

    #[test]
    fn test_asset_metadata_creation() {
        let m = AssetMetadata::new("ch".to_string(), AssetType::Character, "/path".to_string(), "art".to_string());
        assert_eq!(m.name, "ch");
    }

    #[test]
    fn test_asset_manager_register() {
        let mut mgr = AssetManager::new();
        let m = AssetMetadata::new("ch".to_string(), AssetType::Character, "/path".to_string(), "art".to_string());
        assert!(mgr.register_asset(m).is_ok());
        assert_eq!(mgr.asset_count(), 1);
    }

    #[test]
    fn test_asset_manager_get() {
        let mut mgr = AssetManager::new();
        let m = AssetMetadata::new("ch".to_string(), AssetType::Character, "/path".to_string(), "art".to_string());
        let id = m.asset_id.clone();
        mgr.register_asset(m).unwrap();
        assert!(mgr.get_asset(&id).is_some());
    }

    #[test]
    fn test_asset_manager_list_by_type() {
        let mut mgr = AssetManager::new();
        for i in 0..3 {
            let m = AssetMetadata::new(format!("ch{}", i), AssetType::Character, "/path".to_string(), "art".to_string());
            mgr.register_asset(m).unwrap();
        }
        assert_eq!(mgr.list_assets_by_type(&AssetType::Character).len(), 3);
    }

    #[test]
    fn test_asset_manager_search() {
        let mut mgr = AssetManager::new();
        let m = AssetMetadata::new("character_hero".to_string(), AssetType::Character, "/path".to_string(), "art".to_string());
        mgr.register_asset(m).unwrap();
        assert_eq!(mgr.search_assets("hero").len(), 1);
    }

    #[test]
    fn test_asset_manager_delete() {
        let mut mgr = AssetManager::new();
        let m = AssetMetadata::new("ch".to_string(), AssetType::Character, "/path".to_string(), "art".to_string());
        let id = m.asset_id.clone();
        mgr.register_asset(m).unwrap();
        mgr.delete_asset(&id).unwrap();
        assert_eq!(mgr.asset_count(), 0);
    }

    #[test]
    fn test_large_collection() {
        let mut mgr = AssetManager::new();
        for i in 0..50000 {
            let atype = match i % 9 {
                0 => AssetType::Character, 1 => AssetType::Prop, 2 => AssetType::Environment,
                3 => AssetType::Animation, 4 => AssetType::Audio, 5 => AssetType::Material,
                6 => AssetType::Texture, 7 => AssetType::Rig, _ => AssetType::Particle,
            };
            let m = AssetMetadata::new(format!("asset_{:06}", i), atype, format!("/a{}", i), format!("art_{}", i % 100));
            mgr.register_asset(m).unwrap();
        }
        assert_eq!(mgr.asset_count(), 50000);
    }

    #[test]
    fn test_asset_type_variants() {
        assert_eq!(AssetType::Character, AssetType::Character);
        assert_ne!(AssetType::Character, AssetType::Prop);
    }

    #[test]
    fn test_asset_metadata_add_version() {
        let mut m = AssetMetadata::new("ch".to_string(), AssetType::Character, "/path".to_string(), "art".to_string());
        let v = AssetVersion::new(m.asset_id.clone(), 1, "art".to_string(), "v1".to_string(), 2048, "hash1");
        m.add_version(v).unwrap();
        assert_eq!(m.current_version, 1);
    }

    #[test]
    fn test_list_all_assets() {
        let mut mgr = AssetManager::new();
        for i in 0..5 {
            let m = AssetMetadata::new(format!("asset_{}", i), AssetType::Character, format!("/path{}", i), "art".to_string());
            mgr.register_asset(m).unwrap();
        }
        assert_eq!(mgr.list_assets().len(), 5);
    }

    #[test]
    fn test_delete_nonexistent() {
        let mut mgr = AssetManager::new();
        assert!(mgr.delete_asset("nonexist").is_err());
    }

    #[test]
    fn test_asset_version_no_dup_tags() {
        let mut v = AssetVersion::new("a1".to_string(), 1, "art".to_string(), "v1".to_string(), 1024, "abc");
        v.add_tag("t1".to_string());
        v.add_tag("t1".to_string());
        assert_eq!(v.tags.len(), 1);
    }

    #[test]
    fn test_asset_manager_duplicate_error() {
        let mut mgr = AssetManager::new();
        let m1 = AssetMetadata::new("hero".to_string(), AssetType::Character, "/path1".to_string(), "art".to_string());
        let m2 = AssetMetadata::new("hero".to_string(), AssetType::Character, "/path2".to_string(), "art".to_string());
        mgr.register_asset(m1).unwrap();
        assert!(mgr.register_asset(m2).is_err());
    }

    #[test]
    fn test_asset_manager_get_by_name() {
        let mut mgr = AssetManager::new();
        let m = AssetMetadata::new("hero".to_string(), AssetType::Character, "/path".to_string(), "art".to_string());
        mgr.register_asset(m).unwrap();
        assert!(mgr.get_asset_by_name("hero").is_some());
    }

    #[test]
    fn test_asset_metadata_latest_version() {
        let mut m = AssetMetadata::new("ch".to_string(), AssetType::Character, "/path".to_string(), "art".to_string());
        let v1 = AssetVersion::new(m.asset_id.clone(), 1, "art".to_string(), "v1".to_string(), 2048, "h1");
        let v2 = AssetVersion::new(m.asset_id.clone(), 2, "art".to_string(), "v2".to_string(), 3072, "h2");
        m.add_version(v1).unwrap();
        m.add_version(v2).unwrap();
        assert_eq!(m.get_latest_version().unwrap().version_number, 2);
    }
}
