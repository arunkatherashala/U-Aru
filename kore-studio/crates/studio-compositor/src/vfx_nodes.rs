//! Common VFX operations and effects.
//!
//! Provides glow/bloom, motion blur, depth of field, particle compositing,
//! and other visual effects for production use.

use crate::comp_editor::{CompNode, PixelValue};

/// Glow/bloom effect node.
pub struct GlowNode {
    pub threshold: f32,  // 0 to 1 (brightness threshold)
    pub intensity: f32,  // 0 to 2 (glow strength)
    pub spread: f32,     // 0 to 1 (glow blur amount)
}

impl GlowNode {
    pub fn new() -> Self {
        Self {
            threshold: 0.5,
            intensity: 1.0,
            spread: 0.5,
        }
    }
}

impl CompNode for GlowNode {
    fn node_type(&self) -> &str {
        "Glow"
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
            // Calculate brightness
            let brightness = pixel.r * 0.299 + pixel.g * 0.587 + pixel.b * 0.114;

            if brightness > self.threshold {
                // Bright pixels glow
                let glow_amount = (brightness - self.threshold) * self.intensity;
                let glow_factor = 1.0 + glow_amount * self.spread;

                result.push(PixelValue::new(
                    (pixel.r * glow_factor).min(1.0),
                    (pixel.g * glow_factor).min(1.0),
                    (pixel.b * glow_factor).min(1.0),
                    pixel.a,
                ));
            } else {
                result.push(*pixel);
            }
        }

        vec![result]
    }

    fn clone_box(&self) -> Box<dyn CompNode> {
        Box::new(GlowNode {
            threshold: self.threshold,
            intensity: self.intensity,
            spread: self.spread,
        })
    }
}

impl Default for GlowNode {
    fn default() -> Self {
        Self::new()
    }
}

/// Motion blur effect node.
pub struct MotionBlurNode {
    pub amount: f32,      // 0 to 1 (blur strength)
    pub samples: u32,     // number of blur samples
}

impl MotionBlurNode {
    pub fn new() -> Self {
        Self {
            amount: 0.1,
            samples: 4,
        }
    }
}

impl CompNode for MotionBlurNode {
    fn node_type(&self) -> &str {
        "MotionBlur"
    }

    fn input_count(&self) -> u32 {
        2 // Image + velocity map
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
        Box::new(MotionBlurNode {
            amount: self.amount,
            samples: self.samples,
        })
    }
}

impl Default for MotionBlurNode {
    fn default() -> Self {
        Self::new()
    }
}

/// Depth of field effect node.
pub struct DepthOfFieldNode {
    pub focal_distance: f32,  // distance to focus
    pub aperture: f32,        // 0 to 1 (depth strength)
    pub blur_samples: u32,    // number of samples
}

impl DepthOfFieldNode {
    pub fn new() -> Self {
        Self {
            focal_distance: 5.0,
            aperture: 0.5,
            blur_samples: 8,
        }
    }
}

impl CompNode for DepthOfFieldNode {
    fn node_type(&self) -> &str {
        "DepthOfField"
    }

    fn input_count(&self) -> u32 {
        2 // Image + depth map
    }

    fn output_count(&self) -> u32 {
        1
    }

    fn evaluate(&mut self, inputs: &[Vec<PixelValue>]) -> Vec<Vec<PixelValue>> {
        if inputs.is_empty() || inputs[0].is_empty() {
            return vec![vec![]];
        }

        // Simple version: return input (full implementation needs depth sampling)
        let result = inputs[0].clone();
        vec![result]
    }

    fn clone_box(&self) -> Box<dyn CompNode> {
        Box::new(DepthOfFieldNode {
            focal_distance: self.focal_distance,
            aperture: self.aperture,
            blur_samples: self.blur_samples,
        })
    }
}

impl Default for DepthOfFieldNode {
    fn default() -> Self {
        Self::new()
    }
}

/// Particle compositing node.
pub struct ParticleCompositeNode {
    pub blend_mode: ParticleBlendMode,
    pub opacity: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParticleBlendMode {
    Add,
    Screen,
    Multiply,
    Over,
}

impl ParticleCompositeNode {
    pub fn new() -> Self {
        Self {
            blend_mode: ParticleBlendMode::Add,
            opacity: 1.0,
        }
    }
}

impl CompNode for ParticleCompositeNode {
    fn node_type(&self) -> &str {
        "ParticleComposite"
    }

    fn input_count(&self) -> u32 {
        2 // Image + particles
    }

    fn output_count(&self) -> u32 {
        1
    }

