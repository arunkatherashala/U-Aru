//! Chroma and luminance keying for compositing.
//!
//! Provides color keying, difference keying, despill algorithms,
//! and edge refinement techniques for professional matte extraction.

use crate::comp_editor::{CompNode, PixelValue};
use crate::color_grading::ColorSpace;
use glam::Vec3;

/// Chroma key node for HSV-based color keying.
pub struct ChromaKeyNode {
    pub key_hue: f32,        // 0 to 1 (hue value)
    pub hue_range: f32,      // 0 to 1 (tolerance)
    pub saturation_range: f32, // 0 to 1
    pub value_range: f32,    // 0 to 1
}

impl ChromaKeyNode {
    /// Create a new chroma key node (default: green screen).
    pub fn new() -> Self {
        Self {
            key_hue: 1.0 / 3.0, // Green
            hue_range: 0.1,
            saturation_range: 0.2,
            value_range: 0.2,
        }
    }

    /// Set for a blue screen key.
    pub fn blue_screen(&mut self) {
        self.key_hue = 2.0 / 3.0; // Blue
    }
}

impl CompNode for ChromaKeyNode {
    fn node_type(&self) -> &str {
        "ChromaKey"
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
            let rgb = Vec3::new(pixel.r, pixel.g, pixel.b);
            let hsv = ColorSpace::rgb_to_hsv(rgb);

            // Check hue distance (circular)
            let hue_dist = (hsv.x - self.key_hue).abs().min(1.0 - (hsv.x - self.key_hue).abs());

            // Check saturation: should be high for key color
            let sat_match = hsv.y >= (1.0 - self.saturation_range);

            // Check value: should be high for key color
            let val_match = hsv.z >= (1.0 - self.value_range);

            let hue_match = hue_dist < self.hue_range;

            // All must match for a key
            let alpha = if hue_match && sat_match && val_match {
                0.0 // Keyed out (transparent)
            } else {
                1.0 // Kept (opaque)
            };

            result.push(PixelValue::new(pixel.r, pixel.g, pixel.b, alpha));
        }

        vec![result]
    }

    fn clone_box(&self) -> Box<dyn CompNode> {
        Box::new(ChromaKeyNode {
            key_hue: self.key_hue,
            hue_range: self.hue_range,
            saturation_range: self.saturation_range,
            value_range: self.value_range,
        })
    }
}

impl Default for ChromaKeyNode {
    fn default() -> Self {
        Self::new()
    }
}

/// Luminance key node for brightness-based keying.
pub struct LuminanceKeyNode {
    pub threshold: f32,     // 0 to 1
    pub softness: f32,      // 0 to 1 (feather)
}

impl LuminanceKeyNode {
    pub fn new() -> Self {
        Self {
            threshold: 0.5,
            softness: 0.1,
        }
    }
}

impl CompNode for LuminanceKeyNode {
    fn node_type(&self) -> &str {
        "LuminanceKey"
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
            // Calculate luminance
            let lum = pixel.r * 0.299 + pixel.g * 0.587 + pixel.b * 0.114;

            // Soft threshold with softness range
            let lower = (self.threshold - self.softness).max(0.0);
            let upper = (self.threshold + self.softness).min(1.0);

            let alpha = if lum < lower {
                0.0
            } else if lum > upper {
                1.0
            } else {
                (lum - lower) / (upper - lower)
            };

            result.push(PixelValue::new(pixel.r, pixel.g, pixel.b, alpha));
        }

        vec![result]
    }

    fn clone_box(&self) -> Box<dyn CompNode> {
        Box::new(LuminanceKeyNode {
            threshold: self.threshold,
            softness: self.softness,
        })
    }
}

impl Default for LuminanceKeyNode {
    fn default() -> Self {
        Self::new()
    }
}

/// Despill algorithm to remove color fringing from keyed edges.
pub struct DespillNode {
    pub despill_strength: f32, // 0 to 1
}

impl DespillNode {
    pub fn new() -> Self {
        Self {
            despill_strength: 0.5,
        }
    }
}

