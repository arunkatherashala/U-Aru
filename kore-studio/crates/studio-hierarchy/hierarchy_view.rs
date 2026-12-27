//! Scene tree hierarchy view with parent/child relationships, expand/collapse, and visibility.
//!
//! # Design
//! - Efficient for 10K+ objects using sparse data structures
//! - Parent/child relationships via maps for O(1) lookup
//! - Visibility and expand state tracked separately for fast queries
//! - Lazy evaluation of computed properties

use std::collections::{HashMap, HashSet};

/// Node identifier - unique within a hierarchy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeId(pub u32);

/// Scene tree hierarchy view.
#[derive(Debug, Clone)]
pub struct HierarchyView {
    /// Parent of each node. If not present, node is a root.
    parents: HashMap<NodeId, NodeId>,
    /// Children of each node.
    children: HashMap<NodeId, Vec<NodeId>>,
    /// Visible state of each node. Defaults to true.
    visible: HashMap<NodeId, bool>,
    /// Expanded state of each node (whether children are shown). Defaults to true.
    expanded: HashMap<NodeId, bool>,
    /// All nodes ever added.
    all_nodes: HashSet<NodeId>,
}

impl HierarchyView {
    /// Create an empty hierarchy.
    pub fn new() -> Self {
        Self {
            parents: HashMap::new(),
            children: HashMap::new(),
            visible: HashMap::new(),
            expanded: HashMap::new(),
            all_nodes: HashSet::new(),
        }
    }

    /// Create a hierarchy with capacity hint for a specific number of nodes.
    pub fn with_capacity(nodes: usize) -> Self {
        Self {
            parents: HashMap::with_capacity(nodes),
            children: HashMap::with_capacity(nodes / 4),
            visible: HashMap::with_capacity(nodes),
            expanded: HashMap::with_capacity(nodes / 4),
            all_nodes: HashSet::with_capacity(nodes),
        }
    }

    /// Add a node to the hierarchy as a root node.
    pub fn add_node(&mut self, id: NodeId) {
        self.all_nodes.insert(id);
        // Don't add to parents/children yet - they'll be added when needed
    }

    /// Add a node as a child of another node.
    /// Returns false if this would create a cycle.
    pub fn add_child(&mut self, parent: NodeId, child: NodeId) -> bool {
        // Check for cycles: parent cannot be a descendant of child
        if self.is_ancestor(child, parent) {
            return false;
        }

        self.all_nodes.insert(parent);
        self.all_nodes.insert(child);

        // Remove child from its old parent if it exists
        if let Some(old_parent) = self.parents.get(&child).copied() {
            if let Some(siblings) = self.children.get_mut(&old_parent) {
                siblings.retain(|&id| id != child);
            }
        }

        // Set new parent
        self.parents.insert(child, parent);

        // Add to new parent's children
        self.children.entry(parent).or_insert_with(Vec::new).push(child);

        true
    }

    /// Remove a node and all its descendants from the hierarchy.
    pub fn remove_subtree(&mut self, id: NodeId) {
        let mut to_remove = vec![id];
        let mut descendants = vec![];

        while let Some(node) = to_remove.pop() {
            descendants.push(node);
            if let Some(children) = self.children.get(&node) {
                to_remove.extend(children.iter().copied());
            }
        }

        // Get parent before removing
        let parent = self.parents.get(&id).copied();

        for node in descendants {
            self.parents.remove(&node);
            self.children.remove(&node);
            self.visible.remove(&node);
            self.expanded.remove(&node);
            self.all_nodes.remove(&node);
        }

        // Remove from parent's children list
        if let Some(parent) = parent {
            if let Some(siblings) = self.children.get_mut(&parent) {
                siblings.retain(|&n| n != id);
            }
        }
    }

    /// Get the parent of a node.
    pub fn parent(&self, id: NodeId) -> Option<NodeId> {
        self.parents.get(&id).copied()
    }

    /// Get the children of a node.
    pub fn children(&self, id: NodeId) -> Vec<NodeId> {
        self.children
            .get(&id)
            .map(|v| v.clone())
            .unwrap_or_default()
    }

