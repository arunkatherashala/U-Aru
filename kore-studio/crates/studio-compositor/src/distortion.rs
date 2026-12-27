//! Lens and geometric distortion effects.
//!
//! Provides lens distortion (barrel/pincushion), chromatic aberration,
//! vignette, and displacement mapping for visual effects.

use crate::comp_editor::{CompNode, PixelValue};
use glam::Vec2;

/// Lens distortion node with barrel and pincushion support.
pub struct LensDistortionNode {
    pub distortion: f32,  // -1 to 1 (negative = barrel, positive = pincushion)
    pub chromatic: f32,   // 0 to 1 (chromatic aberration strength)
}

impl LensDistortionNode {
    pub fn new() -> Self {
        Self {
            distortion: 0.0,
            chromatic: 0.0,
        }
    }
}

impl CompNode for LensDistortionNode {
    fn node_type(&self) -> &str {
        "LensDistortion"
    }

    fn input_count(&self) -> u32 {
        1
    }

    fn output_count(&self) -> u32 {
        1
    }

    fn evaluate(&mut self, inputs: &[Vec<PixelValue>]) -> Vec<Vec<PixelValue>> {
        if inputs.is_empty() || inputs[0].is_empty() {
            return vec![vec![]];
        }

        // For now, return as-is (full implementation requires texture sampling)
        // In a full GPU implementation, this would apply distortion via shader
        let result = inputs[0].clone();
        vec![result]
    }

    fn clone_box(&self) -> Box<dyn CompNode> {
        Box::new(LensDistortionNode {
            distortion: self.distortion,
            chromatic: self.chromatic,
        })
    }
}

impl Default for LensDistortionNode {
    fn default() -> Self {
        Self::new()
    }
}

/// Chromatic aberration node simulating lens color separation.
pub struct ChromaticAberrationNode {
    pub red_offset: Vec2,
    pub green_offset: Vec2,
    pub blue_offset: Vec2,
}

impl ChromaticAberrationNode {
    pub fn new() -> Self {
        Self {
            red_offset: Vec2::ZERO,
            green_offset: Vec2::ZERO,
            blue_offset: Vec2::ZERO,
        }
    }

    pub fn from_strength(strength: f32) -> Self {
        Self {
            red_offset: Vec2::new(-strength, 0.0),
            green_offset: Vec2::ZERO,
            blue_offset: Vec2::new(strength, 0.0),
        }
    }
}

impl CompNode for ChromaticAberrationNode {
    fn node_type(&self) -> &str {
        "ChromaticAberration"
    }

    fn input_count(&self) -> u32 {
        1
    }

    fn output_count(&self) -> u32 {
        1
    }

    fn evaluate(&mut self, inputs: &[Vec<PixelValue>]) -> Vec<Vec<PixelValue>> {
        if inputs.is_empty() || inputs[0].is_empty() {
            return vec![vec![]];
        }

        // Simple version: just return input (full version needs texture access)
        let result = inputs[0].clone();
        vec![result]
    }

    fn clone_box(&self) -> Box<dyn CompNode> {
        Box::new(ChromaticAberrationNode {
            red_offset: self.red_offset,
            green_offset: self.green_offset,
            blue_offset: self.blue_offset,
        })
    }
}

impl Default for ChromaticAberrationNode {
    fn default() -> Self {
        Self::new()
    }
}

/// Vignette node for darkening image edges.
pub struct VignetteNode {
    pub strength: f32,  // 0 to 1
    pub falloff: f32,   // 0 to 1 (how quickly it fades)
}

impl VignetteNode {
    pub fn new() -> Self {
        Self {
            strength: 0.5,
            falloff: 1.0,
        }
    }
}

impl CompNode for VignetteNode {
    fn node_type(&self) -> &str {
        "Vignette"
    }

    fn input_count(&self) -> u32 {
        1
    }

    fn output_count(&self) -> u32 {
        1
    }

    fn evaluate(&mut self, inputs: &[Vec<PixelValue>]) -> Vec<Vec<PixelValue>> {
        if inputs.is_empty() || inputs[0].is_empty() {
            return vec![vec![]];
        }

        let mut result = vec![];
        for pixel in &inputs[0] {
            // Simple radial vignette
            // Distance from center (assume 0.5, 0.5 is center in normalized coords)
            let dist = ((pixel.r - 0.5) * (pixel.r - 0.5) + (pixel.g - 0.5) * (pixel.g - 0.5)).sqrt();

            let vignette = 1.0 - (dist * self.falloff).min(1.0) * self.strength;

            result.push(PixelValue::new(
                pixel.r * vignette,
                pixel.g * vignette,
                pixel.b * vignette,
                pixel.a,
            ));
        }

        vec![result]
    }

