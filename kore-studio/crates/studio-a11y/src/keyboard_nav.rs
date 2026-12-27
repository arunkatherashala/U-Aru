//! Keyboard navigation and focus management for accessible interfaces.

use crate::{A11yError, Result};
use std::collections::HashMap;

/// Direction for keyboard navigation
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusDirection {
    Next,
    Previous,
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
}

/// Navigation mode for focus management
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavigationMode {
    /// Linear navigation through focusable elements
    Linear,
    /// 2D grid navigation
    Grid,
    /// Tree navigation with expand/collapse
    Tree,
    /// Custom navigation defined by application
    Custom,
}

/// A focusable element in the UI
#[derive(Debug, Clone, PartialEq)]
pub struct FocusableElement {
    pub id: String,
    pub element_type: String,
    pub label: String,
    pub enabled: bool,
    pub visible: bool,
    pub focusable: bool,
}

impl FocusableElement {
    /// Create a new focusable element
    pub fn new(id: impl Into<String>, element_type: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            element_type: element_type.into(),
            label: label.into(),
            enabled: true,
            visible: true,
            focusable: true,
        }
    }

    /// Set whether the element is enabled
    pub fn with_enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Set whether the element is visible
    pub fn with_visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    /// Check if element can receive focus
    pub fn can_focus(&self) -> bool {
        self.focusable && self.enabled && self.visible
    }
}

/// Keyboard event handler
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyCode {
    Tab,
    Enter,
    Escape,
    Space,
    ArrowUp,
    ArrowDown,
    ArrowLeft,
    ArrowRight,
    Home,
    End,
    PageUp,
    PageDown,
    Delete,
    Backspace,
    Other,
}

/// Keyboard event with modifiers
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyboardEvent {
    pub key: KeyCode,
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
}

impl KeyboardEvent {
    /// Create a new keyboard event
    pub fn new(key: KeyCode) -> Self {
        Self {
            key,
            shift: false,
            ctrl: false,
            alt: false,
        }
    }

    /// Set shift modifier
    pub fn with_shift(mut self) -> Self {
        self.shift = true;
        self
    }

    /// Set ctrl modifier
    pub fn with_ctrl(mut self) -> Self {
        self.ctrl = true;
        self
    }

    /// Set alt modifier
    pub fn with_alt(mut self) -> Self {
        self.alt = true;
        self
    }
}

/// Focus manager for keyboard navigation
pub struct FocusManager {
    elements: HashMap<String, FocusableElement>,
    focus_order: Vec<String>,
    current_focus: Option<String>,
    mode: NavigationMode,
}

impl FocusManager {
    /// Create a new focus manager
    pub fn new() -> Self {
        Self {
            elements: HashMap::new(),
            focus_order: Vec::new(),
            current_focus: None,
            mode: NavigationMode::Linear,
        }
    }

    /// Create with a specific navigation mode
    pub fn with_mode(mode: NavigationMode) -> Self {
        Self {
            elements: HashMap::new(),
            focus_order: Vec::new(),
            current_focus: None,
            mode,
        }
    }

    /// Register a focusable element
    pub fn register(&mut self, element: FocusableElement) -> Result<()> {
        if element.id.is_empty() {
            return Err(A11yError::InvalidFocusTarget);
        }

        if element.can_focus() {
            self.focus_order.push(element.id.clone());
        }

        self.elements.insert(element.id.clone(), element);
        Ok(())
    }

    /// Register multiple elements at once
    pub fn register_all(&mut self, elements: Vec<FocusableElement>) -> Result<()> {
        for element in elements {
            self.register(element)?;
        }
        Ok(())
    }

    /// Get the currently focused element ID
    pub fn current_focus(&self) -> Option<&str> {
        self.current_focus.as_deref()
    }

    /// Get the currently focused element
    pub fn get_focused_element(&self) -> Option<&FocusableElement> {
        self.current_focus.as_ref().and_then(|id| self.elements.get(id))
    }

