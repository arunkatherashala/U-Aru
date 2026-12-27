//! KORE Studio Scene Hierarchy: Scene tree with parent/child relationships,
//! expand/collapse, visibility toggling, and fast multi-select.
//!
//! * [`HierarchyView`] manages the scene tree with up to 10K+ objects
//! * [`SelectionManager`] handles multi-select, selection groups and fast queries
//! * Optimized for real-time updates with minimal allocations

pub mod hierarchy_view;
pub mod selection;

pub use hierarchy_view::{HierarchyNode, HierarchyView, TreeIterator};
pub use selection::{SelectionGroup, SelectionManager};

use studio_core::{NodeId, Result as CoreResult};

/// Hierarchy errors specific to tree operations
#[derive(Debug, Clone, PartialEq)]
pub enum HierarchyError {
    NodeNotFound(NodeId),
    NodeAlreadyExists(NodeId),
    CyclicParent(NodeId),
    InvalidParent(NodeId),
    SelectionFull,
    SelectionGroupNotFound(usize),
    Invalid(String),
}

impl std::fmt::Display for HierarchyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HierarchyError::NodeNotFound(id) => write!(f, "node {} not found", id.0),
            HierarchyError::NodeAlreadyExists(id) => write!(f, "node {} already exists", id.0),
            HierarchyError::CyclicParent(id) => write!(f, "cycle detected: cannot set node {} as parent", id.0),
            HierarchyError::InvalidParent(id) => write!(f, "invalid parent node {}", id.0),
            HierarchyError::SelectionFull => write!(f, "selection limit reached"),
            HierarchyError::SelectionGroupNotFound(id) => write!(f, "selection group {} not found", id),
            HierarchyError::Invalid(msg) => f.write_str(msg),
        }
    }
}

impl std::error::Error for HierarchyError {}

pub type Result<T> = std::result::Result<T, HierarchyError>;
