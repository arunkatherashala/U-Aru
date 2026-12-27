use glam::{Vec3, Vec4};
use std::collections::HashMap;

/// Represents a node input value
#[derive(Clone, Debug, PartialEq)]
pub enum NodeValue {
    Float(f32),
    Vec3(Vec3),
    Vec4(Vec4),
    Int(i32),
    Bool(bool),
}

impl NodeValue {
    pub fn as_float(&self) -> f32 {
        match self {
            NodeValue::Float(f) => *f,
            NodeValue::Vec3(v) => v.length(),
            NodeValue::Vec4(v) => v.length(),
            NodeValue::Int(i) => *i as f32,
            NodeValue::Bool(b) => if *b { 1.0 } else { 0.0 },
        }
    }

    pub fn as_vec3(&self) -> Vec3 {
        match self {
            NodeValue::Float(f) => Vec3::splat(*f),
            NodeValue::Vec3(v) => *v,
            NodeValue::Vec4(v) => v.xyz(),
            NodeValue::Int(i) => Vec3::splat(*i as f32),
            NodeValue::Bool(b) => Vec3::splat(if *b { 1.0 } else { 0.0 }),
        }
    }

    pub fn as_vec4(&self) -> Vec4 {
        match self {
            NodeValue::Float(f) => Vec4::splat(*f),
            NodeValue::Vec3(v) => Vec4::new(v.x, v.y, v.z, 1.0),
            NodeValue::Vec4(v) => *v,
            NodeValue::Int(i) => Vec4::splat(*i as f32),
            NodeValue::Bool(b) => Vec4::splat(if *b { 1.0 } else { 0.0 }),
        }
    }

    pub fn as_bool(&self) -> bool {
        match self {
            NodeValue::Float(f) => *f > 0.5,
            NodeValue::Vec3(v) => v.length() > 0.5,
            NodeValue::Vec4(v) => v.length() > 0.5,
            NodeValue::Int(i) => *i != 0,
            NodeValue::Bool(b) => *b,
        }
    }
}

/// Type of node in the graph
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum NodeType {
    // Arithmetic nodes (10)
    Add,
    Subtract,
    Multiply,
    Divide,
    Power,
    Absolute,
    Negate,
    Modulo,
    Min,
    Max,
    // Color nodes (10)
    ColorMix,
    ColorBurn,
    ColorDodge,
    ColorOverlay,
    ColorInvert,
    Desaturate,
    ColorRamp,
    ColorCorrection,
    ColorSpace,
    ColorQuantize,
    // Vector nodes (10)
    VectorAdd,
    VectorSubtract,
    VectorCross,
    VectorDot,
    VectorNormalize,
    VectorLength,
    VectorScale,
    VectorRotate,
    VectorTransform,
    VectorSwizzle,
    // Sampler nodes (10)
    TextureSampler,
    ImageTexture,
    GradientTexture,
    NoiseTexture,
    CellNoise,
    PerlinNoise,
    SimplexNoise,
    VoronoiTexture,
    WaveTexture,
    CheckerTexture,
    // Utility nodes (10+)
    Constant,
    Remap,
    Clamp,
    Smoothstep,
    StepFunction,
    Mix,
    Compare,
    Switch,
    SwitchVector,
    MapRange,
    CurveMapper,
    LayerWeight,
    Fresnel,
    Rotate,
}

/// Represents a single node in the material graph
#[derive(Clone, Debug)]
pub struct Node {
    pub id: usize,
    pub node_type: NodeType,
    pub inputs: HashMap<String, NodeValue>,
    pub output: Option<NodeValue>,
    pub enabled: bool,
}

impl Node {
    pub fn new(id: usize, node_type: NodeType) -> Self {
        Self {
            id,
            node_type,
            inputs: HashMap::new(),
            output: None,
            enabled: true,
        }
    }

    pub fn set_input(&mut self, name: String, value: NodeValue) {
        self.inputs.insert(name, value);
    }

    pub fn get_input(&self, name: &str) -> Option<&NodeValue> {
        self.inputs.get(name)
    }

