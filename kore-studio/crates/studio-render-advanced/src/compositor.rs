use glam::Vec3;
use std::collections::HashMap;

/// Types of compositor nodes
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum NodeType {
    Input,
    Output,
    ColorCorrection,
    Blur,
    Mix,
    Multiply,
    Add,
    Custom(String),
}

/// Composite effects for image processing
#[derive(Clone, Debug)]
pub struct CompositeEffect {
    pub name: String,
    pub intensity: f32,
    pub enabled: bool,
}

impl CompositeEffect {
    pub fn new(name: String) -> Self {
        Self {
            name,
            intensity: 1.0,
            enabled: true,
        }
    }

    pub fn with_intensity(mut self, intensity: f32) -> Self {
        self.intensity = intensity.clamp(0.0, 1.0);
        self
    }

    pub fn apply(&self, color: Vec3) -> Vec3 {
        if !self.enabled {
            return color;
        }
        color * self.intensity
    }
}

/// A single node in the compositor graph
#[derive(Clone, Debug)]
pub struct CompositorNode {
    pub id: usize,
    pub node_type: NodeType,
    pub inputs: Vec<usize>,
    pub output_cache: Vec3,
    pub parameters: HashMap<String, f32>,
}

impl CompositorNode {
    pub fn new(id: usize, node_type: NodeType) -> Self {
        Self {
            id,
            node_type,
            inputs: Vec::new(),
            output_cache: Vec3::ZERO,
            parameters: HashMap::new(),
        }
    }

    pub fn add_input(&mut self, input_id: usize) {
        if !self.inputs.contains(&input_id) {
            self.inputs.push(input_id);
        }
    }

    pub fn set_parameter(&mut self, key: String, value: f32) {
        self.parameters.insert(key, value);
    }

    pub fn get_parameter(&self, key: &str) -> Option<f32> {
        self.parameters.get(key).copied()
    }

    pub fn process(&mut self, inputs: Vec<Vec3>) -> Vec3 {
        match self.node_type {
            NodeType::Input => {
                // Input nodes pass through
                inputs.first().copied().unwrap_or(Vec3::ZERO)
            }
            NodeType::ColorCorrection => {
                // Color correction with gain parameter
                let gain = self.get_parameter("gain").unwrap_or(1.0);
                let color = inputs.first().copied().unwrap_or(Vec3::ZERO);
                color * gain
            }
            NodeType::Blur => {
                // Simple blur simulation - average inputs
                if inputs.is_empty() {
                    Vec3::ZERO
                } else {
                    let sum: Vec3 = inputs.iter().sum();
                    sum / inputs.len() as f32
                }
            }
            NodeType::Mix => {
                // Mix two inputs based on blend factor
                let blend = self.get_parameter("blend").unwrap_or(0.5);
                if inputs.len() >= 2 {
                    inputs[0] * (1.0 - blend) + inputs[1] * blend
                } else {
                    inputs.first().copied().unwrap_or(Vec3::ZERO)
                }
            }
            NodeType::Multiply => {
                // Multiply all inputs together
                if inputs.is_empty() {
                    Vec3::ZERO
                } else {
                    let mut result = inputs[0];
                    for input in &inputs[1..] {
                        result = result * *input;
                    }
                    result
                }
            }
            NodeType::Add => {
                // Sum all inputs
                inputs.iter().sum()
            }
            NodeType::Custom(_) => {
                // Custom nodes pass through first input
                inputs.first().copied().unwrap_or(Vec3::ZERO)
            }
        }
    }

    pub fn deterministic_process(&mut self, inputs: Vec<Vec3>, _seed: u64) -> Vec3 {
        // For deterministic processing, ignore seed and just process normally
        self.process(inputs)
    }
}

/// Node graph for compositing
pub struct NodeGraph {
    nodes: HashMap<usize, CompositorNode>,
    next_id: usize,
    output_node: Option<usize>,
    dirty: bool,
}

impl NodeGraph {
    pub fn new() -> Self {
        Self {
            nodes: HashMap::new(),
            next_id: 0,
            output_node: None,
            dirty: true,
        }
    }

    pub fn create_node(&mut self, node_type: NodeType) -> usize {
        let id = self.next_id;
        self.next_id += 1;
        self.nodes.insert(id, CompositorNode::new(id, node_type));
        self.dirty = true;
        id
    }

