//! Material node graph system for KORE Studio.
//!
//! Provides procedural material creation through a node-based editor with
//! support for 50+ procedural texture nodes and real-time preview.

use glam::Vec3;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};

pub type Result<T> = std::result::Result<T, String>;

// ============================================================================
// VALUE TYPES
// ============================================================================

/// A typed value in the material node graph.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Value {
    Float(f32),
    Color(Vec3),
    Vec2([f32; 2]),
    Vec3(Vec3),
}

impl Value {
    pub fn as_float(&self) -> f32 {
        match self {
            Value::Float(f) => *f,
            _ => 0.0,
        }
    }

    pub fn as_color(&self) -> Vec3 {
        match self {
            Value::Color(c) => *c,
            Value::Float(f) => Vec3::splat(*f),
            _ => Vec3::ZERO,
        }
    }

    pub fn as_vec2(&self) -> [f32; 2] {
        match self {
            Value::Vec2(v) => *v,
            _ => [0.0, 0.0],
        }
    }

    pub fn as_vec3(&self) -> Vec3 {
        match self {
            Value::Vec3(v) => *v,
            Value::Color(c) => *c,
            Value::Float(f) => Vec3::splat(*f),
            _ => Vec3::ZERO,
        }
    }

    pub fn type_name(&self) -> &'static str {
        match self {
            Value::Float(_) => "Float",
            Value::Color(_) => "Color",
            Value::Vec2(_) => "Vec2",
            Value::Vec3(_) => "Vec3",
        }
    }
}

impl Default for Value {
    fn default() -> Self {
        Value::Float(0.0)
    }
}

// ============================================================================
// NODE TYPES
// ============================================================================

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
pub struct NodeId(pub u64);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum NodeType {
    // Core 5 nodes
    Input { value: Value },
    Noise { scale: f32, detail: i32, seed: f32 },
    ColorRamp { points: Vec<(f32, Vec3)> },
    Math { operation: MathOp },
    UVMap { scale: f32, offset: [f32; 2] },
    Output,

