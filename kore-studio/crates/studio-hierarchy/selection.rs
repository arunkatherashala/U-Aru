//! Multi-select and selection groups.
//!
//! # Design
//! - Efficient tracking of selected nodes
//! - Selection groups for grouped operations
//! - Fast membership checks and batch operations
//! - Undo/redo compatible operations

use std::collections::{HashMap, HashSet};

use crate::hierarchy_view::NodeId;

/// A selection group identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SelectionGroupId(pub u32);

/// Multi-selection state and groups.
#[derive(Debug, Clone)]
pub struct Selection {
    /// Currently selected nodes.
    selected: HashSet<NodeId>,
    /// Named selection groups.
    groups: HashMap<SelectionGroupId, HashSet<NodeId>>,
    /// Next available group ID.
    next_group_id: u32,
}

/// A diff of selection changes.
#[derive(Debug, Clone)]
pub struct SelectionDiff {
    /// Nodes that were added to selection.
    pub added: Vec<NodeId>,
    /// Nodes that were removed from selection.
    pub removed: Vec<NodeId>,
}

impl Selection {
    /// Create an empty selection.
    pub fn new() -> Self {
        Self {
            selected: HashSet::new(),
            groups: HashMap::new(),
            next_group_id: 0,
        }
    }

    /// Create a selection with capacity hint.
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            selected: HashSet::with_capacity(capacity),
            groups: HashMap::new(),
            next_group_id: 0,
        }
    }

    /// Check if a node is selected.
    pub fn is_selected(&self, id: NodeId) -> bool {
        self.selected.contains(&id)
    }

    /// Get the number of selected nodes.
    pub fn count(&self) -> usize {
        self.selected.len()
    }

    /// Get all selected nodes.
    pub fn selected(&self) -> Vec<NodeId> {
        let mut nodes: Vec<_> = self.selected.iter().copied().collect();
        nodes.sort();
        nodes
    }

    /// Select a single node (clears other selections).
    pub fn select(&mut self, id: NodeId) -> SelectionDiff {
        let mut diff = SelectionDiff {
            added: vec![id],
            removed: self.selected.iter().copied().collect(),
        };

        self.selected.clear();
        self.selected.insert(id);

        // Remove empty items from diff
        diff.removed.retain(|&n| n != id);

        diff
    }

    /// Add a node to the selection.
    pub fn add(&mut self, id: NodeId) -> bool {
        self.selected.insert(id)
    }

    /// Add multiple nodes to selection.
    pub fn add_all(&mut self, ids: &[NodeId]) -> usize {
        let before = self.selected.len();
        for &id in ids {
            self.selected.insert(id);
        }
        self.selected.len() - before
    }

    /// Remove a node from selection.
    pub fn remove(&mut self, id: NodeId) -> bool {
        self.selected.remove(&id)
    }

    /// Remove multiple nodes from selection.
    pub fn remove_all(&mut self, ids: &[NodeId]) -> usize {
        let before = self.selected.len();
        for &id in ids {
            self.selected.remove(&id);
        }
        before - self.selected.len()
    }

    /// Toggle selection of a node.
    pub fn toggle(&mut self, id: NodeId) -> bool {
        if self.selected.contains(&id) {
            self.selected.remove(&id);
            false
        } else {
            self.selected.insert(id);
            true
        }
    }

    /// Clear all selections.
    pub fn clear(&mut self) -> usize {
        let count = self.selected.len();
        self.selected.clear();
        count
    }

    /// Select a range of nodes (all between first and last in some ordering).
    pub fn select_range(&mut self, first: NodeId, last: NodeId) {
        let mut nodes = vec![first, last];
        nodes.sort();
        self.selected.clear();
        self.selected.insert(first);
        self.selected.insert(last);
    }

    /// Create a new selection group and return its ID.
    pub fn create_group(&mut self) -> SelectionGroupId {
        let id = SelectionGroupId(self.next_group_id);
        self.next_group_id += 1;
        self.groups.insert(id, HashSet::new());
        id
    }

    /// Save current selection to a group.
    pub fn save_to_group(&mut self, group: SelectionGroupId) -> bool {
        if !self.groups.contains_key(&group) {
            return false;
        }
        self.groups.insert(group, self.selected.clone());
        true
    }

    /// Load a selection group as the current selection.
    pub fn load_from_group(&mut self, group: SelectionGroupId) -> bool {
        match self.groups.get(&group) {
            Some(nodes) => {
                self.selected = nodes.clone();
                true
            }
            None => false,
        }
    }

    /// Add a group's selection to the current selection.
    pub fn merge_group(&mut self, group: SelectionGroupId) -> usize {
        match self.groups.get(&group) {
            Some(nodes) => {
                let before = self.selected.len();
                self.selected.extend(nodes.iter().copied());
                self.selected.len() - before
            }
            None => 0,
        }
    }

    /// Get nodes in a selection group.
    pub fn group_nodes(&self, group: SelectionGroupId) -> Option<Vec<NodeId>> {
        self.groups.get(&group).map(|nodes| {
            let mut v: Vec<_> = nodes.iter().copied().collect();
            v.sort();
            v
        })
    }

    /// Delete a selection group.
    pub fn delete_group(&mut self, group: SelectionGroupId) -> bool {
        self.groups.remove(&group).is_some()
    }

    /// Get all group IDs.
    pub fn groups(&self) -> Vec<SelectionGroupId> {
        let mut ids: Vec<_> = self.groups.keys().copied().collect();
        ids.sort();
        ids
    }

    /// Check if a node is in a group.
    pub fn in_group(&self, group: SelectionGroupId, id: NodeId) -> bool {
        self.groups
            .get(&group)
            .map(|nodes| nodes.contains(&id))
            .unwrap_or(false)
    }

    /// Intersect current selection with a set of nodes.
    pub fn intersect(&mut self, ids: &[NodeId]) {
        let filter: HashSet<NodeId> = ids.iter().copied().collect();
        self.selected.retain(|id| filter.contains(id));
    }

    /// Union current selection with a set of nodes.
    pub fn union(&mut self, ids: &[NodeId]) {
        for &id in ids {
            self.selected.insert(id);
        }
    }

    /// Subtract a set of nodes from selection.
    pub fn subtract(&mut self, ids: &[NodeId]) {
        for &id in ids {
            self.selected.remove(&id);
        }
    }

    /// Get the difference between two sets of nodes.
    pub fn diff(&self, other: &[NodeId]) -> SelectionDiff {
        let other_set: HashSet<NodeId> = other.iter().copied().collect();
        let added: Vec<NodeId> = other_set
            .iter()
            .filter(|&&id| !self.selected.contains(&id))
            .copied()
            .collect();
        let removed: Vec<NodeId> = self
            .selected
            .iter()
            .filter(|&&id| !other_set.contains(&id))
            .copied()
            .collect();
        SelectionDiff { added, removed }
    }

    /// Apply a diff to the selection.
    pub fn apply_diff(&mut self, diff: &SelectionDiff) {
        for &id in &diff.added {
            self.selected.insert(id);
        }
        for &id in &diff.removed {
            self.selected.remove(&id);
        }
    }

    /// Invert the diff (useful for undo).
    pub fn invert_diff(diff: &SelectionDiff) -> SelectionDiff {
        SelectionDiff {
            added: diff.removed.clone(),
            removed: diff.added.clone(),
        }
    }
}

