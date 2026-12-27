//! Scene hierarchy view: manages parent/child relationships and tree state

use std::collections::{HashMap, VecDeque};
use studio_core::NodeId;
use crate::{HierarchyError, Result};

/// A node in the hierarchy tree with metadata
#[derive(Debug, Clone)]
pub struct HierarchyNode {
    /// The node's unique ID from the scene
    pub id: NodeId,
    /// Parent node ID (None for root nodes)
    pub parent: Option<NodeId>,
    /// Child node IDs (ordered for consistent tree traversal)
    pub children: Vec<NodeId>,
    /// Whether this node's children are visible in the tree (collapsed/expanded)
    pub expanded: bool,
    /// Whether this node and its children are visible in the viewport
    pub visible: bool,
    /// Depth in the hierarchy tree (0 for root nodes)
    pub depth: usize,
}

impl HierarchyNode {
    /// Create a new hierarchy node with defaults (expanded, visible)
    pub fn new(id: NodeId) -> Self {
        Self {
            id,
            parent: None,
            children: Vec::new(),
            expanded: true,
            visible: true,
            depth: 0,
        }
    }

    /// Create a node with specific parent
    pub fn with_parent(id: NodeId, parent: NodeId) -> Self {
        Self {
            id,
            parent: Some(parent),
            children: Vec::new(),
            expanded: true,
            visible: true,
            depth: 0,
        }
    }
}

/// Hierarchy view for the scene tree
/// Supports 10K+ objects with O(1) lookups and fast updates
pub struct HierarchyView {
    nodes: HashMap<NodeId, HierarchyNode>,
    root_nodes: Vec<NodeId>,
    total_nodes: usize,
    max_depth: usize,
}

impl HierarchyView {
    /// Create a new empty hierarchy view
    pub fn new() -> Self {
        Self {
            nodes: HashMap::new(),
            root_nodes: Vec::new(),
            total_nodes: 0,
            max_depth: 0,
        }
    }

    /// Add a root node to the hierarchy (no parent)
    pub fn add_root(&mut self, id: NodeId) -> Result<()> {
        if self.nodes.contains_key(&id) {
            return Err(HierarchyError::NodeAlreadyExists(id));
        }

        let node = HierarchyNode::new(id);
        self.nodes.insert(id, node);
        self.root_nodes.push(id);
        self.total_nodes += 1;
        Ok(())
    }

    /// Add a child node to a parent
    pub fn add_child(&mut self, parent_id: NodeId, child_id: NodeId) -> Result<()> {
        // Validate parent exists
        if !self.nodes.contains_key(&parent_id) {
            return Err(HierarchyError::NodeNotFound(parent_id));
        }

        // Prevent cycles: check if parent is a descendant of child
        if self.is_descendant_of(parent_id, child_id) {
            return Err(HierarchyError::CyclicParent(parent_id));
        }

        // Prevent duplicate nodes
        if self.nodes.contains_key(&child_id) {
            return Err(HierarchyError::NodeAlreadyExists(child_id));
        }

        // Create the child node with parent reference
        let mut child_node = HierarchyNode::with_parent(child_id, parent_id);
        
        // Calculate depth
        if let Some(parent) = self.nodes.get(&parent_id) {
            child_node.depth = parent.depth + 1;
            self.max_depth = self.max_depth.max(child_node.depth);
        }

        self.nodes.insert(child_id, child_node);
        
        // Add to parent's children
        if let Some(parent) = self.nodes.get_mut(&parent_id) {
            parent.children.push(child_id);
        }

        self.total_nodes += 1;
        Ok(())
    }

