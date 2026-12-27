//! Selection management: multi-select, selection groups, and fast queries

use std::collections::{HashMap, HashSet};
use studio_core::NodeId;
use crate::{HierarchyError, Result};

/// Maximum number of nodes that can be selected at once (10K limit)
const MAX_SELECTION_SIZE: usize = 10_000;

/// A named group of selected nodes for quick recall
#[derive(Debug, Clone)]
pub struct SelectionGroup {
    /// The name of the selection group
    pub name: String,
    /// The selected node IDs in this group
    pub nodes: HashSet<NodeId>,
}

impl SelectionGroup {
    /// Create a new selection group
    pub fn new(name: impl Into<String>, nodes: HashSet<NodeId>) -> Self {
        Self {
            name: name.into(),
            nodes,
        }
    }

    /// Get the number of selected nodes in this group
    pub fn size(&self) -> usize {
        self.nodes.len()
    }
}

/// Manages multi-select state and selection groups
pub struct SelectionManager {
    /// Currently selected node IDs
    selected: HashSet<NodeId>,
    /// Named selection groups for quick recall
    groups: HashMap<String, SelectionGroup>,
    /// Group ID counter for auto-naming
    group_counter: usize,
    /// Last selected node (for range selection)
    last_selected: Option<NodeId>,
    /// Selection change history (for undo/redo)
    history: Vec<HashSet<NodeId>>,
    /// Current position in history
    history_index: usize,
}

impl SelectionManager {
    /// Create a new selection manager
    pub fn new() -> Self {
        let mut manager = Self {
            selected: HashSet::new(),
            groups: HashMap::new(),
            group_counter: 0,
            last_selected: None,
            history: Vec::new(),
            history_index: 0,
        };
        // Initialize with empty selection
        manager.history.push(manager.selected.clone());
        manager
    }

    /// Select a single node (clears previous selection)
    pub fn select(&mut self, id: NodeId) -> Result<()> {
        self.selected.clear();
        self.selected.insert(id);
        self.last_selected = Some(id);
        self.push_history();
        Ok(())
    }

    /// Add a node to current selection
    pub fn add_to_selection(&mut self, id: NodeId) -> Result<()> {
        if self.selected.len() >= MAX_SELECTION_SIZE {
            return Err(HierarchyError::SelectionFull);
        }
        self.selected.insert(id);
        self.last_selected = Some(id);
        self.push_history();
        Ok(())
    }

    /// Remove a node from selection
    pub fn remove_from_selection(&mut self, id: NodeId) -> Result<()> {
        self.selected.remove(&id);
        if self.last_selected == Some(id) {
            self.last_selected = self.selected.iter().next().copied();
        }
        self.push_history();
        Ok(())
    }

    /// Toggle a node's selection state
    pub fn toggle_selection(&mut self, id: NodeId) -> Result<bool> {
        let was_selected = self.selected.contains(&id);
        
        if was_selected {
            self.remove_from_selection(id)?;
            Ok(false)
        } else {
            self.add_to_selection(id)?;
            Ok(true)
        }
    }

    /// Select multiple nodes (clears previous selection)
    pub fn select_multiple(&mut self, ids: impl IntoIterator<Item = NodeId>) -> Result<()> {
        self.selected.clear();
        for id in ids {
            if self.selected.len() >= MAX_SELECTION_SIZE {
                return Err(HierarchyError::SelectionFull);
            }
            self.selected.insert(id);
        }
        self.last_selected = self.selected.iter().next().copied();
        self.push_history();
        Ok(())
    }

    /// Clear all selections
    pub fn clear_selection(&mut self) {
        self.selected.clear();
        self.last_selected = None;
        self.push_history();
    }

    /// Check if a node is selected
    pub fn is_selected(&self, id: NodeId) -> bool {
        self.selected.contains(&id)
    }

    /// Get all selected nodes
    pub fn get_selected(&self) -> Vec<NodeId> {
        self.selected.iter().copied().collect()
    }

    /// Get selected nodes as a set
    pub fn get_selected_set(&self) -> &HashSet<NodeId> {
        &self.selected
    }

    /// Get the number of selected nodes
    pub fn selection_count(&self) -> usize {
        self.selected.len()
    }

    /// Get the last selected node
    pub fn get_last_selected(&self) -> Option<NodeId> {
        self.last_selected
    }