    /// Set focus to a specific element
    pub fn focus(&mut self, id: &str) -> Result<()> {
        if !self.elements.contains_key(id) {
            return Err(A11yError::FocusNotFound);
        }

        let element = &self.elements[id];
        if !element.can_focus() {
            return Err(A11yError::InvalidFocusTarget);
        }

        self.current_focus = Some(id.to_string());
        Ok(())
    }

    /// Move focus in a direction
    pub fn move_focus(&mut self, direction: FocusDirection) -> Result<()> {
        let focusable: Vec<&String> = self
            .focus_order
            .iter()
            .filter(|id| {
                self.elements
                    .get(*id)
                    .map(|e| e.can_focus())
                    .unwrap_or(false)
            })
            .collect();

        if focusable.is_empty() {
            return Err(A11yError::NoFocusableElements);
        }

        let new_focus = match direction {
            FocusDirection::Next => {
                if let Some(current) = &self.current_focus {
                    let pos = focusable.iter().position(|id| *id == current);
                    if let Some(pos) = pos {
                        focusable[(pos + 1) % focusable.len()].clone()
                    } else {
                        focusable[0].clone()
                    }
                } else {
                    focusable[0].clone()
                }
            }
            FocusDirection::Previous => {
                if let Some(current) = &self.current_focus {
                    let pos = focusable.iter().position(|id| *id == current);
                    if let Some(pos) = pos {
                        if pos == 0 {
                            focusable[focusable.len() - 1].clone()
                        } else {
                            focusable[pos - 1].clone()
                        }
                    } else {
                        focusable[focusable.len() - 1].clone()
                    }
                } else {
                    focusable[focusable.len() - 1].clone()
                }
            }
            FocusDirection::Home => focusable[0].clone(),
            FocusDirection::End => focusable[focusable.len() - 1].clone(),
            _ => return Err(A11yError::Invalid("navigation mode not supported".to_string())),
        };

        self.current_focus = Some(new_focus);
        Ok(())
    }

    /// Handle a keyboard event
    pub fn handle_key(&mut self, event: KeyboardEvent) -> Result<()> {
        match event.key {
            KeyCode::Tab => {
                if event.shift {
                    self.move_focus(FocusDirection::Previous)?;
                } else {
                    self.move_focus(FocusDirection::Next)?;
                }
            }
            KeyCode::Home => {
                self.move_focus(FocusDirection::Home)?;
            }
            KeyCode::End => {
                self.move_focus(FocusDirection::End)?;
            }
            KeyCode::ArrowDown => {
                self.move_focus(FocusDirection::Down)?;
            }
            KeyCode::ArrowUp => {
                self.move_focus(FocusDirection::Up)?;
            }
            KeyCode::ArrowLeft => {
                self.move_focus(FocusDirection::Left)?;
            }
            KeyCode::ArrowRight => {
                self.move_focus(FocusDirection::Right)?;
            }
            _ => {}
        }
        Ok(())
    }

    /// Get element by ID
    pub fn get_element(&self, id: &str) -> Option<&FocusableElement> {
        self.elements.get(id)
    }

    /// Update element properties
    pub fn update_element(&mut self, id: &str, element: FocusableElement) -> Result<()> {
        if !self.elements.contains_key(id) {
            return Err(A11yError::FocusNotFound);
        }

        // Update focus order if focusable status changed
        let was_focusable = self.elements[id].can_focus();
        let is_focusable = element.can_focus();

        if !was_focusable && is_focusable {
            self.focus_order.push(id.to_string());
        } else if was_focusable && !is_focusable && id == self.current_focus {
            self.current_focus = None;
        }

        self.elements.insert(id.to_string(), element);
        Ok(())
    }

    /// Remove an element from focus management
    pub fn unregister(&mut self, id: &str) -> Result<()> {
        if !self.elements.contains_key(id) {
            return Err(A11yError::FocusNotFound);
        }

        self.elements.remove(id);
        self.focus_order.retain(|e| e != id);

        if self.current_focus.as_deref() == Some(id) {
            self.current_focus = None;
        }

        Ok(())
    }

    /// Clear all focus and elements
    pub fn clear(&mut self) {
        self.elements.clear();
        self.focus_order.clear();
        self.current_focus = None;
    }

