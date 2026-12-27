//! Story Development System for KORE Studio - Screenplay, breakdown, storyboarding, characters, locations, timelines, and collaborative notes.
//!
//! **Workstream 11 Implementation:** Complete story development pipeline with screenplay formatting, scene breakdown, storyboarding,
//! character tracking, location management, production timelines, and collaborative feedback system.
//!
//! # Features
//! - Professional screenplay format compliance (action, character, dialogue, parenthetical, transition)
//! - Automatic scene detection and slugline generation
//! - Scene breakdown with cast/crew/props extraction
//! - Frame grid storyboarding with annotations
//! - Character profiles and relationship tracking
//! - Location and set management
//! - Production scheduling and crew coordination
//! - Page-keyed collaborative notes with versioning
//! - PDF export for scripts, storyboards, and reports

pub mod script_editor;
pub mod breakdown;
pub mod storyboard;
pub mod character_db;
pub mod location_db;
pub mod timeline;
pub mod notes;

pub use script_editor::{ScriptEditor, SceneType, ScreenplayFormat};
pub use breakdown::{SceneBreakdown, BreakdownReport, BreakdownType};
pub use storyboard::{Storyboard, StoryboardLayout, StoryboardFrame};
pub use character_db::{CharacterDatabase, Character, CharacterRelationship};
pub use location_db::{LocationDatabase, Location, SetDressingNote};
pub use timeline::{ProductionTimeline, ShootingDay, LocationLock};
pub use notes::{NoteSystem, Note, NoteThread, DraftVersion};

use serde::{Deserialize, Serialize};

/// Configuration for story development system
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StoryConfig {
    pub utf8_validation: bool,
    pub screenplay_strict_mode: bool,
    pub auto_format_sluglines: bool,
    pub preserve_original_formatting: bool,
}

impl Default for StoryConfig {
    fn default() -> Self {
        StoryConfig {
            utf8_validation: true,
            screenplay_strict_mode: true,
            auto_format_sluglines: true,
            preserve_original_formatting: false,
        }
    }
}

/// Main Story Development Project
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StoryProject {
    pub title: String,
    pub description: String,
    pub script: ScriptEditor,
    pub breakdown: SceneBreakdown,
    pub storyboard: Storyboard,
    pub characters: CharacterDatabase,
    pub locations: LocationDatabase,
    pub timeline: ProductionTimeline,
    pub notes: NoteSystem,
    pub config: StoryConfig,
}

impl StoryProject {
    pub fn new(title: impl Into<String>) -> Self {
        let title = title.into();
        StoryProject {
            title: title.clone(),
            description: String::new(),
            script: ScriptEditor::new(),
            breakdown: SceneBreakdown::new(),
            storyboard: Storyboard::new(),
            characters: CharacterDatabase::new(),
            locations: LocationDatabase::new(),
            timeline: ProductionTimeline::new(),
            notes: NoteSystem::new(),
            config: StoryConfig::default(),
        }
    }

    pub fn with_config(mut self, config: StoryConfig) -> Self {
        self.config = config;
        self
    }

    pub fn get_script_pages(&self) -> usize {
        self.script.get_total_pages()
    }

    pub fn get_scene_count(&self) -> usize {
        self.breakdown.scenes.len()
    }

    pub fn get_character_count(&self) -> usize {
        self.characters.characters.len()
    }

    pub fn get_location_count(&self) -> usize {
        self.locations.locations.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_story_config_default() {
        let cfg = StoryConfig::default();
        assert!(cfg.utf8_validation);
        assert!(cfg.screenplay_strict_mode);
        assert!(cfg.auto_format_sluglines);
        assert!(!cfg.preserve_original_formatting);
    }

    #[test]
    fn test_story_project_creation() {
        let proj = StoryProject::new("Test Project");
        assert_eq!(proj.title, "Test Project");
        assert_eq!(proj.get_scene_count(), 0);
        assert_eq!(proj.get_character_count(), 0);
        assert_eq!(proj.get_location_count(), 0);
    }

    #[test]
    fn test_story_project_with_config() {
        let cfg = StoryConfig {
            utf8_validation: false,
            screenplay_strict_mode: false,
            auto_format_sluglines: false,
            preserve_original_formatting: true,
        };
        let proj = StoryProject::new("Test").with_config(cfg);
        assert!(!proj.config.utf8_validation);
        assert!(!proj.config.screenplay_strict_mode);
        assert!(!proj.config.auto_format_sluglines);
        assert!(proj.config.preserve_original_formatting);
    }

    #[test]
    fn test_story_project_counts() {
        let proj = StoryProject::new("Test Project");
        assert_eq!(proj.get_script_pages(), 0);
        assert_eq!(proj.get_scene_count(), 0);
        assert_eq!(proj.get_character_count(), 0);
        assert_eq!(proj.get_location_count(), 0);
    }
}