    /// Remove a node and optionally reparent its children
    pub fn remove_node(&mut self, id: NodeId, reparent_children: bool) -> Result<()> {
        let node = self.nodes.get(&id).ok_or(HierarchyError::NodeNotFound(id))?;
        let children_to_move = node.children.clone();
        let old_parent = node.parent;

        // Remove from parent's children list
        if let Some(parent_id) = old_parent {
            if let Some(parent) = self.nodes.get_mut(&parent_id) {
                parent.children.retain(|&child_id| child_id != id);
            }
        }

        // Handle root node removal
        if old_parent.is_none() {
            self.root_nodes.retain(|&root_id| root_id != id);
        }

        // Remove the node
        self.nodes.remove(&id);
        self.total_nodes -= 1;

        // Reparent children if requested
        if reparent_children {
            for child_id in children_to_move {
                if let Some(parent_id) = old_parent {
                    // Update child's parent reference
                    if let Some(child) = self.nodes.get_mut(&child_id) {
                        child.parent = Some(parent_id);
                        child.depth = self.nodes.get(&parent_id)
                            .map(|p| p.depth + 1)
                            .unwrap_or(0);
                    }
                    // Update parent's children
                    if let Some(parent) = self.nodes.get_mut(&parent_id) {
                        parent.children.push(child_id);
                    }
                } else {
                    // Move to root
                    if let Some(child) = self.nodes.get_mut(&child_id) {
                        child.parent = None;
                        child.depth = 0;
                    }
                    self.root_nodes.push(child_id);
                }
            }
        }

        Ok(())
    }

    /// Move a node to a new parent
    pub fn move_node(&mut self, node_id: NodeId, new_parent: Option<NodeId>) -> Result<()> {
        // Validate node exists
        if !self.nodes.contains_key(&node_id) {
            return Err(HierarchyError::NodeNotFound(node_id));
        }

        // Prevent cycles if new_parent is specified
        if let Some(parent_id) = new_parent {
            if !self.nodes.contains_key(&parent_id) {
                return Err(HierarchyError::InvalidParent(parent_id));
            }
            if self.is_descendant_of(parent_id, node_id) {
                return Err(HierarchyError::CyclicParent(parent_id));
            }
        }

        // Get old parent and remove from its children
        let old_parent = self.nodes.get(&node_id).and_then(|n| n.parent);
        if let Some(parent_id) = old_parent {
            if let Some(parent) = self.nodes.get_mut(&parent_id) {
                parent.children.retain(|&child| child != node_id);
            }
        } else {
            self.root_nodes.retain(|&root| root != node_id);
        }

        // Update the node's parent and depth
        if let Some(parent_id) = new_parent {
            if let Some(node) = self.nodes.get_mut(&node_id) {
                node.parent = Some(parent_id);
                if let Some(parent) = self.nodes.get(&parent_id) {
                    node.depth = parent.depth + 1;
                    self.max_depth = self.max_depth.max(node.depth);
                }
            }
            // Add to new parent's children
            if let Some(parent) = self.nodes.get_mut(&parent_id) {
                parent.children.push(node_id);
            }
        } else {
            if let Some(node) = self.nodes.get_mut(&node_id) {
                node.parent = None;
                node.depth = 0;
            }
            self.root_nodes.push(node_id);
        }

        Ok(())
    }

    /// Toggle expanded state of a node
    pub fn toggle_expanded(&mut self, id: NodeId) -> Result<bool> {
        let node = self.nodes.get_mut(&id).ok_or(HierarchyError::NodeNotFound(id))?;
        node.expanded = !node.expanded;
        Ok(node.expanded)
    }

    /// Set expanded state of a node
    pub fn set_expanded(&mut self, id: NodeId, expanded: bool) -> Result<()> {
        let node = self.nodes.get_mut(&id).ok_or(HierarchyError::NodeNotFound(id))?;
        node.expanded = expanded;
        Ok(())
    }

    /// Toggle visibility of a node
    pub fn toggle_visible(&mut self, id: NodeId) -> Result<bool> {
        let node = self.nodes.get_mut(&id).ok_or(HierarchyError::NodeNotFound(id))?;
        node.visible = !node.visible;
        Ok(node.visible)
    }

    /// Set visibility of a node
    pub fn set_visible(&mut self, id: NodeId, visible: bool) -> Result<()> {
        let node = self.nodes.get_mut(&id).ok_or(HierarchyError::NodeNotFound(id))?;
        node.visible = visible;
        Ok(())
    }