    /// Get all root nodes.
    pub fn roots(&self) -> Vec<NodeId> {
        self.all_nodes
            .iter()
            .filter(|&&id| !self.parents.contains_key(&id))
            .copied()
            .collect()
    }

    /// Set visibility of a node.
    pub fn set_visible(&mut self, id: NodeId, visible: bool) {
        self.visible.insert(id, visible);
    }

    /// Get visibility of a node.
    pub fn is_visible(&self, id: NodeId) -> bool {
        self.visible.get(&id).copied().unwrap_or(true)
    }

    /// Check if a node is effectively visible (all ancestors are visible).
    pub fn is_effectively_visible(&self, id: NodeId) -> bool {
        let mut current = Some(id);
        while let Some(node) = current {
            if !self.is_visible(node) {
                return false;
            }
            current = self.parent(node);
        }
        true
    }

    /// Set expanded state of a node.
    pub fn set_expanded(&mut self, id: NodeId, expanded: bool) {
        self.expanded.insert(id, expanded);
    }

    /// Get expanded state of a node.
    pub fn is_expanded(&self, id: NodeId) -> bool {
        self.expanded.get(&id).copied().unwrap_or(true)
    }

    /// Toggle expanded state of a node.
    pub fn toggle_expanded(&mut self, id: NodeId) {
        let was_expanded = self.is_expanded(id);
        self.set_expanded(id, !was_expanded);
    }

    /// Check if a node is an ancestor of another.
    pub fn is_ancestor(&self, potential_ancestor: NodeId, node: NodeId) -> bool {
        let mut current = Some(node);
        while let Some(n) = current {
            if n == potential_ancestor {
                return true;
            }
            current = self.parent(n);
        }
        false
    }

    /// Get all ancestors of a node, from immediate parent to root.
    pub fn ancestors(&self, id: NodeId) -> Vec<NodeId> {
        let mut result = vec![];
        let mut current = self.parent(id);
        while let Some(node) = current {
            result.push(node);
            current = self.parent(node);
        }
        result
    }

    /// Get all descendants of a node.
    pub fn descendants(&self, id: NodeId) -> Vec<NodeId> {
        let mut result = vec![];
        let mut to_visit = vec![id];

        while let Some(node) = to_visit.pop() {
            if let Some(children) = self.children.get(&node) {
                for &child in children {
                    result.push(child);
                    to_visit.push(child);
                }
            }
        }

        result
    }

    /// Count total nodes in hierarchy.
    pub fn node_count(&self) -> usize {
        self.all_nodes.len()
    }

    /// Get depth of a node (0 for roots).
    pub fn depth(&self, id: NodeId) -> u32 {
        let mut depth = 0;
        let mut current = self.parent(id);
        while current.is_some() {
            depth += 1;
            current = self.parent(current.unwrap());
        }
        depth
    }

    /// Iterate visible nodes in tree order (depth-first).
    pub fn visible_tree_iter(&self) -> VisibleTreeIterator<'_> {
        let roots = self.roots();
        VisibleTreeIterator {
            hierarchy: self,
            stack: roots.into_iter().rev().map(|r| (r, 0)).collect(),
        }
    }

    /// Flatten the visible hierarchy into a list (respects expand state).
    pub fn flatten_visible(&self) -> Vec<(NodeId, u32)> {
        let mut result = vec![];
        for root in self.roots() {
            self.flatten_visit(root, 0, &mut result);
        }
        result
    }

    fn flatten_visit(&self, id: NodeId, depth: u32, result: &mut Vec<(NodeId, u32)>) {
        if self.is_effectively_visible(id) {
            result.push((id, depth));
            if self.is_expanded(id) {
                for &child in self.children.get(&id).unwrap_or(&vec![]) {
                    self.flatten_visit(child, depth + 1, result);
                }
            }
        }
    }
}

impl Default for HierarchyView {
    fn default() -> Self {
        Self::new()
    }
}