impl Default for Selection {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new_selection() {
        let s = Selection::new();
        assert_eq!(s.count(), 0);
        assert_eq!(s.selected().len(), 0);
    }

    #[test]
    fn test_select_single() {
        let mut s = Selection::new();
        let n1 = NodeId(1);
        let diff = s.select(n1);

        assert!(s.is_selected(n1));
        assert_eq!(s.count(), 1);
        assert_eq!(diff.added.len(), 1);
    }

    #[test]
    fn test_select_clears_previous() {
        let mut s = Selection::new();
        let n1 = NodeId(1);
        let n2 = NodeId(2);

        s.select(n1);
        assert!(s.is_selected(n1));

        s.select(n2);
        assert!(!s.is_selected(n1));
        assert!(s.is_selected(n2));
        assert_eq!(s.count(), 1);
    }

    #[test]
    fn test_add_to_selection() {
        let mut s = Selection::new();
        let n1 = NodeId(1);
        let n2 = NodeId(2);

        s.add(n1);
        s.add(n2);

        assert!(s.is_selected(n1));
        assert!(s.is_selected(n2));
        assert_eq!(s.count(), 2);
    }

    #[test]
    fn test_add_duplicate() {
        let mut s = Selection::new();
        let n1 = NodeId(1);

        assert!(s.add(n1));
        assert!(!s.add(n1)); // Adding again returns false
        assert_eq!(s.count(), 1);
    }