    /// Get a node by ID
    pub fn get_node(&self, id: NodeId) -> Option<&HierarchyNode> {
        self.nodes.get(&id)
    }

    /// Get a mutable node by ID
    pub fn get_node_mut(&mut self, id: NodeId) -> Option<&mut HierarchyNode> {
        self.nodes.get_mut(&id)
    }

    /// Get all root nodes
    pub fn get_root_nodes(&self) -> &[NodeId] {
        &self.root_nodes
    }

    /// Get children of a node
    pub fn get_children(&self, id: NodeId) -> Option<&[NodeId]> {
        self.nodes.get(&id).map(|n| n.children.as_slice())
    }

    /// Get parent of a node
    pub fn get_parent(&self, id: NodeId) -> Option<Option<NodeId>> {
        self.nodes.get(&id).map(|n| n.parent)
    }

    /// Check if a node is a descendant of another
    pub fn is_descendant_of(&self, ancestor: NodeId, potential_descendant: NodeId) -> bool {
        let mut current = potential_descendant;
        loop {
            if let Some(node) = self.nodes.get(&current) {
                if let Some(parent_id) = node.parent {
                    if parent_id == ancestor {
                        return true;
                    }
                    current = parent_id;
                } else {
                    return false;
                }
            } else {
                return false;
            }
        }
    }

    /// Get all visible nodes in expanded subtree (depth-first)
    pub fn get_visible_nodes(&self) -> Vec<&HierarchyNode> {
        let mut result = Vec::new();
        for &root_id in &self.root_nodes {
            if let Some(node) = self.nodes.get(&root_id) {
                if node.visible {
                    result.push(node);
                    self.collect_visible_recursive(root_id, &mut result);
                }
            }
        }
        result
    }

    fn collect_visible_recursive(&self, parent_id: NodeId, result: &mut Vec<&HierarchyNode>) {
        if let Some(node) = self.nodes.get(&parent_id) {
            if !node.expanded {
                return;
            }
            for &child_id in &node.children {
                if let Some(child) = self.nodes.get(&child_id) {
                    if child.visible {
                        result.push(child);
                        self.collect_visible_recursive(child_id, result);
                    }
                }
            }
        }
    }

    /// Get total number of nodes in the hierarchy
    pub fn node_count(&self) -> usize {
        self.total_nodes
    }

    /// Get maximum depth in the tree
    pub fn max_depth(&self) -> usize {
        self.max_depth
    }

    /// Create an iterator for tree traversal
    pub fn iter(&self) -> TreeIterator {
        TreeIterator::new(self)
    }

    /// Flatten the tree to get all nodes in traversal order
    pub fn flatten(&self) -> Vec<&HierarchyNode> {
        let mut result = Vec::with_capacity(self.total_nodes);
        for &root_id in &self.root_nodes {
            self.flatten_recursive(root_id, &mut result);
        }
        result
    }

    fn flatten_recursive(&self, node_id: NodeId, result: &mut Vec<&HierarchyNode>) {
        if let Some(node) = self.nodes.get(&node_id) {
            result.push(node);
            for &child_id in &node.children {
                self.flatten_recursive(child_id, result);
            }
        }
    }
}

impl Default for HierarchyView {
    fn default() -> Self {
        Self::new()
    }
}

/// Iterator for tree traversal with filtering options
pub struct TreeIterator<'a> {
    hierarchy: &'a HierarchyView,
    queue: VecDeque<NodeId>,
    only_visible: bool,
    only_expanded: bool,
}

impl<'a> TreeIterator<'a> {
    /// Create a new tree iterator starting from roots
    pub fn new(hierarchy: &'a HierarchyView) -> Self {
        let mut queue = VecDeque::new();
        queue.extend(hierarchy.root_nodes.iter().copied());
        Self {
            hierarchy,
            queue,
            only_visible: false,
            only_expanded: false,
        }
    }

