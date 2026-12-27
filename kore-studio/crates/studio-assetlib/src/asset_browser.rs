//! Asset browser with thumbnailing and search capabilities

use crate::{AssetLibError, AssetMetadata, Result};
use image::{ImageBuffer, Rgba};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use uuid::Uuid;

/// Thumbnail size configuration
#[derive(Debug, Clone, Copy)]
pub struct ThumbnailSize {
    pub width: u32,
    pub height: u32,
}

impl Default for ThumbnailSize {
    fn default() -> Self {
        ThumbnailSize { width: 256, height: 256 }
    }
}

/// Asset filter for browsing
#[derive(Debug, Clone, Default)]
pub struct AssetFilter {
    pub search_text: Option<String>,
    pub asset_types: Vec<String>,
    pub tags: Vec<String>,
    pub favorites_only: bool,
    pub date_range: Option<(i64, i64)>,
    pub size_range: Option<(u64, u64)>,
}

impl AssetFilter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_search(mut self, text: String) -> Self {
        self.search_text = Some(text);
        self
    }

    pub fn with_types(mut self, types: Vec<String>) -> Self {
        self.asset_types = types;
        self
    }

    pub fn with_tags(mut self, tags: Vec<String>) -> Self {
        self.tags = tags;
        self
    }

    fn matches(&self, asset: &AssetMetadata) -> bool {
        if let Some(ref search) = self.search_text {
            if !asset.name.to_lowercase().contains(&search.to_lowercase()) {
                return false;
            }
        }

        if !self.asset_types.is_empty() && !self.asset_types.contains(&asset.format) {
            return false;
        }

        if !self.tags.is_empty() {
            if !self.tags.iter().any(|t| asset.tags.contains(t)) {
                return false;
            }
        }

        if let Some((min, max)) = self.date_range {
            if asset.created_at < min || asset.created_at > max {
                return false;
            }
        }

        if let Some((min, max)) = self.size_range {
            if asset.size_bytes < min || asset.size_bytes > max {
                return false;
            }
        }

        true
    }
}

/// Thumbnail generator
pub struct ThumbnailGenerator {
    cache_dir: PathBuf,
    size: ThumbnailSize,
}

impl ThumbnailGenerator {
    pub fn new(cache_dir: PathBuf, size: ThumbnailSize) -> Self {
        ThumbnailGenerator { cache_dir, size }
    }

    pub fn generate_placeholder(&self, asset_id: &str, asset_type: &str) -> Result<PathBuf> {
        let size = self.size;
        let mut img = ImageBuffer::from_pixel(size.width, size.height, Rgba([200, 200, 200, 255]));
        let color = match asset_type {
            "fbx" | "obj" => Rgba([100, 150, 255, 255]),
            "gltf" | "glb" => Rgba([100, 200, 100, 255]),
            "usd" | "usda" => Rgba([200, 100, 200, 255]),
            _ => Rgba([150, 150, 150, 255]),
        };
        for x in 0..size.width {
            for y in 0..size.height / 2 {
                img.put_pixel(x, y, color);
            }
        }
        let filename = format!("{}.png", asset_id);
        let path = self.cache_dir.join(&filename);
        img.save(&path)?;
        Ok(path)
    }

    pub fn batch_generate(&self, assets: &[AssetMetadata]) -> Result<HashMap<String, PathBuf>> {
        let mut results = HashMap::new();
        for asset in assets {
            let thumbnail_path = self.generate_placeholder(&asset.id, &asset.format)?;
            results.insert(asset.id.clone(), thumbnail_path);
        }
        Ok(results)
    }
}

/// Asset browser
pub struct AssetBrowser {
    assets: HashMap<String, AssetMetadata>,
    favorites: std::collections::HashSet<String>,
    collections: HashMap<String, Vec<String>>,
    thumbnail_generator: ThumbnailGenerator,
}

impl AssetBrowser {
    pub fn new(cache_dir: PathBuf, thumbnail_size: ThumbnailSize) -> Self {
        let thumbnail_generator = ThumbnailGenerator::new(cache_dir, thumbnail_size);
        AssetBrowser {
            assets: HashMap::new(),
            favorites: std::collections::HashSet::new(),
            collections: HashMap::new(),
            thumbnail_generator,
        }
    }

    pub fn add_asset(&mut self, asset: AssetMetadata) {
        self.assets.insert(asset.id.clone(), asset);
    }

    pub fn remove_asset(&mut self, asset_id: &str) -> Option<AssetMetadata> {
        self.assets.remove(asset_id)
    }

    pub fn get_asset(&self, asset_id: &str) -> Option<&AssetMetadata> {
        self.assets.get(asset_id)
    }

    pub fn all_assets(&self) -> Vec<&AssetMetadata> {
        self.assets.values().collect()
    }

    pub fn search(&self, filter: &AssetFilter) -> Vec<AssetMetadata> {
        self.assets
            .values()
            .filter(|asset| {
                filter.matches(asset) && (!filter.favorites_only || self.favorites.contains(&asset.id))
            })
            .cloned()
            .collect()
    }