impl CompNode for DespillNode {
    fn node_type(&self) -> &str {
        "Despill"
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
            let mut rgb = Vec3::new(pixel.r, pixel.g, pixel.b);

            // Find the dominant green (spill) channel
            let max_channel = rgb.x.max(rgb.y).max(rgb.z);
            if max_channel > 0.0 {
                // Reduce the dominant channel (spill) based on others
                if rgb.y > rgb.x && rgb.y > rgb.z {
                    // Green is dominant, reduce it
                    rgb.y = rgb.y * (1.0 - self.despill_strength)
                        + ((rgb.x + rgb.z) / 2.0) * self.despill_strength;
                } else if rgb.x > rgb.y && rgb.x > rgb.z {
                    // Red is dominant, reduce it
                    rgb.x = rgb.x * (1.0 - self.despill_strength)
                        + ((rgb.y + rgb.z) / 2.0) * self.despill_strength;
                } else {
                    // Blue is dominant, reduce it
                    rgb.z = rgb.z * (1.0 - self.despill_strength)
                        + ((rgb.x + rgb.y) / 2.0) * self.despill_strength;
                }
            }

            result.push(PixelValue::new(rgb.x, rgb.y, rgb.z, pixel.a));
        }

        vec![result]
    }

    fn clone_box(&self) -> Box<dyn CompNode> {
        Box::new(DespillNode {
            despill_strength: self.despill_strength,
        })
    }
}

impl Default for DespillNode {
    fn default() -> Self {
        Self::new()
    }
}

/// Matte operation: erode or dilate the alpha channel.
pub struct MatteMorphNode {
    pub operation: MatteMorphOp,
    pub strength: f32, // 0 to 1
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatteMorphOp {
    Erode,
    Dilate,
}

impl MatteMorphNode {
    pub fn new() -> Self {
        Self {
            operation: MatteMorphOp::Erode,
            strength: 0.1,
        }
    }
}

impl CompNode for MatteMorphNode {
    fn node_type(&self) -> &str {
        "MatteMorph"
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
            let new_alpha = match self.operation {
                MatteMorphOp::Erode => {
                    // Reduce alpha (shrink the matte)
                    (pixel.a - self.strength).max(0.0)
                }
                MatteMorphOp::Dilate => {
                    // Increase alpha (grow the matte)
                    (pixel.a + self.strength).min(1.0)
                }
            };

            result.push(PixelValue::new(pixel.r, pixel.g, pixel.b, new_alpha));
        }

        vec![result]
    }

    fn clone_box(&self) -> Box<dyn CompNode> {
        Box::new(MatteMorphNode {
            operation: self.operation,
            strength: self.strength,
        })
    }
}

impl Default for MatteMorphNode {
    fn default() -> Self {
        Self::new()
    }
}

/// Edge refinement node with feather/blur support.
pub struct EdgeRefineNode {
    pub feather: f32, // 0 to 1
}

impl EdgeRefineNode {
    pub fn new() -> Self {
        Self { feather: 0.0 }
    }
}

impl CompNode for EdgeRefineNode {
    fn node_type(&self) -> &str {
        "EdgeRefine"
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

        // Simple feathering by reducing alpha at edges
        let mut result = vec![];
        for pixel in &inputs[0] {
            if self.feather > 0.0 {
                // Simple soft alpha falloff
                let edge_factor = if pixel.a < self.feather {
                    pixel.a / self.feather
                } else if pixel.a > (1.0 - self.feather) {
                    (1.0 - pixel.a) / self.feather
                } else {
                    1.0
                };

                let new_alpha = pixel.a * edge_factor.sqrt();
                result.push(PixelValue::new(pixel.r, pixel.g, pixel.b, new_alpha));
            } else {
                result.push(*pixel);
            }
        }

        vec![result]
    }

    fn clone_box(&self) -> Box<dyn CompNode> {
        Box::new(EdgeRefineNode {
            feather: self.feather,
        })
    }
}

impl Default for EdgeRefineNode {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_chroma_key_node() {
        let mut node = ChromaKeyNode::new();
        let green_pixel = PixelValue::new(0.0, 1.0, 0.0, 1.0);

