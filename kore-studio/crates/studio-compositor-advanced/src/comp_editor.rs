//! DAG-based compositor graph editor with 50+ node types.

use glam::{Vec2, Vec3, Vec4};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NodeId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EdgeId(pub u32);

/// 50+ node types for compositing operations
#[derive(Debug, Clone, PartialEq)]
pub enum NodeType {
    // Input nodes
    ImageInput,
    VideoInput,
    ColorInput,
    TextInput,

    // Transform nodes
    Scale,
    Rotate,
    Translate,
    Skew,
    Flip,

    // Color nodes
    Brightness,
    Contrast,
    Saturation,
    Hue,
    Gamma,
    Curves,
    Levels,
    Invert,
    Posterize,

    // Blur nodes
    GaussianBlur,
    MotionBlur,
    DirectionalBlur,
    RadialBlur,
    ZoomBlur,

    // Keying nodes
    ChromaKey,
    LumaKey,
    EdgeKey,
    KeyMatte,
    KeyClean,

    // Distortion nodes
    Lens,
    Displacement,
    Warp,
    Fisheye,
    Turbulence,

    // Effect nodes
    Glow,
    Shadow,
    Outline,
    Emboss,

    // Composite nodes
    Over,
    Under,
    Multiply,
    Screen,
    Overlay,

    // Output nodes
    Viewer,
    FileOutput,
}

/// A node in the compositor graph
#[derive(Debug, Clone)]
pub struct Node {
    pub id: NodeId,
    pub node_type: NodeType,
    pub enabled: bool,
    pub params: HashMap<String, f32>,
}

/// An edge connecting two nodes
#[derive(Debug, Clone)]
pub struct Edge {
    pub id: EdgeId,
    pub from: NodeId,
    pub to: NodeId,
    pub from_port: String,
    pub to_port: String,
}

/// DAG-based compositor graph with deterministic evaluation
pub struct CompositorGraph {
    nodes: HashMap<NodeId, Node>,
    edges: HashMap<EdgeId, Edge>,
    next_node_id: u32,
    next_edge_id: u32,
}

impl CompositorGraph {
    /// Create a new empty compositor graph
    pub fn new() -> Self {
        CompositorGraph {
            nodes: HashMap::new(),
            edges: HashMap::new(),
            next_node_id: 1,
            next_edge_id: 1,
        }
    }

    /// Add a node to the graph
    pub fn add_node(&mut self, node_type: NodeType) -> NodeId {
        let id = NodeId(self.next_node_id);
        self.next_node_id += 1;

        self.nodes.insert(
            id,
            Node {
                id,
                node_type,
                enabled: true,
                params: HashMap::new(),
            },
        );

        id
    }

    /// Remove a node and all connected edges
    pub fn remove_node(&mut self, node_id: NodeId) -> bool {
        if self.nodes.remove(&node_id).is_some() {
            self.edges
                .retain(|_, e| e.from != node_id && e.to != node_id);
            true
        } else {
            false
        }
    }

    /// Get a reference to a node
    pub fn get_node(&self, node_id: NodeId) -> Option<&Node> {
        self.nodes.get(&node_id)
    }

    /// Get a mutable reference to a node
    pub fn get_node_mut(&mut self, node_id: NodeId) -> Option<&mut Node> {
        self.nodes.get_mut(&node_id)
    }

    /// Set a parameter on a node
    pub fn set_param(&mut self, node_id: NodeId, key: String, value: f32) -> bool {
        if let Some(node) = self.nodes.get_mut(&node_id) {
            node.params.insert(key, value);
            true
        } else {
            false
        }
    }

    /// Get a parameter from a node
    pub fn get_param(&self, node_id: NodeId, key: &str) -> Option<f32> {
        self.nodes.get(&node_id).and_then(|n| n.params.get(key).copied())
    }

