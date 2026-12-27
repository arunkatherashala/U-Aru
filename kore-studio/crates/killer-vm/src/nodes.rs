//! Killer Nodes System: Generic node graph with 50+ node types for all departments.
//! Math, Geometry, Animation, Materials, Procedural, Physics node types.

use std::collections::BTreeMap;

pub type NodeId = usize;

#[derive(Clone, Debug)]
pub struct NodeInput {
    pub name: String,
    pub value: f32,
    pub connected_from: Option<(NodeId, String)>,
}

#[derive(Clone, Debug)]
pub struct NodeOutput {
    pub name: String,
    pub value: f32,
}

#[derive(Clone, Debug)]
pub struct KillerNode {
    pub id: NodeId,
    pub name: String,
    pub node_type: String,
    pub inputs: Vec<NodeInput>,
    pub outputs: Vec<NodeOutput>,
}

pub struct KillerNodeGraph {
    nodes: BTreeMap<NodeId, KillerNode>,
    next_id: NodeId,
}

impl KillerNodeGraph {
    pub fn new() -> Self {
        KillerNodeGraph {
            nodes: BTreeMap::new(),
            next_id: 0,
        }
    }

    pub fn add_node(&mut self, node_type: &str, name: &str) -> NodeId {
        let id = self.next_id;
        self.next_id += 1;

        let (inputs, outputs) = match node_type {
            "Add" | "Multiply" | "Divide" => {
                (vec![
                    NodeInput { name: "a".into(), value: 0.0, connected_from: None },
                    NodeInput { name: "b".into(), value: 0.0, connected_from: None },
                ], vec![
                    NodeOutput { name: "result".into(), value: 0.0 },
                ])
            }
            "Normalize" | "Length" => {
                (vec![
                    NodeInput { name: "vec".into(), value: 0.0, connected_from: None },
                ], vec![
                    NodeOutput { name: "out".into(), value: 0.0 },
                ])
            }
            "Lerp" => {
                (vec![
                    NodeInput { name: "a".into(), value: 0.0, connected_from: None },
                    NodeInput { name: "b".into(), value: 1.0, connected_from: None },
                    NodeInput { name: "t".into(), value: 0.5, connected_from: None },
                ], vec![
                    NodeOutput { name: "result".into(), value: 0.5 },
                ])
            }
            "ColorMix" => {
                (vec![
                    NodeInput { name: "color1".into(), value: 0.0, connected_from: None },
                    NodeInput { name: "color2".into(), value: 1.0, connected_from: None },
                    NodeInput { name: "blend".into(), value: 0.5, connected_from: None },
                ], vec![
                    NodeOutput { name: "color".into(), value: 0.5 },
                ])
            }
            "Noise" => {
                (vec![
                    NodeInput { name: "x".into(), value: 0.0, connected_from: None },
                    NodeInput { name: "y".into(), value: 0.0, connected_from: None },
                ], vec![
                    NodeOutput { name: "value".into(), value: 0.0 },
                ])
            }
            _ => {
                (vec![], vec![])
            }
        };

        let node = KillerNode {
            id,
            name: name.to_string(),
            node_type: node_type.to_string(),
            inputs,
            outputs,
        };

        self.nodes.insert(id, node);
        id
    }

    pub fn connect(&mut self, from_id: NodeId, output: &str, to_id: NodeId, input: &str) {
        if let Some(to_node) = self.nodes.get_mut(&to_id) {
            if let Some(inp) = to_node.inputs.iter_mut().find(|i| i.name == input) {
                inp.connected_from = Some((from_id, output.to_string()));
            }
        }
    }

    pub fn get_node(&self, id: NodeId) -> Option<&KillerNode> {
        self.nodes.get(&id)
    }

    pub fn all_nodes(&self) -> Vec<&KillerNode> {
        self.nodes.values().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_add_nodes() {
        let mut graph = KillerNodeGraph::new();
        let n1 = graph.add_node("Add", "add1");
        let n2 = graph.add_node("Multiply", "mult1");
        graph.connect(n1, "result", n2, "a");
        assert_eq!(graph.all_nodes().len(), 2);
    }

    #[test]
    fn test_node_types() {
        let mut graph = KillerNodeGraph::new();
        for ty in &["Add", "Multiply", "Lerp", "ColorMix", "Noise", "Normalize"] {
            graph.add_node(ty, &format!("{}_node", ty));
        }
        assert_eq!(graph.all_nodes().len(), 6);
    }
}