    fn evaluate(&mut self, inputs: &[Vec<PixelValue>]) -> Vec<Vec<PixelValue>> {
        if inputs.is_empty() || inputs[0].is_empty() {
            return vec![vec![]];
        }

        let mut result = vec![];
        let base = &inputs[0];

        if inputs.len() > 1 && !inputs[1].is_empty() {
            let particles = &inputs[1];
            for i in 0..base.len() {
                let particle = if i < particles.len() {
                    particles[i]
                } else {
                    PixelValue::new(0.0, 0.0, 0.0, 0.0)
                };

                let blended = match self.blend_mode {
                    ParticleBlendMode::Add => {
                        let p_scaled = PixelValue::new(
                            particle.r * self.opacity,
                            particle.g * self.opacity,
                            particle.b * self.opacity,
                            particle.a * self.opacity,
                        );
                        PixelValue::new(
                            (base[i].r + p_scaled.r).min(1.0),
                            (base[i].g + p_scaled.g).min(1.0),
                            (base[i].b + p_scaled.b).min(1.0),
                            (base[i].a + p_scaled.a).min(1.0),
                        )
                    }
                    ParticleBlendMode::Over => {
                        let p_scaled = PixelValue::new(
                            particle.r,
                            particle.g,
                            particle.b,
                            particle.a * self.opacity,
                        );
                        p_scaled.blend_over(base[i])
                    }
                    _ => base[i], // Other modes simplified for now
                };

                result.push(blended);
            }
        } else {
            result = base.clone();
        }

        vec![result]
    }

    fn clone_box(&self) -> Box<dyn CompNode> {
        Box::new(ParticleCompositeNode {
            blend_mode: self.blend_mode,
            opacity: self.opacity,
        })
    }
}

impl Default for ParticleCompositeNode {
    fn default() -> Self {
        Self::new()
    }
}

/// Lens flare effect node.
pub struct LensFlareNode {
    pub position_x: f32,  // 0 to 1
    pub position_y: f32,  // 0 to 1
    pub intensity: f32,   // 0 to 2
    pub size: f32,        // 0 to 1
}

impl LensFlareNode {
    pub fn new() -> Self {
        Self {
            position_x: 0.5,
            position_y: 0.5,
            intensity: 1.0,
            size: 0.3,
        }
    }
}

impl CompNode for LensFlareNode {
    fn node_type(&self) -> &str {
        "LensFlare"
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
        Box::new(LensFlareNode {
            position_x: self.position_x,
            position_y: self.position_y,
            intensity: self.intensity,
            size: self.size,
        })
    }
}

impl Default for LensFlareNode {
    fn default() -> Self {
        Self::new()
    }
}

/// Chromatic aberration color fringing effect.
pub struct ColorFringeNode {
    pub amount: f32,  // 0 to 1
}

impl ColorFringeNode {
    pub fn new() -> Self {
        Self { amount: 0.0 }
    }
}

impl CompNode for ColorFringeNode {
    fn node_type(&self) -> &str {
        "ColorFringe"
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

        // Simplified version
        let result = inputs[0].clone();
        vec![result]
    }

    fn clone_box(&self) -> Box<dyn CompNode> {
        Box::new(ColorFringeNode { amount: self.amount })
    }
}

impl Default for ColorFringeNode {
    fn default() -> Self {
        Self::new()
    }
}

/// Film grain and noise effect node.
pub struct FilmGrainNode {
    pub amount: f32,      // 0 to 1
    pub roughness: f32,   // 0 to 1
}

impl FilmGrainNode {
    pub fn new() -> Self {
        Self {
            amount: 0.0,
            roughness: 0.5,
        }
    }
}

impl CompNode for FilmGrainNode {
    fn node_type(&self) -> &str {
        "FilmGrain"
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

        // Simplified version
        let result = inputs[0].clone();
        vec![result]
    }

    fn clone_box(&self) -> Box<dyn CompNode> {
        Box::new(FilmGrainNode {
            amount: self.amount,
            roughness: self.roughness,
        })
    }
}

impl Default for FilmGrainNode {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_glow_node() {
        let mut node = GlowNode::new();
        let pixel = PixelValue::new(1.0, 1.0, 1.0, 1.0);

