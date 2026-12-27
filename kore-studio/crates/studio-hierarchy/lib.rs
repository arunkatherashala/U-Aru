//! Scene hierarchy and selection management for KORE Studio.
//!
//! # Overview
//!
//! This crate provides efficient scene tree hierarchy management and multi-selection
//! support, optimized for handling 10K+ objects with fast updates.
//!
//! ## Features
//!
//! * **Hierarchy View**: Parent/child relationships with expand/collapse and visibility control
//! * **Multi-Selection**: Efficient selection tracking with groups for batch operations
//! * **Production-ready**: Comprehensive test coverage and performance optimizations
//!
//! ## Examples
//!
//! ```
//! use studio_hierarchy::hierarchy_view::{HierarchyView, NodeId};
//! use studio_hierarchy::selection::Selection;
//!
//! let mut hierarchy = HierarchyView::new();
//! let root = NodeId(1);
//! let child = NodeId(2);
//!
//! hierarchy.add_child(root, child);
//! assert!(hierarchy.is_ancestor(root, child));
//!
//! let mut selection = Selection::new();
//! selection.add(root);
//! selection.add(child);
//! assert_eq!(selection.count(), 2);
//! ```

pub mod hierarchy_view;
pub mod selection;

pub use hierarchy_view::{HierarchyView, NodeId, VisibleTreeIterator};
pub use selection::{Selection, SelectionDiff, SelectionGroupId};
