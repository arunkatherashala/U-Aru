use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum ShortcutError {
    #[error("Shortcut not found: {0}")]
    NotFound(String),
    #[error("Shortcut already exists: {0}")]
    AlreadyExists(String),
    #[error("Conflicting shortcut: {0}")]
    Conflict(String),
    #[error("Invalid action: {0}")]
    InvalidAction(String),
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum KeyModifier {
    None,
    Ctrl,
    Shift,
    Alt,
    CtrlShift,
    CtrlAlt,
    ShiftAlt,
    CtrlShiftAlt,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum Key {
    A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P, Q, R, S, T, U, V, W, X, Y, Z,
    Num0, Num1, Num2, Num3, Num4, Num5, Num6, Num7, Num8, Num9,
    F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12,
    Enter, Escape, Backspace, Tab, Space,
    Delete, Insert, Home, End, PageUp, PageDown,
    Left, Right, Up, Down,
    Plus, Minus, Asterisk, Slash,
    Dot, Comma,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub struct Shortcut {
    pub key: Key,
    pub modifier: KeyModifier,
    pub action: String,
}

impl Shortcut {
    pub fn new(key: Key, modifier: KeyModifier, action: String) -> Self {
        Shortcut { key, modifier, action }
    }

    pub fn simple(key: Key, action: String) -> Self {
        Shortcut {
            key,
            modifier: KeyModifier::None,
            action,
        }
    }

    pub fn to_string(&self) -> String {
        let modifier_str = match self.modifier {
            KeyModifier::None => "".to_string(),
            KeyModifier::Ctrl => "Ctrl+".to_string(),
            KeyModifier::Shift => "Shift+".to_string(),
            KeyModifier::Alt => "Alt+".to_string(),
            KeyModifier::CtrlShift => "Ctrl+Shift+".to_string(),
            KeyModifier::CtrlAlt => "Ctrl+Alt+".to_string(),
            KeyModifier::ShiftAlt => "Shift+Alt+".to_string(),
            KeyModifier::CtrlShiftAlt => "Ctrl+Shift+Alt+".to_string(),
        };

        let key_str = match self.key {
            Key::A => "A",
            Key::B => "B",
            Key::C => "C",
            Key::D => "D",
            Key::E => "E",
            Key::F => "F",
            Key::G => "G",
            Key::H => "H",
            Key::I => "I",
            Key::J => "J",
            Key::K => "K",
            Key::L => "L",
            Key::M => "M",
            Key::N => "N",
            Key::O => "O",
            Key::P => "P",
            Key::Q => "Q",
            Key::R => "R",
            Key::S => "S",
            Key::T => "T",
            Key::U => "U",
            Key::V => "V",
            Key::W => "W",
            Key::X => "X",
            Key::Y => "Y",
            Key::Z => "Z",
            Key::Num0 => "0",
            Key::Num1 => "1",
            Key::Num2 => "2",
            Key::Num3 => "3",
            Key::Num4 => "4",
            Key::Num5 => "5",
            Key::Num6 => "6",
            Key::Num7 => "7",
            Key::Num8 => "8",
            Key::Num9 => "9",
            Key::F1 => "F1",
            Key::F2 => "F2",
            Key::F3 => "F3",
            Key::F4 => "F4",
            Key::F5 => "F5",
            Key::F6 => "F6",
            Key::F7 => "F7",
            Key::F8 => "F8",
            Key::F9 => "F9",
            Key::F10 => "F10",
            Key::F11 => "F11",
            Key::F12 => "F12",
            Key::Enter => "Enter",
            Key::Escape => "Escape",
            Key::Backspace => "Backspace",
            Key::Tab => "Tab",
            Key::Space => "Space",
            Key::Delete => "Delete",
            Key::Insert => "Insert",
            Key::Home => "Home",
            Key::End => "End",
            Key::PageUp => "PageUp",
            Key::PageDown => "PageDown",
            Key::Left => "Left",
            Key::Right => "Right",
            Key::Up => "Up",
            Key::Down => "Down",
            Key::Plus => "Plus",
            Key::Minus => "Minus",
            Key::Asterisk => "Asterisk",
            Key::Slash => "Slash",
            Key::Dot => "Dot",
            Key::Comma => "Comma",
        };

        format!("{}{}", modifier_str, key_str)
    }
}

pub struct ShortcutManager {
    shortcuts: HashMap<String, Shortcut>,
    action_map: HashMap<String, Vec<String>>,
}

impl ShortcutManager {
    pub fn new() -> Self {
        ShortcutManager {
            shortcuts: HashMap::new(),
            action_map: HashMap::new(),
        }
    }

    pub fn register(&mut self, name: String, shortcut: Shortcut) -> Result<(), ShortcutError> {
        if self.shortcuts.contains_key(&name) {
            return Err(ShortcutError::AlreadyExists(name));
        }

        // Check for conflicts
        for (_, existing) in &self.shortcuts {
            if existing.key == shortcut.key && existing.modifier == shortcut.modifier {
                return Err(ShortcutError::Conflict(format!(
                    "{} is already bound to {}",
                    shortcut.to_string(),
                    existing.action
                )));
            }
        }

        // Add to action map
        self.action_map
            .entry(shortcut.action.clone())
            .or_insert_with(Vec::new)
            .push(name.clone());

        self.shortcuts.insert(name, shortcut);
        Ok(())
    }

    pub fn unregister(&mut self, name: &str) -> Result<(), ShortcutError> {
        let shortcut = self.shortcuts.remove(name)
            .ok_or_else(|| ShortcutError::NotFound(name.to_string()))?;

        // Remove from action map
        if let Some(shortcuts) = self.action_map.get_mut(&shortcut.action) {
            shortcuts.retain(|s| s != name);
        }

        Ok(())
    }

    pub fn get(&self, name: &str) -> Option<&Shortcut> {
        self.shortcuts.get(name)
    }

    pub fn get_by_action(&self, action: &str) -> Vec<&Shortcut> {
        self.action_map
            .get(action)
            .map(|shortcuts| {
                shortcuts
                    .iter()
                    .filter_map(|name| self.shortcuts.get(name))
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn list_shortcuts(&self) -> Vec<(&String, &Shortcut)> {
        self.shortcuts.iter().collect()
    }

    pub fn rebind(&mut self, name: &str, new_shortcut: Shortcut) -> Result<(), ShortcutError> {
        let old_shortcut = self.shortcuts.get(name)
            .ok_or_else(|| ShortcutError::NotFound(name.to_string()))?
            .clone();

        // Check for conflicts with other shortcuts
        for (n, existing) in &self.shortcuts {
            if n != name && existing.key == new_shortcut.key && existing.modifier == new_shortcut.modifier {
                return Err(ShortcutError::Conflict(format!(
                    "{} is already bound to {}",
                    new_shortcut.to_string(),
                    existing.action
                )));
            }
        }

        // Remove from old action map
        if let Some(shortcuts) = self.action_map.get_mut(&old_shortcut.action) {
            shortcuts.retain(|s| s != name);
        }

        // Add to new action map
        self.action_map
            .entry(new_shortcut.action.clone())
            .or_insert_with(Vec::new)
            .push(name.to_string());

        self.shortcuts.insert(name.to_string(), new_shortcut);
        Ok(())
    }

    pub fn get_conflict(&self, key: Key, modifier: KeyModifier) -> Option<&Shortcut> {
        self.shortcuts.values().find(|s| s.key == key && s.modifier == modifier)
    }
}

impl Default for ShortcutManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_shortcut_creation() {
        let sc = Shortcut::new(Key::S, KeyModifier::Ctrl, "save".to_string());
        assert_eq!(sc.key, Key::S);
        assert_eq!(sc.modifier, KeyModifier::Ctrl);
        assert_eq!(sc.action, "save");
    }

    #[test]
    fn test_shortcut_simple() {
        let sc = Shortcut::simple(Key::Delete, "delete".to_string());
        assert_eq!(sc.modifier, KeyModifier::None);
    }

    #[test]
    fn test_shortcut_to_string_no_modifier() {
        let sc = Shortcut::simple(Key::Delete, "delete".to_string());
        assert_eq!(sc.to_string(), "Delete");
    }

    #[test]
    fn test_shortcut_to_string_with_modifier() {
        let sc = Shortcut::new(Key::S, KeyModifier::Ctrl, "save".to_string());
        assert_eq!(sc.to_string(), "Ctrl+S");
    }

    #[test]
    fn test_shortcut_to_string_multiple_modifiers() {
        let sc = Shortcut::new(Key::S, KeyModifier::CtrlShift, "save".to_string());
        assert_eq!(sc.to_string(), "Ctrl+Shift+S");
    }

    #[test]
    fn test_shortcut_to_string_function_key() {
        let sc = Shortcut::simple(Key::F5, "refresh".to_string());
        assert_eq!(sc.to_string(), "F5");
    }

    #[test]
    fn test_shortcut_manager_creation() {
        let manager = ShortcutManager::new();
        assert_eq!(manager.list_shortcuts().len(), 0);
    }

    #[test]
    fn test_register_shortcut() {
        let mut manager = ShortcutManager::new();
        let sc = Shortcut::new(Key::S, KeyModifier::Ctrl, "save".to_string());

        assert!(manager.register("save".to_string(), sc).is_ok());
        assert_eq!(manager.list_shortcuts().len(), 1);
    }

    #[test]
    fn test_register_duplicate_shortcut() {
        let mut manager = ShortcutManager::new();
        let sc = Shortcut::new(Key::S, KeyModifier::Ctrl, "save".to_string());

        manager.register("save".to_string(), sc.clone()).ok();
        let result = manager.register("save".to_string(), sc);

        assert!(matches!(result, Err(ShortcutError::AlreadyExists(_))));
    }

    #[test]
    fn test_register_conflicting_shortcut() {
        let mut manager = ShortcutManager::new();
        let sc1 = Shortcut::new(Key::S, KeyModifier::Ctrl, "save".to_string());
        let sc2 = Shortcut::new(Key::S, KeyModifier::Ctrl, "submit".to_string());

        manager.register("save".to_string(), sc1).ok();
        let result = manager.register("submit".to_string(), sc2);

        assert!(matches!(result, Err(ShortcutError::Conflict(_))));
    }

    #[test]
    fn test_unregister_shortcut() {
        let mut manager = ShortcutManager::new();
        let sc = Shortcut::new(Key::S, KeyModifier::Ctrl, "save".to_string());

        manager.register("save".to_string(), sc).ok();
        assert!(manager.unregister("save").is_ok());
        assert_eq!(manager.list_shortcuts().len(), 0);
    }

    #[test]
    fn test_unregister_nonexistent_shortcut() {
        let mut manager = ShortcutManager::new();
        let result = manager.unregister("nonexistent");

        assert!(matches!(result, Err(ShortcutError::NotFound(_))));
    }

    #[test]
    fn test_get_shortcut() {
        let mut manager = ShortcutManager::new();
        let sc = Shortcut::new(Key::S, KeyModifier::Ctrl, "save".to_string());

        manager.register("save".to_string(), sc.clone()).ok();
        let retrieved = manager.get("save");

        assert!(retrieved.is_some());
        assert_eq!(retrieved.unwrap(), &sc);
    }

    #[test]
    fn test_get_by_action() {
        let mut manager = ShortcutManager::new();
        manager.register("save1".to_string(), Shortcut::new(Key::S, KeyModifier::Ctrl, "save".to_string())).ok();
        manager.register("save2".to_string(), Shortcut::new(Key::S, KeyModifier::CtrlShift, "save".to_string())).ok();

        let shortcuts = manager.get_by_action("save");
        assert_eq!(shortcuts.len(), 2);
    }

    #[test]
    fn test_list_shortcuts() {
        let mut manager = ShortcutManager::new();

        manager.register("save".to_string(), Shortcut::new(Key::S, KeyModifier::Ctrl, "save".to_string())).ok();
        manager.register("open".to_string(), Shortcut::new(Key::O, KeyModifier::Ctrl, "open".to_string())).ok();
        manager.register("cut".to_string(), Shortcut::new(Key::X, KeyModifier::Ctrl, "cut".to_string())).ok();

        assert_eq!(manager.list_shortcuts().len(), 3);
    }

    #[test]
    fn test_rebind_shortcut() {
        let mut manager = ShortcutManager::new();
        let old_sc = Shortcut::new(Key::S, KeyModifier::Ctrl, "save".to_string());
        let new_sc = Shortcut::new(Key::S, KeyModifier::CtrlShift, "save".to_string());

        manager.register("save".to_string(), old_sc).ok();
        assert!(manager.rebind("save", new_sc).is_ok());

        let retrieved = manager.get("save").unwrap();
        assert_eq!(retrieved.modifier, KeyModifier::CtrlShift);
    }

    #[test]
    fn test_rebind_nonexistent_shortcut() {
        let mut manager = ShortcutManager::new();
        let sc = Shortcut::new(Key::S, KeyModifier::Ctrl, "save".to_string());

        let result = manager.rebind("save", sc);
        assert!(matches!(result, Err(ShortcutError::NotFound(_))));
    }

    #[test]
    fn test_rebind_to_conflicting_shortcut() {
        let mut manager = ShortcutManager::new();
        manager.register("save".to_string(), Shortcut::new(Key::S, KeyModifier::Ctrl, "save".to_string())).ok();
        manager.register("submit".to_string(), Shortcut::new(Key::O, KeyModifier::Ctrl, "submit".to_string())).ok();

        let new_sc = Shortcut::new(Key::O, KeyModifier::Ctrl, "save".to_string());
        let result = manager.rebind("save", new_sc);

        assert!(matches!(result, Err(ShortcutError::Conflict(_))));
    }

    #[test]
    fn test_get_conflict() {
        let mut manager = ShortcutManager::new();
        let sc = Shortcut::new(Key::S, KeyModifier::Ctrl, "save".to_string());

        manager.register("save".to_string(), sc).ok();
        let conflict = manager.get_conflict(Key::S, KeyModifier::Ctrl);

        assert!(conflict.is_some());
    }

    #[test]
    fn test_get_no_conflict() {
        let manager = ShortcutManager::new();
        let conflict = manager.get_conflict(Key::S, KeyModifier::Ctrl);

        assert!(conflict.is_none());
    }

    #[test]
    fn test_shortcut_manager_default() {
        let manager = ShortcutManager::default();
        assert_eq!(manager.list_shortcuts().len(), 0);
    }

    #[test]
    fn test_multiple_actions_same_key() {
        let mut manager = ShortcutManager::new();

        // Different modifiers, same key
        manager.register("save".to_string(), Shortcut::new(Key::S, KeyModifier::Ctrl, "save".to_string())).ok();
        manager.register("submit".to_string(), Shortcut::new(Key::S, KeyModifier::CtrlShift, "submit".to_string())).ok();

        assert_eq!(manager.list_shortcuts().len(), 2);
    }

    #[test]
    fn test_function_key_shortcuts() {
        let mut manager = ShortcutManager::new();

        manager.register("refresh".to_string(), Shortcut::simple(Key::F5, "refresh".to_string())).ok();
        manager.register("debug".to_string(), Shortcut::simple(Key::F6, "debug".to_string())).ok();
        manager.register("profile".to_string(), Shortcut::simple(Key::F7, "profile".to_string())).ok();

        assert_eq!(manager.list_shortcuts().len(), 3);
    }

    #[test]
    fn test_all_key_modifiers() {
        let modifiers = vec![
            KeyModifier::None,
            KeyModifier::Ctrl,
            KeyModifier::Shift,
            KeyModifier::Alt,
            KeyModifier::CtrlShift,
            KeyModifier::CtrlAlt,
            KeyModifier::ShiftAlt,
            KeyModifier::CtrlShiftAlt,
        ];

        let mut manager = ShortcutManager::new();

        for (i, modifier) in modifiers.iter().enumerate() {
            let name = format!("action-{}", i);
            let sc = Shortcut::new(Key::A, *modifier, name.clone());
            manager.register(name, sc).ok();
        }

        assert_eq!(manager.list_shortcuts().len(), 8);
    }

    #[test]
    fn test_shortcut_serialization() {
        let sc = Shortcut::new(Key::S, KeyModifier::Ctrl, "save".to_string());
        let json = serde_json::to_string(&sc).unwrap();
        let deserialized: Shortcut = serde_json::from_str(&json).unwrap();

        assert_eq!(sc, deserialized);
    }

    #[test]
    fn test_remove_action_from_map() {
        let mut manager = ShortcutManager::new();
        manager.register("save1".to_string(), Shortcut::new(Key::S, KeyModifier::Ctrl, "save".to_string())).ok();
        manager.register("save2".to_string(), Shortcut::new(Key::S, KeyModifier::CtrlShift, "save".to_string())).ok();

        manager.unregister("save1").ok();

        let by_action = manager.get_by_action("save");
        assert_eq!(by_action.len(), 1);
    }

    #[test]
    fn test_all_number_keys() {
        let mut manager = ShortcutManager::new();

        let keys = vec![
            Key::Num0, Key::Num1, Key::Num2, Key::Num3, Key::Num4,
            Key::Num5, Key::Num6, Key::Num7, Key::Num8, Key::Num9,
        ];

        for (i, key) in keys.iter().enumerate() {
            let name = format!("num-{}", i);
            let sc = Shortcut::simple(*key, name.clone());
            manager.register(name, sc).ok();
        }

        assert_eq!(manager.list_shortcuts().len(), 10);
    }
}
