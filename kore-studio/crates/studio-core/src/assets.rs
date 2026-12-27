//! Asset management with versioning and search.

use std::collections::BTreeMap;
use std::time::SystemTime;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum AssetType {
    Animation, Character, Body, Rig, Material, Mesh, Texture, Model,
    Terrain, Sky, Effect, Sound, Video, Unknown,
}

#[derive(Clone, Debug)]
pub struct AssetVersion {
    pub version_number: usize,
    pub timestamp: SystemTime,
    pub file_hash: String,
    pub metadata: String,
}

#[derive(Clone, Debug)]
pub struct Asset {
    pub id: String,
    pub path: String,
    pub name: String,
    pub asset_type: AssetType,
    pub description: Option<String>,
    pub versions: Vec<AssetVersion>,
    pub tags: Vec<String>,
}

pub struct AssetFilter {
    pub asset_type: Option<AssetType>,
    pub name_contains: Option<String>,
    pub tags: Vec<String>,
}

impl AssetFilter {
    pub fn new() -> Self {
        AssetFilter {
            asset_type: None,
            name_contains: None,
            tags: Vec::new(),
        }
    }
}

#[derive(Debug)]
pub enum AssetError {
    NotFound(String),
    AlreadyExists(String),
}

pub type AssetResult<T> = Result<T, AssetError>;

pub struct AssetLibrary {
    assets: BTreeMap<String, Asset>,
}

impl AssetLibrary {
    pub fn new() -> Self {
        AssetLibrary { assets: BTreeMap::new() }
    }

    pub fn add_asset(&mut self, asset: Asset) -> AssetResult<()> {
        if self.assets.contains_key(&asset.id) {
            return Err(AssetError::AlreadyExists(asset.id));
        }
        self.assets.insert(asset.id.clone(), asset);
        Ok(())
    }

    pub fn get_asset(&self, id: &str) -> AssetResult<Asset> {
        self.assets
            .get(id)
            .cloned()
            .ok_or_else(|| AssetError::NotFound(id.to_string()))
    }

    pub fn add_version(&mut self, asset_id: &str, version: AssetVersion) -> AssetResult<()> {
        if let Some(asset) = self.assets.get_mut(asset_id) {
            asset.versions.push(version);
            Ok(())
        } else {
            Err(AssetError::NotFound(asset_id.to_string()))
        }
    }

    pub fn filter_by_type(&self, ty: AssetType) -> Vec<Asset> {
        self.assets
            .values()
            .filter(|a| a.asset_type == ty)
            .cloned()
            .collect()
    }

    pub fn all_assets(&self) -> Vec<Asset> {
        self.assets.values().cloned().collect()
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

    #[test]
    fn test_library() {
        let mut lib = AssetLibrary::new();
        let asset = Asset {
            id: "test".into(),
            path: "killer/test".into(),
            name: "Test".into(),
            asset_type: AssetType::Material,
            description: None,
            versions: vec![],
            tags: vec![],
        };
        lib.add_asset(asset).unwrap();
        assert_eq!(lib.all_assets().len(), 1);
    }
}
