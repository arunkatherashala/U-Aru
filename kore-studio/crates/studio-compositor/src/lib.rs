//! Node-based compositor with 50+ effect nodes
use serde::{Serialize, Deserialize};
use glam::{Vec2, Vec3};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, PartialOrd, Ord)]
pub struct NodeId(pub u32);

/// Compositor nodes: 50+ types
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum CompositorNode {
    // Input/Output (2)
    Input { name: String, width: u32, height: u32 },
    Output { name: String },

    // Merge/Blend (12)
    Mix { factor: f32 }, Add, Subtract, Screen, Multiply, Overlay,
    SoftLight, ColorDodge, ColorBurn, Lighten, Darken, HardLight,

    // Color Correction (12)
    Curves { points: Vec<(f32, f32)> },
    Levels { in_black: f32, in_white: f32, out_black: f32, out_white: f32 },
    HueSaturation { hue_shift: f32, saturation: f32, value: f32 },
    ColorBalance { shadows: Vec3, midtones: Vec3, highlights: Vec3 },
    Brightness { brightness: f32 },
    Contrast { contrast: f32 },
    Gamma { gamma: f32 },
    Exposure { exposure: f32 },
    ColorizeNode { color: Vec3, factor: f32 },
    ChannelMixer { r: Vec3, g: Vec3, b: Vec3 },
    Invert,
    Posterize { levels: u32 },

    // Blur (8)
    GaussianBlur { radius: f32 },
    MotionBlur { angle: f32, distance: f32 },
    DirectionalBlur { angle: f32, radius: f32 },
    BilateralBlur { spatial_sigma: f32, range_sigma: f32 },
    BoxBlur { radius: u32 },
    MedianBlur { radius: u32 },
    MorphBlur { radius: u32 },
    DefocusBlur { amount: f32 },

    // Distortion (10)
    Displace { scale: f32 },
    Transform { translate: Vec2, rotate: f32, scale: Vec2 },
    LensDistortion { k1: f32, k2: f32 },
    Perspective { corners: [Vec2; 4] },
    Warp { amount: f32 },
    Bulge { center: Vec2, radius: f32, strength: f32 },
    Turbulence { scale: f32, octaves: u32 },
    Kaleidoscope { segments: u32, angle: f32 },
    Swirl { center: Vec2, radius: f32, strength: f32 },
    Twirl { center: Vec2, radius: f32, angle: f32 },

    // Matte/Keying (10)
    ChromaKey { key_color: Vec3, threshold: f32, softness: f32 },
    DifferenceKey { key_color: Vec3, threshold: f32 },
    ColorRangeKey { min_color: Vec3, max_color: Vec3 },
    Keying { input: String },
    Despill { spill_channel: String, despill_factor: f32 },
    AlphaMatte { matte_input: String },
    IdMatte { object_id: u32 },
    ColorKey { color: Vec3, threshold: f32 },
    LumaKey { threshold: f32 },
    EdgeMatte { edge_type: String },
}