        let result = node.evaluate(&[vec![green_pixel]]);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].len(), 1);
        assert!(result[0][0].a < 0.5); // Green should be keyed out
    }

    #[test]
    fn test_chroma_key_blue_screen() {
        let mut node = ChromaKeyNode::new();
        node.blue_screen();

        let blue_pixel = PixelValue::new(0.0, 0.0, 1.0, 1.0);
        let result = node.evaluate(&[vec![blue_pixel]]);
        assert!(result[0][0].a < 0.5);
    }

    #[test]
    fn test_luminance_key_node() {
        let mut node = LuminanceKeyNode::new();
        let bright_pixel = PixelValue::new(1.0, 1.0, 1.0, 1.0);

        let result = node.evaluate(&[vec![bright_pixel]]);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].len(), 1);
        assert!(result[0][0].a > 0.5);
    }

    #[test]
    fn test_luminance_key_dark() {
        let mut node = LuminanceKeyNode::new();
        let dark_pixel = PixelValue::new(0.0, 0.0, 0.0, 1.0);

        let result = node.evaluate(&[vec![dark_pixel]]);
        assert!(result[0][0].a < 0.5);
    }

    #[test]
    fn test_despill_node() {
        let mut node = DespillNode::new();
        let green_pixel = PixelValue::new(0.1, 0.9, 0.1, 1.0);

        let result = node.evaluate(&[vec![green_pixel]]);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].len(), 1);
        // Green should be reduced
        assert!(result[0][0].g < green_pixel.g);
    }

    #[test]
    fn test_matte_morph_erode() {
        let mut node = MatteMorphNode::new();
        node.operation = MatteMorphOp::Erode;

        let pixel = PixelValue::new(1.0, 1.0, 1.0, 0.8);
        let result = node.evaluate(&[vec![pixel]]);
        assert!(result[0][0].a < pixel.a);
    }

    #[test]
    fn test_matte_morph_dilate() {
        let mut node = MatteMorphNode::new();
        node.operation = MatteMorphOp::Dilate;

        let pixel = PixelValue::new(1.0, 1.0, 1.0, 0.2);
        let result = node.evaluate(&[vec![pixel]]);
        assert!(result[0][0].a > pixel.a);
    }

    #[test]
    fn test_edge_refine_node() {
        let mut node = EdgeRefineNode::new();
        node.feather = 0.1;

        let pixel = PixelValue::new(1.0, 1.0, 1.0, 0.05);
        let result = node.evaluate(&[vec![pixel]]);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].len(), 1);
    }

    #[test]
    fn test_chroma_key_node_type() {
        let node = ChromaKeyNode::new();
        assert_eq!(node.node_type(), "ChromaKey");
        assert_eq!(node.input_count(), 1);
        assert_eq!(node.output_count(), 1);
    }

    #[test]
    fn test_luminance_key_node_type() {
        let node = LuminanceKeyNode::new();
        assert_eq!(node.node_type(), "LuminanceKey");
    }

    #[test]
    fn test_despill_node_type() {
        let node = DespillNode::new();
        assert_eq!(node.node_type(), "Despill");
    }

    #[test]
    fn test_matte_morph_node_type() {
        let node = MatteMorphNode::new();
        assert_eq!(node.node_type(), "MatteMorph");
    }

    #[test]
    fn test_edge_refine_node_type() {
        let node = EdgeRefineNode::new();
        assert_eq!(node.node_type(), "EdgeRefine");
    }

    #[test]
    fn test_chroma_key_cloning() {
        let node = ChromaKeyNode::new();
        let cloned = node.clone_box();
        assert_eq!(cloned.node_type(), "ChromaKey");
    }

    #[test]
    fn test_luminance_key_softness() {
        let mut node = LuminanceKeyNode::new();
        node.threshold = 0.5;
        node.softness = 0.2;

        // Test value just below threshold
        let pixel = PixelValue::new(0.35, 0.35, 0.35, 1.0);
        let result = node.evaluate(&[vec![pixel]]);
        assert!(result[0][0].a > 0.0 && result[0][0].a < 1.0);
    }

    #[test]
    fn test_matte_morph_clipping() {
        let mut node = MatteMorphNode::new();
        node.operation = MatteMorphOp::Dilate;
        node.strength = 0.5;

        let pixel = PixelValue::new(1.0, 1.0, 1.0, 0.8);
        let result = node.evaluate(&[vec![pixel]]);
        assert!(result[0][0].a <= 1.0);
    }
}
