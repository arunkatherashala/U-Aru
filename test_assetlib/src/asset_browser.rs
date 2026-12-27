use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use regex::Regex;
use sha2::{Sha256, Digest};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Asset {
    pub id: String,
    pub name: String,
    pub asset_type: AssetType,
    pub path: String,
    pub thumbnail_path: Option<String>,
    pub tags: Vec<String>,
    pub size_bytes: u64,
    pub created_at: String,
    pub metadata: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum AssetType {
    Mesh,
    Texture,
    Material,
    Rig,
    Animation,
    Audio,
    Video,
    Shader,
    Script,
    Other(String),
}

#[derive(Debug, Clone)]
pub struct SearchQuery {
    pub keywords: Vec<String>,
    pub asset_types: Vec<AssetType>,
    pub tags: Vec<String>,
    pub size_min: Option<u64>,
    pub size_max: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Thumbnail {
    pub asset_id: String,
    pub path: String,
    pub width: u32,
    pub height: u32,
    pub format: String,
}

pub struct AssetBrowser {
    assets: HashMap<String, Asset>,
    search_index: HashMap<String, Vec<String>>,
    thumbnails: HashMap<String, Thumbnail>,
}

impl AssetBrowser {
    pub fn new() -> Self {
        AssetBrowser {
            assets: HashMap::new(),
            search_index: HashMap::new(),
            thumbnails: HashMap::new(),
        }
    }

    pub fn add_asset(&mut self, asset: Asset) -> Result<String, String> {
        if asset.id.is_empty() {
            return Err("Asset ID cannot be empty".to_string());
        }

        let id = asset.id.clone();
        self.assets.insert(id.clone(), asset.clone());

        // Build search index
        self.index_asset(&asset);

        Ok(id)
    }

    fn index_asset(&mut self, asset: &Asset) {
        let mut keywords = Vec::new();
        keywords.push(asset.name.to_lowercase());
        keywords.extend(asset.tags.iter().map(|t| t.to_lowercase()));

        for keyword in keywords {
            self.search_index
                .entry(keyword)
                .or_insert_with(Vec::new)
                .push(asset.id.clone());
        }
    }

    pub fn search(&self, query: &SearchQuery) -> Vec<Asset> {
        let mut results = Vec::new();

        for asset in self.assets.values() {
            // Filter by asset type
            if !query.asset_types.is_empty()
                && !query.asset_types.iter().any(|t| t == &asset.asset_type) {
                continue;
            }

            // Filter by size
            if let Some(min) = query.size_min {
                if asset.size_bytes < min {
                    continue;
                }
            }
            if let Some(max) = query.size_max {
                if asset.size_bytes > max {
                    continue;
                }
            }

            // Filter by tags
            if !query.tags.is_empty() {
                let has_all_tags = query.tags.iter().all(|tag| {
                    asset.tags.iter().any(|a| a.to_lowercase() == tag.to_lowercase())
                });
                if !has_all_tags {
                    continue;
                }
            }

            // Filter by keywords
            if !query.keywords.is_empty() {
                let matches_keyword = query.keywords.iter().any(|kw| {
                    asset.name.to_lowercase().contains(&kw.to_lowercase())
                        || asset.tags.iter().any(|t| t.to_lowercase().contains(&kw.to_lowercase()))
                });
                if !matches_keyword {
                    continue;
                }
            }

            results.push(asset.clone());
        }

        results
    }

    pub fn search_by_regex(&self, pattern: &str) -> Result<Vec<Asset>, String> {
        let regex = Regex::new(pattern).map_err(|e| format!("Invalid regex: {}", e))?;

        let results = self.assets
            .values()
            .filter(|asset| regex.is_match(&asset.name))
            .cloned()
            .collect();

        Ok(results)
    }

    pub fn get_asset(&self, asset_id: &str) -> Option<Asset> {
        self.assets.get(asset_id).cloned()
    }

    pub fn add_thumbnail(&mut self, thumbnail: Thumbnail) -> Result<(), String> {
        if !self.assets.contains_key(&thumbnail.asset_id) {
            return Err(format!("Asset {} not found", thumbnail.asset_id));
        }
        self.thumbnails.insert(thumbnail.asset_id.clone(), thumbnail);
        Ok(())
    }

    pub fn get_thumbnail(&self, asset_id: &str) -> Option<Thumbnail> {
        self.thumbnails.get(asset_id).cloned()
    }

    pub fn list_assets(&self) -> Vec<Asset> {
        self.assets.values().cloned().collect()
    }

    pub fn asset_count(&self) -> usize {
        self.assets.len()
    }

    pub fn generate_asset_hash(&self, asset_id: &str) -> Option<String> {
        self.assets.get(asset_id).map(|asset| {
            let mut hasher = Sha256::new();
            hasher.update(asset.id.as_bytes());
            hasher.update(asset.path.as_bytes());
            format!("{:x}", hasher.finalize())
        })
    }

    pub fn filter_by_type(&self, asset_type: &AssetType) -> Vec<Asset> {
        self.assets
            .values()
            .filter(|a| &a.asset_type == asset_type)
            .cloned()
            .collect()
    }

    pub fn get_asset_stats(&self) -> AssetStats {
        let mut type_counts = HashMap::new();
        let mut total_size = 0u64;

        for asset in self.assets.values() {
            *type_counts.entry(format!("{:?}", asset.asset_type))
                .or_insert(0) += 1;
            total_size += asset.size_bytes;
        }

        AssetStats {
            total_assets: self.assets.len(),
            total_size_bytes: total_size,
            type_distribution: type_counts,
            thumbnail_count: self.thumbnails.len(),
        }
    }

    pub fn remove_asset(&mut self, asset_id: &str) -> Option<Asset> {
        let asset = self.assets.remove(asset_id);
        self.thumbnails.remove(asset_id);
        asset
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetStats {
    pub total_assets: usize,
    pub total_size_bytes: u64,
    pub type_distribution: HashMap<String, usize>,
    pub thumbnail_count: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_asset(id: &str, name: &str, asset_type: AssetType) -> Asset {
        Asset {
            id: id.to_string(),
            name: name.to_string(),
            asset_type,
            path: format!("/assets/{}", name),
            thumbnail_path: Some(format!("/thumbs/{}.png", name)),
            tags: vec!["test".to_string()],
            size_bytes: 1024,
            created_at: "2024-01-01".to_string(),
            metadata: HashMap::new(),
        }
    }

    #[test]
    fn test_new_browser() {
        let browser = AssetBrowser::new();
        assert_eq!(browser.asset_count(), 0);
    }

    #[test]
    fn test_add_single_asset() {
        let mut browser = AssetBrowser::new();
        let asset = create_test_asset("asset1", "test_mesh", AssetType::Mesh);
        let result = browser.add_asset(asset);
        assert!(result.is_ok());
        assert_eq!(browser.asset_count(), 1);
    }

    #[test]
    fn test_add_multiple_assets() {
        let mut browser = AssetBrowser::new();
        for i in 0..100 {
            let asset = create_test_asset(&format!("asset{}", i), &format!("mesh{}", i), AssetType::Mesh);
            browser.add_asset(asset).unwrap();
        }
        assert_eq!(browser.asset_count(), 100);
    }

    #[test]
    fn test_add_50k_assets() {
        let mut browser = AssetBrowser::new();
        for i in 0..50000 {
            let asset = Asset {
                id: format!("asset{}", i),
                name: format!("asset_name_{}", i),
                asset_type: AssetType::Mesh,
                path: format!("/assets/mesh_{}", i),
                thumbnail_path: Some(format!("/thumbs/mesh_{}.png", i)),
                tags: vec![format!("tag_{}", i % 100)],
                size_bytes: 1024 + (i as u64 * 10),
                created_at: "2024-01-01".to_string(),
                metadata: HashMap::new(),
            };
            browser.add_asset(asset).unwrap();
        }
        assert_eq!(browser.asset_count(), 50000);
    }

    #[test]
    fn test_get_asset() {
        let mut browser = AssetBrowser::new();
        let asset = create_test_asset("asset1", "test_mesh", AssetType::Mesh);
        browser.add_asset(asset.clone()).unwrap();

        let retrieved = browser.get_asset("asset1");
        assert!(retrieved.is_some());
        assert_eq!(retrieved.unwrap(), asset);
    }

    #[test]
    fn test_search_by_keyword() {
        let mut browser = AssetBrowser::new();
        let asset1 = create_test_asset("asset1", "character_mesh", AssetType::Mesh);
        let asset2 = create_test_asset("asset2", "environment_mesh", AssetType::Mesh);

        browser.add_asset(asset1).unwrap();
        browser.add_asset(asset2).unwrap();

        let query = SearchQuery {
            keywords: vec!["character".to_string()],
            asset_types: vec![],
            tags: vec![],
            size_min: None,
            size_max: None,
        };

        let results = browser.search(&query);
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].name, "character_mesh");
    }

    #[test]
    fn test_search_by_type() {
        let mut browser = AssetBrowser::new();
        let mesh = create_test_asset("asset1", "mesh", AssetType::Mesh);
        let texture = create_test_asset("asset2", "texture", AssetType::Texture);

        browser.add_asset(mesh).unwrap();
        browser.add_asset(texture).unwrap();

        let query = SearchQuery {
            keywords: vec![],
            asset_types: vec![AssetType::Mesh],
            tags: vec![],
            size_min: None,
            size_max: None,
        };

        let results = browser.search(&query);
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].asset_type, AssetType::Mesh);
    }

    #[test]
    fn test_search_by_tags() {
        let mut browser = AssetBrowser::new();
        let mut asset = create_test_asset("asset1", "mesh", AssetType::Mesh);
        asset.tags = vec!["character".to_string(), "humanoid".to_string()];

        browser.add_asset(asset).unwrap();

        let query = SearchQuery {
            keywords: vec![],
            asset_types: vec![],
            tags: vec!["character".to_string()],
            size_min: None,
            size_max: None,
        };

        let results = browser.search(&query);
        assert_eq!(results.len(), 1);
    }

    #[test]
    fn test_search_by_size() {
        let mut browser = AssetBrowser::new();
        let mut asset1 = create_test_asset("asset1", "small", AssetType::Mesh);
        asset1.size_bytes = 100;

        let mut asset2 = create_test_asset("asset2", "large", AssetType::Mesh);
        asset2.size_bytes = 10000;

        browser.add_asset(asset1).unwrap();
        browser.add_asset(asset2).unwrap();

        let query = SearchQuery {
            keywords: vec![],
            asset_types: vec![],
            tags: vec![],
            size_min: Some(1000),
            size_max: None,
        };

        let results = browser.search(&query);
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].name, "large");
    }

    #[test]
    fn test_add_thumbnail() {
        let mut browser = AssetBrowser::new();
        let asset = create_test_asset("asset1", "mesh", AssetType::Mesh);
        browser.add_asset(asset).unwrap();

        let thumbnail = Thumbnail {
            asset_id: "asset1".to_string(),
            path: "/thumbs/asset1.png".to_string(),
            width: 128,
            height: 128,
            format: "PNG".to_string(),
        };

        let result = browser.add_thumbnail(thumbnail);
        assert!(result.is_ok());
    }

    #[test]
    fn test_get_thumbnail() {
        let mut browser = AssetBrowser::new();
        let asset = create_test_asset("asset1", "mesh", AssetType::Mesh);
        browser.add_asset(asset).unwrap();

        let thumbnail = Thumbnail {
            asset_id: "asset1".to_string(),
            path: "/thumbs/asset1.png".to_string(),
            width: 256,
            height: 256,
            format: "PNG".to_string(),
        };

        browser.add_thumbnail(thumbnail.clone()).unwrap();
        let retrieved = browser.get_thumbnail("asset1");
        assert!(retrieved.is_some());
    }

    #[test]
    fn test_search_by_regex() {
        let mut browser = AssetBrowser::new();
        let asset1 = create_test_asset("asset1", "mesh_01_v1", AssetType::Mesh);
        let asset2 = create_test_asset("asset2", "texture_02_v2", AssetType::Texture);

        browser.add_asset(asset1).unwrap();
        browser.add_asset(asset2).unwrap();

        let results = browser.search_by_regex("mesh.*").unwrap();
        assert_eq!(results.len(), 1);
    }

    #[test]
    fn test_filter_by_type() {
        let mut browser = AssetBrowser::new();
        for i in 0..10 {
            let asset = create_test_asset(&format!("mesh{}", i), &format!("mesh_{}", i), AssetType::Mesh);
            browser.add_asset(asset).unwrap();
        }
        for i in 0..5 {
            let asset = create_test_asset(&format!("texture{}", i), &format!("texture_{}", i), AssetType::Texture);
            browser.add_asset(asset).unwrap();
        }

        let meshes = browser.filter_by_type(&AssetType::Mesh);
        assert_eq!(meshes.len(), 10);
    }

    #[test]
    fn test_asset_stats() {
        let mut browser = AssetBrowser::new();
        let asset1 = create_test_asset("asset1", "mesh", AssetType::Mesh);
        let asset2 = create_test_asset("asset2", "texture", AssetType::Texture);

        browser.add_asset(asset1).unwrap();
        browser.add_asset(asset2).unwrap();

        let stats = browser.get_asset_stats();
        assert_eq!(stats.total_assets, 2);
    }

    #[test]
    fn test_remove_asset() {
        let mut browser = AssetBrowser::new();
        let asset = create_test_asset("asset1", "mesh", AssetType::Mesh);
        browser.add_asset(asset.clone()).unwrap();

        let removed = browser.remove_asset("asset1");
        assert_eq!(removed, Some(asset));
        assert_eq!(browser.asset_count(), 0);
    }

    #[test]
    fn test_list_all_assets() {
        let mut browser = AssetBrowser::new();
        for i in 0..20 {
            let asset = create_test_asset(&format!("asset{}", i), &format!("asset_{}", i), AssetType::Mesh);
            browser.add_asset(asset).unwrap();
        }

        let list = browser.list_assets();
        assert_eq!(list.len(), 20);
    }

    #[test]
    fn test_generate_asset_hash() {
        let mut browser = AssetBrowser::new();
        let asset = create_test_asset("asset1", "mesh", AssetType::Mesh);
        browser.add_asset(asset).unwrap();

        let hash = browser.generate_asset_hash("asset1");
        assert!(hash.is_some());
        assert!(hash.unwrap().len() > 0);
    }

    #[test]
    fn test_add_asset_with_empty_id() {
        let mut browser = AssetBrowser::new();
        let asset = Asset {
            id: "".to_string(),
            name: "mesh".to_string(),
            asset_type: AssetType::Mesh,
            path: "/assets/mesh".to_string(),
            thumbnail_path: None,
            tags: vec![],
            size_bytes: 1024,
            created_at: "2024-01-01".to_string(),
            metadata: HashMap::new(),
        };

        let result = browser.add_asset(asset);
        assert!(result.is_err());
    }

    #[test]
    fn test_add_thumbnail_for_nonexistent_asset() {
        let mut browser = AssetBrowser::new();
        let thumbnail = Thumbnail {
            asset_id: "nonexistent".to_string(),
            path: "/thumbs/nonexistent.png".to_string(),
            width: 128,
            height: 128,
            format: "PNG".to_string(),
        };

        let result = browser.add_thumbnail(thumbnail);
        assert!(result.is_err());
    }

    #[test]
    fn test_complex_search_query() {
        let mut browser = AssetBrowser::new();
        let mut asset = create_test_asset("asset1", "character_model_v2", AssetType::Mesh);
        asset.tags = vec!["character".to_string(), "humanoid".to_string()];
        asset.size_bytes = 5000;

        browser.add_asset(asset).unwrap();

        let query = SearchQuery {
            keywords: vec!["character".to_string()],
            asset_types: vec![AssetType::Mesh],
            tags: vec!["humanoid".to_string()],
            size_min: Some(1000),
            size_max: Some(10000),
        };

        let results = browser.search(&query);
        assert_eq!(results.len(), 1);
    }
}
