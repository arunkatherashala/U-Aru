//! Storyboarding system with frame grids and annotations.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum StoryboardLayout {
    Grid2x2, Grid3x3, Grid4x4, Custom(usize, usize),
}

impl StoryboardLayout {
    pub fn get_dimensions(&self) -> (usize, usize) {
        match self {
            StoryboardLayout::Grid2x2 => (2, 2),
            StoryboardLayout::Grid3x3 => (3, 3),
            StoryboardLayout::Grid4x4 => (4, 4),
            StoryboardLayout::Custom(rows, cols) => (*rows, *cols),
        }
    }

    pub fn get_frame_count(&self) -> usize {
        let (rows, cols) = self.get_dimensions();
        rows * cols
    }

    pub fn get_name(&self) -> String {
        match self {
            StoryboardLayout::Grid2x2 => "2x2 Grid".to_string(),
            StoryboardLayout::Grid3x3 => "3x3 Grid".to_string(),
            StoryboardLayout::Grid4x4 => "4x4 Grid".to_string(),
            StoryboardLayout::Custom(rows, cols) => format!("{}x{} Grid", rows, cols),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StoryboardFrame {
    pub frame_number: usize,
    pub scene_id: String,
    pub image_path: Option<String>,
    pub annotation: String,
    pub timing_seconds: f32,
    pub camera_direction: String,
    pub notes: Vec<String>,
    pub position_in_grid: (usize, usize),
}

impl StoryboardFrame {
    pub fn new(frame_number: usize, scene_id: String) -> Self {
        StoryboardFrame {
            frame_number,
            scene_id,
            image_path: None,
            annotation: String::new(),
            timing_seconds: 0.0,
            camera_direction: "Wide".to_string(),
            notes: Vec::new(),
            position_in_grid: (0, 0),
        }
    }

    pub fn with_image(mut self, path: String) -> Self {
        self.image_path = Some(path);
        self
    }

    pub fn with_annotation(mut self, text: String) -> Self {
        self.annotation = text;
        self
    }

    pub fn with_timing(mut self, seconds: f32) -> Self {
        self.timing_seconds = seconds;
        self
    }

    pub fn with_camera_direction(mut self, direction: String) -> Self {
        self.camera_direction = direction;
        self
    }

    pub fn add_note(&mut self, note: String) {
        if !self.notes.contains(&note) {
            self.notes.push(note);
        }
    }

    pub fn get_summary(&self) -> String {
        format!("Frame {}: {} - {} ({:.1}s)",
            self.frame_number, self.scene_id, self.camera_direction, self.timing_seconds)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StoryboardPage {
    pub page_number: usize,
    pub layout: StoryboardLayout,
    pub frames: Vec<StoryboardFrame>,
    pub title: String,
    pub description: String,
}

impl StoryboardPage {
    pub fn new(page_number: usize, layout: StoryboardLayout) -> Self {
        StoryboardPage {
            page_number,
            layout,
            frames: Vec::new(),
            title: String::new(),
            description: String::new(),
        }
    }

    pub fn with_title(mut self, title: String) -> Self {
        self.title = title;
        self
    }

    pub fn add_frame(&mut self, frame: StoryboardFrame) -> usize {
        self.frames.push(frame);
        self.frames.len()
    }

    pub fn get_frames_for_scene(&self, scene_id: &str) -> Vec<&StoryboardFrame> {
        self.frames.iter().filter(|f| f.scene_id == scene_id).collect()
    }

    pub fn get_total_duration(&self) -> f32 {
        self.frames.iter().map(|f| f.timing_seconds).sum()
    }

    pub fn is_full(&self) -> bool {
        self.frames.len() >= self.layout.get_frame_count()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Storyboard {
    pub pages: Vec<StoryboardPage>,
    pub title: String,
    pub description: String,
    pub default_layout: StoryboardLayout,
}

impl Storyboard {
    pub fn new() -> Self {
        Storyboard {
            pages: Vec::new(),
            title: String::new(),
            description: String::new(),
            default_layout: StoryboardLayout::Grid3x3,
        }
    }

    pub fn with_title(mut self, title: String) -> Self {
        self.title = title;
        self
    }

    pub fn with_layout(mut self, layout: StoryboardLayout) -> Self {
        self.default_layout = layout;
        self
    }

    pub fn add_page(&mut self, page: StoryboardPage) -> usize {
        self.pages.push(page);
        self.pages.len()
    }

    pub fn create_new_page(&mut self) -> usize {
        let page_number = self.pages.len() + 1;
        let page = StoryboardPage::new(page_number, self.default_layout.clone());
        self.add_page(page)
    }

    pub fn get_page(&self, index: usize) -> Option<&StoryboardPage> {
        self.pages.get(index)
    }

    pub fn get_page_mut(&mut self, index: usize) -> Option<&mut StoryboardPage> {
        self.pages.get_mut(index)
    }

    pub fn get_total_frames(&self) -> usize {
        self.pages.iter().map(|p| p.frames.len()).sum()
    }

    pub fn get_total_duration(&self) -> f32 {
        self.pages.iter().map(|p| p.get_total_duration()).sum()
    }

    pub fn get_all_frames(&self) -> Vec<&StoryboardFrame> {
        self.pages.iter().flat_map(|p| &p.frames).collect()
    }

    pub fn get_frames_for_scene(&self, scene_id: &str) -> Vec<&StoryboardFrame> {
        self.get_all_frames().into_iter().filter(|f| f.scene_id == scene_id).collect()
    }

    pub fn create_frame_for_scene(&mut self, scene_id: String, annotation: String) -> usize {
        let frame_number = self.get_total_frames() + 1;
        let frame = StoryboardFrame::new(frame_number, scene_id).with_annotation(annotation);

        if let Some(page) = self.pages.last_mut() {
            if !page.is_full() {
                page.add_frame(frame);
                return self.get_total_frames();
            }
        }

        self.create_new_page();
        if let Some(page) = self.pages.last_mut() {
            page.add_frame(frame);
        }
        self.get_total_frames()
    }

    pub fn export_to_pdf(&self) -> String {
        format!("%PDF-1.4\n%Title: {}\n%Pages: {}\n%FrameCount: {}\n",
            self.title, self.pages.len(), self.get_total_frames())
    }

    pub fn get_scene_timing(&self, scene_id: &str) -> f32 {
        self.get_frames_for_scene(scene_id).iter().map(|f| f.timing_seconds).sum()
    }

    pub fn get_camera_directions(&self) -> Vec<String> {
        let mut directions = Vec::new();
        for frame in self.get_all_frames() {
            if !directions.contains(&frame.camera_direction) {
                directions.push(frame.camera_direction.clone());
            }
        }
        directions.sort();
        directions
    }

    pub fn get_frames_with_missing_images(&self) -> Vec<&StoryboardFrame> {
        self.get_all_frames().into_iter().filter(|f| f.image_path.is_none()).collect()
    }

    pub fn get_average_frame_duration(&self) -> f32 {
        let total = self.get_total_frames();
        if total == 0 { 0.0 } else { self.get_total_duration() / total as f32 }
    }

    pub fn generate_storyboard_summary(&self) -> StoryboardSummary {
        StoryboardSummary {
            title: self.title.clone(),
            page_count: self.pages.len(),
            total_frames: self.get_total_frames(),
            total_duration: self.get_total_duration(),
            average_frame_duration: self.get_average_frame_duration(),
            scenes: self.get_all_frames()
                .iter()
                .map(|f| f.scene_id.clone())
                .collect::<std::collections::HashSet<_>>()
                .into_iter()
                .collect(),
            camera_directions: self.get_camera_directions(),
        }
    }
}

impl Default for Storyboard {
    fn default() -> Self { Self::new() }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StoryboardSummary {
    pub title: String,
    pub page_count: usize,
    pub total_frames: usize,
    pub total_duration: f32,
    pub average_frame_duration: f32,
    pub scenes: Vec<String>,
    pub camera_directions: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_layout_grid_2x2() {
        let layout = StoryboardLayout::Grid2x2;
        assert_eq!(layout.get_dimensions(), (2, 2));
        assert_eq!(layout.get_frame_count(), 4);
    }

    #[test]
    fn test_layout_grid_3x3() {
        let layout = StoryboardLayout::Grid3x3;
        assert_eq!(layout.get_frame_count(), 9);
    }

    #[test]
    fn test_storyboard_frame_creation() {
        let frame = StoryboardFrame::new(1, "SC-001".to_string());
        assert_eq!(frame.frame_number, 1);
        assert_eq!(frame.timing_seconds, 0.0);
    }

    #[test]
    fn test_storyboard_frame_with_image() {
        let frame = StoryboardFrame::new(1, "SC-001".to_string())
            .with_image("frame1.png".to_string());
        assert_eq!(frame.image_path, Some("frame1.png".to_string()));
    }

    #[test]
    fn test_storyboard_frame_with_timing() {
        let frame = StoryboardFrame::new(1, "SC-001".to_string()).with_timing(5.5);
        assert_eq!(frame.timing_seconds, 5.5);
    }

    #[test]
    fn test_storyboard_page_creation() {
        let page = StoryboardPage::new(1, StoryboardLayout::Grid3x3);
        assert_eq!(page.page_number, 1);
        assert!(!page.is_full());
    }

    #[test]
    fn test_storyboard_page_add_frame() {
        let mut page = StoryboardPage::new(1, StoryboardLayout::Grid2x2);
        let frame = StoryboardFrame::new(1, "SC-001".to_string());
        page.add_frame(frame);
        assert_eq!(page.frames.len(), 1);
    }

    #[test]
    fn test_storyboard_page_is_full() {
        let mut page = StoryboardPage::new(1, StoryboardLayout::Grid2x2);
        for i in 1..=4 {
            page.add_frame(StoryboardFrame::new(i, format!("SC-{:03}", i)));
        }
        assert!(page.is_full());
    }

    #[test]
    fn test_storyboard_creation() {
        let storyboard = Storyboard::new();
        assert_eq!(storyboard.pages.len(), 0);
    }

    #[test]
    fn test_storyboard_add_page() {
        let mut storyboard = Storyboard::new();
        let page = StoryboardPage::new(1, StoryboardLayout::Grid3x3);
        storyboard.add_page(page);
        assert_eq!(storyboard.pages.len(), 1);
    }

    #[test]
    fn test_storyboard_create_new_page() {
        let mut storyboard = Storyboard::new();
        storyboard.create_new_page();
        assert_eq!(storyboard.pages.len(), 1);
    }

    #[test]
    fn test_storyboard_get_total_frames() {
        let mut storyboard = Storyboard::new();
        storyboard.create_new_page();

        if let Some(page) = storyboard.get_page_mut(0) {
            page.add_frame(StoryboardFrame::new(1, "SC-001".to_string()));
        }

        assert_eq!(storyboard.get_total_frames(), 1);
    }

    #[test]
    fn test_storyboard_export_to_pdf() {
        let mut storyboard = Storyboard::new().with_title("Test".to_string());
        storyboard.create_new_page();

        let pdf = storyboard.export_to_pdf();
        assert!(pdf.contains("%PDF"));
    }

    #[test]
    fn test_storyboard_get_camera_directions() {
        let mut storyboard = Storyboard::new();
        storyboard.create_new_page();

        let frame1 = StoryboardFrame::new(1, "SC-001".to_string())
            .with_camera_direction("Wide".to_string());
        let frame2 = StoryboardFrame::new(2, "SC-001".to_string())
            .with_camera_direction("Close-up".to_string());

        if let Some(page) = storyboard.get_page_mut(0) {
            page.add_frame(frame1);
            page.add_frame(frame2);
        }

        let directions = storyboard.get_camera_directions();
        assert_eq!(directions.len(), 2);
    }

    #[test]
    fn test_storyboard_get_frames_with_missing_images() {
        let mut storyboard = Storyboard::new();
        storyboard.create_new_page();

        let frame1 = StoryboardFrame::new(1, "SC-001".to_string())
            .with_image("frame1.png".to_string());
        let frame2 = StoryboardFrame::new(2, "SC-001".to_string());

        if let Some(page) = storyboard.get_page_mut(0) {
            page.add_frame(frame1);
            page.add_frame(frame2);
        }

        let missing = storyboard.get_frames_with_missing_images();
        assert_eq!(missing.len(), 1);
    }

    #[test]
    fn test_storyboard_average_frame_duration() {
        let mut storyboard = Storyboard::new();
        storyboard.create_new_page();

        let f1 = StoryboardFrame::new(1, "SC-001".to_string()).with_timing(4.0);
        let f2 = StoryboardFrame::new(2, "SC-001".to_string()).with_timing(6.0);

        if let Some(page) = storyboard.get_page_mut(0) {
            page.add_frame(f1);
            page.add_frame(f2);
        }

        assert_eq!(storyboard.get_average_frame_duration(), 5.0);
    }

    #[test]
    fn test_storyboard_summary() {
        let mut storyboard = Storyboard::new().with_title("Test".to_string());
        storyboard.create_new_page();

        let frame = StoryboardFrame::new(1, "SC-001".to_string()).with_timing(5.0);
        if let Some(page) = storyboard.get_page_mut(0) {
            page.add_frame(frame);
        }

        let summary = storyboard.generate_storyboard_summary();
        assert_eq!(summary.total_frames, 1);
    }

    #[test]
    fn test_storyboard_multiple_pages() {
        let mut storyboard = Storyboard::new().with_layout(StoryboardLayout::Grid2x2);

        for i in 1..=10 {
            storyboard.create_frame_for_scene(format!("SC-{:03}", i), "Frame".to_string());
        }

        assert!(storyboard.pages.len() > 1);
    }
}