    #[test]
    fn test_remove_from_selection() {
        let mut s = Selection::new();
        let n1 = NodeId(1);
        let n2 = NodeId(2);

        s.add(n1);
        s.add(n2);

        assert!(s.remove(n1));
        assert!(!s.is_selected(n1));
        assert!(s.is_selected(n2));
        assert_eq!(s.count(), 1);
    }

    #[test]
    fn test_remove_nonexistent() {
        let mut s = Selection::new();
        let n1 = NodeId(1);

        assert!(!s.remove(n1)); // Removing non-selected returns false
    }

    #[test]
    fn test_toggle_selection() {
        let mut s = Selection::new();
        let n1 = NodeId(1);

        assert!(s.toggle(n1)); // Was not selected, now is
        assert!(s.is_selected(n1));

        assert!(!s.toggle(n1)); // Was selected, now isn't
        assert!(!s.is_selected(n1));
    }

    #[test]
    fn test_clear_selection() {
        let mut s = Selection::new();
        s.add(NodeId(1));
        s.add(NodeId(2));
        s.add(NodeId(3));

        assert_eq!(s.count(), 3);
        let cleared = s.clear();
        assert_eq!(cleared, 3);
        assert_eq!(s.count(), 0);
    }

    #[test]
    fn test_add_all() {
        let mut s = Selection::new();
        let nodes = vec![NodeId(1), NodeId(2), NodeId(3)];

        let count = s.add_all(&nodes);
        assert_eq!(count, 3);
        assert_eq!(s.count(), 3);

        // Adding again should not increase count
        let count = s.add_all(&nodes);
        assert_eq!(count, 0);
        assert_eq!(s.count(), 3);
    }

    #[test]
    fn test_remove_all() {
        let mut s = Selection::new();
        s.add_all(&[NodeId(1), NodeId(2), NodeId(3), NodeId(4)]);

        let count = s.remove_all(&[NodeId(1), NodeId(3)]);
        assert_eq!(count, 2);
        assert_eq!(s.count(), 2);
        assert!(s.is_selected(NodeId(2)));
        assert!(s.is_selected(NodeId(4)));
    }

    #[test]
    fn test_create_group() {
        let mut s = Selection::new();
        let g1 = s.create_group();
        let g2 = s.create_group();

        assert_ne!(g1, g2);
        assert!(s.groups().contains(&g1));
        assert!(s.groups().contains(&g2));
    }

    #[test]
    fn test_save_and_load_group() {
        let mut s = Selection::new();
        let group = s.create_group();

        s.add_all(&[NodeId(1), NodeId(2), NodeId(3)]);
        assert!(s.save_to_group(group));

        s.clear();
        assert_eq!(s.count(), 0);

        assert!(s.load_from_group(group));
        assert_eq!(s.count(), 3);
        assert!(s.is_selected(NodeId(1)));
        assert!(s.is_selected(NodeId(2)));
        assert!(s.is_selected(NodeId(3)));
    }

    #[test]
    fn test_load_nonexistent_group() {
        let mut s = Selection::new();
        let fake_group = SelectionGroupId(999);

        assert!(!s.load_from_group(fake_group));
    }

    #[test]
    fn test_merge_group() {
        let mut s = Selection::new();
        let group = s.create_group();

        s.add(NodeId(1));
        s.save_to_group(group);

        s.select(NodeId(2));
        let count = s.merge_group(group);
        assert_eq!(count, 1);
        assert_eq!(s.count(), 2);
        assert!(s.is_selected(NodeId(1)));
        assert!(s.is_selected(NodeId(2)));
    }

    #[test]
    fn test_group_nodes() {
        let mut s = Selection::new();
        let group = s.create_group();

        s.add_all(&[NodeId(1), NodeId(2), NodeId(3)]);
        s.save_to_group(group);

        let nodes = s.group_nodes(group).unwrap();
        assert_eq!(nodes.len(), 3);
        assert!(nodes.contains(&NodeId(1)));
    }

    #[test]
    fn test_in_group() {
        let mut s = Selection::new();
        let group = s.create_group();

        s.add(NodeId(1));
        s.save_to_group(group);

        assert!(s.in_group(group, NodeId(1)));
        assert!(!s.in_group(group, NodeId(2)));
    }

    #[test]
    fn test_delete_group() {
        let mut s = Selection::new();
        let group = s.create_group();

        assert!(s.delete_group(group));
        assert!(!s.groups().contains(&group));
        assert!(!s.delete_group(group)); // Can't delete twice
    }