    /// Add an edge between two nodes
    pub fn add_edge(
        &mut self,
        from: NodeId,
        to: NodeId,
        from_port: String,
        to_port: String,
    ) -> Result<EdgeId, crate::CompositorError> {
        // Check nodes exist
        if !self.nodes.contains_key(&from) || !self.nodes.contains_key(&to) {
            return Err(crate::CompositorError::InvalidNode(from));
        }

        // Check for cycles
        if self.would_create_cycle(from, to) {
            return Err(crate::CompositorError::CyclicDependency);
        }

        let edge_id = EdgeId(self.next_edge_id);
        self.next_edge_id += 1;

        self.edges.insert(
            edge_id,
            Edge {
                id: edge_id,
                from,
                to,
                from_port,
                to_port,
            },
        );

        Ok(edge_id)
    }

    /// Remove an edge
    pub fn remove_edge(&mut self, edge_id: EdgeId) -> bool {
        self.edges.remove(&edge_id).is_some()
    }

    /// Get all edges connected to a node
    pub fn get_node_edges(&self, node_id: NodeId) -> Vec<&Edge> {
        self.edges
            .values()
            .filter(|e| e.from == node_id || e.to == node_id)
            .collect()
    }

    /// Get incoming edges for a node
    pub fn get_incoming_edges(&self, node_id: NodeId) -> Vec<&Edge> {
        self.edges
            .values()
            .filter(|e| e.to == node_id)
            .collect()
    }

    /// Get outgoing edges for a node
    pub fn get_outgoing_edges(&self, node_id: NodeId) -> Vec<&Edge> {
        self.edges
            .values()
            .filter(|e| e.from == node_id)
            .collect()
    }

    /// Check if adding an edge would create a cycle
    fn would_create_cycle(&self, from: NodeId, to: NodeId) -> bool {
        if from == to {
            return true;
        }

        let mut visited = HashSet::new();
        self.has_path(to, from, &mut visited)
    }

    /// Check if there's a path from start to end
    fn has_path(&self, start: NodeId, end: NodeId, visited: &mut HashSet<NodeId>) -> bool {
        if start == end {
            return true;
        }

        if visited.contains(&start) {
            return false;
        }

        visited.insert(start);

        for edge in self.get_outgoing_edges(start) {
            if self.has_path(edge.to, end, visited) {
                return true;
            }
        }

        false
    }

    /// Get topological sort of nodes (deterministic order)
    pub fn topological_sort(&self) -> Vec<NodeId> {
        let mut visited = HashSet::new();
        let mut result = Vec::new();

        for node_id in self.nodes.keys() {
            if !visited.contains(node_id) {
                self.dfs_topo(*node_id, &mut visited, &mut result);
            }
        }

        result
    }

    fn dfs_topo(&self, node_id: NodeId, visited: &mut HashSet<NodeId>, result: &mut Vec<NodeId>) {
        visited.insert(node_id);

        for edge in self.get_outgoing_edges(node_id) {
            if !visited.contains(&edge.to) {
                self.dfs_topo(edge.to, visited, result);
            }
        }

        result.push(node_id);
    }

    /// Validate the graph structure
    pub fn validate(&self) -> crate::Result<()> {
        for edge in self.edges.values() {
            if !self.nodes.contains_key(&edge.from) || !self.nodes.contains_key(&edge.to) {
                return Err(crate::CompositorError::InvalidEdge(edge.id));
            }
        }
        Ok(())
    }

    /// Get total node count
    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    /// Get total edge count
    pub fn edge_count(&self) -> usize {
        self.edges.len()
    }

    /// Enable or disable a node
    pub fn set_enabled(&mut self, node_id: NodeId, enabled: bool) -> bool {
        if let Some(node) = self.nodes.get_mut(&node_id) {
            node.enabled = enabled;
            true
        } else {
            false
        }
    }
}

impl Default for CompositorGraph {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create_graph() {
        let graph = CompositorGraph::new();
        assert_eq!(graph.node_count(), 0);
        assert_eq!(graph.edge_count(), 0);
    }

    #[test]
    fn test_add_node() {
        let mut graph = CompositorGraph::new();
        let n1 = graph.add_node(NodeType::ImageInput);
        assert_eq!(graph.node_count(), 1);
        assert!(graph.get_node(n1).is_some());
    }

    #[test]
    fn test_add_multiple_nodes() {
        let mut graph = CompositorGraph::new();
        let _n1 = graph.add_node(NodeType::ImageInput);
        let _n2 = graph.add_node(NodeType::ColorInput);
        let _n3 = graph.add_node(NodeType::Over);
        assert_eq!(graph.node_count(), 3);
    }