    /// Create a new selection group from current selection
    pub fn save_selection_group(&mut self, name: impl Into<String>) -> Result<String> {
        let name_str = name.into();
        if self.selected.is_empty() {
            return Err(HierarchyError::Invalid("Cannot save empty selection".to_string()));
        }

        let group_name = if name_str.is_empty() {
            format!("Group_{}", self.group_counter)
        } else {
            name_str
        };

        self.group_counter += 1;
        let group = SelectionGroup::new(group_name.clone(), self.selected.clone());
        self.groups.insert(group_name.clone(), group);
        Ok(group_name)
    }

    /// Load a selection group
    pub fn load_selection_group(&mut self, name: &str) -> Result<()> {
        let group = self.groups.get(name).ok_or(HierarchyError::SelectionGroupNotFound(0))?;
        self.select_multiple(group.nodes.iter().copied())?;
        Ok(())
    }

    /// Add a selection group to current selection
    pub fn add_selection_group(&mut self, name: &str) -> Result<()> {
        let group = self.groups.get(name).ok_or(HierarchyError::SelectionGroupNotFound(0))?;
        
        for &id in &group.nodes {
            if self.selected.len() >= MAX_SELECTION_SIZE {
                return Err(HierarchyError::SelectionFull);
            }
            self.selected.insert(id);
        }
        self.push_history();
        Ok(())
    }

    /// Remove a selection group
    pub fn delete_selection_group(&mut self, name: &str) -> Result<()> {
        self.groups.remove(name).ok_or(HierarchyError::SelectionGroupNotFound(0))?;
        Ok(())
    }

    /// Get all selection groups
    pub fn get_selection_groups(&self) -> Vec<&SelectionGroup> {
        self.groups.values().collect()
    }

    /// Get a selection group by name
    pub fn get_selection_group(&self, name: &str) -> Option<&SelectionGroup> {
        self.groups.get(name)
    }

    /// Intersect current selection with another set
    pub fn intersect_selection(&mut self, ids: &HashSet<NodeId>) -> Result<()> {
        self.selected.retain(|id| ids.contains(id));
        self.last_selected = self.selected.iter().next().copied();
        self.push_history();
        Ok(())
    }

    /// Invert selection (select all except currently selected)
    pub fn invert_selection(&mut self, all_ids: &HashSet<NodeId>) -> Result<()> {
        let mut new_selection = all_ids.clone();
        for &id in &self.selected {
            new_selection.remove(&id);
        }
        self.select_multiple(new_selection)?;
        Ok(())
    }

    /// Select all nodes
    pub fn select_all(&mut self, ids: &HashSet<NodeId>) -> Result<()> {
        if ids.len() > MAX_SELECTION_SIZE {
            return Err(HierarchyError::SelectionFull);
        }
        self.select_multiple(ids.iter().copied())?;
        Ok(())
    }

    /// Undo last selection change
    pub fn undo(&mut self) -> Result<()> {
        if self.history_index > 0 {
            self.history_index -= 1;
            self.selected = self.history[self.history_index].clone();
            self.last_selected = self.selected.iter().next().copied();
            Ok(())
        } else {
            Err(HierarchyError::Invalid("Cannot undo: at beginning of history".to_string()))
        }
    }

    /// Redo last selection change
    pub fn redo(&mut self) -> Result<()> {
        if self.history_index < self.history.len() - 1 {
            self.history_index += 1;
            self.selected = self.history[self.history_index].clone();
            self.last_selected = self.selected.iter().next().copied();
            Ok(())
        } else {
            Err(HierarchyError::Invalid("Cannot redo: at end of history".to_string()))
        }
    }

    /// Push current selection to history
    fn push_history(&mut self) {
        // Remove any forward history if we're not at the end
        self.history.truncate(self.history_index + 1);
        
        // Add new state
        self.history.push(self.selected.clone());
        self.history_index = self.history.len() - 1;
    }

    /// Can we undo?
    pub fn can_undo(&self) -> bool {
        self.history_index > 0
    }

    /// Can we redo?
    pub fn can_redo(&self) -> bool {
        self.history_index < self.history.len() - 1
    }

