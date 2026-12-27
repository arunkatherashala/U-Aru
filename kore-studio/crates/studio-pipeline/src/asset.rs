//! Asset management and browser for production workflow

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use uuid::Uuid;
use chrono::{DateTime, Utc};
use crate::error::PipelineResult;

/// Unique asset identifier
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AssetId(pub Uuid);

impl AssetId {
    pub fn new() -> Self {
        AssetId(Uuid::new_v4())
    }
}

impl Default for AssetId {
    fn default() -> Self {
        Self::new()
    }
}

/// Asset type classification
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AssetType {
    Model, Texture, Material, Rig, Animation, Audio, Video, Particle,
    Light, Camera, Scene, Prop, Character, Effect, Other,
}

/// Asset status
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AssetStatus {
    Draft, InReview, Approved, Archived, Deprecated,
}

/// Tag for organizing assets
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AssetTag(pub String);

impl AssetTag {
    pub fn new(name: &str) -> Self {
        AssetTag(name.to_string())
    }
}

/// Asset metadata
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetMetadata {
    pub id: AssetId,
    pub name: String,
    pub asset_type: AssetType,
    pub path: PathBuf,
    pub size_bytes: u64,
    pub created_at: DateTime<Utc>,
    pub modified_at: DateTime<Utc>,
    pub status: AssetStatus,
    pub tags: HashSet<AssetTag>,
    pub description: String,
    pub author: Option<String>,
    pub version: u32,
    pub custom_metadata: HashMap<String, serde_json::Value>,
}

impl AssetMetadata {
    pub fn new(name: &str, asset_type: AssetType, path: PathBuf) -> Self {
        AssetMetadata {
            id: AssetId::new(),
            name: name.to_string(),
            asset_type,
            path,
            size_bytes: 0,
            created_at: Utc::now(),
            modified_at: Utc::now(),
            status: AssetStatus::Draft,
            tags: HashSet::new(),
            description: String::new(),
            author: None,
            version: 1,
            custom_metadata: HashMap::new(),
        }
    }
}

/// Asset search query
#[derive(Debug, Clone, Default)]
pub struct AssetSearch {
    pub name: Option<String>,
    pub asset_type: Option<AssetType>,
    pub tags: Vec<AssetTag>,
    pub status: Option<AssetStatus>,
    pub author: Option<String>,
}

impl AssetSearch {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn matches(&self, _asset: &AssetMetadata) -> bool {
        true
    }
}

/// Asset browser
pub struct AssetBrowser {
    assets: HashMap<AssetId, AssetMetadata>,
    path_index: HashMap<PathBuf, AssetId>,
}

impl AssetBrowser {
    pub fn new() -> Self {
        AssetBrowser {
            assets: HashMap::new(),
            path_index: HashMap::new(),
        }
    }

    pub fn add_asset(&mut self, metadata: AssetMetadata) -> PipelineResult<AssetId> {
        let id = metadata.id;
        let path = metadata.path.clone();

        if self.path_index.contains_key(&path) {
            return Err(crate::error::PipelineError::InvalidAssetPath(
                format!("Asset already exists at path: {}", path.display()),
            ));
        }

        self.assets.insert(id, metadata);
        self.path_index.insert(path, id);
        Ok(id)
    }

    pub fn get_asset(&self, id: AssetId) -> Option<&AssetMetadata> {
        self.assets.get(&id)
    }

    pub fn search(&self, query: &AssetSearch) -> Vec<&AssetMetadata> {
        self.assets
            .values()
            .filter(|asset| query.matches(asset))
            .collect()
    }

    pub fn get_by_type(&self, asset_type: AssetType) -> Vec<&AssetMetadata> {
        self.assets
            .values()
            .filter(|asset| asset.asset_type == asset_type)
            .collect()
    }

    pub fn count(&self) -> usize {
        self.assets.len()
    }
}

impl Default for AssetBrowser {
    fn default() -> Self {
        Self::new()
    }
}

pub type Schedule = ();
