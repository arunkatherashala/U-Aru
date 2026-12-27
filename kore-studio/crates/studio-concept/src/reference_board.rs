use glam::Vec2;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Reference image metadata
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ReferenceImage {
    pub id: String,
    pub name: String,
    pub path: String,
    pub width: u32,
    pub height: u32,
    pub tags: Vec<String>,
    pub position: Vec2,
    pub scale: f32,
    pub rotation: f32,
    pub opacity: f32,
    pub visible: bool,
}

impl ReferenceImage {
    pub fn new(id: String, name: String, path: String, width: u32, height: u32) -> Self {
        Self {
            id,
            name,
            path,
            width,
            height,
            tags: Vec::new(),
            position: Vec2::ZERO,
            scale: 1.0,
            rotation: 0.0,
            opacity: 1.0,
            visible: true,
        }
    }

    pub fn with_position(mut self, position: Vec2) -> Self {
        self.position = position;
        self
    }

    pub fn with_scale(mut self, scale: f32) -> Self {
        self.scale = scale.max(0.1);
        self
    }

    pub fn with_rotation(mut self, rotation: f32) -> Self {
        self.rotation = rotation % 360.0;
        self
    }

    pub fn with_opacity(mut self, opacity: f32) -> Self {
        self.opacity = opacity.max(0.0).min(1.0);
        self
    }

    pub fn add_tag(&mut self, tag: String) {
        if !self.tags.contains(&tag) {
            self.tags.push(tag);
        }
    }

    pub fn remove_tag(&mut self, tag: &str) {
        self.tags.retain(|t| t != tag);
    }

    pub fn has_tag(&self, tag: &str) -> bool {
        self.tags.contains(&tag.to_string())
    }

    pub fn get_bounds(&self) -> (Vec2, Vec2) {
        let scaled_width = self.width as f32 * self.scale;
        let scaled_height = self.height as f32 * self.scale;
        let min = self.position;
        let max = self.position + Vec2::new(scaled_width, scaled_height);
        (min, max)
    }

    pub fn aspect_ratio(&self) -> f32 {
        if self.height == 0 {
            1.0
        } else {
            self.width as f32 / self.height as f32
        }
    }

    pub fn pixel_count(&self) -> u64 {
        self.width as u64 * self.height as u64
    }
}

impl Default for ReferenceImage {
    fn default() -> Self {
        Self::new(
            "default".to_string(),
            "Default".to_string(),
            "".to_string(),
            0,
            0,
        )
    }
}

/// A reference board containing multiple reference images
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ReferenceBoard {
    pub id: String,
    pub name: String,
    pub images: HashMap<String, ReferenceImage>,
    pub tags: Vec<String>,
    pub created_at: u64,
    pub modified_at: u64,
}

impl ReferenceBoard {
    pub fn new(id: String, name: String, timestamp: u64) -> Self {
        Self {
            id,
            name,
            images: HashMap::new(),
            tags: Vec::new(),
            created_at: timestamp,
            modified_at: timestamp,
        }
    }

    pub fn add_image(&mut self, image: ReferenceImage) {
        self.images.insert(image.id.clone(), image);
    }

    pub fn remove_image(&mut self, id: &str) -> Option<ReferenceImage> {
        self.images.remove(id)
    }

    pub fn get_image(&self, id: &str) -> Option<&ReferenceImage> {
        self.images.get(id)
    }

    pub fn get_image_mut(&mut self, id: &str) -> Option<&mut ReferenceImage> {
        self.images.get_mut(id)
    }

    pub fn image_count(&self) -> usize {
        self.images.len()
    }

    pub fn list_images(&self) -> Vec<&ReferenceImage> {
        self.images.values().collect()
    }

    pub fn add_tag(&mut self, tag: String) {
        if !self.tags.contains(&tag) {
            self.tags.push(tag);
        }
    }

    pub fn remove_tag(&mut self, tag: &str) {
        self.tags.retain(|t| t != tag);
    }

    pub fn has_tag(&self, tag: &str) -> bool {
        self.tags.contains(&tag.to_string())
    }

    pub fn filter_by_tag(&self, tag: &str) -> Vec<&ReferenceImage> {
        self.images
            .values()
            .filter(|img| img.has_tag(tag))
            .collect()
    }

    pub fn filter_visible(&self) -> Vec<&ReferenceImage> {
        self.images.values().filter(|img| img.visible).collect()
    }

    pub fn get_all_tags(&self) -> Vec<String> {
        let mut tags = self.tags.clone();
        for image in self.images.values() {
            for tag in &image.tags {
                if !tags.contains(tag) {
                    tags.push(tag.clone());
                }
            }
        }
        tags.sort();
        tags
    }

    pub fn total_pixel_count(&self) -> u64 {
        self.images.values().map(|img| img.pixel_count()).sum()
    }

    pub fn get_bounds(&self) -> Option<(Vec2, Vec2)> {
        if self.images.is_empty() {
            return None;
        }

        let mut min = Vec2::new(f32::MAX, f32::MAX);
        let mut max = Vec2::new(f32::MIN, f32::MIN);

        for image in self.images.values() {
            let (img_min, img_max) = image.get_bounds();
            min = min.min(img_min);
            max = max.max(img_max);
        }

        Some((min, max))
    }
}