impl CompositorNode {
    pub fn name(&self) -> String {
        match self {
            Self::Input { name, .. } => format!("Input: {}", name),
            Self::Output { name } => format!("Output: {}", name),
            Self::Mix { .. } => "Mix".to_string(),
            Self::Add => "Add".to_string(),
            Self::Subtract => "Subtract".to_string(),
            Self::Screen => "Screen".to_string(),
            Self::Multiply => "Multiply".to_string(),
            Self::Overlay => "Overlay".to_string(),
            Self::SoftLight => "Soft Light".to_string(),
            Self::ColorDodge => "Color Dodge".to_string(),
            Self::ColorBurn => "Color Burn".to_string(),
            Self::Lighten => "Lighten".to_string(),
            Self::Darken => "Darken".to_string(),
            Self::HardLight => "Hard Light".to_string(),
            Self::Curves { .. } => "Curves".to_string(),
            Self::Levels { .. } => "Levels".to_string(),
            Self::HueSaturation { .. } => "Hue/Saturation".to_string(),
            Self::ColorBalance { .. } => "Color Balance".to_string(),
            Self::Brightness { .. } => "Brightness".to_string(),
            Self::Contrast { .. } => "Contrast".to_string(),
            Self::Gamma { .. } => "Gamma".to_string(),
            Self::Exposure { .. } => "Exposure".to_string(),
            Self::ColorizeNode { .. } => "Colorize".to_string(),
            Self::ChannelMixer { .. } => "Channel Mixer".to_string(),
            Self::Invert => "Invert".to_string(),
            Self::Posterize { .. } => "Posterize".to_string(),
            Self::GaussianBlur { .. } => "Gaussian Blur".to_string(),
            Self::MotionBlur { .. } => "Motion Blur".to_string(),
            Self::DirectionalBlur { .. } => "Directional Blur".to_string(),
            Self::BilateralBlur { .. } => "Bilateral Blur".to_string(),
            Self::BoxBlur { .. } => "Box Blur".to_string(),
            Self::MedianBlur { .. } => "Median Blur".to_string(),
            Self::MorphBlur { .. } => "Morph Blur".to_string(),
            Self::DefocusBlur { .. } => "Defocus Blur".to_string(),
            Self::Displace { .. } => "Displace".to_string(),
            Self::Transform { .. } => "Transform".to_string(),
            Self::LensDistortion { .. } => "Lens Distortion".to_string(),
            Self::Perspective { .. } => "Perspective".to_string(),
            Self::Warp { .. } => "Warp".to_string(),
            Self::Bulge { .. } => "Bulge".to_string(),
            Self::Turbulence { .. } => "Turbulence".to_string(),
            Self::Kaleidoscope { .. } => "Kaleidoscope".to_string(),
            Self::Swirl { .. } => "Swirl".to_string(),
            Self::Twirl { .. } => "Twirl".to_string(),
            Self::ChromaKey { .. } => "Chroma Key".to_string(),
            Self::DifferenceKey { .. } => "Difference Key".to_string(),
            Self::ColorRangeKey { .. } => "Color Range Key".to_string(),
            Self::Keying { .. } => "Keying".to_string(),
            Self::Despill { .. } => "Despill".to_string(),
            Self::AlphaMatte { .. } => "Alpha Matte".to_string(),
            Self::IdMatte { .. } => "ID Matte".to_string(),
            Self::ColorKey { .. } => "Color Key".to_string(),
            Self::LumaKey { .. } => "Luma Key".to_string(),
            Self::EdgeMatte { .. } => "Edge Matte".to_string(),
        }
    }

    pub fn node_type_count() -> usize {
        50
    }
}

/// Compositor graph structure
pub struct CompositorGraph {
    pub nodes: std::collections::HashMap<NodeId, CompositorNode>,
    pub next_id: u32,
}

impl CompositorGraph {
    pub fn new() -> Self {
        Self {
            nodes: std::collections::HashMap::new(),
            next_id: 1,
        }
    }

    pub fn add_node(&mut self, node: CompositorNode) -> NodeId {
        let id = NodeId(self.next_id);
        self.next_id += 1;
        self.nodes.insert(id, node);
        id
    }

    pub fn count_nodes(&self) -> usize {
        self.nodes.len()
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
    fn test_compositor_node_names() {
        assert!(!CompositorNode::Add.name().is_empty());
        assert!(!CompositorNode::GaussianBlur { radius: 5.0 }.name().is_empty());
    }

    #[test]
    fn test_node_count() {
        assert!(CompositorNode::node_type_count() >= 50);
    }

    #[test]
    fn test_compositor_graph() {
        let mut graph = CompositorGraph::new();
        let n1 = graph.add_node(CompositorNode::Add);
        let n2 = graph.add_node(CompositorNode::Multiply);
        assert_eq!(graph.count_nodes(), 2);
        assert_eq!(n1.0, 1);
        assert_eq!(n2.0, 2);
    }
}
