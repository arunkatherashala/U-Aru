//! Main compositing interface and node system.
//!
//! This module provides the core DAG evaluation system for compositing operations,
//! including node types, graph management, and layer stack management.

use glam::Vec4;
use std::collections::{HashMap, VecDeque};
use std::fmt;

/// Unique identifier for a compositor node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeId(pub u32);

impl fmt::Display for NodeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Node({})", self.0)
    }
}

/// Connection between two nodes: source node port to destination node port.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Connection {
    pub from_node: NodeId,
    pub from_port: u32,
    pub to_node: NodeId,
    pub to_port: u32,
}

/// Represents a single image pixel or value used in compositing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PixelValue {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl PixelValue {
    pub fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    pub fn from_rgba(rgba: Vec4) -> Self {
        Self {
            r: rgba.x,
            g: rgba.y,
            b: rgba.z,
            a: rgba.w,
        }
    }

    pub fn to_rgba(&self) -> Vec4 {
        Vec4::new(self.r, self.g, self.b, self.a)
    }

    pub fn premultiplied(&self) -> PixelValue {
        PixelValue {
            r: self.r * self.a,
            g: self.g * self.a,
            b: self.b * self.a,
            a: self.a,
        }
    }

    pub fn unpremultiplied(&self) -> PixelValue {
        if self.a <= 0.0 {
            PixelValue {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            }
        } else {
            PixelValue {
                r: self.r / self.a,
                g: self.g / self.a,
                b: self.b / self.a,
                a: self.a,
            }
        }
    }

    pub fn blend_over(&self, bg: PixelValue) -> PixelValue {
        let fg_a = self.a;
        let bg_a = bg.a * (1.0 - fg_a);
        let out_a = fg_a + bg_a;

        if out_a <= 0.0 {
            PixelValue {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            }
        } else {
            PixelValue {
                r: (self.r * fg_a + bg.r * bg_a) / out_a,
                g: (self.g * fg_a + bg.g * bg_a) / out_a,
                b: (self.b * fg_a + bg.b * bg_a) / out_a,
                a: out_a,
            }
        }
    }
}

/// Trait for all compositor nodes. Each node processes inputs and produces outputs.
pub trait CompNode: Send + Sync {
    fn node_type(&self) -> &str;
    fn input_count(&self) -> u32;
    fn output_count(&self) -> u32;
    fn evaluate(&mut self, inputs: &[Vec<PixelValue>]) -> Vec<Vec<PixelValue>>;

    fn input_name(&self, port: u32) -> &str {
        match port {
            0 => "Input",
            _ => "Input",
        }
    }

    fn output_name(&self, port: u32) -> &str {
        match port {
            0 => "Output",
            _ => "Output",
        }
    }

    fn clone_box(&self) -> Box<dyn CompNode>;
}

impl Clone for Box<dyn CompNode> {
    fn clone(&self) -> Self {
        self.clone_box()
    }
}

/// Represents an image layer with metadata.
#[derive(Debug, Clone)]
pub struct Layer {
    pub id: NodeId,
    pub name: String,
    pub visible: bool,
    pub opacity: f32,
}

impl Layer {
    pub fn new(id: NodeId, name: String) -> Self {
        Self {
            id,
            name,
            visible: true,
            opacity: 1.0,
        }
    }
}

/// Directed acyclic graph for compositor nodes.
pub struct CompGraph {
    nodes: HashMap<NodeId, Box<dyn CompNode>>,
    connections: Vec<Connection>,
    layers: Vec<Layer>,
    next_node_id: u32,
    evaluation_cache: HashMap<NodeId, Vec<Vec<PixelValue>>>,
    pub enable_cache: bool,
}

impl CompGraph {
    pub fn new() -> Self {
        Self {
            nodes: HashMap::new(),
            connections: Vec::new(),
            layers: Vec::new(),
            next_node_id: 1,
            evaluation_cache: HashMap::new(),
            enable_cache: true,
        }
    }

    pub fn add_node(&mut self, node: Box<dyn CompNode>) -> NodeId {
        let id = NodeId(self.next_node_id);
        self.next_node_id += 1;
        self.nodes.insert(id, node);
        id
    }

    pub fn connect(
        &mut self,
        from: NodeId,
        from_port: u32,
        to: NodeId,
        to_port: u32,
    ) -> Result<(), String> {
        if !self.nodes.contains_key(&from) {
            return Err(format!("Source node {} does not exist", from.0));
        }
        if !self.nodes.contains_key(&to) {
            return Err(format!("Destination node {} does not exist", to.0));
        }

        if from_port >= self.nodes[&from].output_count() {
            return Err(format!("Invalid output port {} on node {}", from_port, from.0));
        }
        if to_port >= self.nodes[&to].input_count() {
            return Err(format!("Invalid input port {} on node {}", to_port, to.0));
        }

        let conn = Connection {
            from_node: from,
            from_port,
            to_node: to,
            to_port,
        };

        self.connections.push(conn);
        self.clear_cache();
        Ok(())
    }