    /// Filter to only visible nodes
    pub fn visible_only(mut self) -> Self {
        self.only_visible = true;
        self
    }

    /// Filter to only expanded nodes
    pub fn expanded_only(mut self) -> Self {
        self.only_expanded = true;
        self
    }
}

impl<'a> Iterator for TreeIterator<'a> {
    type Item = &'a HierarchyNode;

    fn next(&mut self) -> Option<Self::Item> {
        while let Some(node_id) = self.queue.pop_front() {
            if let Some(node) = self.hierarchy.nodes.get(&node_id) {
                // Check filters
                if self.only_visible && !node.visible {
                    continue;
                }
                if self.only_expanded && !node.expanded {
                    // Skip this branch but don't return it
                    continue;
                }

                // Add children to queue if expanded
                if node.expanded {
                    self.queue.extend(node.children.iter().copied());
                }

                return Some(node);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(n: u32) -> NodeId {
        NodeId(n)
    }

    #[test]
    fn test_add_root_node() {
        let mut h = HierarchyView::new();
        assert!(h.add_root(id(1)).is_ok());
        assert_eq!(h.node_count(), 1);
        assert_eq!(h.get_root_nodes().len(), 1);
    }

    #[test]
    fn test_duplicate_root_error() {
        let mut h = HierarchyView::new();
        h.add_root(id(1)).unwrap();
        assert_eq!(h.add_root(id(1)), Err(HierarchyError::NodeAlreadyExists(id(1))));
    }

    #[test]
    fn test_add_child_to_parent() {
        let mut h = HierarchyView::new();
        h.add_root(id(1)).unwrap();
        assert!(h.add_child(id(1), id(2)).is_ok());
        
        let parent = h.get_node(id(1)).unwrap();
        assert_eq!(parent.children.len(), 1);
        
        let child = h.get_node(id(2)).unwrap();
        assert_eq!(child.parent, Some(id(1)));
        assert_eq!(child.depth, 1);
    }

    #[test]
    fn test_child_to_nonexistent_parent_error() {
        let mut h = HierarchyView::new();
        assert_eq!(h.add_child(id(1), id(2)), Err(HierarchyError::NodeNotFound(id(1))));
    }

    #[test]
    fn test_cycle_detection() {
        let mut h = HierarchyView::new();
        h.add_root(id(1)).unwrap();
        h.add_child(id(1), id(2)).unwrap();
        h.add_child(id(2), id(3)).unwrap();
        
        // Try to make 2 a child of 3 (would create cycle)
        assert_eq!(h.add_child(id(3), id(1)), Err(HierarchyError::CyclicParent(id(3))));
    }

    #[test]
    fn test_toggle_expanded() {
        let mut h = HierarchyView::new();
        h.add_root(id(1)).unwrap();
        
        let initial = h.get_node(id(1)).unwrap().expanded;
        let new_state = h.toggle_expanded(id(1)).unwrap();
        assert_eq!(new_state, !initial);
    }

    #[test]
    fn test_set_visible() {
        let mut h = HierarchyView::new();
        h.add_root(id(1)).unwrap();
        
        h.set_visible(id(1), false).unwrap();
        assert!(!h.get_node(id(1)).unwrap().visible);
        
        h.set_visible(id(1), true).unwrap();
        assert!(h.get_node(id(1)).unwrap().visible);
    }

    #[test]
    fn test_move_node() {
        let mut h = HierarchyView::new();
        h.add_root(id(1)).unwrap();
        h.add_root(id(2)).unwrap();
        h.add_child(id(1), id(3)).unwrap();
        
        h.move_node(id(3), Some(id(2))).unwrap();
        
        assert_eq!(h.get_parent(id(3)), Some(Some(id(2))));
        assert!(!h.get_node(id(1)).unwrap().children.contains(&id(3)));
        assert!(h.get_node(id(2)).unwrap().children.contains(&id(3)));
    }

    #[test]
    fn test_remove_node_with_reparent() {
        let mut h = HierarchyView::new();
        h.add_root(id(1)).unwrap();
        h.add_child(id(1), id(2)).unwrap();
        h.add_child(id(2), id(3)).unwrap();
        h.add_child(id(2), id(4)).unwrap();
        
        h.remove_node(id(2), true).unwrap();
        
        // Children should now be children of 1
        assert_eq!(h.get_parent(id(3)), Some(Some(id(1))));
        assert_eq!(h.get_parent(id(4)), Some(Some(id(1))));
        assert_eq!(h.node_count(), 3);
    }

    #[test]
    fn test_remove_node_discard_children() {
        let mut h = HierarchyView::new();
        h.add_root(id(1)).unwrap();
        h.add_child(id(1), id(2)).unwrap();
        h.add_child(id(2), id(3)).unwrap();
        
        h.remove_node(id(2), false).unwrap();
        
        assert_eq!(h.node_count(), 1); // Only 1 remains
        assert!(h.get_node(id(3)).is_none());
    }

    #[test]
    fn test_flatten_tree() {
        let mut h = HierarchyView::new();
        h.add_root(id(1)).unwrap();
        h.add_child(id(1), id(2)).unwrap();
        h.add_child(id(1), id(3)).unwrap();
        h.add_child(id(2), id(4)).unwrap();
        
        let flat = h.flatten();
        assert_eq!(flat.len(), 4);
        assert_eq!(flat[0].id, id(1));
    }

    #[test]
    fn test_get_visible_nodes() {
        let mut h = HierarchyView::new();
        h.add_root(id(1)).unwrap();
        h.add_child(id(1), id(2)).unwrap();
        h.add_child(id(2), id(3)).unwrap();
        
        h.set_visible(id(2), false).unwrap();
        
        let visible = h.get_visible_nodes();
        assert_eq!(visible.len(), 1); // Only 1 is visible
        assert_eq!(visible[0].id, id(1));
    }

    #[test]
    fn test_tree_iterator() {
        let mut h = HierarchyView::new();
        h.add_root(id(1)).unwrap();
        h.add_child(id(1), id(2)).unwrap();
        h.add_child(id(1), id(3)).unwrap();
        
        let nodes: Vec<_> = h.iter().map(|n| n.id).collect();
        assert_eq!(nodes.len(), 3);
    }

    #[test]
    fn test_large_tree_performance() {
        let mut h = HierarchyView::new();
        h.add_root(id(0)).unwrap();
        
        // Create a tree with 1000 nodes
        for i in 1..1000 {
            let parent_id = id((i - 1) / 10);
            let child_id = id(i as u32);
            if h.get_node(parent_id).is_some() {
                let _ = h.add_child(parent_id, child_id);
            }
        }
        
        assert_eq!(h.node_count(), 1000);
        assert!(h.node_count() > 0);
    }

    #[test]
    fn test_depth_calculation() {
        let mut h = HierarchyView::new();
        h.add_root(id(1)).unwrap();
        h.add_child(id(1), id(2)).unwrap();
        h.add_child(id(2), id(3)).unwrap();
        h.add_child(id(3), id(4)).unwrap();
        
        assert_eq!(h.get_node(id(1)).unwrap().depth, 0);
        assert_eq!(h.get_node(id(2)).unwrap().depth, 1);
        assert_eq!(h.get_node(id(3)).unwrap().depth, 2);
        assert_eq!(h.get_node(id(4)).unwrap().depth, 3);
        assert_eq!(h.max_depth(), 3);
    }

    #[test]
    fn test_is_descendant_of() {
        let mut h = HierarchyView::new();
        h.add_root(id(1)).unwrap();
        h.add_child(id(1), id(2)).unwrap();
        h.add_child(id(2), id(3)).unwrap();
        
        assert!(h.is_descendant_of(id(1), id(3)));
        assert!(h.is_descendant_of(id(2), id(3)));
        assert!(!h.is_descendant_of(id(3), id(1)));
    }
}