    /// Get the number of focusable elements
    pub fn focusable_count(&self) -> usize {
        self.elements
            .values()
            .filter(|e| e.can_focus())
            .count()
    }

    /// Get all focusable elements
    pub fn get_focusable_elements(&self) -> Vec<&FocusableElement> {
        self.elements
            .values()
            .filter(|e| e.can_focus())
            .collect()
    }

    /// Set navigation mode
    pub fn set_mode(&mut self, mode: NavigationMode) {
        self.mode = mode;
    }

    /// Get current navigation mode
    pub fn mode(&self) -> NavigationMode {
        self.mode
    }

    /// Check if an element is currently focused
    pub fn is_focused(&self, id: &str) -> bool {
        self.current_focus.as_deref() == Some(id)
    }

    /// Validate focus path exists
    pub fn validate_focus_path(&self) -> Result<()> {
        if self.focusable_count() == 0 {
            return Err(A11yError::NoFocusableElements);
        }
        Ok(())
    }
}

impl Default for FocusManager {
    fn default() -> Self {
        Self::new()
    }
}

/// Keyboard handler for processing keyboard input
pub struct KeyboardHandler {
    focus_manager: FocusManager,
}

impl KeyboardHandler {
    /// Create a new keyboard handler
    pub fn new() -> Self {
        Self {
            focus_manager: FocusManager::new(),
        }
    }

    /// Get mutable reference to focus manager
    pub fn focus_manager_mut(&mut self) -> &mut FocusManager {
        &mut self.focus_manager
    }

    /// Get reference to focus manager
    pub fn focus_manager(&self) -> &FocusManager {
        &self.focus_manager
    }

    /// Process a keyboard event
    pub fn process_event(&mut self, event: KeyboardEvent) -> Result<()> {
        self.focus_manager.handle_key(event)
    }
}

impl Default for KeyboardHandler {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_focusable_element_creation() {
        let elem = FocusableElement::new("btn-1", "button", "Submit");
        assert_eq!(elem.id, "btn-1");
        assert_eq!(elem.element_type, "button");
        assert_eq!(elem.label, "Submit");
        assert!(elem.enabled);
        assert!(elem.visible);
        assert!(elem.focusable);
    }

    #[test]
    fn test_focusable_element_with_enabled() {
        let elem = FocusableElement::new("btn-1", "button", "Submit").with_enabled(false);
        assert!(!elem.enabled);
        assert!(!elem.can_focus());
    }

    #[test]
    fn test_focusable_element_with_visible() {
        let elem = FocusableElement::new("btn-1", "button", "Submit").with_visible(false);
        assert!(!elem.visible);
        assert!(!elem.can_focus());
    }

    #[test]
    fn test_focusable_element_can_focus() {
        let elem = FocusableElement::new("btn-1", "button", "Submit");
        assert!(elem.can_focus());
    }

    #[test]
    fn test_keyboard_event_creation() {
        let event = KeyboardEvent::new(KeyCode::Tab);
        assert_eq!(event.key, KeyCode::Tab);
        assert!(!event.shift);
        assert!(!event.ctrl);
        assert!(!event.alt);
    }

    #[test]
    fn test_keyboard_event_with_shift() {
        let event = KeyboardEvent::new(KeyCode::Tab).with_shift();
        assert!(event.shift);
    }

    #[test]
    fn test_keyboard_event_with_ctrl() {
        let event = KeyboardEvent::new(KeyCode::Home).with_ctrl();
        assert!(event.ctrl);
    }

    #[test]
    fn test_keyboard_event_with_alt() {
        let event = KeyboardEvent::new(KeyCode::Enter).with_alt();
        assert!(event.alt);
    }

    #[test]
    fn test_focus_manager_creation() {
        let mgr = FocusManager::new();
        assert_eq!(mgr.mode(), NavigationMode::Linear);
        assert!(mgr.current_focus().is_none());
    }

    #[test]
    fn test_focus_manager_with_mode() {
        let mgr = FocusManager::with_mode(NavigationMode::Grid);
        assert_eq!(mgr.mode(), NavigationMode::Grid);
    }

