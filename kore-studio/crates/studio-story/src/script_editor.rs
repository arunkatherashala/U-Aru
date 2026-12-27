//! Full screenplay editor with professional format compliance.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ScreenplayFormat {
    Action, Character, Dialogue, Parenthetical, Transition, Slugline, Blank,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum SceneType {
    Interior, Exterior, InteriorExterior, Unknown,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ScreenplayElement {
    pub format: ScreenplayFormat,
    pub content: String,
    pub page_number: usize,
    pub line_number: usize,
    pub scene_type: Option<SceneType>,
}

impl ScreenplayElement {
    pub fn new(format: ScreenplayFormat, content: String, page: usize, line: usize) -> Self {
        ScreenplayElement { format, content, page_number: page, line_number: line, scene_type: None }
    }

    pub fn get_scene_location(&self) -> Option<String> {
        if self.format == ScreenplayFormat::Slugline {
            self.content.split(" - ").next().map(|s| s.trim().to_string())
        } else { None }
    }

    pub fn get_time_of_day(&self) -> Option<String> {
        if self.format == ScreenplayFormat::Slugline {
            self.content.split(" - ").last().map(|s| s.trim().to_string())
        } else { None }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ScriptEditor {
    pub elements: Vec<ScreenplayElement>,
    pub title: String,
    pub total_pages: usize,
}

impl ScriptEditor {
    pub fn new() -> Self {
        ScriptEditor { elements: Vec::new(), title: String::new(), total_pages: 0 }
    }

    pub fn with_title(mut self, title: String) -> Self {
        self.title = title;
        self
    }

    pub fn add_element(&mut self, element: ScreenplayElement) -> usize {
        self.elements.push(element);
        self.elements.len()
    }

    pub fn add_action(&mut self, text: String) {
        let page = (self.elements.len() / 14).max(1);
        let line = self.elements.len() + 1;
        self.add_element(ScreenplayElement::new(ScreenplayFormat::Action, text, page, line));
    }

    pub fn add_character(&mut self, name: String) {
        let page = (self.elements.len() / 14).max(1);
        let line = self.elements.len() + 1;
        self.add_element(ScreenplayElement::new(ScreenplayFormat::Character, name, page, line));
    }

    pub fn add_dialogue(&mut self, text: String) {
        let page = (self.elements.len() / 14).max(1);
        let line = self.elements.len() + 1;
        self.add_element(ScreenplayElement::new(ScreenplayFormat::Dialogue, text, page, line));
    }

    pub fn add_parenthetical(&mut self, text: String) {
        let page = (self.elements.len() / 14).max(1);
        let line = self.elements.len() + 1;
        self.add_element(ScreenplayElement::new(ScreenplayFormat::Parenthetical, text, page, line));
    }

    pub fn add_transition(&mut self, text: String) {
        let page = (self.elements.len() / 14).max(1);
        let line = self.elements.len() + 1;
        self.add_element(ScreenplayElement::new(ScreenplayFormat::Transition, text, page, line));
    }

    pub fn add_slugline(&mut self, location: String, time: String) {
        let scene_type = self.detect_scene_type(&location);
        let page = (self.elements.len() / 14).max(1);
        let line = self.elements.len() + 1;
        let content = format!("{} - {}", location, time);
        let mut elem = ScreenplayElement::new(ScreenplayFormat::Slugline, content, page, line);
        elem.scene_type = Some(scene_type);
        self.add_element(elem);
    }

    fn detect_scene_type(&self, location: &str) -> SceneType {
        let lower = location.to_lowercase();
        if (lower.contains("int.") || lower.contains("interior")) && (lower.contains("ext.") || lower.contains("exterior")) {
            SceneType::InteriorExterior
        } else if lower.contains("ext.") || lower.contains("exterior") {
            SceneType::Exterior
        } else if lower.contains("int.") || lower.contains("interior") {
            SceneType::Interior
        } else {
            SceneType::Unknown
        }
    }

    pub fn get_total_pages(&self) -> usize {
        (self.elements.len() as f32 / 14.0).ceil() as usize
    }

    pub fn count_sluglines(&self) -> usize {
        self.elements.iter().filter(|e| e.format == ScreenplayFormat::Slugline).count()
    }

    pub fn get_all_dialogue(&self) -> Vec<String> {
        self.elements.iter().filter(|e| e.format == ScreenplayFormat::Dialogue)
            .map(|e| e.content.clone()).collect()
    }

    pub fn validate_utf8(&self) -> bool {
        self.elements.iter().all(|e| e.content.chars().all(|c| !c.is_control() || c == '\n'))
    }

    pub fn export_pdf_metadata(&self) -> String {
        format!("%PDF-1.4\n%Title: {}\n%Pages: {}\n%CreationDate: 2026-12-27\n",
            self.title, self.get_total_pages())
    }
}

impl Default for ScriptEditor {
    fn default() -> Self { Self::new() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_screenplay_element_creation() {
        let elem = ScreenplayElement::new(ScreenplayFormat::Action, "John walks".to_string(), 1, 1);
        assert_eq!(elem.format, ScreenplayFormat::Action);
    }

    #[test]
    fn test_script_editor_creation() {
        let editor = ScriptEditor::new();
        assert_eq!(editor.elements.len(), 0);
    }

    #[test]
    fn test_add_action() {
        let mut editor = ScriptEditor::new();
        editor.add_action("John enters.".to_string());
        assert_eq!(editor.elements.len(), 1);
    }

    #[test]
    fn test_add_character() {
        let mut editor = ScriptEditor::new();
        editor.add_character("JOHN".to_string());
        assert_eq!(editor.elements[0].format, ScreenplayFormat::Character);
    }

    #[test]
    fn test_add_dialogue() {
        let mut editor = ScriptEditor::new();
        editor.add_dialogue("Hello".to_string());
        assert_eq!(editor.elements[0].format, ScreenplayFormat::Dialogue);
    }

    #[test]
    fn test_add_slugline() {
        let mut editor = ScriptEditor::new();
        editor.add_slugline("INT. HOUSE".to_string(), "DAY".to_string());
        assert_eq!(editor.elements[0].scene_type, Some(SceneType::Interior));
    }

    #[test]
    fn test_detect_scene_type_interior() {
        let editor = ScriptEditor::new();
        assert_eq!(editor.detect_scene_type("INT. BEDROOM"), SceneType::Interior);
    }

    #[test]
    fn test_detect_scene_type_exterior() {
        let editor = ScriptEditor::new();
        assert_eq!(editor.detect_scene_type("EXT. FOREST"), SceneType::Exterior);
    }

    #[test]
    fn test_total_pages_calculation() {
        let mut editor = ScriptEditor::new();
        for _ in 0..28 {
            editor.add_action("Line".to_string());
        }
        assert_eq!(editor.get_total_pages(), 2);
    }

    #[test]
    fn test_count_sluglines() {
        let mut editor = ScriptEditor::new();
        editor.add_slugline("INT. BEDROOM".to_string(), "DAY".to_string());
        editor.add_slugline("EXT. PARK".to_string(), "NIGHT".to_string());
        assert_eq!(editor.count_sluglines(), 2);
    }

    #[test]
    fn test_validate_utf8() {
        let mut editor = ScriptEditor::new();
        editor.add_action("Action with émojis 🎬".to_string());
        assert!(editor.validate_utf8());
    }

    #[test]
    fn test_get_all_dialogue() {
        let mut editor = ScriptEditor::new();
        editor.add_dialogue("Hello".to_string());
        editor.add_action("Action".to_string());
        editor.add_dialogue("How are you?".to_string());

        let dialogues = editor.get_all_dialogue();
        assert_eq!(dialogues.len(), 2);
    }

    #[test]
    fn test_get_scene_location() {
        let elem = ScreenplayElement::new(ScreenplayFormat::Slugline, "INT. BEDROOM - DAY".to_string(), 1, 1);
        assert_eq!(elem.get_scene_location(), Some("INT. BEDROOM".to_string()));
    }

    #[test]
    fn test_get_time_of_day() {
        let elem = ScreenplayElement::new(ScreenplayFormat::Slugline, "INT. BEDROOM - NIGHT".to_string(), 1, 1);
        assert_eq!(elem.get_time_of_day(), Some("NIGHT".to_string()));
    }

    #[test]
    fn test_script_editor_with_title() {
        let editor = ScriptEditor::new().with_title("Test".to_string());
        assert_eq!(editor.title, "Test");
    }

    #[test]
    fn test_large_script() {
        let mut editor = ScriptEditor::new();
        for i in 0..100 {
            editor.add_action(format!("Action {}", i));
        }
        assert_eq!(editor.elements.len(), 100);
        assert!(editor.get_total_pages() > 0);
    }

    #[test]
    fn test_export_pdf_metadata() {
        let editor = ScriptEditor::new().with_title("Test".to_string());
        let pdf = editor.export_pdf_metadata();
        assert!(pdf.contains("%PDF"));
    }

    #[test]
    fn test_mixed_elements() {
        let mut editor = ScriptEditor::new();
        editor.add_slugline("INT. ROOM".to_string(), "DAY".to_string());
        editor.add_action("John enters".to_string());
        editor.add_character("JOHN".to_string());
        editor.add_dialogue("Hello".to_string());

        assert_eq!(editor.count_sluglines(), 1);
        assert_eq!(editor.get_all_dialogue().len(), 1);
    }

    #[test]
    fn test_parenthetical() {
        let mut editor = ScriptEditor::new();
        editor.add_parenthetical("(nervously)".to_string());
        assert_eq!(editor.elements[0].format, ScreenplayFormat::Parenthetical);
    }

    #[test]
    fn test_transition() {
        let mut editor = ScriptEditor::new();
        editor.add_transition("CUT TO:".to_string());
        assert_eq!(editor.elements[0].format, ScreenplayFormat::Transition);
    }
}