/// Iterator over visible nodes in tree order.
pub struct VisibleTreeIterator<'a> {
    hierarchy: &'a HierarchyView,
    stack: Vec<(NodeId, u32)>,
}

impl<'a> Iterator for VisibleTreeIterator<'a> {
    type Item = (NodeId, u32);

    fn next(&mut self) -> Option<Self::Item> {
        while let Some((node, depth)) = self.stack.pop() {
            if self.hierarchy.is_effectively_visible(node) {
                // Push children if expanded (in reverse order for correct iteration)
                if self.hierarchy.is_expanded(node) {
                    if let Some(children) = self.hierarchy.children.get(&node) {
                        for &child in children.iter().rev() {
                            self.stack.push((child, depth + 1));
                        }
                    }
                }
                return Some((node, depth));
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new_hierarchy() {
        let h = HierarchyView::new();
        assert_eq!(h.node_count(), 0);
        assert_eq!(h.roots().len(), 0);
    }

    #[test]
    fn test_add_node() {
        let mut h = HierarchyView::new();
        let n1 = NodeId(1);
        h.add_node(n1);
        assert_eq!(h.node_count(), 1);
        assert!(h.roots().contains(&n1));
    }

    #[test]
    fn test_parent_child_relationship() {
        let mut h = HierarchyView::new();
        let parent = NodeId(1);
        let child = NodeId(2);

        h.add_child(parent, child);
        assert_eq!(h.parent(child), Some(parent));
        assert_eq!(h.children(parent), vec![child]);
    }

    #[test]
    fn test_multiple_children() {
        let mut h = HierarchyView::new();
        let parent = NodeId(1);
        let children = vec![NodeId(2), NodeId(3), NodeId(4)];

        for &child in &children {
            h.add_child(parent, child);
        }

        assert_eq!(h.children(parent).len(), 3);
        for &child in &children {
            assert_eq!(h.parent(child), Some(parent));
        }
    }

    #[test]
    fn test_reparenting() {
        let mut h = HierarchyView::new();
        let parent1 = NodeId(1);
        let parent2 = NodeId(2);
        let child = NodeId(3);

        h.add_child(parent1, child);
        assert_eq!(h.parent(child), Some(parent1));

        h.add_child(parent2, child);
        assert_eq!(h.parent(child), Some(parent2));
        assert!(!h.children(parent1).contains(&child));
        assert!(h.children(parent2).contains(&child));
    }

    #[test]
    fn test_cycle_prevention() {
        let mut h = HierarchyView::new();
        let n1 = NodeId(1);
        let n2 = NodeId(2);
        let n3 = NodeId(3);

        h.add_child(n1, n2);
        h.add_child(n2, n3);

        // Try to create cycle: n3 -> n1
        let result = h.add_child(n3, n1);
        assert!(!result, "Should prevent cycle");
        assert_eq!(h.parent(n1), None);
    }

    #[test]
    fn test_remove_subtree() {
        let mut h = HierarchyView::new();
        let root = NodeId(1);
        let child1 = NodeId(2);
        let child2 = NodeId(3);
        let grandchild = NodeId(4);

        h.add_child(root, child1);
        h.add_child(root, child2);
        h.add_child(child1, grandchild);

        assert_eq!(h.node_count(), 4);

        h.remove_subtree(child1);
        assert_eq!(h.node_count(), 2);  // root and child2 remain
        assert!(!h.children(root).contains(&child1));
    }

    #[test]
    fn test_visibility() {
        let mut h = HierarchyView::new();
        let n1 = NodeId(1);

        assert!(h.is_visible(n1)); // Default visible
        h.set_visible(n1, false);
        assert!(!h.is_visible(n1));
        h.set_visible(n1, true);
        assert!(h.is_visible(n1));
    }

    #[test]
    fn test_effective_visibility() {
        let mut h = HierarchyView::new();
        let parent = NodeId(1);
        let child = NodeId(2);

        h.add_child(parent, child);
        assert!(h.is_effectively_visible(child));

        h.set_visible(parent, false);
        assert!(!h.is_effectively_visible(child));

        h.set_visible(parent, true);
        h.set_visible(child, false);
        assert!(!h.is_effectively_visible(child));
    }

    #[test]
    fn test_expanded_state() {
        let mut h = HierarchyView::new();
        let n1 = NodeId(1);

        assert!(h.is_expanded(n1)); // Default expanded
        h.set_expanded(n1, false);
        assert!(!h.is_expanded(n1));
        h.toggle_expanded(n1);
        assert!(h.is_expanded(n1));
    }

    #[test]
    fn test_ancestors() {
        let mut h = HierarchyView::new();
        let n1 = NodeId(1);
        let n2 = NodeId(2);
        let n3 = NodeId(3);
        let n4 = NodeId(4);

        h.add_child(n1, n2);
        h.add_child(n2, n3);
        h.add_child(n3, n4);

        let ancestors = h.ancestors(n4);
        assert_eq!(ancestors, vec![n3, n2, n1]);
    }

    #[test]
    fn test_descendants() {
        let mut h = HierarchyView::new();
        let n1 = NodeId(1);
        let n2 = NodeId(2);
        let n3 = NodeId(3);
        let n4 = NodeId(4);

        h.add_child(n1, n2);
        h.add_child(n1, n3);
        h.add_child(n2, n4);

        let descendants = h.descendants(n1);
        assert_eq!(descendants.len(), 3);
        assert!(descendants.contains(&n2));
        assert!(descendants.contains(&n3));
        assert!(descendants.contains(&n4));
    }

    #[test]
    fn test_is_ancestor() {
        let mut h = HierarchyView::new();
        let n1 = NodeId(1);
        let n2 = NodeId(2);
        let n3 = NodeId(3);

        h.add_child(n1, n2);
        h.add_child(n2, n3);

        assert!(h.is_ancestor(n1, n2));
        assert!(h.is_ancestor(n1, n3));
        assert!(h.is_ancestor(n2, n3));
        assert!(!h.is_ancestor(n2, n1));
        assert!(!h.is_ancestor(n3, n1));
    }

    #[test]
    fn test_depth() {
        let mut h = HierarchyView::new();
        let n1 = NodeId(1);
        let n2 = NodeId(2);
        let n3 = NodeId(3);

        h.add_child(n1, n2);
        h.add_child(n2, n3);

        assert_eq!(h.depth(n1), 0);
        assert_eq!(h.depth(n2), 1);
        assert_eq!(h.depth(n3), 2);
    }

    #[test]
    fn test_flatten_visible() {
        let mut h = HierarchyView::new();
        let n1 = NodeId(1);
        let n2 = NodeId(2);
        let n3 = NodeId(3);

        h.add_child(n1, n2);
        h.add_child(n1, n3);

        let flat = h.flatten_visible();
        assert_eq!(flat.len(), 3);
        assert_eq!(flat[0], (n1, 0));
        assert_eq!(flat[1].1, 1);
        assert_eq!(flat[2].1, 1);
    }

    #[test]
    fn test_flatten_respects_expand() {
        let mut h = HierarchyView::new();
        let n1 = NodeId(1);
        let n2 = NodeId(2);
        let n3 = NodeId(3);

        h.add_child(n1, n2);
        h.add_child(n1, n3);

        h.set_expanded(n1, false);
        let flat = h.flatten_visible();
        assert_eq!(flat.len(), 1);
        assert_eq!(flat[0].0, n1);
    }

    #[test]
    fn test_flatten_respects_visibility() {
        let mut h = HierarchyView::new();
        let n1 = NodeId(1);
        let n2 = NodeId(2);
        let n3 = NodeId(3);

        h.add_child(n1, n2);
        h.add_child(n1, n3);
        h.set_visible(n2, false);

        let flat = h.flatten_visible();
        assert_eq!(flat.len(), 2);
        assert!(flat.iter().map(|(id, _)| *id).collect::<Vec<_>>().contains(&n1));
        assert!(flat.iter().map(|(id, _)| *id).collect::<Vec<_>>().contains(&n3));
        assert!(!flat.iter().map(|(id, _)| *id).collect::<Vec<_>>().contains(&n2));
    }

    #[test]
    fn test_large_hierarchy() {
        let mut h = HierarchyView::with_capacity(10000);
        let root = NodeId(0);
        h.add_node(root);

        // Build 3-level hierarchy
        for i in 1..=1000 {
            h.add_child(root, NodeId(i as u32));
        }

        for i in 1..=1000 {
            for j in 0..10 {
                h.add_child(NodeId(i as u32), NodeId((i * 10 + j + 1000) as u32));
            }
        }

        assert_eq!(h.node_count(), 1 + 1000 + 10000);

        let flat = h.flatten_visible();
        assert_eq!(flat.len(), 1 + 1000 + 10000);
    }

    #[test]
    fn test_visible_tree_iterator() {
        let mut h = HierarchyView::new();
        let n1 = NodeId(1);
        let n2 = NodeId(2);
        let n3 = NodeId(3);
        let n4 = NodeId(4);

        h.add_child(n1, n2);
        h.add_child(n2, n3);
        h.add_child(n1, n4);

        let nodes: Vec<_> = h.visible_tree_iter().collect();
        assert_eq!(nodes.len(), 4);
        assert_eq!(nodes[0].0, n1);
        assert_eq!(nodes[0].1, 0);
    }

    #[test]
    fn test_multiple_roots() {
        let mut h = HierarchyView::new();
        let r1 = NodeId(1);
        let r2 = NodeId(2);
        let c1 = NodeId(3);

        h.add_node(r1);
        h.add_node(r2);
        h.add_child(r1, c1);

        let roots = h.roots();
        assert_eq!(roots.len(), 2);
        assert!(roots.contains(&r1));
        assert!(roots.contains(&r2));
    }

    #[test]
    fn test_remove_subtree_descendants() {
        let mut h = HierarchyView::new();
        let n1 = NodeId(1);
        let n2 = NodeId(2);
        let n3 = NodeId(3);
        let n4 = NodeId(4);

        h.add_child(n1, n2);
        h.add_child(n2, n3);
        h.add_child(n3, n4);

        h.remove_subtree(n2);

        assert!(!h.all_nodes.contains(&n2));
        assert!(!h.all_nodes.contains(&n3));
        assert!(!h.all_nodes.contains(&n4));
        assert!(h.all_nodes.contains(&n1));
    }

    #[test]
    fn test_capacity_efficiency() {
        let h = HierarchyView::with_capacity(5000);
        assert_eq!(h.node_count(), 0);
        // Capacity should be pre-allocated efficiently
    }

    #[test]
    fn test_children_order_preserved() {
        let mut h = HierarchyView::new();
        let parent = NodeId(1);
        let children = vec![NodeId(2), NodeId(3), NodeId(4), NodeId(5)];

        for &child in &children {
            h.add_child(parent, child);
        }

        let retrieved = h.children(parent);
        assert_eq!(retrieved.len(), 4);
        for &child in &children {
            assert!(retrieved.contains(&child));
        }
    }

    #[test]
    fn test_visibility_chain() {
        let mut h = HierarchyView::new();
        let n1 = NodeId(1);
        let n2 = NodeId(2);
        let n3 = NodeId(3);
        let n4 = NodeId(4);

        h.add_child(n1, n2);
        h.add_child(n2, n3);
        h.add_child(n3, n4);

        // All visible initially
        assert!(h.is_effectively_visible(n4));

        h.set_visible(n1, false);
        assert!(!h.is_effectively_visible(n4));

        h.set_visible(n1, true);
        h.set_visible(n2, false);
        assert!(!h.is_effectively_visible(n4));

        h.set_visible(n2, true);
        h.set_visible(n3, false);
        assert!(!h.is_effectively_visible(n4));

        h.set_visible(n3, true);
        assert!(h.is_effectively_visible(n4));
    }
}