    #[test]
    fn test_register_element() {
        let mut mgr = FocusManager::new();
        let elem = FocusableElement::new("btn-1", "button", "Submit");
        mgr.register(elem).unwrap();
        assert_eq!(mgr.focusable_count(), 1);
    }

    #[test]
    fn test_register_multiple_elements() {
        let mut mgr = FocusManager::new();
        let elem1 = FocusableElement::new("btn-1", "button", "Submit");
        let elem2 = FocusableElement::new("btn-2", "button", "Cancel");
        mgr.register_all(vec![elem1, elem2]).unwrap();
        assert_eq!(mgr.focusable_count(), 2);
    }

    #[test]
    fn test_register_disabled_element() {
        let mut mgr = FocusManager::new();
        let elem = FocusableElement::new("btn-1", "button", "Submit").with_enabled(false);
        mgr.register(elem).unwrap();
        assert_eq!(mgr.focusable_count(), 0);
    }

    #[test]
    fn test_register_hidden_element() {
        let mut mgr = FocusManager::new();
        let elem = FocusableElement::new("btn-1", "button", "Submit").with_visible(false);
        mgr.register(elem).unwrap();
        assert_eq!(mgr.focusable_count(), 0);
    }

    #[test]
    fn test_set_focus() {
        let mut mgr = FocusManager::new();
        let elem = FocusableElement::new("btn-1", "button", "Submit");
        mgr.register(elem).unwrap();
        mgr.focus("btn-1").unwrap();
        assert_eq!(mgr.current_focus(), Some("btn-1"));
    }

    #[test]
    fn test_focus_nonexistent() {
        let mut mgr = FocusManager::new();
        assert!(mgr.focus("btn-1").is_err());
    }

    #[test]
    fn test_focus_disabled_element() {
        let mut mgr = FocusManager::new();
        let elem = FocusableElement::new("btn-1", "button", "Submit").with_enabled(false);
        mgr.register(elem).unwrap();
        assert!(mgr.focus("btn-1").is_err());
    }

    #[test]
    fn test_move_focus_next() {
        let mut mgr = FocusManager::new();
        mgr.register(FocusableElement::new("btn-1", "button", "First")).unwrap();
        mgr.register(FocusableElement::new("btn-2", "button", "Second")).unwrap();
        mgr.focus("btn-1").unwrap();
        mgr.move_focus(FocusDirection::Next).unwrap();
        assert_eq!(mgr.current_focus(), Some("btn-2"));
    }

    #[test]
    fn test_move_focus_previous() {
        let mut mgr = FocusManager::new();
        mgr.register(FocusableElement::new("btn-1", "button", "First")).unwrap();
        mgr.register(FocusableElement::new("btn-2", "button", "Second")).unwrap();
        mgr.focus("btn-2").unwrap();
        mgr.move_focus(FocusDirection::Previous).unwrap();
        assert_eq!(mgr.current_focus(), Some("btn-1"));
    }

    #[test]
    fn test_move_focus_next_wraps() {
        let mut mgr = FocusManager::new();
        mgr.register(FocusableElement::new("btn-1", "button", "First")).unwrap();
        mgr.register(FocusableElement::new("btn-2", "button", "Second")).unwrap();
        mgr.focus("btn-2").unwrap();
        mgr.move_focus(FocusDirection::Next).unwrap();
        assert_eq!(mgr.current_focus(), Some("btn-1"));
    }

    #[test]
    fn test_move_focus_previous_wraps() {
        let mut mgr = FocusManager::new();
        mgr.register(FocusableElement::new("btn-1", "button", "First")).unwrap();
        mgr.register(FocusableElement::new("btn-2", "button", "Second")).unwrap();
        mgr.focus("btn-1").unwrap();
        mgr.move_focus(FocusDirection::Previous).unwrap();
        assert_eq!(mgr.current_focus(), Some("btn-2"));
    }