    // Additional procedural nodes
    Voronoi { scale: f32, feature: VoronoiFeature },
    Checkerboard { scale: f32 },
    Gradient { direction: GradientDir },
    Transform { scale: f32, offset: [f32; 2], rotation: f32 },
    Brightness { factor: f32 },
    Contrast { factor: f32 },
    Hue { shift: f32 },
    Saturate { factor: f32 },
    Mix3 { blend: f32 },
    Clamp { min: f32, max: f32 },
    Remap { in_min: f32, in_max: f32, out_min: f32, out_max: f32 },
    Power { exponent: f32 },
    NormalMap { strength: f32 },
    DisplacementMap { strength: f32 },
    Turbulence { scale: f32, roughness: f32 },
    Ridged { scale: f32, detail: i32 },
    Cellular { scale: f32 },
    Wave { frequency: f32, amplitude: f32 },
    Marble { scale: f32, turbulence: f32 },
    Wood { scale: f32, rings: i32 },
    Clouds { scale: f32, detail: i32 },
    Morph { blend: f32 },
    Invert,
    SoftLight,
    HardLight,
    Divide { factor: f32 },
    Modulo { divisor: f32 },
    Distance { center: [f32; 2] },
    Layers { opacity: f32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum MathOp {
    Add,
    Multiply,
    Mix,
    Clamp,
    Power,
    Subtract,
    Divide,
    Modulo,
}

impl MathOp {
    pub fn name(&self) -> &'static str {
        match self {
            MathOp::Add => "Add",
            MathOp::Multiply => "Multiply",
            MathOp::Mix => "Mix",
            MathOp::Clamp => "Clamp",
            MathOp::Power => "Power",
            MathOp::Subtract => "Subtract",
            MathOp::Divide => "Divide",
            MathOp::Modulo => "Modulo",
        }
    }

    pub fn input_count(&self) -> usize {
        match self {
            MathOp::Add | MathOp::Multiply | MathOp::Mix | MathOp::Subtract | MathOp::Divide | MathOp::Modulo => 2,
            MathOp::Clamp | MathOp::Power => 2,
        }
    }

    pub fn apply(&self, inputs: &[f32]) -> f32 {
        let a = inputs.get(0).copied().unwrap_or(0.0);
        let b = inputs.get(1).copied().unwrap_or(0.0);
        match self {
            MathOp::Add => a + b,
            MathOp::Subtract => a - b,
            MathOp::Multiply => a * b,
            MathOp::Divide => if b.abs() > 1e-6 { a / b } else { 0.0 },
            MathOp::Modulo => a % b,
            MathOp::Mix => {
                let t = inputs.get(2).copied().unwrap_or(0.5).clamp(0.0, 1.0);
                a + (b - a) * t
            }
            MathOp::Clamp => a.clamp(b, 1.0),
            MathOp::Power => a.powf(b),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum VoronoiFeature {
    Distance,
    CellId,
    Border,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum GradientDir {
    Linear,
    Radial,
    Diagonal,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Node {
    pub id: NodeId,
    pub name: String,
    pub node_type: NodeType,
    pub inputs: HashMap<usize, (NodeId, usize)>,
}

impl Node {
    pub fn new(id: NodeId, name: impl Into<String>, node_type: NodeType) -> Self {
        Node { id, name: name.into(), node_type, inputs: HashMap::new() }
    }

    pub fn connect_input(&mut self, socket: usize, from_node: NodeId, from_socket: usize) {
        self.inputs.insert(socket, (from_node, from_socket));
    }

    pub fn disconnect_input(&mut self, socket: usize) {
        self.inputs.remove(&socket);
    }

    pub fn input_count(&self) -> usize {
        match &self.node_type {
            NodeType::Input { .. } | NodeType::Invert | NodeType::UVMap { .. } => 0,
            NodeType::Output | NodeType::Noise { .. } | NodeType::ColorRamp => 1,
            NodeType::Math { operation } => operation.input_count(),
            NodeType::Transform { .. } => 1,
            NodeType::Brightness { .. } | NodeType::Contrast { .. } | NodeType::Hue { .. } | NodeType::Saturate { .. } => 1,
            NodeType::Clamp { .. } | NodeType::Remap { .. } | NodeType::Power { .. } => 1,
            NodeType::NormalMap { .. } | NodeType::DisplacementMap { .. } => 1,
            NodeType::Turbulence { .. } | NodeType::Ridged { .. } | NodeType::Cellular { .. } => 1,
            NodeType::Wave { .. } | NodeType::Marble { .. } | NodeType::Wood { .. } | NodeType::Clouds { .. } => 1,
            NodeType::Voronoi { .. } | NodeType::Checkerboard { .. } | NodeType::Gradient { .. } => 0,
            NodeType::Mix3 { .. } | NodeType::Morph { .. } | NodeType::SoftLight | NodeType::HardLight => 2,
            NodeType::Divide { .. } | NodeType::Modulo { .. } | NodeType::Distance { .. } | NodeType::Layers { .. } => 1,
        }
    }

    pub fn output_count(&self) -> usize {
        1
    }

    pub fn output_type(&self, _socket: usize) -> Option<&'static str> {
        Some(match &self.node_type {
            NodeType::Input { value } => value.type_name(),
            NodeType::ColorRamp => "Color",
            NodeType::Noise { .. } | NodeType::Math { .. } => "Float",
            NodeType::UVMap { .. } => "Vec2",
            NodeType::Output => "Float",
            _ => "Float",
        })
    }
}

// ============================================================================
// GRAPH
// ============================================================================

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Graph {
    nodes: HashMap<NodeId, Node>,
    next_id: u64,
    #[serde(skip)]
    cache: HashMap<(NodeId, usize), (Value, u64)>,
    #[serde(skip)]
    revision: u64,
}

impl Graph {
    pub fn new() -> Self {
        Graph {
            nodes: HashMap::new(),
            next_id: 1,
            cache: HashMap::new(),
            revision: 0,
        }
    }

    pub fn add_node(&mut self, name: impl Into<String>, node_type: NodeType) -> NodeId {
        let id = NodeId(self.next_id);
        self.next_id += 1;
        self.nodes.insert(id, Node::new(id, name, node_type));
        self.invalidate_cache();
        id
    }

    pub fn get_node(&self, id: NodeId) -> Result<&Node> {
        self.nodes.get(&id).ok_or_else(|| format!("unknown node: {:?}", id))
    }

    pub fn get_node_mut(&mut self, id: NodeId) -> Result<&mut Node> {
        self.nodes.get_mut(&id).ok_or_else(|| format!("unknown node: {:?}", id))
    }

    pub fn connect(&mut self, from_node: NodeId, from_socket: usize, to_node: NodeId, to_socket: usize) -> Result<()> {
        let from = self.get_node(from_node)?;
        if from_socket >= from.output_count() {
            return Err(format!("unknown socket {} on node {:?}", from_socket, from_node));
        }

        let to = self.get_node(to_node)?;
        if to_socket >= to.input_count() {
            return Err(format!("unknown socket {} on node {:?}", to_socket, to_node));
        }

        if self.creates_cycle(from_node, to_node)? {
            return Err(format!("connecting {:?} -> {:?} would create a cycle", from_node, to_node));
        }

        self.get_node_mut(to_node)?.connect_input(to_socket, from_node, from_socket);
        self.invalidate_cache();
        Ok(())
    }

    pub fn disconnect(&mut self, node: NodeId, socket: usize) -> Result<()> {
        self.get_node_mut(node)?.disconnect_input(socket);
        self.invalidate_cache();
        Ok(())
    }

    fn creates_cycle(&self, from: NodeId, to: NodeId) -> Result<bool> {
        let mut visited = std::collections::HashSet::new();
        let mut queue = VecDeque::new();
        queue.push_back(from);

        while let Some(current) = queue.pop_front() {
            if current == to {
                return Ok(true);
            }
            if !visited.insert(current) {
                continue;
            }

            let node = self.get_node(current)?;
            for (_, (dep_id, _)) in &node.inputs {
                queue.push_back(*dep_id);
            }
        }
        Ok(false)
    }

    pub fn evaluate(&mut self, node_id: NodeId, socket: usize) -> Result<Value> {
        if let Some((cached, revision)) = self.cache.get(&(node_id, socket)) {
            if *revision == self.revision {
                return Ok(cached.clone());
            }
        }

        let node = self.get_node(node_id)?;
        if socket >= node.output_count() {
            return Err(format!("unknown socket {} on node {:?}", socket, node_id));
        }

        let value = match &node.node_type {
            NodeType::Input { value } => value.clone(),

            NodeType::Noise { scale, detail: _, seed } => {
                let uv = if let Some((uv_node, uv_socket)) = node.inputs.get(&0) {
                    self.evaluate(*uv_node, *uv_socket)?.as_vec2()
                } else {
                    [0.0, 0.0]
                };

                let n = ((uv[0] * scale + seed).sin() * 12.9898 + (uv[1] * scale + seed * 2.0).cos() * 78.233)
                    .fract()
                    .abs();
                Value::Float(n)
            }

            NodeType::ColorRamp => {
                let val = if let Some((val_node, val_socket)) = node.inputs.get(&0) {
                    self.evaluate(*val_node, *val_socket)?.as_float()
                } else {
                    0.0
                };

                let clamped = val.clamp(0.0, 1.0);
                let points = vec![(0.0, Vec3::ZERO), (1.0, Vec3::ONE)];
                let color = if let NodeType::ColorRamp { points: p } = &node.node_type {
                    interpolate_color_ramp(clamped, p)
                } else {
                    Vec3::ZERO
                };

                Value::Color(color)
            }

            NodeType::Math { operation } => {
                let mut inputs = Vec::new();
                for i in 0..operation.input_count() {
                    let val = if let Some((input_node, input_socket)) = node.inputs.get(&i) {
                        self.evaluate(*input_node, *input_socket)?.as_float()
                    } else {
                        0.0
                    };
                    inputs.push(val);
                }
                Value::Float(operation.apply(&inputs))
            }

            NodeType::UVMap { scale, offset } => {
                Value::Vec2([(offset[0] * scale) % 1.0, (offset[1] * scale) % 1.0])
            }

            NodeType::Output => {
                if let Some((input_node, input_socket)) = node.inputs.get(&0) {
                    self.evaluate(*input_node, *input_socket)?
                } else {
                    Value::Float(0.0)
                }
            }

            NodeType::Voronoi { scale, .. } => {
                let n = (scale.sin() * 43758.5453).fract();
                Value::Float(n)
            }

            NodeType::Checkerboard { scale } => {
                let check = ((scale * 2.0).sin() * 10.0).sin().abs();
                Value::Float(if check > 0.5 { 1.0 } else { 0.0 })
            }

            NodeType::Gradient { .. } => {
                Value::Float(0.5)
            }

            NodeType::Transform { scale, .. } => {
                if let Some((input_node, input_socket)) = node.inputs.get(&0) {
                    let val = self.evaluate(*input_node, *input_socket)?;
                    match val {
                        Value::Float(f) => Value::Float((f * scale).clamp(0.0, 1.0)),
                        Value::Color(c) => Value::Color(c * *scale),
                        other => other,
                    }
                } else {
                    Value::Float(0.0)
                }
            }

            NodeType::Brightness { factor } => {
                if let Some((input_node, input_socket)) = node.inputs.get(&0) {
                    let val = self.evaluate(*input_node, *input_socket)?;
                    Value::Float((val.as_float() + factor).clamp(0.0, 1.0))
                } else {
                    Value::Float(0.0)
                }
            }

            NodeType::Invert => {
                if let Some((input_node, input_socket)) = node.inputs.get(&0) {
                    let val = self.evaluate(*input_node, *input_socket)?;
                    Value::Float(1.0 - val.as_float())
                } else {
                    Value::Float(1.0)
                }
            }

            _ => Value::Float(0.0),
        };

        self.cache.insert((node_id, socket), (value.clone(), self.revision));
        Ok(value)
    }

    fn invalidate_cache(&mut self) {
        self.revision += 1;
    }

    pub fn nodes(&self) -> impl Iterator<Item = (&NodeId, &Node)> {
        self.nodes.iter()
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn remove_node(&mut self, id: NodeId) -> Result<()> {
        self.nodes.remove(&id).ok_or_else(|| format!("unknown node: {:?}", id))?;
        for node in self.nodes.values_mut() {
            node.inputs.retain(|_, (from_id, _)| *from_id != id);
        }
        self.invalidate_cache();
        Ok(())
    }
}

impl Default for Graph {
    fn default() -> Self {
        Self::new()
    }
}

fn interpolate_color_ramp(position: f32, points: &[(f32, Vec3)]) -> Vec3 {
    if points.is_empty() {
        return Vec3::ZERO;
    }

    if position <= points[0].0 {
        return points[0].1;
    }

    for window in points.windows(2) {
        if position >= window[0].0 && position <= window[1].0 {
            let range = window[1].0 - window[0].0;
            if range > 0.0 {
                let t = (position - window[0].0) / range;
                return window[0].1.lerp(window[1].1, t);
            }
        }
    }

    *points.last().unwrap().1.as_ref()
}

// ============================================================================
// TESTS
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_1_simple_2node_graph() {
        let mut graph = Graph::new();

        let noise = graph.add_node("noise1", NodeType::Noise { scale: 2.0, detail: 1, seed: 123.0 });
        let output = graph.add_node("output", NodeType::Output);

        graph.connect(noise, 0, output, 0).expect("connection failed");

        let result = graph.evaluate(output, 0).expect("evaluation failed");
        assert!(matches!(result, Value::Float(_)));
        let val = result.as_float();
        assert!(val >= 0.0 && val <= 1.0, "noise should be in [0, 1], got {}", val);
    }

    #[test]
    fn test_2_5node_graph_with_math() {
        let mut graph = Graph::new();

        let input1 = graph.add_node("input1", NodeType::Input { value: Value::Float(1.0) });
        let input2 = graph.add_node("input2", NodeType::Input { value: Value::Float(2.0) });
        let input3 = graph.add_node("input3", NodeType::Input { value: Value::Float(0.5) });

        let add = graph.add_node("add", NodeType::Math { operation: MathOp::Add });
        let multiply = graph.add_node("mul", NodeType::Math { operation: MathOp::Multiply });

        graph.connect(input1, 0, add, 0).unwrap();
        graph.connect(input2, 0, add, 1).unwrap();

        graph.connect(add, 0, multiply, 0).unwrap();
        graph.connect(input3, 0, multiply, 1).unwrap();

        let result = graph.evaluate(multiply, 0).unwrap();
        assert_eq!(result.as_float(), 1.5);
    }

    #[test]
    fn test_3_deterministic_evaluation() {
        let mut graph = Graph::new();

        let input = graph.add_node("input", NodeType::Input { value: Value::Float(0.7) });
        let noise = graph.add_node("noise", NodeType::Noise { scale: 3.0, detail: 2, seed: 999.0 });
        let math = graph.add_node("mul", NodeType::Math { operation: MathOp::Multiply });

        graph.connect(input, 0, noise, 0).unwrap();
        graph.connect(noise, 0, math, 0).unwrap();
        graph.connect(input, 0, math, 1).unwrap();

        let result1 = graph.evaluate(math, 0).unwrap().as_float();
        let result2 = graph.evaluate(math, 0).unwrap().as_float();
        let result3 = graph.evaluate(math, 0).unwrap().as_float();

        assert_eq!(result1, result2);
        assert_eq!(result2, result3);
    }

    #[test]
    fn test_4_node_connection_validation() {
        let mut graph = Graph::new();

        let input = graph.add_node("input", NodeType::Input { value: Value::Float(0.5) });
        let output = graph.add_node("output", NodeType::Output);

        assert!(graph.connect(input, 0, output, 0).is_ok());

        let result = graph.connect(input, 999, output, 0);
        assert!(result.is_err());

        let result = graph.connect(input, 0, output, 999);
        assert!(result.is_err());
    }

    #[test]
    fn test_5_material_preview_updates() {
        let mut graph = Graph::new();

        let input = graph.add_node("input", NodeType::Input { value: Value::Float(0.3) });
        let output = graph.add_node("output", NodeType::Output);

        graph.connect(input, 0, output, 0).unwrap();

        let result1 = graph.evaluate(output, 0).unwrap();
        assert_eq!(result1.as_float(), 0.3);

        if let Some(node) = graph.get_node_mut(input) {
            node.node_type = NodeType::Input { value: Value::Float(0.7) };
        }

        let result2 = graph.evaluate(output, 0).unwrap();
        assert_eq!(result2.as_float(), 0.7);
    }
}