    /// Get selection statistics
    pub fn stats(&self) -> SelectionStats {
        SelectionStats {
            selected_count: self.selected.len(),
            group_count: self.groups.len(),
            last_selected: self.last_selected,
            can_undo: self.can_undo(),
            can_redo: self.can_redo(),
        }
    }
}

impl Default for SelectionManager {
    fn default() -> Self {
        Self::new()
    }
}

/// Statistics about the current selection state
#[derive(Debug, Clone)]
pub struct SelectionStats {
    pub selected_count: usize,
    pub group_count: usize,
    pub last_selected: Option<NodeId>,
    pub can_undo: bool,
    pub can_redo: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(n: u32) -> NodeId {
        NodeId(n)
    }

    #[test]
    fn test_select_single_node() {
        let mut s = SelectionManager::new();
        s.select(id(1)).unwrap();
        
        assert!(s.is_selected(id(1)));
        assert_eq!(s.selection_count(), 1);
        assert_eq!(s.get_last_selected(), Some(id(1)));
    }

    #[test]
    fn test_add_to_selection() {
        let mut s = SelectionManager::new();
        s.select(id(1)).unwrap();
        s.add_to_selection(id(2)).unwrap();
        
        assert!(s.is_selected(id(1)));
        assert!(s.is_selected(id(2)));
        assert_eq!(s.selection_count(), 2);
    }

    #[test]
    fn test_remove_from_selection() {
        let mut s = SelectionManager::new();
        s.select(id(1)).unwrap();
        s.add_to_selection(id(2)).unwrap();
        s.remove_from_selection(id(1)).unwrap();
        
        assert!(!s.is_selected(id(1)));
        assert!(s.is_selected(id(2)));
        assert_eq!(s.selection_count(), 1);
    }

    #[test]
    fn test_toggle_selection() {
        let mut s = SelectionManager::new();
        let was_selected = s.toggle_selection(id(1)).unwrap();
        assert!(!was_selected);
        assert!(s.is_selected(id(1)));
        
        let was_selected = s.toggle_selection(id(1)).unwrap();
        assert!(was_selected);
        assert!(!s.is_selected(id(1)));
    }

    #[test]
    fn test_clear_selection() {
        let mut s = SelectionManager::new();
        s.select(id(1)).unwrap();
        s.add_to_selection(id(2)).unwrap();
        s.clear_selection();
        
        assert_eq!(s.selection_count(), 0);
        assert_eq!(s.get_last_selected(), None);
    }

    #[test]
    fn test_select_multiple() {
        let mut s = SelectionManager::new();
        s.select_multiple(vec![id(1), id(2), id(3)]).unwrap();
        
        assert_eq!(s.selection_count(), 3);
        assert!(s.is_selected(id(1)));
        assert!(s.is_selected(id(2)));
        assert!(s.is_selected(id(3)));
    }

    #[test]
    fn test_selection_limit() {
        let mut s = SelectionManager::new();
        
        // Fill to limit
        for i in 0..MAX_SELECTION_SIZE as u32 {
            s.add_to_selection(id(i)).unwrap();
        }
        
        // Try to exceed limit
        let result = s.add_to_selection(id(MAX_SELECTION_SIZE as u32));
        assert_eq!(result, Err(HierarchyError::SelectionFull));
    }

    #[test]
    fn test_save_selection_group() {
        let mut s = SelectionManager::new();
        s.select_multiple(vec![id(1), id(2), id(3)]).unwrap();
        
        let group_name = s.save_selection_group("test_group").unwrap();
        assert_eq!(group_name, "test_group");
        
        let group = s.get_selection_group("test_group").unwrap();
        assert_eq!(group.size(), 3);
    }

    #[test]
    fn test_load_selection_group() {
        let mut s = SelectionManager::new();
        s.select_multiple(vec![id(1), id(2), id(3)]).unwrap();
        s.save_selection_group("test_group").unwrap();
        
        s.clear_selection();
        assert_eq!(s.selection_count(), 0);
        
        s.load_selection_group("test_group").unwrap();
        assert_eq!(s.selection_count(), 3);
        assert!(s.is_selected(id(1)));
        assert!(s.is_selected(id(2)));
        assert!(s.is_selected(id(3)));
    }