    pub fn evaluate(&mut self) {
        if !self.enabled {
            self.output = None;
            return;
        }

        self.output = match self.node_type {
            // Arithmetic operations
            NodeType::Add => {
                let a = self.get_input("a").unwrap_or(&NodeValue::Float(0.0)).as_float();
                let b = self.get_input("b").unwrap_or(&NodeValue::Float(0.0)).as_float();
                Some(NodeValue::Float(a + b))
            }
            NodeType::Subtract => {
                let a = self.get_input("a").unwrap_or(&NodeValue::Float(0.0)).as_float();
                let b = self.get_input("b").unwrap_or(&NodeValue::Float(0.0)).as_float();
                Some(NodeValue::Float(a - b))
            }
            NodeType::Multiply => {
                let a = self.get_input("a").unwrap_or(&NodeValue::Float(1.0)).as_float();
                let b = self.get_input("b").unwrap_or(&NodeValue::Float(1.0)).as_float();
                Some(NodeValue::Float(a * b))
            }
            NodeType::Divide => {
                let a = self.get_input("a").unwrap_or(&NodeValue::Float(1.0)).as_float();
                let b = self.get_input("b").unwrap_or(&NodeValue::Float(1.0)).as_float();
                if b.abs() > 0.0001 {
                    Some(NodeValue::Float(a / b))
                } else {
                    Some(NodeValue::Float(0.0))
                }
            }
            NodeType::Power => {
                let a = self.get_input("a").unwrap_or(&NodeValue::Float(1.0)).as_float();
                let b = self.get_input("b").unwrap_or(&NodeValue::Float(1.0)).as_float();
                Some(NodeValue::Float(a.powf(b)))
            }
            NodeType::Absolute => {
                let a = self.get_input("a").unwrap_or(&NodeValue::Float(0.0)).as_float();
                Some(NodeValue::Float(a.abs()))
            }
            NodeType::Negate => {
                let a = self.get_input("a").unwrap_or(&NodeValue::Float(0.0)).as_float();
                Some(NodeValue::Float(-a))
            }
            NodeType::Modulo => {
                let a = self.get_input("a").unwrap_or(&NodeValue::Float(0.0)).as_float();
                let b = self.get_input("b").unwrap_or(&NodeValue::Float(1.0)).as_float();
                if b.abs() > 0.0001 {
                    Some(NodeValue::Float(a % b))
                } else {
                    Some(NodeValue::Float(0.0))
                }
            }
            NodeType::Min => {
                let a = self.get_input("a").unwrap_or(&NodeValue::Float(0.0)).as_float();
                let b = self.get_input("b").unwrap_or(&NodeValue::Float(0.0)).as_float();
                Some(NodeValue::Float(a.min(b)))
            }
            NodeType::Max => {
                let a = self.get_input("a").unwrap_or(&NodeValue::Float(0.0)).as_float();
                let b = self.get_input("b").unwrap_or(&NodeValue::Float(0.0)).as_float();
                Some(NodeValue::Float(a.max(b)))
            }

            // Color operations
            NodeType::ColorMix => {
                let a = self.get_input("color_a").unwrap_or(&NodeValue::Vec4(Vec4::ZERO)).as_vec4();
                let b = self.get_input("color_b").unwrap_or(&NodeValue::Vec4(Vec4::ZERO)).as_vec4();
                let factor = self.get_input("factor").unwrap_or(&NodeValue::Float(0.5)).as_float().clamp(0.0, 1.0);
                let result = a.lerp(b, factor);
                Some(NodeValue::Vec4(result))
            }
            NodeType::ColorInvert => {
                let col = self.get_input("color").unwrap_or(&NodeValue::Vec4(Vec4::ZERO)).as_vec4();
                Some(NodeValue::Vec4(Vec4::new(1.0 - col.x, 1.0 - col.y, 1.0 - col.z, col.w)))
            }
            NodeType::Desaturate => {
                let col = self.get_input("color").unwrap_or(&NodeValue::Vec4(Vec4::ZERO)).as_vec4();
                let gray = (col.x + col.y + col.z) / 3.0;
                let factor = self.get_input("factor").unwrap_or(&NodeValue::Float(1.0)).as_float().clamp(0.0, 1.0);
                let result = col.xyz().lerp(Vec3::splat(gray), factor);
                Some(NodeValue::Vec4(Vec4::new(result.x, result.y, result.z, col.w)))
            }
            NodeType::ColorRamp => {
                let val = self.get_input("value").unwrap_or(&NodeValue::Float(0.5)).as_float().clamp(0.0, 1.0);
                let col = Vec4::new(val, val, val, 1.0);
                Some(NodeValue::Vec4(col))
            }
            NodeType::ColorCorrection => {
                let col = self.get_input("color").unwrap_or(&NodeValue::Vec4(Vec4::ONE)).as_vec4();
                let brightness = self.get_input("brightness").unwrap_or(&NodeValue::Float(1.0)).as_float();
                let contrast = self.get_input("contrast").unwrap_or(&NodeValue::Float(1.0)).as_float();
                let adjusted = (col * brightness - Vec4::splat(0.5)) * contrast + Vec4::splat(0.5);
                Some(NodeValue::Vec4(adjusted))
            }
            NodeType::ColorSpace => {
                let col = self.get_input("color").unwrap_or(&NodeValue::Vec4(Vec4::ZERO)).as_vec4();
                Some(NodeValue::Vec4(col))
            }
            NodeType::ColorQuantize => {
                let col = self.get_input("color").unwrap_or(&NodeValue::Vec4(Vec4::ZERO)).as_vec4();
                let steps = self.get_input("steps").unwrap_or(&NodeValue::Float(8.0)).as_float().max(1.0);
                let quantized = (col * steps).floor() / steps;
                Some(NodeValue::Vec4(quantized))
            }
            NodeType::ColorBurn | NodeType::ColorDodge | NodeType::ColorOverlay => {
                let a = self.get_input("color_a").unwrap_or(&NodeValue::Vec4(Vec4::ZERO)).as_vec4();
                let b = self.get_input("color_b").unwrap_or(&NodeValue::Vec4(Vec4::ZERO)).as_vec4();
                Some(NodeValue::Vec4((a + b).clamp(Vec4::ZERO, Vec4::ONE)))
            }

            // Vector operations
            NodeType::VectorAdd => {
                let a = self.get_input("a").unwrap_or(&NodeValue::Vec3(Vec3::ZERO)).as_vec3();
                let b = self.get_input("b").unwrap_or(&NodeValue::Vec3(Vec3::ZERO)).as_vec3();
                Some(NodeValue::Vec3(a + b))
            }
            NodeType::VectorSubtract => {
                let a = self.get_input("a").unwrap_or(&NodeValue::Vec3(Vec3::ZERO)).as_vec3();
                let b = self.get_input("b").unwrap_or(&NodeValue::Vec3(Vec3::ZERO)).as_vec3();
                Some(NodeValue::Vec3(a - b))
            }
            NodeType::VectorCross => {
                let a = self.get_input("a").unwrap_or(&NodeValue::Vec3(Vec3::ZERO)).as_vec3();
                let b = self.get_input("b").unwrap_or(&NodeValue::Vec3(Vec3::ZERO)).as_vec3();
                Some(NodeValue::Vec3(a.cross(b)))
            }
            NodeType::VectorDot => {
                let a = self.get_input("a").unwrap_or(&NodeValue::Vec3(Vec3::ZERO)).as_vec3();
                let b = self.get_input("b").unwrap_or(&NodeValue::Vec3(Vec3::ZERO)).as_vec3();
                Some(NodeValue::Float(a.dot(b)))
            }
            NodeType::VectorNormalize => {
                let a = self.get_input("a").unwrap_or(&NodeValue::Vec3(Vec3::ZERO)).as_vec3();
                Some(NodeValue::Vec3(a.normalize_or_zero()))
            }
            NodeType::VectorLength => {
                let a = self.get_input("a").unwrap_or(&NodeValue::Vec3(Vec3::ZERO)).as_vec3();
                Some(NodeValue::Float(a.length()))
            }
            NodeType::VectorScale => {
                let a = self.get_input("a").unwrap_or(&NodeValue::Vec3(Vec3::ZERO)).as_vec3();
                let scale = self.get_input("scale").unwrap_or(&NodeValue::Float(1.0)).as_float();
                Some(NodeValue::Vec3(a * scale))
            }
            NodeType::VectorRotate | NodeType::VectorTransform | NodeType::VectorSwizzle => {
                let a = self.get_input("a").unwrap_or(&NodeValue::Vec3(Vec3::ZERO)).as_vec3();
                Some(NodeValue::Vec3(a))
            }

            // Texture samplers
            NodeType::TextureSampler | NodeType::ImageTexture => {
                Some(NodeValue::Vec4(Vec4::new(0.5, 0.5, 0.5, 1.0)))
            }
            NodeType::GradientTexture => {
                let uv = self.get_input("uv").unwrap_or(&NodeValue::Vec3(Vec3::new(0.5, 0.5, 0.0))).as_vec3();
                Some(NodeValue::Vec4(Vec4::new(uv.x, uv.x, uv.x, 1.0)))
            }
            NodeType::NoiseTexture => {
                let uv = self.get_input("uv").unwrap_or(&NodeValue::Vec3(Vec3::ZERO)).as_vec3();
                let seed = (uv.x * 73.156 + uv.y * 94.673).sin() * 43758.5453;
                let noise = (seed - seed.floor()).abs();
                Some(NodeValue::Vec4(Vec4::new(noise, noise, noise, 1.0)))
            }
            NodeType::CellNoise | NodeType::PerlinNoise | NodeType::SimplexNoise => {
                Some(NodeValue::Vec4(Vec4::new(0.5, 0.5, 0.5, 1.0)))
            }
            NodeType::VoronoiTexture | NodeType::WaveTexture | NodeType::CheckerTexture => {
                Some(NodeValue::Vec4(Vec4::new(0.5, 0.5, 0.5, 1.0)))
            }

            // Utility nodes
            NodeType::Constant => {
                self.get_input("value").cloned()
            }
            NodeType::Remap => {
                let val = self.get_input("value").unwrap_or(&NodeValue::Float(0.5)).as_float();
                let from_min = self.get_input("from_min").unwrap_or(&NodeValue::Float(0.0)).as_float();
                let from_max = self.get_input("from_max").unwrap_or(&NodeValue::Float(1.0)).as_float();
                let to_min = self.get_input("to_min").unwrap_or(&NodeValue::Float(0.0)).as_float();
                let to_max = self.get_input("to_max").unwrap_or(&NodeValue::Float(1.0)).as_float();
                let normalized = (val - from_min) / (from_max - from_min).max(0.0001);
                let remapped = to_min + normalized * (to_max - to_min);
                Some(NodeValue::Float(remapped))
            }
            NodeType::Clamp => {
                let val = self.get_input("value").unwrap_or(&NodeValue::Float(0.5)).as_float();
                let min = self.get_input("min").unwrap_or(&NodeValue::Float(0.0)).as_float();
                let max = self.get_input("max").unwrap_or(&NodeValue::Float(1.0)).as_float();
                Some(NodeValue::Float(val.clamp(min, max)))
            }
            NodeType::Smoothstep => {
                let val = self.get_input("value").unwrap_or(&NodeValue::Float(0.5)).as_float();
                let edge0 = self.get_input("edge0").unwrap_or(&NodeValue::Float(0.0)).as_float();
                let edge1 = self.get_input("edge1").unwrap_or(&NodeValue::Float(1.0)).as_float();
                let t = ((val - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
                let result = t * t * (3.0 - 2.0 * t);
                Some(NodeValue::Float(result))
            }
            NodeType::StepFunction => {
                let val = self.get_input("value").unwrap_or(&NodeValue::Float(0.5)).as_float();
                let edge = self.get_input("edge").unwrap_or(&NodeValue::Float(0.5)).as_float();
                Some(NodeValue::Float(if val >= edge { 1.0 } else { 0.0 }))
            }
            NodeType::Mix => {
                let a = self.get_input("a").unwrap_or(&NodeValue::Float(0.0)).as_float();
                let b = self.get_input("b").unwrap_or(&NodeValue::Float(1.0)).as_float();
                let factor = self.get_input("factor").unwrap_or(&NodeValue::Float(0.5)).as_float();
                Some(NodeValue::Float(a.lerp(b, factor)))
            }
            NodeType::Compare => {
                let a = self.get_input("a").unwrap_or(&NodeValue::Float(0.0)).as_float();
                let b = self.get_input("b").unwrap_or(&NodeValue::Float(0.0)).as_float();
                Some(NodeValue::Bool(a > b))
            }
            NodeType::Switch => {
                let condition = self.get_input("condition").unwrap_or(&NodeValue::Bool(false)).as_bool();
                if condition {
                    self.get_input("true_value").cloned().or(Some(NodeValue::Float(1.0)))
                } else {
                    self.get_input("false_value").cloned().or(Some(NodeValue::Float(0.0)))
                }
            }
            NodeType::SwitchVector => {
                let condition = self.get_input("condition").unwrap_or(&NodeValue::Bool(false)).as_bool();
                if condition {
                    self.get_input("true_value").cloned().or(Some(NodeValue::Vec3(Vec3::ONE)))
                } else {
                    self.get_input("false_value").cloned().or(Some(NodeValue::Vec3(Vec3::ZERO)))
                }
            }
            NodeType::MapRange => {
                let val = self.get_input("value").unwrap_or(&NodeValue::Float(0.5)).as_float();
                let from_min = self.get_input("from_min").unwrap_or(&NodeValue::Float(0.0)).as_float();
                let from_max = self.get_input("from_max").unwrap_or(&NodeValue::Float(1.0)).as_float();
                let to_min = self.get_input("to_min").unwrap_or(&NodeValue::Float(0.0)).as_float();
                let to_max = self.get_input("to_max").unwrap_or(&NodeValue::Float(1.0)).as_float();
                let normalized = (val - from_min) / (from_max - from_min).max(0.0001);
                let mapped = to_min + normalized * (to_max - to_min);
                Some(NodeValue::Float(mapped))
            }
            NodeType::CurveMapper => {
                let val = self.get_input("value").unwrap_or(&NodeValue::Float(0.5)).as_float();
                Some(NodeValue::Float(val))
            }
            NodeType::LayerWeight => {
                Some(NodeValue::Float(1.0))
            }
            NodeType::Fresnel => {
                Some(NodeValue::Float(0.5))
            }
            NodeType::Rotate => {
                let val = self.get_input("value").unwrap_or(&NodeValue::Vec3(Vec3::ZERO)).as_vec3();
                Some(NodeValue::Vec3(val))
            }
        };
    }
}

/// Material node wrapper
pub struct MaterialNode;

/// Arithmetic node wrapper
pub struct ArithmeticNode;

/// Color node wrapper
pub struct ColorNode;

/// Vector node wrapper
pub struct VectorNode;

/// Sampler node wrapper
pub struct SamplerNode;

/// Utility node wrapper
pub struct UtilityNode;

/// Represents output from the graph
#[derive(Clone, Debug)]
pub struct GraphOutput {
    pub node_id: usize,
    pub value: NodeValue,
}

/// Complete material node graph
#[derive(Clone, Debug)]
pub struct NodeGraph {
    pub nodes: HashMap<usize, Node>,
    pub connections: Vec<(usize, usize)>,
    next_id: usize,
}

impl NodeGraph {
    pub fn new() -> Self {
        Self {
            nodes: HashMap::new(),
            connections: Vec::new(),
            next_id: 0,
        }
    }

    pub fn add_node(&mut self, node_type: NodeType) -> usize {
        let id = self.next_id;
        self.next_id += 1;
        self.nodes.insert(id, Node::new(id, node_type));
        id
    }

    pub fn connect(&mut self, from: usize, to: usize) {
        self.connections.push((from, to));
    }

    pub fn set_node_input(&mut self, node_id: usize, input_name: String, value: NodeValue) {
        if let Some(node) = self.nodes.get_mut(&node_id) {
            node.set_input(input_name, value);
        }
    }

    pub fn evaluate(&mut self) {
        let ids: Vec<_> = self.nodes.keys().copied().collect();
        for id in ids {
            if let Some(node) = self.nodes.get_mut(&id) {
                node.evaluate();
            }
        }
    }

    pub fn get_output(&self, node_id: usize) -> Option<NodeValue> {
        self.nodes.get(&node_id)?.output.clone()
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
    fn test_node_value_conversions() {
        let f = NodeValue::Float(2.5);
        assert!((f.as_float() - 2.5).abs() < 0.001);
        assert!(f.as_bool());

        let v = NodeValue::Vec3(Vec3::new(1.0, 2.0, 3.0));
        assert!((v.as_float() - (14.0_f32).sqrt()).abs() < 0.001);
    }

    #[test]
    fn test_arithmetic_add() {
        let mut node = Node::new(0, NodeType::Add);
        node.set_input("a".to_string(), NodeValue::Float(3.0));
        node.set_input("b".to_string(), NodeValue::Float(5.0));
        node.evaluate();
        assert_eq!(node.output, Some(NodeValue::Float(8.0)));
    }

    #[test]
    fn test_arithmetic_subtract() {
        let mut node = Node::new(0, NodeType::Subtract);
        node.set_input("a".to_string(), NodeValue::Float(10.0));
        node.set_input("b".to_string(), NodeValue::Float(3.0));
        node.evaluate();
        assert_eq!(node.output, Some(NodeValue::Float(7.0)));
    }

    #[test]
    fn test_arithmetic_multiply() {
        let mut node = Node::new(0, NodeType::Multiply);
        node.set_input("a".to_string(), NodeValue::Float(4.0));
        node.set_input("b".to_string(), NodeValue::Float(5.0));
        node.evaluate();
        assert_eq!(node.output, Some(NodeValue::Float(20.0)));
    }

    #[test]
    fn test_arithmetic_divide() {
        let mut node = Node::new(0, NodeType::Divide);
        node.set_input("a".to_string(), NodeValue::Float(10.0));
        node.set_input("b".to_string(), NodeValue::Float(2.0));
        node.evaluate();
        assert_eq!(node.output, Some(NodeValue::Float(5.0)));
    }

    #[test]
    fn test_arithmetic_power() {
        let mut node = Node::new(0, NodeType::Power);
        node.set_input("a".to_string(), NodeValue::Float(2.0));
        node.set_input("b".to_string(), NodeValue::Float(3.0));
        node.evaluate();
        assert_eq!(node.output, Some(NodeValue::Float(8.0)));
    }

    #[test]
    fn test_arithmetic_absolute() {
        let mut node = Node::new(0, NodeType::Absolute);
        node.set_input("a".to_string(), NodeValue::Float(-5.0));
        node.evaluate();
        assert_eq!(node.output, Some(NodeValue::Float(5.0)));
    }

    #[test]
    fn test_arithmetic_negate() {
        let mut node = Node::new(0, NodeType::Negate);
        node.set_input("a".to_string(), NodeValue::Float(5.0));
        node.evaluate();
        assert_eq!(node.output, Some(NodeValue::Float(-5.0)));
    }

    #[test]
    fn test_arithmetic_modulo() {
        let mut node = Node::new(0, NodeType::Modulo);
        node.set_input("a".to_string(), NodeValue::Float(10.0));
        node.set_input("b".to_string(), NodeValue::Float(3.0));
        node.evaluate();
        if let Some(NodeValue::Float(val)) = node.output {
            assert!((val - 1.0).abs() < 0.001);
        }
    }

    #[test]
    fn test_arithmetic_min_max() {
        let mut min_node = Node::new(0, NodeType::Min);
        min_node.set_input("a".to_string(), NodeValue::Float(5.0));
        min_node.set_input("b".to_string(), NodeValue::Float(3.0));
        min_node.evaluate();
        assert_eq!(min_node.output, Some(NodeValue::Float(3.0)));

        let mut max_node = Node::new(1, NodeType::Max);
        max_node.set_input("a".to_string(), NodeValue::Float(5.0));
        max_node.set_input("b".to_string(), NodeValue::Float(3.0));
        max_node.evaluate();
        assert_eq!(max_node.output, Some(NodeValue::Float(5.0)));
    }

    #[test]
    fn test_color_mix() {
        let mut node = Node::new(0, NodeType::ColorMix);
        node.set_input("color_a".to_string(), NodeValue::Vec4(Vec4::new(0.0, 0.0, 0.0, 1.0)));
        node.set_input("color_b".to_string(), NodeValue::Vec4(Vec4::new(1.0, 1.0, 1.0, 1.0)));
        node.set_input("factor".to_string(), NodeValue::Float(0.5));
        node.evaluate();
        if let Some(NodeValue::Vec4(col)) = node.output {
            assert!((col.x - 0.5).abs() < 0.001);
            assert!((col.y - 0.5).abs() < 0.001);
        }
    }

    #[test]
    fn test_color_invert() {
        let mut node = Node::new(0, NodeType::ColorInvert);
        node.set_input("color".to_string(), NodeValue::Vec4(Vec4::new(0.2, 0.4, 0.6, 1.0)));
        node.evaluate();
        if let Some(NodeValue::Vec4(col)) = node.output {
            assert!((col.x - 0.8).abs() < 0.001);
            assert!((col.y - 0.6).abs() < 0.001);
            assert!((col.z - 0.4).abs() < 0.001);
        }
    }

    #[test]
    fn test_color_desaturate() {
        let mut node = Node::new(0, NodeType::Desaturate);
        node.set_input("color".to_string(), NodeValue::Vec4(Vec4::new(1.0, 0.5, 0.0, 1.0)));
        node.set_input("factor".to_string(), NodeValue::Float(1.0));
        node.evaluate();
        if let Some(NodeValue::Vec4(col)) = node.output {
            let gray = (1.0 + 0.5 + 0.0) / 3.0;
            assert!((col.x - gray).abs() < 0.001);
        }
    }

    #[test]
    fn test_vector_add() {
        let mut node = Node::new(0, NodeType::VectorAdd);
        node.set_input("a".to_string(), NodeValue::Vec3(Vec3::new(1.0, 2.0, 3.0)));
        node.set_input("b".to_string(), NodeValue::Vec3(Vec3::new(4.0, 5.0, 6.0)));
        node.evaluate();
        if let Some(NodeValue::Vec3(v)) = node.output {
            assert_eq!(v, Vec3::new(5.0, 7.0, 9.0));
        }
    }

    #[test]
    fn test_vector_subtract() {
        let mut node = Node::new(0, NodeType::VectorSubtract);
        node.set_input("a".to_string(), NodeValue::Vec3(Vec3::new(5.0, 7.0, 9.0)));
        node.set_input("b".to_string(), NodeValue::Vec3(Vec3::new(1.0, 2.0, 3.0)));
        node.evaluate();
        if let Some(NodeValue::Vec3(v)) = node.output {
            assert_eq!(v, Vec3::new(4.0, 5.0, 6.0));
        }
    }

    #[test]
    fn test_vector_dot() {
        let mut node = Node::new(0, NodeType::VectorDot);
        node.set_input("a".to_string(), NodeValue::Vec3(Vec3::new(1.0, 0.0, 0.0)));
        node.set_input("b".to_string(), NodeValue::Vec3(Vec3::new(1.0, 0.0, 0.0)));
        node.evaluate();
        assert_eq!(node.output, Some(NodeValue::Float(1.0)));
    }

    #[test]
    fn test_vector_cross() {
        let mut node = Node::new(0, NodeType::VectorCross);
        node.set_input("a".to_string(), NodeValue::Vec3(Vec3::new(1.0, 0.0, 0.0)));
        node.set_input("b".to_string(), NodeValue::Vec3(Vec3::new(0.0, 1.0, 0.0)));
        node.evaluate();
        if let Some(NodeValue::Vec3(v)) = node.output {
            assert_eq!(v, Vec3::new(0.0, 0.0, 1.0));
        }
    }

    #[test]
    fn test_vector_normalize() {
        let mut node = Node::new(0, NodeType::VectorNormalize);
        node.set_input("a".to_string(), NodeValue::Vec3(Vec3::new(3.0, 4.0, 0.0)));
        node.evaluate();
        if let Some(NodeValue::Vec3(v)) = node.output {
            assert!((v.length() - 1.0).abs() < 0.001);
            assert!((v.x - 0.6).abs() < 0.001);
            assert!((v.y - 0.8).abs() < 0.001);
        }
    }

    #[test]
    fn test_clamp() {
        let mut node = Node::new(0, NodeType::Clamp);
        node.set_input("value".to_string(), NodeValue::Float(1.5));
        node.set_input("min".to_string(), NodeValue::Float(0.0));
        node.set_input("max".to_string(), NodeValue::Float(1.0));
        node.evaluate();
        assert_eq!(node.output, Some(NodeValue::Float(1.0)));
    }

    #[test]
    fn test_smoothstep() {
        let mut node = Node::new(0, NodeType::Smoothstep);
        node.set_input("value".to_string(), NodeValue::Float(0.5));
        node.set_input("edge0".to_string(), NodeValue::Float(0.0));
        node.set_input("edge1".to_string(), NodeValue::Float(1.0));
        node.evaluate();
        if let Some(NodeValue::Float(val)) = node.output {
            assert!((val - 0.5).abs() < 0.001);
        }
    }

    #[test]
    fn test_mix() {
        let mut node = Node::new(0, NodeType::Mix);
        node.set_input("a".to_string(), NodeValue::Float(0.0));
        node.set_input("b".to_string(), NodeValue::Float(10.0));
        node.set_input("factor".to_string(), NodeValue::Float(0.5));
        node.evaluate();
        assert_eq!(node.output, Some(NodeValue::Float(5.0)));
    }

    #[test]
    fn test_remap() {
        let mut node = Node::new(0, NodeType::Remap);
        node.set_input("value".to_string(), NodeValue::Float(0.5));
        node.set_input("from_min".to_string(), NodeValue::Float(0.0));
        node.set_input("from_max".to_string(), NodeValue::Float(1.0));
        node.set_input("to_min".to_string(), NodeValue::Float(0.0));
        node.set_input("to_max".to_string(), NodeValue::Float(10.0));
        node.evaluate();
        assert_eq!(node.output, Some(NodeValue::Float(5.0)));
    }

    #[test]
    fn test_node_graph_creation() {
        let graph = NodeGraph::new();
        assert_eq!(graph.nodes.len(), 0);
        assert_eq!(graph.connections.len(), 0);
    }

    #[test]
    fn test_node_graph_add_node() {
        let mut graph = NodeGraph::new();
        let id1 = graph.add_node(NodeType::Add);
        let id2 = graph.add_node(NodeType::Multiply);
        assert_eq!(id1, 0);
        assert_eq!(id2, 1);
        assert_eq!(graph.nodes.len(), 2);
    }

    #[test]
    fn test_node_graph_connect() {
        let mut graph = NodeGraph::new();
        let id1 = graph.add_node(NodeType::Add);
        let id2 = graph.add_node(NodeType::Multiply);
        graph.connect(id1, id2);
        assert_eq!(graph.connections.len(), 1);
        assert_eq!(graph.connections[0], (id1, id2));
    }

    #[test]
    fn test_node_graph_evaluate() {
        let mut graph = NodeGraph::new();
        let id = graph.add_node(NodeType::Add);
        graph.set_node_input(id, "a".to_string(), NodeValue::Float(3.0));
        graph.set_node_input(id, "b".to_string(), NodeValue::Float(7.0));
        graph.evaluate();
        assert_eq!(graph.get_output(id), Some(NodeValue::Float(10.0)));
    }

    #[test]
    fn test_node_disabled() {
        let mut node = Node::new(0, NodeType::Add);
        node.enabled = false;
        node.set_input("a".to_string(), NodeValue::Float(5.0));
        node.set_input("b".to_string(), NodeValue::Float(5.0));
        node.evaluate();
        assert_eq!(node.output, None);
    }

    #[test]
    fn test_color_ramp() {
        let mut node = Node::new(0, NodeType::ColorRamp);
        node.set_input("value".to_string(), NodeValue::Float(0.75));
        node.evaluate();
        if let Some(NodeValue::Vec4(col)) = node.output {
            assert!((col.x - 0.75).abs() < 0.001);
            assert!((col.y - 0.75).abs() < 0.001);
            assert!((col.z - 0.75).abs() < 0.001);
        }
    }

    #[test]
    fn test_compare_node() {
        let mut node = Node::new(0, NodeType::Compare);
        node.set_input("a".to_string(), NodeValue::Float(5.0));
        node.set_input("b".to_string(), NodeValue::Float(3.0));
        node.evaluate();
        assert_eq!(node.output, Some(NodeValue::Bool(true)));
    }

    #[test]
    fn test_step_function() {
        let mut node = Node::new(0, NodeType::StepFunction);
        node.set_input("value".to_string(), NodeValue::Float(0.7));
        node.set_input("edge".to_string(), NodeValue::Float(0.5));
        node.evaluate();
        assert_eq!(node.output, Some(NodeValue::Float(1.0)));
    }

    #[test]
    fn test_deterministic_evaluation_1() {
        let mut node1 = Node::new(0, NodeType::Multiply);
        node1.set_input("a".to_string(), NodeValue::Float(3.5));
        node1.set_input("b".to_string(), NodeValue::Float(2.0));
        node1.evaluate();

        let mut node2 = Node::new(1, NodeType::Multiply);
        node2.set_input("a".to_string(), NodeValue::Float(3.5));
        node2.set_input("b".to_string(), NodeValue::Float(2.0));
        node2.evaluate();

        assert_eq!(node1.output, node2.output);
    }

    #[test]
    fn test_deterministic_evaluation_2() {
        let mut graph1 = NodeGraph::new();
        let id = graph1.add_node(NodeType::Add);
        graph1.set_node_input(id, "a".to_string(), NodeValue::Float(1.5));
        graph1.set_node_input(id, "b".to_string(), NodeValue::Float(2.5));
        graph1.evaluate();

        let mut graph2 = NodeGraph::new();
        let id2 = graph2.add_node(NodeType::Add);
        graph2.set_node_input(id2, "a".to_string(), NodeValue::Float(1.5));
        graph2.set_node_input(id2, "b".to_string(), NodeValue::Float(2.5));
        graph2.evaluate();

        assert_eq!(graph1.get_output(id), graph2.get_output(id2));
    }

    #[test]
    fn test_color_correction() {
        let mut node = Node::new(0, NodeType::ColorCorrection);
        node.set_input("color".to_string(), NodeValue::Vec4(Vec4::new(0.5, 0.5, 0.5, 1.0)));
        node.set_input("brightness".to_string(), NodeValue::Float(1.0));
        node.set_input("contrast".to_string(), NodeValue::Float(1.0));
        node.evaluate();
        if let Some(NodeValue::Vec4(col)) = node.output {
            assert!((col.x - 0.5).abs() < 0.001);
        }
    }
}
