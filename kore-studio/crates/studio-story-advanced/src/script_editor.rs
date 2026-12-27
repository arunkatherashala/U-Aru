use std::collections::HashMap;

/// Screenplay formatting standards (FDF, ASTD, etc)
#[derive(Clone, Debug, PartialEq)]
pub enum ScreenplayFormat {
    FDF,
    ASTD,
    Industry,
    Custom(String),
}

/// Scene heading types
#[derive(Clone, Debug, PartialEq)]
pub enum SceneHeadingType {
    Interior,
    Exterior,
    InteriorExterior,
}

/// Action element in screenplay
#[derive(Clone, Debug)]
pub struct ActionElement {
    pub text: String,
    pub page_number: f32,
}

impl ActionElement {
    pub fn new(text: String) -> Self {
        Self {
            text,
            page_number: 0.0,
        }
    }

    pub fn with_page(mut self, page: f32) -> Self {
        self.page_number = page;
        self
    }
}

/// Dialogue with character and parentheticals
#[derive(Clone, Debug)]
pub struct DialogueElement {
    pub character: String,
    pub text: String,
    pub parenthetical: Option<String>,
    pub page_number: f32,
}

impl DialogueElement {
    pub fn new(character: String, text: String) -> Self {
        Self {
            character,
            text,
            parenthetical: None,
            page_number: 0.0,
        }
    }

    pub fn with_parenthetical(mut self, paren: String) -> Self {
        self.parenthetical = Some(paren);
        self
    }

    pub fn with_page(mut self, page: f32) -> Self {
        self.page_number = page;
        self
    }
}

/// Scene heading with location and time
#[derive(Clone, Debug)]
pub struct SceneHeading {
    pub location: String,
    pub scene_type: SceneHeadingType,
    pub time_of_day: String,
    pub page_number: f32,
}

impl SceneHeading {
    pub fn new(location: String, scene_type: SceneHeadingType, time_of_day: String) -> Self {
        Self {
            location,
            scene_type,
            time_of_day,
            page_number: 0.0,
        }
    }

    pub fn with_page(mut self, page: f32) -> Self {
        self.page_number = page;
        self
    }
}

/// Transitions between scenes
#[derive(Clone, Debug)]
pub struct Transition {
    pub transition_type: String,
    pub page_number: f32,
}

impl Transition {
    pub fn new(transition_type: String) -> Self {
        Self {
            transition_type,
            page_number: 0.0,
        }
    }
}

/// Complete screenplay
pub struct Screenplay {
    pub title: String,
    pub format: ScreenplayFormat,
    pub elements: Vec<ScreenplayElement>,
    pub metadata: HashMap<String, String>,
}

#[derive(Clone, Debug)]
pub enum ScreenplayElement {
    SceneHeading(SceneHeading),
    Action(ActionElement),
    Dialogue(DialogueElement),
    Transition(Transition),
}

impl Screenplay {
    pub fn new(title: String, format: ScreenplayFormat) -> Self {
        Self {
            title,
            format,
            elements: Vec::new(),
            metadata: HashMap::new(),
        }
    }

    pub fn add_element(&mut self, element: ScreenplayElement) {
        self.elements.push(element);
    }

    pub fn add_metadata(&mut self, key: String, value: String) {
        self.metadata.insert(key, value);
    }

    pub fn get_scene_headings(&self) -> Vec<&SceneHeading> {
        self.elements
            .iter()
            .filter_map(|e| match e {
                ScreenplayElement::SceneHeading(h) => Some(h),
                _ => None,
            })
            .collect()
    }

    pub fn get_dialogues(&self) -> Vec<&DialogueElement> {
        self.elements
            .iter()
            .filter_map(|e| match e {
                ScreenplayElement::Dialogue(d) => Some(d),
                _ => None,
            })
            .collect()
    }

    pub fn get_actions(&self) -> Vec<&ActionElement> {
        self.elements
            .iter()
            .filter_map(|e| match e {
                ScreenplayElement::Action(a) => Some(a),
                _ => None,
            })
            .collect()
    }

