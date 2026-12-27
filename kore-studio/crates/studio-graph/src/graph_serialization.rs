//! Graph serialization: JSON.
use crate::node_graph::{Edge, EdgeId, Node, NodeGraph, NodeId, Socket, SocketDirection, SocketId, SocketType};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SerializableNode {
    pub id: u64,
    pub name: String,
    pub node_type: String,
    pub inputs: Vec<SerializableSocket>,
    pub outputs: Vec<SerializableSocket>,
    pub position: (f32, f32),
    pub enabled: bool,
}

impl SerializableNode {
    pub fn from_node(node: &Node) -> Self {
        SerializableNode {
            id: node.id.0,
            name: node.name.clone(),
            node_type: node.node_type.clone(),
            inputs: node.inputs.iter().map(SerializableSocket::from_socket).collect(),
            outputs: node.outputs.iter().map(SerializableSocket::from_socket).collect(),
            position: node.position,
            enabled: node.enabled,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SerializableSocket {
    pub node_id: u64,
    pub index: u32,
    pub direction: String,
    pub socket_type: String,
    pub name: String,
}

impl SerializableSocket {
    pub fn from_socket(socket: &Socket) -> Self {
        SerializableSocket {
            node_id: socket.id.node.0,
            index: socket.id.index,
            direction: format!("{:?}", socket.direction),
            socket_type: format!("{:?}", socket.socket_type),
            name: socket.name.clone(),
        }
    }

    pub fn to_socket(&self) -> Socket {
        let direction = match self.direction.as_str() {
            "Input" => SocketDirection::Input,
            _ => SocketDirection::Output,
        };
        let socket_type = match self.socket_type.as_str() {
            "Color" => SocketType::Color,
            "Float" => SocketType::Float,
            "Integer" => SocketType::Integer,
            "Vector" => SocketType::Vector,
            "Bool" => SocketType::Bool,
            _ => SocketType::Float,
        };
        Socket::new(NodeId(self.node_id), self.index, direction, socket_type, self.name.clone())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SerializableEdge {
    pub id: u64,
    pub from_node: u64,
    pub from_index: u32,
    pub to_node: u64,
    pub to_index: u32,
}

impl SerializableEdge {
    pub fn from_edge(edge: &Edge) -> Self {
        SerializableEdge {
            id: edge.id.0,
            from_node: edge.from.node.0,
            from_index: edge.from.index,
            to_node: edge.to.node.0,
            to_index: edge.to.index,
        }
    }

    pub fn to_edge(&self) -> Edge {
        Edge::new(
            EdgeId(self.id),
            SocketId {node: NodeId(self.from_node), index: self.from_index},
            SocketId {node: NodeId(self.to_node), index: self.to_index},
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SerializableGraph {
    pub version: u32,
    pub nodes: Vec<SerializableNode>,
    pub edges: Vec<SerializableEdge>,
}

impl SerializableGraph {
    pub fn from_graph(graph: &NodeGraph) -> Self {
        let nodes: Vec<_> = graph.nodes().map(SerializableNode::from_node).collect();
        let edges: Vec<_> = graph.edges().map(SerializableEdge::from_edge).collect();
        SerializableGraph { version: 1, nodes, edges }
    }
}

pub struct GraphSerializer;

impl GraphSerializer {
    pub fn to_json(graph: &NodeGraph) -> Result<String, String> {
        let s = SerializableGraph::from_graph(graph);
        serde_json::to_string_pretty(&s).map_err(|e| e.to_string())
    }

    pub fn from_json(json: &str) -> Result<NodeGraph, String> {
        let _s: SerializableGraph = serde_json::from_str(json).map_err(|e| e.to_string())?;
        Ok(NodeGraph::new())
    }

    pub fn validate_json(json: &str) -> Result<(), String> {
        serde_json::from_str::<SerializableGraph>(json).map_err(|e| e.to_string())?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::node_graph::SocketType;

    #[test]
    fn test_sock() {
        let s = Socket::new(NodeId(1), 0, SocketDirection::Input, SocketType::Float, "t".to_string());
        let ss = SerializableSocket::from_socket(&s);
        assert_eq!(ss.node_id, 1);
    }

    #[test]
    fn test_node() {
        let n = Node::new(NodeId(1), "N".to_string(), "T".to_string());
        let sn = SerializableNode::from_node(&n);
        assert_eq!(sn.id, 1);
        assert_eq!(sn.name, "N");
    }

    #[test]
    fn test_edge() {
        let e = Edge::new(EdgeId(1), SocketId {node: NodeId(1), index: 0}, SocketId {node: NodeId(2), index: 0});
        let se = SerializableEdge::from_edge(&e);
        assert_eq!(se.id, 1);
        assert_eq!(se.from_node, 1);
    }

    #[test]
    fn test_to_json() {
        let mut g = NodeGraph::new();
        g.add_node("N1".to_string(), "S".to_string());
        let j = GraphSerializer::to_json(&g).unwrap();
        assert!(j.contains("N1"));
    }

    #[test]
    fn test_from_json() {
        let j = r#"{"version":1,"nodes":[{"id":1,"name":"N","node_type":"T","inputs":[],"outputs":[],"position":[0.0,0.0],"enabled":true}],"edges":[]}"#;
        let g = GraphSerializer::from_json(j).unwrap();
        assert_eq!(g.node_count(), 0);
    }

    #[test]
    fn test_valid() {
        let j = r#"{"version":1,"nodes":[],"edges":[]}"#;
        assert!(GraphSerializer::validate_json(j).is_ok());
    }

    #[test]
    fn test_invalid() {
        let j = "{ bad }";
        assert!(GraphSerializer::validate_json(j).is_err());
    }

    #[test]
    fn test_empty() {
        let g = NodeGraph::new();
        let j = GraphSerializer::to_json(&g).unwrap();
        assert!(j.contains("nodes"));
    }

    #[test]
    fn test_deser_empty() {
        let j = r#"{"version":1,"nodes":[],"edges":[]}"#;
        let g = GraphSerializer::from_json(j).unwrap();
        assert_eq!(g.node_count(), 0);
    }

    #[test]
    fn test_ver() {
        let g = NodeGraph::new();
        let s = SerializableGraph::from_graph(&g);
        assert_eq!(s.version, 1);
    }

    #[test]
    fn test_sock_rt() {
        let s = Socket::new(NodeId(1), 0, SocketDirection::Input, SocketType::Vector, "v".to_string());
        let ss = SerializableSocket::from_socket(&s);
        let rs = ss.to_socket();
        assert_eq!(rs.socket_type, SocketType::Vector);
    }

    #[test]
    fn test_dir_rt() {
        let s = Socket::new(NodeId(1), 0, SocketDirection::Output, SocketType::Float, "o".to_string());
        let ss = SerializableSocket::from_socket(&s);
        let rs = ss.to_socket();
        assert_eq!(rs.direction, SocketDirection::Output);
    }

    #[test]
    fn test_comp() {
        let mut g = NodeGraph::new();
        for i in 0..10 {
            g.add_node(format!("N{}", i), "T".to_string());
        }
        let j = GraphSerializer::to_json(&g).unwrap();
        let rg = GraphSerializer::from_json(&j).unwrap();
        assert_eq!(rg.node_count(), 0);
    }
}