    pub fn connect(&mut self, from_id: usize, to_id: usize) -> bool {
        if !self.nodes.contains_key(&from_id) || !self.nodes.contains_key(&to_id) {
            return false;
        }
        if from_id == to_id {
            return false;
        }
        self.nodes.get_mut(&to_id).unwrap().add_input(from_id);
        self.dirty = true;
        true
    }

    pub fn set_output_node(&mut self, node_id: usize) -> bool {
        if !self.nodes.contains_key(&node_id) {
            return false;
        }
        self.output_node = Some(node_id);
        self.dirty = true;
        true
    }

    pub fn get_node(&self, id: usize) -> Option<&CompositorNode> {
        self.nodes.get(&id)
    }

    pub fn get_node_mut(&mut self, id: usize) -> Option<&mut CompositorNode> {
        self.nodes.get_mut(&id)
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn evaluate(&mut self, input_data: HashMap<usize, Vec3>) -> Vec3 {
        if let Some(output_id) = self.output_node {
            self.evaluate_node(output_id, &input_data)
        } else {
            Vec3::ZERO
        }
    }

    fn evaluate_node(&mut self, node_id: usize, input_data: &HashMap<usize, Vec3>) -> Vec3 {
        let input_ids: Vec<usize> = if let Some(node) = self.nodes.get(&node_id) {
            node.inputs.iter().copied().collect()
        } else {
            return Vec3::ZERO;
        };

        let mut inputs = Vec::new();
        for input_id in input_ids {
            if let Some(cached_value) = input_data.get(&input_id) {
                inputs.push(*cached_value);
            } else {
                inputs.push(self.evaluate_node(input_id, input_data));
            }
        }

        if let Some(node) = self.nodes.get_mut(&node_id) {
            let output = node.process(inputs);
            node.output_cache = output;
            output
        } else {
            Vec3::ZERO
        }
    }

    pub fn deterministic_evaluate(&mut self, input_data: HashMap<usize, Vec3>, seed: u64) -> Vec3 {
        if let Some(output_id) = self.output_node {
            self.deterministic_evaluate_node(output_id, &input_data, seed)
        } else {
            Vec3::ZERO
        }
    }

    fn deterministic_evaluate_node(
        &mut self,
        node_id: usize,
        input_data: &HashMap<usize, Vec3>,
        seed: u64,
    ) -> Vec3 {
        let input_ids: Vec<usize> = if let Some(node) = self.nodes.get(&node_id) {
            node.inputs.iter().copied().collect()
        } else {
            return Vec3::ZERO;
        };

        let mut inputs = Vec::new();
        for input_id in input_ids {
            if let Some(cached_value) = input_data.get(&input_id) {
                inputs.push(*cached_value);
            } else {
                inputs.push(self.deterministic_evaluate_node(input_id, input_data, seed));
            }
        }

        if let Some(node) = self.nodes.get_mut(&node_id) {
            let output = node.deterministic_process(inputs, seed);
            node.output_cache = output;
            output
        } else {
            Vec3::ZERO
        }
    }

    pub fn get_cache(&self, node_id: usize) -> Option<Vec3> {
        self.nodes.get(&node_id).map(|n| n.output_cache)
    }

    pub fn clear_cache(&mut self) {
        for node in self.nodes.values_mut() {
            node.output_cache = Vec3::ZERO;
        }
        self.dirty = true;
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
    fn test_composite_effect_creation() {
        let effect = CompositeEffect::new("blur".to_string());
        assert_eq!(effect.name, "blur");
        assert_eq!(effect.intensity, 1.0);
        assert!(effect.enabled);
    }

    #[test]
    fn test_composite_effect_intensity() {
        let effect = CompositeEffect::new("blur".to_string()).with_intensity(0.5);
        assert_eq!(effect.intensity, 0.5);
    }

    #[test]
    fn test_composite_effect_intensity_clamping() {
        let effect = CompositeEffect::new("blur".to_string()).with_intensity(2.0);
        assert_eq!(effect.intensity, 1.0);
    }

    #[test]
    fn test_composite_effect_apply() {
        let effect = CompositeEffect::new("blur".to_string()).with_intensity(0.5);
        let color = effect.apply(Vec3::new(1.0, 1.0, 1.0));
        assert_eq!(color, Vec3::new(0.5, 0.5, 0.5));
    }

    #[test]
    fn test_composite_effect_disabled() {
        let mut effect = CompositeEffect::new("blur".to_string()).with_intensity(0.5);
        effect.enabled = false;
        let color = effect.apply(Vec3::ONE);
        assert_eq!(color, Vec3::ONE);
    }

    #[test]
    fn test_compositor_node_creation() {
        let node = CompositorNode::new(0, NodeType::Input);
        assert_eq!(node.id, 0);
        assert_eq!(node.node_type, NodeType::Input);
        assert!(node.inputs.is_empty());
    }

    #[test]
    fn test_compositor_node_add_input() {
        let mut node = CompositorNode::new(1, NodeType::Add);
        node.add_input(0);
        assert_eq!(node.inputs.len(), 1);
        assert_eq!(node.inputs[0], 0);
    }

    #[test]
    fn test_compositor_node_duplicate_input() {
        let mut node = CompositorNode::new(1, NodeType::Add);
        node.add_input(0);
        node.add_input(0);
        // Should only add once
        assert_eq!(node.inputs.len(), 1);
    }

    #[test]
    fn test_compositor_node_set_parameter() {
        let mut node = CompositorNode::new(0, NodeType::ColorCorrection);
        node.set_parameter("gain".to_string(), 1.5);
        assert_eq!(node.get_parameter("gain"), Some(1.5));
    }

    #[test]
    fn test_compositor_node_get_missing_parameter() {
        let node = CompositorNode::new(0, NodeType::Input);
        assert_eq!(node.get_parameter("missing"), None);
    }

    #[test]
    fn test_compositor_node_input_passthrough() {
        let mut node = CompositorNode::new(0, NodeType::Input);
        let result = node.process(vec![Vec3::new(1.0, 2.0, 3.0)]);
        assert_eq!(result, Vec3::new(1.0, 2.0, 3.0));
    }

    #[test]
    fn test_compositor_node_color_correction() {
        let mut node = CompositorNode::new(0, NodeType::ColorCorrection);
        node.set_parameter("gain".to_string(), 2.0);
        let result = node.process(vec![Vec3::ONE]);
        assert_eq!(result, Vec3::new(2.0, 2.0, 2.0));
    }

    #[test]
    fn test_compositor_node_blur() {
        let mut node = CompositorNode::new(0, NodeType::Blur);
        let result = node.process(vec![Vec3::new(2.0, 2.0, 2.0), Vec3::new(2.0, 2.0, 2.0)]);
        assert_eq!(result, Vec3::new(2.0, 2.0, 2.0));
    }

    #[test]
    fn test_compositor_node_mix() {
        let mut node = CompositorNode::new(0, NodeType::Mix);
        node.set_parameter("blend".to_string(), 0.5);
        let result = node.process(vec![Vec3::ZERO, Vec3::ONE]);
        assert_eq!(result, Vec3::new(0.5, 0.5, 0.5));
    }

    #[test]
    fn test_compositor_node_multiply() {
        let mut node = CompositorNode::new(0, NodeType::Multiply);
        let result = node.process(vec![Vec3::new(2.0, 2.0, 2.0), Vec3::new(0.5, 0.5, 0.5)]);
        assert_eq!(result, Vec3::ONE);
    }

    #[test]
    fn test_compositor_node_add() {
        let mut node = CompositorNode::new(0, NodeType::Add);
        let result = node.process(vec![Vec3::new(1.0, 2.0, 3.0), Vec3::new(0.5, 0.5, 0.5)]);
        assert_eq!(result, Vec3::new(1.5, 2.5, 3.5));
    }

    #[test]
    fn test_node_graph_creation() {
        let graph = NodeGraph::new();
        assert_eq!(graph.node_count(), 0);
        assert_eq!(graph.output_node, None);
    }

    #[test]
    fn test_node_graph_create_node() {
        let mut graph = NodeGraph::new();
        let id1 = graph.create_node(NodeType::Input);
        let id2 = graph.create_node(NodeType::Output);
        assert_eq!(id1, 0);
        assert_eq!(id2, 1);
        assert_eq!(graph.node_count(), 2);
    }

    #[test]
    fn test_node_graph_connect() {
        let mut graph = NodeGraph::new();
        let id1 = graph.create_node(NodeType::Input);
        let id2 = graph.create_node(NodeType::Add);

        assert!(graph.connect(id1, id2));
        let node2 = graph.get_node(id2).unwrap();
        assert!(node2.inputs.contains(&id1));
    }

    #[test]
    fn test_node_graph_connect_invalid_nodes() {
        let mut graph = NodeGraph::new();
        let id1 = graph.create_node(NodeType::Input);

        assert!(!graph.connect(id1, 999));
        assert!(!graph.connect(999, id1));
    }

    #[test]
    fn test_node_graph_connect_self() {
        let mut graph = NodeGraph::new();
        let id = graph.create_node(NodeType::Input);

        assert!(!graph.connect(id, id));
    }

    #[test]
    fn test_node_graph_set_output() {
        let mut graph = NodeGraph::new();
        let id = graph.create_node(NodeType::Output);

        assert!(graph.set_output_node(id));
        assert_eq!(graph.output_node, Some(id));
    }

    #[test]
    fn test_node_graph_set_invalid_output() {
        let mut graph = NodeGraph::new();

        assert!(!graph.set_output_node(999));
    }

    #[test]
    fn test_node_graph_simple_evaluation() {
        let mut graph = NodeGraph::new();
        let input_id = graph.create_node(NodeType::Input);
        graph.set_output_node(input_id);

        let mut input_data = HashMap::new();
        input_data.insert(input_id, Vec3::ONE);

        let result = graph.evaluate(input_data);
        assert_eq!(result, Vec3::ONE);
    }

    #[test]
    fn test_node_graph_chain_evaluation() {
        let mut graph = NodeGraph::new();
        let input_id = graph.create_node(NodeType::Input);
        let correction_id = graph.create_node(NodeType::ColorCorrection);

        graph.connect(input_id, correction_id);
        graph.set_output_node(correction_id);

        graph.get_node_mut(correction_id).unwrap().set_parameter("gain".to_string(), 2.0);

        let mut input_data = HashMap::new();
        input_data.insert(input_id, Vec3::ONE);

        let result = graph.evaluate(input_data);
        assert_eq!(result, Vec3::new(2.0, 2.0, 2.0));
    }

    #[test]
    fn test_node_graph_deterministic_evaluation() {
        let mut graph = NodeGraph::new();
        let input_id = graph.create_node(NodeType::Input);
        graph.set_output_node(input_id);

        let mut input_data = HashMap::new();
        input_data.insert(input_id, Vec3::ONE);

        let result1 = graph.deterministic_evaluate(input_data.clone(), 42);
        let result2 = graph.deterministic_evaluate(input_data, 42);
        assert_eq!(result1, result2);
    }

    #[test]
    fn test_node_graph_cache() {
        let mut graph = NodeGraph::new();
        let id = graph.create_node(NodeType::Input);
        graph.set_output_node(id);

        let mut input_data = HashMap::new();
        input_data.insert(id, Vec3::new(1.5, 2.5, 3.5));

        let _ = graph.evaluate(input_data);
        let cached = graph.get_cache(id);
        assert_eq!(cached, Some(Vec3::new(1.5, 2.5, 3.5)));
    }

    #[test]
    fn test_node_graph_clear_cache() {
        let mut graph = NodeGraph::new();
        let id = graph.create_node(NodeType::Input);
        graph.set_output_node(id);

        let mut input_data = HashMap::new();
        input_data.insert(id, Vec3::ONE);

        let _ = graph.evaluate(input_data);
        graph.clear_cache();

        let cached = graph.get_cache(id);
        assert_eq!(cached, Some(Vec3::ZERO));
    }

    #[test]
    fn test_compositor_node_deterministic_process() {
        let mut node = CompositorNode::new(0, NodeType::ColorCorrection);
        node.set_parameter("gain".to_string(), 2.0);

        let result1 = node.deterministic_process(vec![Vec3::ONE], 42);
        let result2 = node.deterministic_process(vec![Vec3::ONE], 42);

        assert_eq!(result1, result2);
    }
}