    pub fn disconnect(&mut self, conn: Connection) {
        self.connections.retain(|c| c != &conn);
        self.clear_cache();
    }

    pub fn add_layer(&mut self, layer: Layer) {
        self.layers.push(layer);
    }

    pub fn remove_layer(&mut self, id: NodeId) {
        self.layers.retain(|l| l.id != id);
    }

    pub fn layers(&self) -> &[Layer] {
        &self.layers
    }

    pub fn clear_cache(&mut self) {
        self.evaluation_cache.clear();
    }

    pub fn set_cache_enabled(&mut self, enable: bool) {
        self.enable_cache = enable;
        if !enable {
            self.clear_cache();
        }
    }

    pub fn get_node_mut(&mut self, id: NodeId) -> Option<&mut Box<dyn CompNode>> {
        self.nodes.get_mut(&id)
    }

    pub fn get_node(&self, id: NodeId) -> Option<&Box<dyn CompNode>> {
        self.nodes.get(&id)
    }

    pub fn remove_node(&mut self, id: NodeId) -> bool {
        let removed = self.nodes.remove(&id).is_some();
        if removed {
            self.connections.retain(|c| c.from_node != id && c.to_node != id);
            self.layers.retain(|l| l.id != id);
            self.clear_cache();
        }
        removed
    }

    pub fn would_create_cycle(&self, from: NodeId, to: NodeId) -> bool {
        let mut visited = std::collections::HashSet::new();
        self.has_path(to, from, &mut visited)
    }

    fn has_path(
        &self,
        from: NodeId,
        to: NodeId,
        visited: &mut std::collections::HashSet<NodeId>,
    ) -> bool {
        if from == to {
            return true;
        }

        if visited.contains(&from) {
            return false;
        }

        visited.insert(from);

        for conn in &self.connections {
            if conn.from_node == from {
                if self.has_path(conn.to_node, to, visited) {
                    return true;
                }
            }
        }

        false
    }

    pub fn topological_sort(&self) -> Result<Vec<NodeId>, String> {
        let mut in_degree: HashMap<NodeId, usize> = HashMap::new();

        for node_id in self.nodes.keys() {
            in_degree.insert(*node_id, 0);
        }

        for conn in &self.connections {
            *in_degree.get_mut(&conn.to_node).unwrap() += 1;
        }

        let mut queue: VecDeque<NodeId> = VecDeque::new();
        for (node_id, degree) in &in_degree {
            if *degree == 0 {
                queue.push_back(*node_id);
            }
        }

        let mut sorted = Vec::new();

        while let Some(node) = queue.pop_front() {
            sorted.push(node);

            for conn in self.connections.iter().filter(|c| c.from_node == node) {
                let degree = in_degree.get_mut(&conn.to_node).unwrap();
                *degree -= 1;
                if *degree == 0 {
                    queue.push_back(conn.to_node);
                }
            }
        }

        if sorted.len() != self.nodes.len() {
            return Err("Graph contains cycles".to_string());
        }

        Ok(sorted)
    }

    pub fn connections(&self) -> &[Connection] {
        &self.connections
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn connection_count(&self) -> usize {
        self.connections.len()
    }
}

impl Default for CompGraph {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct PassThroughNode;

    impl CompNode for PassThroughNode {
        fn node_type(&self) -> &str { "PassThrough" }
        fn input_count(&self) -> u32 { 1 }
        fn output_count(&self) -> u32 { 1 }
        fn evaluate(&mut self, inputs: &[Vec<PixelValue>]) -> Vec<Vec<PixelValue>> {
            if inputs.is_empty() || inputs[0].is_empty() {
                vec![vec![]]
            } else {
                vec![inputs[0].clone()]
            }
        }
        fn clone_box(&self) -> Box<dyn CompNode> {
            Box::new(PassThroughNode)
        }
    }

    #[test]
    fn test_pixel_value_creation() {
        let pv = PixelValue::new(1.0, 0.5, 0.25, 1.0);
        assert_eq!(pv.r, 1.0);
    }

    #[test]
    fn test_comp_graph_add_node() {
        let mut graph = CompGraph::new();
        let node1 = Box::new(PassThroughNode);
        let id = graph.add_node(node1);
        assert_eq!(graph.node_count(), 1);
    }

    #[test]
    fn test_comp_graph_connect() {
        let mut graph = CompGraph::new();
        let n1 = graph.add_node(Box::new(PassThroughNode));
        let n2 = graph.add_node(Box::new(PassThroughNode));
        let result = graph.connect(n1, 0, n2, 0);
        assert!(result.is_ok());
    }

    #[test]
    fn test_topological_sort() {
        let mut graph = CompGraph::new();
        let n1 = graph.add_node(Box::new(PassThroughNode));
        let n2 = graph.add_node(Box::new(PassThroughNode));
        let n3 = graph.add_node(Box::new(PassThroughNode));
        graph.connect(n1, 0, n2, 0).unwrap();
        graph.connect(n2, 0, n3, 0).unwrap();
        let sorted = graph.topological_sort().unwrap();
        assert_eq!(sorted.len(), 3);
    }
}