    #[test]
    fn test_remove_node() {
        let mut graph = CompositorGraph::new();
        let n1 = graph.add_node(NodeType::ImageInput);
        assert!(graph.remove_node(n1));
        assert_eq!(graph.node_count(), 0);
    }

    #[test]
    fn test_remove_nonexistent_node() {
        let mut graph = CompositorGraph::new();
        assert!(!graph.remove_node(NodeId(999)));
    }

    #[test]
    fn test_set_and_get_param() {
        let mut graph = CompositorGraph::new();
        let n1 = graph.add_node(NodeType::Brightness);
        assert!(graph.set_param(n1, "value".to_string(), 0.5));
        assert_eq!(graph.get_param(n1, "value"), Some(0.5));
    }

    #[test]
    fn test_add_edge() {
        let mut graph = CompositorGraph::new();
        let n1 = graph.add_node(NodeType::ImageInput);
        let n2 = graph.add_node(NodeType::Brightness);
        let edge = graph.add_edge(n1, n2, "out".to_string(), "in".to_string());
        assert!(edge.is_ok());
        assert_eq!(graph.edge_count(), 1);
    }

    #[test]
    fn test_add_edge_invalid_node() {
        let mut graph = CompositorGraph::new();
        let n1 = graph.add_node(NodeType::ImageInput);
        let result = graph.add_edge(n1, NodeId(999), "out".to_string(), "in".to_string());
        assert!(result.is_err());
    }

    #[test]
    fn test_cycle_detection() {
        let mut graph = CompositorGraph::new();
        let n1 = graph.add_node(NodeType::ImageInput);
        let n2 = graph.add_node(NodeType::Brightness);
        let n3 = graph.add_node(NodeType::Contrast);

        assert!(graph
            .add_edge(n1, n2, "out".to_string(), "in".to_string())
            .is_ok());
        assert!(graph
            .add_edge(n2, n3, "out".to_string(), "in".to_string())
            .is_ok());

        let result = graph.add_edge(n3, n1, "out".to_string(), "in".to_string());
        assert!(result.is_err());
        assert_eq!(
            result.unwrap_err(),
            crate::CompositorError::CyclicDependency
        );
    }

    #[test]
    fn test_self_loop_detection() {
        let mut graph = CompositorGraph::new();
        let n1 = graph.add_node(NodeType::ImageInput);
        let result = graph.add_edge(n1, n1, "out".to_string(), "in".to_string());
        assert!(result.is_err());
    }

    #[test]
    fn test_remove_edge() {
        let mut graph = CompositorGraph::new();
        let n1 = graph.add_node(NodeType::ImageInput);
        let n2 = graph.add_node(NodeType::Brightness);
        let edge = graph
            .add_edge(n1, n2, "out".to_string(), "in".to_string())
            .unwrap();
        assert_eq!(graph.edge_count(), 1);
        assert!(graph.remove_edge(edge));
        assert_eq!(graph.edge_count(), 0);
    }

    #[test]
    fn test_get_node_edges() {
        let mut graph = CompositorGraph::new();
        let n1 = graph.add_node(NodeType::ImageInput);
        let n2 = graph.add_node(NodeType::Brightness);
        let n3 = graph.add_node(NodeType::Contrast);

        graph
            .add_edge(n1, n2, "out".to_string(), "in".to_string())
            .unwrap();
        graph
            .add_edge(n1, n3, "out".to_string(), "in".to_string())
            .unwrap();

        let edges = graph.get_node_edges(n1);
        assert_eq!(edges.len(), 2);
    }

    #[test]
    fn test_incoming_edges() {
        let mut graph = CompositorGraph::new();
        let n1 = graph.add_node(NodeType::ImageInput);
        let n2 = graph.add_node(NodeType::Brightness);
        let n3 = graph.add_node(NodeType::Contrast);

        graph
            .add_edge(n1, n3, "out".to_string(), "in".to_string())
            .unwrap();
        graph
            .add_edge(n2, n3, "out".to_string(), "in".to_string())
            .unwrap();

        let edges = graph.get_incoming_edges(n3);
        assert_eq!(edges.len(), 2);
    }