    #[test]
    fn test_move_focus_home() {
        let mut mgr = FocusManager::new();
        mgr.register(FocusableElement::new("btn-1", "button", "First")).unwrap();
        mgr.register(FocusableElement::new("btn-2", "button", "Second")).unwrap();
        mgr.register(FocusableElement::new("btn-3", "button", "Third")).unwrap();
        mgr.focus("btn-3").unwrap();
        mgr.move_focus(FocusDirection::Home).unwrap();
        assert_eq!(mgr.current_focus(), Some("btn-1"));
    }

    #[test]
    fn test_move_focus_end() {
        let mut mgr = FocusManager::new();
        mgr.register(FocusableElement::new("btn-1", "button", "First")).unwrap();
        mgr.register(FocusableElement::new("btn-2", "button", "Second")).unwrap();
        mgr.register(FocusableElement::new("btn-3", "button", "Third")).unwrap();
        mgr.focus("btn-1").unwrap();
        mgr.move_focus(FocusDirection::End).unwrap();
        assert_eq!(mgr.current_focus(), Some("btn-3"));
    }

    #[test]
    fn test_move_focus_no_focusable() {
        let mut mgr = FocusManager::new();
        assert!(mgr.move_focus(FocusDirection::Next).is_err());
    }

    #[test]
    fn test_handle_tab_key() {
        let mut mgr = FocusManager::new();
        mgr.register(FocusableElement::new("btn-1", "button", "First")).unwrap();
        mgr.register(FocusableElement::new("btn-2", "button", "Second")).unwrap();
        mgr.focus("btn-1").unwrap();
        let event = KeyboardEvent::new(KeyCode::Tab);
        mgr.handle_key(event).unwrap();
        assert_eq!(mgr.current_focus(), Some("btn-2"));
    }

    #[test]
    fn test_handle_shift_tab_key() {
        let mut mgr = FocusManager::new();
        mgr.register(FocusableElement::new("btn-1", "button", "First")).unwrap();
        mgr.register(FocusableElement::new("btn-2", "button", "Second")).unwrap();
        mgr.focus("btn-2").unwrap();
        let event = KeyboardEvent::new(KeyCode::Tab).with_shift();
        mgr.handle_key(event).unwrap();
        assert_eq!(mgr.current_focus(), Some("btn-1"));
    }

    #[test]
    fn test_handle_home_key() {
        let mut mgr = FocusManager::new();
        mgr.register(FocusableElement::new("btn-1", "button", "First")).unwrap();
        mgr.register(FocusableElement::new("btn-2", "button", "Second")).unwrap();
        mgr.focus("btn-2").unwrap();
        let event = KeyboardEvent::new(KeyCode::Home);
        mgr.handle_key(event).unwrap();
        assert_eq!(mgr.current_focus(), Some("btn-1"));
    }

    #[test]
    fn test_handle_end_key() {
        let mut mgr = FocusManager::new();
        mgr.register(FocusableElement::new("btn-1", "button", "First")).unwrap();
        mgr.register(FocusableElement::new("btn-2", "button", "Second")).unwrap();
        mgr.focus("btn-1").unwrap();
        let event = KeyboardEvent::new(KeyCode::End);
        mgr.handle_key(event).unwrap();
        assert_eq!(mgr.current_focus(), Some("btn-2"));
    }

    #[test]
    fn test_get_element() {
        let mut mgr = FocusManager::new();
        let elem = FocusableElement::new("btn-1", "button", "Submit");
        mgr.register(elem).unwrap();
        let retrieved = mgr.get_element("btn-1").unwrap();
        assert_eq!(retrieved.id, "btn-1");
    }

    #[test]
    fn test_unregister_element() {
        let mut mgr = FocusManager::new();
        mgr.register(FocusableElement::new("btn-1", "button", "Submit")).unwrap();
        mgr.unregister("btn-1").unwrap();
        assert_eq!(mgr.focusable_count(), 0);
    }

    #[test]
    fn test_unregister_focused_element() {
        let mut mgr = FocusManager::new();
        mgr.register(FocusableElement::new("btn-1", "button", "Submit")).unwrap();
        mgr.focus("btn-1").unwrap();
        mgr.unregister("btn-1").unwrap();
        assert!(mgr.current_focus().is_none());
    }