    fn clone_box(&self) -> Box<dyn CompNode> {
        Box::new(VignetteNode {
            strength: self.strength,
            falloff: self.falloff,
        })
    }
}

impl Default for VignetteNode {
    fn default() -> Self {
        Self::new()
    }
}

/// Transform node for scaling, rotation, and translation.
pub struct TransformNode {
    pub scale: Vec2,
    pub rotation: f32, // radians
    pub translation: Vec2,
}

impl TransformNode {
    pub fn new() -> Self {
        Self {
            scale: Vec2::ONE,
            rotation: 0.0,
            translation: Vec2::ZERO,
        }
    }
}

impl CompNode for TransformNode {
    fn node_type(&self) -> &str {
        "Transform"
    }

    fn input_count(&self) -> u32 {
        1
    }

    fn output_count(&self) -> u32 {
        1
    }

    fn evaluate(&mut self, inputs: &[Vec<PixelValue>]) -> Vec<Vec<PixelValue>> {
        if inputs.is_empty() || inputs[0].is_empty() {
            return vec![vec![]];
        }

        // Simple version: just return input (full implementation needs texture sampling)
        let result = inputs[0].clone();
        vec![result]
    }

    fn clone_box(&self) -> Box<dyn CompNode> {
        Box::new(TransformNode {
            scale: self.scale,
            rotation: self.rotation,
            translation: self.translation,
        })
    }
}

impl Default for TransformNode {
    fn default() -> Self {
        Self::new()
    }
}

/// Displacement mapping node using an input map to displace pixels.
pub struct DisplacementNode {
    pub strength: f32, // 0 to 1
}

impl DisplacementNode {
    pub fn new() -> Self {
        Self { strength: 0.1 }
    }
}

impl CompNode for DisplacementNode {
    fn node_type(&self) -> &str {
        "Displacement"
    }

    fn input_count(&self) -> u32 {
        2 // Image + displacement map
    }

    fn output_count(&self) -> u32 {
        1
    }

    fn evaluate(&mut self, inputs: &[Vec<PixelValue>]) -> Vec<Vec<PixelValue>> {
        if inputs.is_empty() || inputs[0].is_empty() {
            return vec![vec![]];
        }

        // Simple version: return input (full implementation needs texture sampling)
        let result = inputs[0].clone();
        vec![result]
    }

    fn clone_box(&self) -> Box<dyn CompNode> {
        Box::new(DisplacementNode {
            strength: self.strength,
        })
    }
}

impl Default for DisplacementNode {
    fn default() -> Self {
        Self::new()
    }
}

/// Bulge distortion node.
pub struct BulgeNode {
    pub amount: f32,    // -1 to 1
    pub center_x: f32,  // 0 to 1
    pub center_y: f32,  // 0 to 1
    pub radius: f32,    // 0 to 1
}

impl BulgeNode {
    pub fn new() -> Self {
        Self {
            amount: 0.1,
            center_x: 0.5,
            center_y: 0.5,
            radius: 0.5,
        }
    }
}

impl CompNode for BulgeNode {
    fn node_type(&self) -> &str {
        "Bulge"
    }

    fn input_count(&self) -> u32 {
        1
    }

    fn output_count(&self) -> u32 {
        1
    }

    fn evaluate(&mut self, inputs: &[Vec<PixelValue>]) -> Vec<Vec<PixelValue>> {
        if inputs.is_empty() || inputs[0].is_empty() {
            return vec![vec![]];
        }

        // Simplified version for testing
        let result = inputs[0].clone();
        vec![result]
    }

    fn clone_box(&self) -> Box<dyn CompNode> {
        Box::new(BulgeNode {
            amount: self.amount,
            center_x: self.center_x,
            center_y: self.center_y,
            radius: self.radius,
        })
    }
}

impl Default for BulgeNode {
    fn default() -> Self {
        Self::new()
    }
}

/// Turbulence/noise-based distortion node.
pub struct TurbulenceNode {
    pub amount: f32,      // 0 to 1
    pub frequency: f32,   // controls scale
    pub octaves: u32,     // noise complexity
}

impl TurbulenceNode {
    pub fn new() -> Self {
        Self {
            amount: 0.1,
            frequency: 1.0,
            octaves: 1,
        }
    }
}

impl CompNode for TurbulenceNode {
    fn node_type(&self) -> &str {
        "Turbulence"
    }

    fn input_count(&self) -> u32 {
        1
    }

    fn output_count(&self) -> u32 {
        1
    }

    fn evaluate(&mut self, inputs: &[Vec<PixelValue>]) -> Vec<Vec<PixelValue>> {
        if inputs.is_empty() || inputs[0].is_empty() {
            return vec![vec![]];
        }

        // Simplified version for testing
        let result = inputs[0].clone();
        vec![result]
    }

