//! Compositor node graph structure

use crate::nodes::{CompositorNode, NodeId};
use std::collections::HashMap;
use serde::{Serialize, Deserialize};

/// A connection between two nodes
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Connection {
    pub from_node: NodeId,
    pub from_output: String,
    pub to_node: NodeId,
    pub to_input: String,
}

/// Graph of compositor nodes
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompositorGraph {
    pub nodes: HashMap<NodeId, CompositorNode>,
    pub connections: Vec<Connection>,
    pub next_id: u32,
}

impl CompositorGraph {
    /// Create a new empty compositor graph
    pub fn new() -> Self {
        Self {
            nodes: HashMap::new(),
            connections: Vec::new(),
            next_id: 1,
        }
    }

    /// Add a node to the graph
    pub fn add_node(&mut self, node: CompositorNode) -> NodeId {
        let id = NodeId(self.next_id);
        self.next_id += 1;
        self.nodes.insert(id, node);
        id
    }

    /// Count nodes
    pub fn count_nodes(&self) -> usize {
        self.nodes.len()
    }

    /// Count connections
    pub fn count_connections(&self) -> usize {
        self.connections.len()
    }
}

impl Default for CompositorGraph {
    fn default() -> Self {
        Self::new()
    }
}