    #[test]
    fn test_intersect() {
        let mut s = Selection::new();
        s.add_all(&[NodeId(1), NodeId(2), NodeId(3), NodeId(4)]);

        s.intersect(&[NodeId(1), NodeId(3)]);
        assert_eq!(s.count(), 2);
        assert!(s.is_selected(NodeId(1)));
        assert!(s.is_selected(NodeId(3)));
        assert!(!s.is_selected(NodeId(2)));
    }

    #[test]
    fn test_union() {
        let mut s = Selection::new();
        s.add_all(&[NodeId(1), NodeId(2)]);

        s.union(&[NodeId(2), NodeId(3), NodeId(4)]);
        assert_eq!(s.count(), 4);
        assert!(s.is_selected(NodeId(1)));
        assert!(s.is_selected(NodeId(4)));
    }

    #[test]
    fn test_subtract() {
        let mut s = Selection::new();
        s.add_all(&[NodeId(1), NodeId(2), NodeId(3), NodeId(4)]);

        s.subtract(&[NodeId(2), NodeId(4)]);
        assert_eq!(s.count(), 2);
        assert!(s.is_selected(NodeId(1)));
        assert!(s.is_selected(NodeId(3)));
    }

    #[test]
    fn test_diff() {
        let mut s = Selection::new();
        s.add_all(&[NodeId(1), NodeId(2), NodeId(3)]);

        let diff = s.diff(&[NodeId(2), NodeId(3), NodeId(4)]);
        assert!(diff.added.contains(&NodeId(4)));
        assert!(diff.removed.contains(&NodeId(1)));
    }

    #[test]
    fn test_apply_diff() {
        let mut s = Selection::new();
        s.add(NodeId(1));

        let diff = SelectionDiff {
            added: vec![NodeId(2), NodeId(3)],
            removed: vec![NodeId(1)],
        };

        s.apply_diff(&diff);
        assert!(!s.is_selected(NodeId(1)));
        assert!(s.is_selected(NodeId(2)));
        assert!(s.is_selected(NodeId(3)));
    }

    #[test]
    fn test_invert_diff() {
        let diff = SelectionDiff {
            added: vec![NodeId(1), NodeId(2)],
            removed: vec![NodeId(3)],
        };

        let inverted = Selection::invert_diff(&diff);
        assert_eq!(inverted.added, vec![NodeId(3)]);
        assert!(inverted.removed.contains(&NodeId(1)));
    }

    #[test]
    fn test_capacity_hint() {
        let s = Selection::with_capacity(1000);
        assert_eq!(s.count(), 0);
    }

    #[test]
    fn test_selected_sorted() {
        let mut s = Selection::new();
        s.add(NodeId(5));
        s.add(NodeId(1));
        s.add(NodeId(3));

        let nodes = s.selected();
        assert_eq!(nodes, vec![NodeId(1), NodeId(3), NodeId(5)]);
    }

    #[test]
    fn test_groups_sorted() {
        let mut s = Selection::new();
        let _g3 = s.create_group();
        let _g1 = s.create_group();
        let _g2 = s.create_group();

        let groups = s.groups();
        assert_eq!(groups.len(), 3);
        // Groups should be sorted by ID
        assert!(groups[0] < groups[1] && groups[1] < groups[2]);
    }

    #[test]
    fn test_large_selection() {
        let mut s = Selection::with_capacity(10000);
        let nodes: Vec<_> = (0..10000).map(NodeId).collect();

        let count = s.add_all(&nodes);
        assert_eq!(count, 10000);
        assert_eq!(s.count(), 10000);

        for &node in &nodes {
            assert!(s.is_selected(node));
        }
    }

    #[test]
    fn test_select_range() {
        let mut s = Selection::new();
        let n1 = NodeId(1);
        let n5 = NodeId(5);

        s.select_range(n1, n5);
        assert!(s.is_selected(n1));
        assert!(s.is_selected(n5));
        assert_eq!(s.count(), 2);
    }

    #[test]
    fn test_multiple_groups_independent() {
        let mut s = Selection::new();
        let g1 = s.create_group();
        let g2 = s.create_group();

        s.add_all(&[NodeId(1), NodeId(2)]);
        s.save_to_group(g1);

        s.select(NodeId(3));
        s.add(NodeId(4));
        s.save_to_group(g2);

        let g1_nodes = s.group_nodes(g1).unwrap();
        let g2_nodes = s.group_nodes(g2).unwrap();

        assert_eq!(g1_nodes.len(), 2);
        assert_eq!(g2_nodes.len(), 2);
        assert!(g1_nodes.contains(&NodeId(1)));
        assert!(g2_nodes.contains(&NodeId(3)));
    }
}