impl Default for ReferenceBoard {
    fn default() -> Self {
        Self::new("default".to_string(), "Default".to_string(), 0)
    }
}

/// Reference board manager
pub struct ReferenceBoardManager {
    boards: HashMap<String, ReferenceBoard>,
    current_board: Option<String>,
}

impl ReferenceBoardManager {
    pub fn new() -> Self {
        Self {
            boards: HashMap::new(),
            current_board: None,
        }
    }

    pub fn create_board(&mut self, id: String, name: String, timestamp: u64) -> ReferenceBoard {
        let board = ReferenceBoard::new(id.clone(), name, timestamp);
        self.boards.insert(id.clone(), board.clone());
        if self.current_board.is_none() {
            self.current_board = Some(id);
        }
        board
    }

    pub fn get_board(&self, id: &str) -> Option<&ReferenceBoard> {
        self.boards.get(id)
    }

    pub fn get_board_mut(&mut self, id: &str) -> Option<&mut ReferenceBoard> {
        self.boards.get_mut(id)
    }

    pub fn delete_board(&mut self, id: &str) -> bool {
        if self.boards.remove(id).is_some() {
            if self.current_board.as_deref() == Some(id) {
                self.current_board = self.boards.keys().next().cloned();
            }
            true
        } else {
            false
        }
    }

    pub fn set_current_board(&mut self, id: String) -> bool {
        if self.boards.contains_key(&id) {
            self.current_board = Some(id);
            true
        } else {
            false
        }
    }

    pub fn get_current_board(&self) -> Option<&ReferenceBoard> {
        self.current_board
            .as_ref()
            .and_then(|id| self.boards.get(id))
    }

    pub fn get_current_board_mut(&mut self) -> Option<&mut ReferenceBoard> {
        let id = self.current_board.clone()?;
        self.boards.get_mut(&id)
    }

    pub fn board_count(&self) -> usize {
        self.boards.len()
    }

    pub fn list_boards(&self) -> Vec<&ReferenceBoard> {
        self.boards.values().collect()
    }

    pub fn search_by_tag(&self, tag: &str) -> Vec<(&ReferenceBoard, Vec<&ReferenceImage>)> {
        self.boards
            .values()
            .map(|board| (board, board.filter_by_tag(tag)))
            .filter(|(_, images)| !images.is_empty())
            .collect()
    }
}