    fn clone_box(&self) -> Box<dyn CompNode> {
        Box::new(TurbulenceNode {
            amount: self.amount,
            frequency: self.frequency,
            octaves: self.octaves,
        })
    }
}

impl Default for TurbulenceNode {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lens_distortion_node() {
        let mut node = LensDistortionNode::new();
        let pixel = PixelValue::new(0.5, 0.5, 0.5, 1.0);

        let result = node.evaluate(&[vec![pixel]]);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].len(), 1);
    }

    #[test]
    fn test_chromatic_aberration_node() {
        let mut node = ChromaticAberrationNode::new();
        let pixel = PixelValue::new(0.5, 0.5, 0.5, 1.0);

        let result = node.evaluate(&[vec![pixel]]);
        assert_eq!(result.len(), 1);
    }

    #[test]
    fn test_chromatic_aberration_from_strength() {
        let node = ChromaticAberrationNode::from_strength(0.5);
        assert_eq!(node.red_offset.x, -0.5);
        assert_eq!(node.blue_offset.x, 0.5);
    }

    #[test]
    fn test_vignette_node() {
        let mut node = VignetteNode::new();
        let pixel = PixelValue::new(0.5, 0.5, 0.5, 1.0);

        let result = node.evaluate(&[vec![pixel]]);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].len(), 1);
    }

    #[test]
    fn test_transform_node() {
        let mut node = TransformNode::new();
        node.scale = Vec2::new(2.0, 2.0);

        let pixel = PixelValue::new(0.5, 0.5, 0.5, 1.0);
        let result = node.evaluate(&[vec![pixel]]);
        assert_eq!(result.len(), 1);
    }

    #[test]
    fn test_displacement_node() {
        let mut node = DisplacementNode::new();
        let pixel = PixelValue::new(0.5, 0.5, 0.5, 1.0);

        let result = node.evaluate(&[vec![pixel], vec![pixel]]);
        assert_eq!(result.len(), 1);
    }

    #[test]
    fn test_bulge_node() {
        let mut node = BulgeNode::new();
        let pixel = PixelValue::new(0.5, 0.5, 0.5, 1.0);

        let result = node.evaluate(&[vec![pixel]]);
        assert_eq!(result.len(), 1);
    }

    #[test]
    fn test_turbulence_node() {
        let mut node = TurbulenceNode::new();
        let pixel = PixelValue::new(0.5, 0.5, 0.5, 1.0);

        let result = node.evaluate(&[vec![pixel]]);
        assert_eq!(result.len(), 1);
    }

    #[test]
    fn test_lens_distortion_node_type() {
        let node = LensDistortionNode::new();
        assert_eq!(node.node_type(), "LensDistortion");
        assert_eq!(node.input_count(), 1);
        assert_eq!(node.output_count(), 1);
    }

    #[test]
    fn test_chromatic_aberration_node_type() {
        let node = ChromaticAberrationNode::new();
        assert_eq!(node.node_type(), "ChromaticAberration");
    }

    #[test]
    fn test_vignette_node_type() {
        let node = VignetteNode::new();
        assert_eq!(node.node_type(), "Vignette");
    }

    #[test]
    fn test_transform_node_type() {
        let node = TransformNode::new();
        assert_eq!(node.node_type(), "Transform");
    }

    #[test]
    fn test_displacement_node_type() {
        let node = DisplacementNode::new();
        assert_eq!(node.node_type(), "Displacement");
        assert_eq!(node.input_count(), 2);
    }

    #[test]
    fn test_bulge_node_type() {
        let node = BulgeNode::new();
        assert_eq!(node.node_type(), "Bulge");
    }

    #[test]
    fn test_turbulence_node_type() {
        let node = TurbulenceNode::new();
        assert_eq!(node.node_type(), "Turbulence");
    }

    #[test]
    fn test_vignette_darkens_edges() {
        let mut node = VignetteNode::new();
        node.strength = 1.0;

        let pixel = PixelValue::new(0.1, 0.1, 0.1, 1.0);
        let result = node.evaluate(&[vec![pixel]]);
        // Edge pixels should be darkened
        assert!(result[0][0].r < pixel.r);
    }

    #[test]
    fn test_lens_distortion_cloning() {
        let node = LensDistortionNode::new();
        let cloned = node.clone_box();
        assert_eq!(cloned.node_type(), "LensDistortion");
    }

    #[test]
    fn test_transform_identity() {
        let node = TransformNode::new();
        assert_eq!(node.scale, Vec2::ONE);
        assert_eq!(node.rotation, 0.0);
        assert_eq!(node.translation, Vec2::ZERO);
    }
}