    pub fn add_favorite(&mut self, asset_id: String) -> Result<()> {
        if !self.assets.contains_key(&asset_id) {
            return Err(AssetLibError::AssetNotFound(asset_id));
        }
        self.favorites.insert(asset_id);
        Ok(())
    }

    pub fn remove_favorite(&mut self, asset_id: &str) -> bool {
        self.favorites.remove(asset_id)
    }

    pub fn get_favorites(&self) -> Vec<AssetMetadata> {
        self.favorites
            .iter()
            .filter_map(|id| self.assets.get(id).cloned())
            .collect()
    }

    pub fn create_collection(&mut self, _name: String) -> String {
        let id = Uuid::new_v4().to_string();
        self.collections.insert(id.clone(), Vec::new());
        id
    }

    pub fn add_to_collection(&mut self, asset_id: String, collection_id: &str) -> Result<()> {
        if !self.assets.contains_key(&asset_id) {
            return Err(AssetLibError::AssetNotFound(asset_id));
        }
        if let Some(collection) = self.collections.get_mut(collection_id) {
            collection.push(asset_id);
            Ok(())
        } else {
            Err(AssetLibError::AssetNotFound(collection_id.to_string()))
        }
    }

    pub fn get_collection(&self, collection_id: &str) -> Option<Vec<AssetMetadata>> {
        self.collections.get(collection_id).map(|ids| {
            ids.iter()
                .filter_map(|id| self.assets.get(id).cloned())
                .collect()
        })
    }

    pub fn full_text_search(&self, query: &str) -> Vec<(AssetMetadata, f32)> {
        let query_lower = query.to_lowercase();
        let mut results: Vec<_> = self.assets
            .values()
            .map(|asset| {
                let mut score = 0.0;
                if asset.name.to_lowercase() == query_lower {
                    score += 100.0;
                } else if asset.name.to_lowercase().starts_with(&query_lower) {
                    score += 50.0;
                } else if asset.name.to_lowercase().contains(&query_lower) {
                    score += 25.0;
                }
                for tag in &asset.tags {
                    if tag.to_lowercase().contains(&query_lower) {
                        score += 10.0;
                    }
                }
                (asset.clone(), score)
            })
            .filter(|(_, score)| *score > 0.0)
            .collect();

        results.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        results
    }

    pub fn get_stats(&self) -> crate::LibraryStats {
        let total_size_bytes: u64 = self.assets.values().map(|a| a.size_bytes).sum();
        let total_assets = self.assets.len();
        let mut formats = std::collections::HashSet::new();
        for asset in self.assets.values() {
            formats.insert(asset.format.clone());
        }
        crate::LibraryStats {
            total_assets,
            total_size_bytes,
            average_asset_size: if total_assets > 0 { total_size_bytes / total_assets as u64 } else { 0 },
            supported_formats: formats.into_iter().collect(),
            total_libraries: self.collections.len(),
        }
    }

    pub fn generate_thumbnails(&self) -> Result<HashMap<String, PathBuf>> {
        let assets: Vec<_> = self.assets.values().cloned().collect();
        self.thumbnail_generator.batch_generate(&assets)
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
    fn test_browser_add_assets() {
        let mut browser = AssetBrowser::new(PathBuf::from("./cache"), ThumbnailSize::default());
        let asset = sample_asset("1", "model");
        browser.add_asset(asset);
        assert_eq!(browser.all_assets().len(), 1);
    }

    #[test]
    fn test_filter_by_type() {
        let mut browser = AssetBrowser::new(PathBuf::from("./cache"), ThumbnailSize::default());
        let mut a1 = sample_asset("1", "m1");
        a1.format = "obj".to_string();
        let mut a2 = sample_asset("2", "m2");
        a2.format = "fbx".to_string();
        browser.add_asset(a1);
        browser.add_asset(a2);
        let filter = AssetFilter::new().with_types(vec!["obj".to_string()]);
        assert_eq!(browser.search(&filter).len(), 1);
    }

    #[test]
    fn test_favorites() {
        let mut browser = AssetBrowser::new(PathBuf::from("./cache"), ThumbnailSize::default());
        browser.add_asset(sample_asset("1", "model"));
        browser.add_favorite("1".to_string()).ok();
        assert_eq!(browser.get_favorites().len(), 1);
    }

    #[test]
    fn test_collections() {
        let mut browser = AssetBrowser::new(PathBuf::from("./cache"), ThumbnailSize::default());
        browser.add_asset(sample_asset("1", "m1"));
        let cid = browser.create_collection("Test".to_string());
        browser.add_to_collection("1".to_string(), &cid).ok();
        assert_eq!(browser.get_collection(&cid).unwrap().len(), 1);
    }

    #[test]
    fn test_search() {
        let mut browser = AssetBrowser::new(PathBuf::from("./cache"), ThumbnailSize::default());
        browser.add_asset(sample_asset("1", "character_model"));
        let results = browser.full_text_search("character");
        assert!(!results.is_empty());
    }
}