impl Default for ReferenceBoardManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_reference_image_creation() {
        let image = ReferenceImage::new(
            "img1".to_string(),
            "Test Image".to_string(),
            "/path/to/image.png".to_string(),
            800,
            600,
        );
        assert_eq!(image.id, "img1");
        assert_eq!(image.name, "Test Image");
        assert_eq!(image.width, 800);
        assert_eq!(image.height, 600);
    }

    #[test]
    fn test_reference_image_with_position() {
        let image = ReferenceImage::new(
            "img1".to_string(),
            "Test".to_string(),
            "path".to_string(),
            800,
            600,
        )
        .with_position(Vec2::new(100.0, 200.0));

        assert_eq!(image.position, Vec2::new(100.0, 200.0));
    }

    #[test]
    fn test_reference_image_with_scale() {
        let image = ReferenceImage::new(
            "img1".to_string(),
            "Test".to_string(),
            "path".to_string(),
            800,
            600,
        )
        .with_scale(2.0);

        assert_eq!(image.scale, 2.0);
    }

    #[test]
    fn test_reference_image_with_rotation() {
        let image = ReferenceImage::new(
            "img1".to_string(),
            "Test".to_string(),
            "path".to_string(),
            800,
            600,
        )
        .with_rotation(45.0);

        assert_eq!(image.rotation, 45.0);
    }

    #[test]
    fn test_reference_image_with_opacity() {
        let image = ReferenceImage::new(
            "img1".to_string(),
            "Test".to_string(),
            "path".to_string(),
            800,
            600,
        )
        .with_opacity(0.5);

        assert_eq!(image.opacity, 0.5);
    }

    #[test]
    fn test_reference_image_add_tag() {
        let mut image = ReferenceImage::new(
            "img1".to_string(),
            "Test".to_string(),
            "path".to_string(),
            800,
            600,
        );
        image.add_tag("character".to_string());

        assert!(image.has_tag("character"));
    }

    #[test]
    fn test_reference_image_remove_tag() {
        let mut image = ReferenceImage::new(
            "img1".to_string(),
            "Test".to_string(),
            "path".to_string(),
            800,
            600,
        );
        image.add_tag("character".to_string());
        image.remove_tag("character");

        assert!(!image.has_tag("character"));
    }

    #[test]
    fn test_reference_image_aspect_ratio() {
        let image = ReferenceImage::new(
            "img1".to_string(),
            "Test".to_string(),
            "path".to_string(),
            800,
            600,
        );

        assert!((image.aspect_ratio() - 4.0 / 3.0).abs() < 0.01);
    }

    #[test]
    fn test_reference_image_pixel_count() {
        let image = ReferenceImage::new(
            "img1".to_string(),
            "Test".to_string(),
            "path".to_string(),
            800,
            600,
        );

        assert_eq!(image.pixel_count(), 480_000);
    }

    #[test]
    fn test_reference_board_creation() {
        let board = ReferenceBoard::new("board1".to_string(), "Test Board".to_string(), 1000);
        assert_eq!(board.id, "board1");
        assert_eq!(board.name, "Test Board");
        assert_eq!(board.image_count(), 0);
    }

    #[test]
    fn test_reference_board_add_image() {
        let mut board = ReferenceBoard::new("board1".to_string(), "Test Board".to_string(), 1000);
        let image = ReferenceImage::new(
            "img1".to_string(),
            "Test".to_string(),
            "path".to_string(),
            800,
            600,
        );

        board.add_image(image);
        assert_eq!(board.image_count(), 1);
    }

    #[test]
    fn test_reference_board_remove_image() {
        let mut board = ReferenceBoard::new("board1".to_string(), "Test Board".to_string(), 1000);
        let image = ReferenceImage::new(
            "img1".to_string(),
            "Test".to_string(),
            "path".to_string(),
            800,
            600,
        );

        board.add_image(image);
        let removed = board.remove_image("img1");

        assert!(removed.is_some());
        assert_eq!(board.image_count(), 0);
    }

    #[test]
    fn test_reference_board_filter_by_tag() {
        let mut board = ReferenceBoard::new("board1".to_string(), "Test Board".to_string(), 1000);
        let mut image1 = ReferenceImage::new(
            "img1".to_string(),
            "Test1".to_string(),
            "path1".to_string(),
            800,
            600,
        );
        let mut image2 = ReferenceImage::new(
            "img2".to_string(),
            "Test2".to_string(),
            "path2".to_string(),
            800,
            600,
        );

        image1.add_tag("character".to_string());
        image2.add_tag("environment".to_string());

        board.add_image(image1);
        board.add_image(image2);

        let characters = board.filter_by_tag("character");
        assert_eq!(characters.len(), 1);
    }

    #[test]
    fn test_reference_board_filter_visible() {
        let mut board = ReferenceBoard::new("board1".to_string(), "Test Board".to_string(), 1000);
        let mut image1 = ReferenceImage::new(
            "img1".to_string(),
            "Test1".to_string(),
            "path1".to_string(),
            800,
            600,
        );
        let mut image2 = ReferenceImage::new(
            "img2".to_string(),
            "Test2".to_string(),
            "path2".to_string(),
            800,
            600,
        );

        image1.visible = true;
        image2.visible = false;

        board.add_image(image1);
        board.add_image(image2);

        let visible = board.filter_visible();
        assert_eq!(visible.len(), 1);
    }

    #[test]
    fn test_reference_board_total_pixel_count() {
        let mut board = ReferenceBoard::new("board1".to_string(), "Test Board".to_string(), 1000);
        let image1 = ReferenceImage::new(
            "img1".to_string(),
            "Test1".to_string(),
            "path1".to_string(),
            800,
            600,
        );
        let image2 = ReferenceImage::new(
            "img2".to_string(),
            "Test2".to_string(),
            "path2".to_string(),
            800,
            600,
        );

        board.add_image(image1);
        board.add_image(image2);

        assert_eq!(board.total_pixel_count(), 960_000);
    }

    #[test]
    fn test_reference_board_manager_creation() {
        let manager = ReferenceBoardManager::new();
        assert_eq!(manager.board_count(), 0);
    }

    #[test]
    fn test_reference_board_manager_create_board() {
        let mut manager = ReferenceBoardManager::new();
        manager.create_board("board1".to_string(), "Test Board".to_string(), 1000);

        assert_eq!(manager.board_count(), 1);
        assert!(manager.get_board("board1").is_some());
    }

    #[test]
    fn test_reference_board_manager_set_current() {
        let mut manager = ReferenceBoardManager::new();
        manager.create_board("board1".to_string(), "Test Board 1".to_string(), 1000);
        manager.create_board("board2".to_string(), "Test Board 2".to_string(), 2000);

        assert!(manager.set_current_board("board2".to_string()));
        assert_eq!(manager.get_current_board().unwrap().name, "Test Board 2");
    }

    #[test]
    fn test_reference_board_manager_delete_board() {
        let mut manager = ReferenceBoardManager::new();
        manager.create_board("board1".to_string(), "Test Board".to_string(), 1000);

        assert!(manager.delete_board("board1"));
        assert_eq!(manager.board_count(), 0);
    }

    #[test]
    fn test_reference_board_manager_search_by_tag() {
        let mut manager = ReferenceBoardManager::new();
        let mut board = manager.create_board("board1".to_string(), "Test Board".to_string(), 1000);

        let mut image = ReferenceImage::new(
            "img1".to_string(),
            "Test".to_string(),
            "path".to_string(),
            800,
            600,
        );
        image.add_tag("character".to_string());
        board.add_image(image);

        let results = manager.search_by_tag("character");
        assert!(!results.is_empty());
    }
}