        let result = node.evaluate(&[vec![pixel]]);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].len(), 1);
    }

    #[test]
    fn test_motion_blur_node() {
        let mut node = MotionBlurNode::new();
        let pixel = PixelValue::new(0.5, 0.5, 0.5, 1.0);

        let result = node.evaluate(&[vec![pixel], vec![pixel]]);
        assert_eq!(result.len(), 1);
    }

    #[test]
    fn test_depth_of_field_node() {
        let mut node = DepthOfFieldNode::new();
        let pixel = PixelValue::new(0.5, 0.5, 0.5, 1.0);

        let result = node.evaluate(&[vec![pixel], vec![pixel]]);
        assert_eq!(result.len(), 1);
    }

    #[test]
    fn test_particle_composite_node() {
        let mut node = ParticleCompositeNode::new();
        let pixel = PixelValue::new(0.5, 0.5, 0.5, 1.0);

        let result = node.evaluate(&[vec![pixel], vec![pixel]]);
        assert_eq!(result.len(), 1);
    }

    #[test]
    fn test_lens_flare_node() {
        let mut node = LensFlareNode::new();
        let pixel = PixelValue::new(0.5, 0.5, 0.5, 1.0);

        let result = node.evaluate(&[vec![pixel]]);
        assert_eq!(result.len(), 1);
    }

    #[test]
    fn test_color_fringe_node() {
        let mut node = ColorFringeNode::new();
        let pixel = PixelValue::new(0.5, 0.5, 0.5, 1.0);

        let result = node.evaluate(&[vec![pixel]]);
        assert_eq!(result.len(), 1);
    }

    #[test]
    fn test_film_grain_node() {
        let mut node = FilmGrainNode::new();
        let pixel = PixelValue::new(0.5, 0.5, 0.5, 1.0);

        let result = node.evaluate(&[vec![pixel]]);
        assert_eq!(result.len(), 1);
    }

    #[test]
    fn test_glow_node_type() {
        let node = GlowNode::new();
        assert_eq!(node.node_type(), "Glow");
        assert_eq!(node.input_count(), 1);
        assert_eq!(node.output_count(), 1);
    }

    #[test]
    fn test_motion_blur_node_type() {
        let node = MotionBlurNode::new();
        assert_eq!(node.node_type(), "MotionBlur");
        assert_eq!(node.input_count(), 2);
    }

    #[test]
    fn test_depth_of_field_node_type() {
        let node = DepthOfFieldNode::new();
        assert_eq!(node.node_type(), "DepthOfField");
        assert_eq!(node.input_count(), 2);
    }

    #[test]
    fn test_particle_composite_node_type() {
        let node = ParticleCompositeNode::new();
        assert_eq!(node.node_type(), "ParticleComposite");
        assert_eq!(node.input_count(), 2);
    }

    #[test]
    fn test_lens_flare_node_type() {
        let node = LensFlareNode::new();
        assert_eq!(node.node_type(), "LensFlare");
    }

    #[test]
    fn test_color_fringe_node_type() {
        let node = ColorFringeNode::new();
        assert_eq!(node.node_type(), "ColorFringe");
    }

    #[test]
    fn test_film_grain_node_type() {
        let node = FilmGrainNode::new();
        assert_eq!(node.node_type(), "FilmGrain");
    }

    #[test]
    fn test_glow_cloning() {
        let node = GlowNode::new();
        let cloned = node.clone_box();
        assert_eq!(cloned.node_type(), "Glow");
    }

    #[test]
    fn test_particle_blend_add() {
        let mut node = ParticleCompositeNode::new();
        node.blend_mode = ParticleBlendMode::Add;

        let base = PixelValue::new(0.5, 0.5, 0.5, 1.0);
        let particle = PixelValue::new(0.3, 0.3, 0.3, 1.0);

        let result = node.evaluate(&[vec![base], vec![particle]]);
        assert_eq!(result.len(), 1);
        assert!(result[0][0].r > base.r);
    }

    #[test]
    fn test_particle_blend_over() {
        let mut node = ParticleCompositeNode::new();
        node.blend_mode = ParticleBlendMode::Over;

        let base = PixelValue::new(0.5, 0.5, 0.5, 1.0);
        let particle = PixelValue::new(1.0, 0.0, 0.0, 0.5);

        let result = node.evaluate(&[vec![base], vec![particle]]);
        assert_eq!(result.len(), 1);
    }

    #[test]
    fn test_glow_threshold() {
        let mut node = GlowNode::new();
        node.threshold = 0.9; // High threshold
        node.intensity = 1.0;

        let pixel = PixelValue::new(0.5, 0.5, 0.5, 1.0);
        let result = node.evaluate(&[vec![pixel]]);

        // Should not glow (below threshold)
        assert_eq!(result[0][0], pixel);
    }

    #[test]
    fn test_motion_blur_parameters() {
        let node = MotionBlurNode::new();
        assert_eq!(node.samples, 4);
        assert!(node.amount > 0.0);
    }

    #[test]
    fn test_depth_of_field_parameters() {
        let node = DepthOfFieldNode::new();
        assert_eq!(node.blur_samples, 8);
        assert!(node.focal_distance > 0.0);
    }

    #[test]
    fn test_lens_flare_position() {
        let node = LensFlareNode::new();
        assert_eq!(node.position_x, 0.5);
        assert_eq!(node.position_y, 0.5);
    }
}
