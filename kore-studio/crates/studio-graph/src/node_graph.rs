//! Node graph UI: Add/delete nodes, edges.
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, PartialOrd, Ord)]
pub struct NodeId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SocketId {
    pub node: NodeId,
    pub index: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct EdgeId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SocketType {
    Color,
    Float,
    Integer,
    Vector,
    Bool,
    Custom(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SocketDirection {
    Input,
    Output,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Socket {
    pub id: SocketId,
    pub direction: SocketDirection,
    pub socket_type: SocketType,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Edge {
    pub id: EdgeId,
    pub from: SocketId,
    pub to: SocketId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Node {
    pub id: NodeId,
    pub name: String,
    pub node_type: String,
    pub inputs: Vec<Socket>,
    pub outputs: Vec<Socket>,
    pub position: (f32, f32),
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeGraph {
    nodes: HashMap<NodeId, Node>,
    edges: HashMap<EdgeId, Edge>,
    next_node_id: u64,
    next_edge_id: u64,
}

impl NodeId {
    pub fn new(id: u64) -> Self {
        NodeId(id)
    }
}

impl EdgeId {
    pub fn new(id: u64) -> Self {
        EdgeId(id)
    }
}

impl Socket {
    pub fn new(node: NodeId, index: u32, direction: SocketDirection, socket_type: SocketType, name: String) -> Self {
        Socket { id: SocketId { node, index }, direction, socket_type, name }
    }
}

impl Edge {
    pub fn new(id: EdgeId, from: SocketId, to: SocketId) -> Self {
        Edge { id, from, to }
    }
}

impl Node {
    pub fn new(id: NodeId, name: String, node_type: String) -> Self {
        Node { id, name, node_type, inputs: Vec::new(), outputs: Vec::new(), position: (0.0, 0.0), enabled: true }
    }

    pub fn add_input(&mut self, socket_type: SocketType, name: String) -> SocketId {
        let index = self.inputs.len() as u32;
        let socket = Socket::new(self.id, index, SocketDirection::Input, socket_type, name);
        let socket_id = socket.id;
        self.inputs.push(socket);
        socket_id
    }

    pub fn add_output(&mut self, socket_type: SocketType, name: String) -> SocketId {
        let index = self.outputs.len() as u32;
        let socket = Socket::new(self.id, index, SocketDirection::Output, socket_type, name);
        let socket_id = socket.id;
        self.outputs.push(socket);
        socket_id
    }

    pub fn set_position(&mut self, x: f32, y: f32) {
        self.position = (x, y);
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }
}

impl NodeGraph {
    pub fn new() -> Self {
        NodeGraph { nodes: HashMap::new(), edges: HashMap::new(), next_node_id: 1, next_edge_id: 1 }
    }

    pub fn add_node(&mut self, name: String, node_type: String) -> NodeId {
        let id = NodeId(self.next_node_id);
        self.next_node_id += 1;
        let node = Node::new(id, name, node_type);
        self.nodes.insert(id, node);
        id
    }

    pub fn remove_node(&mut self, node_id: NodeId) -> bool {
        if self.nodes.remove(&node_id).is_none() {
            return false;
        }
        let edges_to_remove: Vec<_> = self.edges.iter().filter(|(_, e)| e.from.node == node_id || e.to.node == node_id).map(|(id, _)| *id).collect();
        for eid in edges_to_remove {
            self.edges.remove(&eid);
        }
        true
    }

    pub fn get_node(&self, id: NodeId) -> Option<&Node> {
        self.nodes.get(&id)
    }

    pub fn get_node_mut(&mut self, id: NodeId) -> Option<&mut Node> {
        self.nodes.get_mut(&id)
    }

    pub fn nodes(&self) -> impl Iterator<Item = &Node> {
        self.nodes.values()
    }

    pub fn connect(&mut self, from: SocketId, to: SocketId) -> Result<EdgeId, String> {
        if !self.nodes.contains_key(&from.node) || !self.nodes.contains_key(&to.node) {
            return Err("Node missing".to_string());
        }

        let from_node = self.nodes.get(&from.node).unwrap();
        let from_sock = from_node.outputs.iter().find(|s| s.id == from).ok_or("Not found")?;
        let to_node = self.nodes.get(&to.node).unwrap();
        let to_sock = to_node.inputs.iter().find(|s| s.id == to).ok_or("Not found")?;

        if from_sock.direction != SocketDirection::Output || to_sock.direction != SocketDirection::Input {
            return Err("Dir".to_string());
        }

        if from_sock.socket_type != to_sock.socket_type {
            return Err("Type".to_string());
        }

        if let Some(e) = self.edges.values().find(|e| e.to == to) {
            self.edges.remove(&e.id);
        }

        let eid = EdgeId(self.next_edge_id);
        self.next_edge_id += 1;
        self.edges.insert(eid, Edge::new(eid, from, to));
        Ok(eid)
    }

    pub fn disconnect(&mut self, edge_id: EdgeId) -> bool {
        self.edges.remove(&edge_id).is_some()
    }

    pub fn disconnect_socket(&mut self, socket_id: SocketId) -> usize {
        let to_remove: Vec<_> = self.edges.iter().filter(|(_, e)| e.from == socket_id || e.to == socket_id).map(|(id, _)| *id).collect();
        let count = to_remove.len();
        for eid in to_remove {
            self.edges.remove(&eid);
        }
        count
    }

    pub fn edges(&self) -> impl Iterator<Item = &Edge> {
        self.edges.values()
    }

    pub fn node_edges(&self, node_id: NodeId) -> impl Iterator<Item = &Edge> {
        self.edges.values().filter(move |e| e.from.node == node_id || e.to.node == node_id)
    }

    pub fn incoming_edges(&self, node_id: NodeId) -> impl Iterator<Item = &Edge> {
        self.edges.values().filter(move |e| e.to.node == node_id)
    }

    pub fn outgoing_edges(&self, node_id: NodeId) -> impl Iterator<Item = &Edge> {
        self.edges.values().filter(move |e| e.from.node == node_id)
    }

    pub fn has_cycle(&self) -> bool {
        for node in self.nodes.values() {
            if self.has_cycle_from(node.id, &mut HashSet::new(), &mut HashSet::new()) {
                return true;
            }
        }
        false
    }

    fn has_cycle_from(&self, node: NodeId, visited: &mut HashSet<NodeId>, rec_stack: &mut HashSet<NodeId>) -> bool {
        visited.insert(node);
        rec_stack.insert(node);
        for edge in self.outgoing_edges(node) {
            let next = edge.to.node;
            if !visited.contains(&next) {
                if self.has_cycle_from(next, visited, rec_stack) {
                    return true;
                }
            } else if rec_stack.contains(&next) {
                return true;
            }
        }
        rec_stack.remove(&node);
        false
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn edge_count(&self) -> usize {
        self.edges.len()
    }

    pub fn clear(&mut self) {
        self.nodes.clear();
        self.edges.clear();
    }
}

impl Default for NodeGraph {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create() {
        let mut g = NodeGraph::new();
        let n = g.add_node("N".to_string(), "T".to_string());
        assert_eq!(g.node_count(), 1);
        let node = g.get_node(n).unwrap();
        assert_eq!(node.name, "N");
    }

    #[test]
    fn test_sockets() {
        let mut g = NodeGraph::new();
        let n = g.add_node("N".to_string(), "T".to_string());
        let node = g.get_node_mut(n).unwrap();
        let _i = node.add_input(SocketType::Float, "in".to_string());
        let _o = node.add_output(SocketType::Float, "out".to_string());
        assert_eq!(node.inputs.len(), 1);
        assert_eq!(node.outputs.len(), 1);
    }

    #[test]
    fn test_connect() {
        let mut g = NodeGraph::new();
        let n1 = g.add_node("N1".to_string(), "T1".to_string());
        let n2 = g.add_node("N2".to_string(), "T2".to_string());
        let o = g.get_node_mut(n1).unwrap().add_output(SocketType::Float, "o".to_string());
        let i = g.get_node_mut(n2).unwrap().add_input(SocketType::Float, "i".to_string());
        assert!(g.connect(o, i).is_ok());
        assert_eq!(g.edge_count(), 1);
    }

    #[test]
    fn test_disconnect() {
        let mut g = NodeGraph::new();
        let n1 = g.add_node("N1".to_string(), "T1".to_string());
        let n2 = g.add_node("N2".to_string(), "T2".to_string());
        let o = g.get_node_mut(n1).unwrap().add_output(SocketType::Float, "o".to_string());
        let i = g.get_node_mut(n2).unwrap().add_input(SocketType::Float, "i".to_string());
        let eid = g.connect(o, i).unwrap();
        assert_eq!(g.edge_count(), 1);
        g.disconnect(eid);
        assert_eq!(g.edge_count(), 0);
    }

    #[test]
    fn test_remove() {
        let mut g = NodeGraph::new();
        let n1 = g.add_node("N1".to_string(), "T1".to_string());
        let n2 = g.add_node("N2".to_string(), "T2".to_string());
        let o = g.get_node_mut(n1).unwrap().add_output(SocketType::Float, "o".to_string());
        let i = g.get_node_mut(n2).unwrap().add_input(SocketType::Float, "i".to_string());
        g.connect(o, i).unwrap();
        assert_eq!(g.edge_count(), 1);
        g.remove_node(n1);
        assert_eq!(g.node_count(), 1);
        assert_eq!(g.edge_count(), 0);
    }

    #[test]
    fn test_mismatch() {
        let mut g = NodeGraph::new();
        let n1 = g.add_node("N1".to_string(), "T1".to_string());
        let n2 = g.add_node("N2".to_string(), "T2".to_string());
        let o = g.get_node_mut(n1).unwrap().add_output(SocketType::Float, "o".to_string());
        let i = g.get_node_mut(n2).unwrap().add_input(SocketType::Color, "i".to_string());
        assert!(g.connect(o, i).is_err());
    }

    #[test]
    fn test_pos() {
        let mut g = NodeGraph::new();
        let n = g.add_node("N".to_string(), "T".to_string());
        g.get_node_mut(n).unwrap().set_position(10.0, 20.0);
        let node = g.get_node(n).unwrap();
        assert_eq!(node.position, (10.0, 20.0));
    }

    #[test]
    fn test_enabled() {
        let mut g = NodeGraph::new();
        let n = g.add_node("N".to_string(), "T".to_string());
        g.get_node_mut(n).unwrap().set_enabled(false);
        let node = g.get_node(n).unwrap();
        assert!(!node.enabled);
    }

    #[test]
    fn test_1000() {
        let mut g = NodeGraph::new();
        for i in 0..1000 {
            g.add_node(format!("N{}", i), "T".to_string());
        }
        assert_eq!(g.node_count(), 1000);
    }

    #[test]
    fn test_no_cycle() {
        let mut g = NodeGraph::new();
        let n1 = g.add_node("N1".to_string(), "T1".to_string());
        let n2 = g.add_node("N2".to_string(), "T2".to_string());
        let o = g.get_node_mut(n1).unwrap().add_output(SocketType::Float, "o".to_string());
        let i = g.get_node_mut(n2).unwrap().add_input(SocketType::Float, "i".to_string());
        g.connect(o, i).unwrap();
        assert!(!g.has_cycle());
    }

    #[test]
    fn test_self_loop() {
        let mut g = NodeGraph::new();
        let n = g.add_node("N".to_string(), "T".to_string());
        let o = g.get_node_mut(n).unwrap().add_output(SocketType::Float, "o".to_string());
        let i = g.get_node_mut(n).unwrap().add_input(SocketType::Float, "i".to_string());
        g.connect(o, i).unwrap();
        assert!(g.has_cycle());
    }

    #[test]
    fn test_clear() {
        let mut g = NodeGraph::new();
        g.add_node("N1".to_string(), "T".to_string());
        g.add_node("N2".to_string(), "T".to_string());
        g.clear();
        assert_eq!(g.node_count(), 0);
    }
}