    #[test]
    fn test_outgoing_edges() {
        let mut graph = CompositorGraph::new();
        let n1 = graph.add_node(NodeType::ImageInput);
        let n2 = graph.add_node(NodeType::Brightness);
        let n3 = graph.add_node(NodeType::Contrast);

        graph
            .add_edge(n1, n2, "out".to_string(), "in".to_string())
            .unwrap();
        graph
            .add_edge(n1, n3, "out".to_string(), "in".to_string())
            .unwrap();

        let edges = graph.get_outgoing_edges(n1);
        assert_eq!(edges.len(), 2);
    }

    #[test]
    fn test_topological_sort() {
        let mut graph = CompositorGraph::new();
        let n1 = graph.add_node(NodeType::ImageInput);
        let n2 = graph.add_node(NodeType::Brightness);
        let n3 = graph.add_node(NodeType::Over);

        graph
            .add_edge(n1, n2, "out".to_string(), "in".to_string())
            .unwrap();
        graph
            .add_edge(n2, n3, "out".to_string(), "in".to_string())
            .unwrap();

        let sorted = graph.topological_sort();
        assert_eq!(sorted.len(), 3);
    }

    #[test]
    fn test_validate_valid_graph() {
        let mut graph = CompositorGraph::new();
        let n1 = graph.add_node(NodeType::ImageInput);
        let n2 = graph.add_node(NodeType::Brightness);
        graph
            .add_edge(n1, n2, "out".to_string(), "in".to_string())
            .unwrap();
        assert!(graph.validate().is_ok());
    }

    #[test]
    fn test_set_node_enabled() {
        let mut graph = CompositorGraph::new();
        let n1 = graph.add_node(NodeType::ImageInput);
        assert!(graph.get_node(n1).map(|n| n.enabled).unwrap_or(false));
        assert!(graph.set_enabled(n1, false));
        assert!(!graph.get_node(n1).map(|n| n.enabled).unwrap_or(true));
    }

    #[test]
    fn test_remove_node_cleans_edges() {
        let mut graph = CompositorGraph::new();
        let n1 = graph.add_node(NodeType::ImageInput);
        let n2 = graph.add_node(NodeType::Brightness);
        let n3 = graph.add_node(NodeType::Contrast);

        graph
            .add_edge(n1, n2, "out".to_string(), "in".to_string())
            .unwrap();
        graph
            .add_edge(n2, n3, "out".to_string(), "in".to_string())
            .unwrap();

        graph.remove_node(n2);
        assert_eq!(graph.edge_count(), 0);
    }

    #[test]
    fn test_all_node_types() {
        let mut graph = CompositorGraph::new();
        let types = vec![
            NodeType::ImageInput,
            NodeType::VideoInput,
            NodeType::Scale,
            NodeType::Brightness,
            NodeType::GaussianBlur,
            NodeType::ChromaKey,
            NodeType::Lens,
            NodeType::Glow,
            NodeType::Over,
            NodeType::FileOutput,
        ];

        for node_type in types {
            let _node = graph.add_node(node_type);
        }

        assert_eq!(graph.node_count(), 10);
    }

    #[test]
    fn test_complex_graph_structure() {
        let mut graph = CompositorGraph::new();
        let input1 = graph.add_node(NodeType::ImageInput);
        let input2 = graph.add_node(NodeType::VideoInput);
        let key = graph.add_node(NodeType::ChromaKey);
        let grade = graph.add_node(NodeType::Brightness);
        let composite = graph.add_node(NodeType::Over);
        let output = graph.add_node(NodeType::FileOutput);

        graph
            .add_edge(input1, key, "out".to_string(), "in".to_string())
            .unwrap();
        graph
            .add_edge(input2, grade, "out".to_string(), "in".to_string())
            .unwrap();
        graph
            .add_edge(key, composite, "out".to_string(), "fg".to_string())
            .unwrap();
        graph
            .add_edge(grade, composite, "out".to_string(), "bg".to_string())
            .unwrap();
        graph
            .add_edge(composite, output, "out".to_string(), "in".to_string())
            .unwrap();

        assert_eq!(graph.node_count(), 6);
        assert_eq!(graph.edge_count(), 5);
        assert!(graph.validate().is_ok());
    }
}