    #[test]
    fn test_clear() {
        let mut mgr = FocusManager::new();
        mgr.register(FocusableElement::new("btn-1", "button", "First")).unwrap();
        mgr.register(FocusableElement::new("btn-2", "button", "Second")).unwrap();
        mgr.focus("btn-1").unwrap();
        mgr.clear();
        assert_eq!(mgr.focusable_count(), 0);
        assert!(mgr.current_focus().is_none());
    }

    #[test]
    fn test_set_mode() {
        let mut mgr = FocusManager::new();
        mgr.set_mode(NavigationMode::Grid);
        assert_eq!(mgr.mode(), NavigationMode::Grid);
    }

    #[test]
    fn test_is_focused() {
        let mut mgr = FocusManager::new();
        mgr.register(FocusableElement::new("btn-1", "button", "Submit")).unwrap();
        mgr.focus("btn-1").unwrap();
        assert!(mgr.is_focused("btn-1"));
        assert!(!mgr.is_focused("btn-2"));
    }

    #[test]
    fn test_validate_focus_path() {
        let mgr = FocusManager::new();
        assert!(mgr.validate_focus_path().is_err());

        let mut mgr = FocusManager::new();
        mgr.register(FocusableElement::new("btn-1", "button", "Submit")).unwrap();
        assert!(mgr.validate_focus_path().is_ok());
    }

    #[test]
    fn test_keyboard_handler_creation() {
        let _handler = KeyboardHandler::new();
    }

    #[test]
    fn test_keyboard_handler_process_event() {
        let mut handler = KeyboardHandler::new();
        handler.focus_manager_mut()
            .register(FocusableElement::new("btn-1", "button", "Submit"))
            .unwrap();
        handler.focus_manager_mut().focus("btn-1").unwrap();

        let event = KeyboardEvent::new(KeyCode::Home);
        handler.process_event(event).unwrap();
    }

    #[test]
    fn test_get_focusable_elements() {
        let mut mgr = FocusManager::new();
        mgr.register(FocusableElement::new("btn-1", "button", "First")).unwrap();
        mgr.register(FocusableElement::new("btn-2", "button", "Second")).unwrap();
        mgr.register(FocusableElement::new("btn-3", "button", "Third").with_enabled(false)).unwrap();

        let focusable = mgr.get_focusable_elements();
        assert_eq!(focusable.len(), 2);
    }

    #[test]
    fn test_update_element() {
        let mut mgr = FocusManager::new();
        mgr.register(FocusableElement::new("btn-1", "button", "Submit")).unwrap();

        let updated = FocusableElement::new("btn-1", "button", "Updated").with_enabled(false);
        mgr.update_element("btn-1", updated).unwrap();

        assert!(!mgr.get_element("btn-1").unwrap().enabled);
    }

    #[test]
    fn test_register_empty_id() {
        let mut mgr = FocusManager::new();
        let elem = FocusableElement::new("", "button", "Submit");
        assert!(mgr.register(elem).is_err());
    }

    #[test]
    fn test_focus_direction_variations() {
        let mut mgr = FocusManager::new();
        mgr.register(FocusableElement::new("btn-1", "button", "First")).unwrap();
        mgr.register(FocusableElement::new("btn-2", "button", "Second")).unwrap();

        mgr.focus("btn-1").unwrap();
        mgr.move_focus(FocusDirection::Down).unwrap();
        // Should handle unsupported direction gracefully
    }

    #[test]
    fn test_multiple_focus_changes() {
        let mut mgr = FocusManager::new();
        mgr.register(FocusableElement::new("btn-1", "button", "First")).unwrap();
        mgr.register(FocusableElement::new("btn-2", "button", "Second")).unwrap();
        mgr.register(FocusableElement::new("btn-3", "button", "Third")).unwrap();

        mgr.focus("btn-1").unwrap();
        assert_eq!(mgr.current_focus(), Some("btn-1"));

        mgr.move_focus(FocusDirection::Next).unwrap();
        assert_eq!(mgr.current_focus(), Some("btn-2"));

        mgr.move_focus(FocusDirection::Next).unwrap();
        assert_eq!(mgr.current_focus(), Some("btn-3"));
    }
}