    pub fn calculate_page_count(&self) -> f32 {
        self.elements
            .iter()
            .filter_map(|e| match e {
                ScreenplayElement::SceneHeading(h) => Some(h.page_number),
                ScreenplayElement::Action(a) => Some(a.page_number),
                ScreenplayElement::Dialogue(d) => Some(d.page_number),
                ScreenplayElement::Transition(t) => Some(t.page_number),
            })
            .fold(0.0, f32::max)
    }

    pub fn word_count(&self) -> usize {
        self.elements
            .iter()
            .map(|e| match e {
                ScreenplayElement::Action(a) => a.text.split_whitespace().count(),
                ScreenplayElement::Dialogue(d) => d.text.split_whitespace().count(),
                _ => 0,
            })
            .sum()
    }
}

impl Default for Screenplay {
    fn default() -> Self {
        Self::new("Untitled".to_string(), ScreenplayFormat::Industry)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_action_element_creation() {
        let action = ActionElement::new("FADE IN.".to_string());
        assert_eq!(action.text, "FADE IN.");
        assert_eq!(action.page_number, 0.0);
    }

    #[test]
    fn test_action_element_with_page() {
        let action = ActionElement::new("Test".to_string()).with_page(1.5);
        assert_eq!(action.page_number, 1.5);
    }

    #[test]
    fn test_dialogue_element_creation() {
        let dialogue = DialogueElement::new("JOHN".to_string(), "Hello world".to_string());
        assert_eq!(dialogue.character, "JOHN");
        assert_eq!(dialogue.text, "Hello world");
        assert!(dialogue.parenthetical.is_none());
    }

    #[test]
    fn test_dialogue_with_parenthetical() {
        let dialogue = DialogueElement::new("JOHN".to_string(), "Hello".to_string())
            .with_parenthetical("angry".to_string());
        assert_eq!(dialogue.parenthetical, Some("angry".to_string()));
    }

    #[test]
    fn test_dialogue_with_page() {
        let dialogue = DialogueElement::new("JOHN".to_string(), "Hello".to_string()).with_page(2.0);
        assert_eq!(dialogue.page_number, 2.0);
    }

    #[test]
    fn test_scene_heading_creation() {
        let heading = SceneHeading::new(
            "INT. COFFEE SHOP".to_string(),
            SceneHeadingType::Interior,
            "DAY".to_string(),
        );
        assert_eq!(heading.location, "INT. COFFEE SHOP");
        assert_eq!(heading.scene_type, SceneHeadingType::Interior);
        assert_eq!(heading.time_of_day, "DAY");
    }

    #[test]
    fn test_scene_heading_exterior() {
        let heading = SceneHeading::new(
            "EXT. PARK".to_string(),
            SceneHeadingType::Exterior,
            "NIGHT".to_string(),
        );
        assert_eq!(heading.scene_type, SceneHeadingType::Exterior);
    }

    #[test]
    fn test_transition_creation() {
        let transition = Transition::new("CUT TO:".to_string());
        assert_eq!(transition.transition_type, "CUT TO:");
    }

    #[test]
    fn test_screenplay_creation() {
        let screenplay = Screenplay::new("My Story".to_string(), ScreenplayFormat::FDF);
        assert_eq!(screenplay.title, "My Story");
        assert_eq!(screenplay.format, ScreenplayFormat::FDF);
        assert_eq!(screenplay.elements.len(), 0);
    }

    #[test]
    fn test_screenplay_default() {
        let screenplay = Screenplay::default();
        assert_eq!(screenplay.title, "Untitled");
        assert_eq!(screenplay.format, ScreenplayFormat::Industry);
    }

    #[test]
    fn test_screenplay_add_element() {
        let mut screenplay = Screenplay::new("Test".to_string(), ScreenplayFormat::Industry);
        let action = ActionElement::new("Test action".to_string());
        screenplay.add_element(ScreenplayElement::Action(action));
        assert_eq!(screenplay.elements.len(), 1);
    }

    #[test]
    fn test_screenplay_add_metadata() {
        let mut screenplay = Screenplay::default();
        screenplay.add_metadata("author".to_string(), "John Doe".to_string());
        assert_eq!(screenplay.metadata.get("author"), Some(&"John Doe".to_string()));
    }

    #[test]
    fn test_screenplay_get_scene_headings() {
        let mut screenplay = Screenplay::default();
        let heading =
            SceneHeading::new("INT. ROOM".to_string(), SceneHeadingType::Interior, "DAY".to_string());
        screenplay.add_element(ScreenplayElement::SceneHeading(heading));
        let headings = screenplay.get_scene_headings();
        assert_eq!(headings.len(), 1);
        assert_eq!(headings[0].location, "INT. ROOM");
    }

    #[test]
    fn test_screenplay_get_dialogues() {
        let mut screenplay = Screenplay::default();
        let dialogue = DialogueElement::new("JANE".to_string(), "Hi there".to_string());
        screenplay.add_element(ScreenplayElement::Dialogue(dialogue));
        let dialogues = screenplay.get_dialogues();
        assert_eq!(dialogues.len(), 1);
        assert_eq!(dialogues[0].character, "JANE");
    }

    #[test]
    fn test_screenplay_get_actions() {
        let mut screenplay = Screenplay::default();
        let action = ActionElement::new("Door opens".to_string());
        screenplay.add_element(ScreenplayElement::Action(action));
        let actions = screenplay.get_actions();
        assert_eq!(actions.len(), 1);
    }

    #[test]
    fn test_screenplay_calculate_page_count() {
        let mut screenplay = Screenplay::default();
        let action = ActionElement::new("Test".to_string()).with_page(3.5);
        screenplay.add_element(ScreenplayElement::Action(action));
        assert_eq!(screenplay.calculate_page_count(), 3.5);
    }

    #[test]
    fn test_screenplay_word_count() {
        let mut screenplay = Screenplay::default();
        let action = ActionElement::new("One two three".to_string());
        screenplay.add_element(ScreenplayElement::Action(action));
        assert_eq!(screenplay.word_count(), 3);
    }

    #[test]
    fn test_screenplay_multiple_elements() {
        let mut screenplay = Screenplay::default();
        screenplay.add_element(ScreenplayElement::SceneHeading(SceneHeading::new(
            "INT. ROOM".to_string(),
            SceneHeadingType::Interior,
            "DAY".to_string(),
        )));
        screenplay.add_element(ScreenplayElement::Action(ActionElement::new(
            "John enters".to_string(),
        )));
        screenplay.add_element(ScreenplayElement::Dialogue(DialogueElement::new(
            "JOHN".to_string(),
            "Hello".to_string(),
        )));
        assert_eq!(screenplay.elements.len(), 3);
    }

    #[test]
    fn test_screenplay_format_custom() {
        let screenplay = Screenplay::new("Test".to_string(), ScreenplayFormat::Custom("MyFormat".to_string()));
        match screenplay.format {
            ScreenplayFormat::Custom(ref s) => assert_eq!(s, "MyFormat"),
            _ => panic!("Expected custom format"),
        }
    }

    #[test]
    fn test_dialogue_multiple_parentheticals() {
        let dialogue = DialogueElement::new("JOHN".to_string(), "Hello".to_string())
            .with_parenthetical("angrily, to himself".to_string());
        assert_eq!(dialogue.parenthetical, Some("angrily, to himself".to_string()));
    }

    #[test]
    fn test_scene_heading_interior_exterior() {
        let heading = SceneHeading::new(
            "INT./EXT. CAR".to_string(),
            SceneHeadingType::InteriorExterior,
            "NIGHT".to_string(),
        );
        assert_eq!(heading.scene_type, SceneHeadingType::InteriorExterior);
    }
}