    #[test]
    fn test_delete_selection_group() {
        let mut s = SelectionManager::new();
        s.select_multiple(vec![id(1), id(2)]).unwrap();
        s.save_selection_group("test_group").unwrap();
        
        s.delete_selection_group("test_group").unwrap();
        assert!(s.get_selection_group("test_group").is_none());
    }

    #[test]
    fn test_add_selection_group() {
        let mut s = SelectionManager::new();
        s.select_multiple(vec![id(1), id(2)]).unwrap();
        s.save_selection_group("group1").unwrap();
        
        s.select(id(3)).unwrap();
        s.add_selection_group("group1").unwrap();
        
        assert_eq!(s.selection_count(), 3);
        assert!(s.is_selected(id(1)));
        assert!(s.is_selected(id(2)));
        assert!(s.is_selected(id(3)));
    }

    #[test]
    fn test_intersect_selection() {
        let mut s = SelectionManager::new();
        s.select_multiple(vec![id(1), id(2), id(3)]).unwrap();
        
        let mut other = HashSet::new();
        other.insert(id(1));
        other.insert(id(3));
        
        s.intersect_selection(&other).unwrap();
        
        assert_eq!(s.selection_count(), 2);
        assert!(s.is_selected(id(1)));
        assert!(!s.is_selected(id(2)));
        assert!(s.is_selected(id(3)));
    }

    #[test]
    fn test_invert_selection() {
        let mut s = SelectionManager::new();
        s.select_multiple(vec![id(1), id(2)]).unwrap();
        
        let mut all = HashSet::new();
        all.insert(id(1));
        all.insert(id(2));
        all.insert(id(3));
        all.insert(id(4));
        
        s.invert_selection(&all).unwrap();
        
        assert_eq!(s.selection_count(), 2);
        assert!(!s.is_selected(id(1)));
        assert!(!s.is_selected(id(2)));
        assert!(s.is_selected(id(3)));
        assert!(s.is_selected(id(4)));
    }

    #[test]
    fn test_select_all() {
        let mut s = SelectionManager::new();
        
        let mut all = HashSet::new();
        all.insert(id(1));
        all.insert(id(2));
        all.insert(id(3));
        
        s.select_all(&all).unwrap();
        assert_eq!(s.selection_count(), 3);
    }

    #[test]
    fn test_undo_redo() {
        let mut s = SelectionManager::new();
        s.select(id(1)).unwrap();
        s.add_to_selection(id(2)).unwrap();
        
        assert!(s.can_undo());
        s.undo().unwrap();
        assert_eq!(s.selection_count(), 1);
        assert!(s.is_selected(id(1)));
        
        assert!(s.can_redo());
        s.redo().unwrap();
        assert_eq!(s.selection_count(), 2);
    }

    #[test]
    fn test_selection_stats() {
        let mut s = SelectionManager::new();
        s.select_multiple(vec![id(1), id(2)]).unwrap();
        s.save_selection_group("group1").unwrap();
        
        let stats = s.stats();
        assert_eq!(stats.selected_count, 2);
        assert_eq!(stats.group_count, 1);
        assert!(stats.can_undo);
    }

    #[test]
    fn test_get_selected_set() {
        let mut s = SelectionManager::new();
        s.select_multiple(vec![id(1), id(2), id(3)]).unwrap();
        
        let selected = s.get_selected_set();
        assert_eq!(selected.len(), 3);
        assert!(selected.contains(&id(1)));
        assert!(selected.contains(&id(2)));
        assert!(selected.contains(&id(3)));
    }

    #[test]
    fn test_get_selected_vec() {
        let mut s = SelectionManager::new();
        s.select_multiple(vec![id(1), id(2)]).unwrap();
        
        let selected = s.get_selected();
        assert_eq!(selected.len(), 2);
    }

    #[test]
    fn test_last_selected_tracking() {
        let mut s = SelectionManager::new();
        s.select(id(1)).unwrap();
        assert_eq!(s.get_last_selected(), Some(id(1)));
        
        s.add_to_selection(id(2)).unwrap();
        assert_eq!(s.get_last_selected(), Some(id(2)));
        
        s.remove_from_selection(id(2)).unwrap();
        assert_eq!(s.get_last_selected(), Some(id(1)));
    }

    #[test]
    fn test_save_empty_selection_error() {
        let mut s = SelectionManager::new();
        let result = s.save_selection_group("empty");
        assert!(result.is_err());
    }
}
