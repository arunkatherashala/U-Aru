use glam::Vec3;
use std::collections::HashMap;

/// Blending mode for animation layers
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BlendMode {
    Additive,
    Multiplicative,
    Override,
    Custom(f32),
}

/// Animation frame containing pose data
#[derive(Clone, Debug)]
pub struct AnimationFrame {
    pub bone_positions: HashMap<String, Vec3>,
    pub bone_rotations: HashMap<String, [f32; 4]>,
    pub timestamp: f32,
}

impl AnimationFrame {
    pub fn new(timestamp: f32) -> Self {
        Self {
            bone_positions: HashMap::new(),
            bone_rotations: HashMap::new(),
            timestamp,
        }
    }

    pub fn set_bone_position(&mut self, bone_name: String, position: Vec3) {
        self.bone_positions.insert(bone_name, position);
    }

    pub fn set_bone_rotation(&mut self, bone_name: String, rotation: [f32; 4]) {
        self.bone_rotations.insert(bone_name, rotation);
    }

    pub fn get_bone_position(&self, bone_name: &str) -> Option<Vec3> {
        self.bone_positions.get(bone_name).copied()
    }

    pub fn get_bone_rotation(&self, bone_name: &str) -> Option<[f32; 4]> {
        self.bone_rotations.get(bone_name).copied()
    }

    /// Non-destructive: creates a new frame with blended data
    pub fn blend_with(&self, other: &AnimationFrame, factor: f32) -> AnimationFrame {
        let mut result = AnimationFrame::new(self.timestamp);

        // Blend positions
        for (bone_name, pos) in &self.bone_positions {
            if let Some(other_pos) = other.bone_positions.get(bone_name) {
                let blended = pos.lerp(*other_pos, factor);
                result.set_bone_position(bone_name.clone(), blended);
            } else {
                result.set_bone_position(bone_name.clone(), *pos);
            }
        }

        // Blend rotations (simple linear interpolation for now)
        for (bone_name, rot) in &self.bone_rotations {
            if let Some(other_rot) = other.bone_rotations.get(bone_name) {
                let blended = blend_quaternions(*rot, *other_rot, factor);
                result.set_bone_rotation(bone_name.clone(), blended);
            } else {
                result.set_bone_rotation(bone_name.clone(), *rot);
            }
        }

        result
    }
}

/// Animation layer with metadata
#[derive(Clone, Debug)]
pub struct AnimationLayer {
    pub name: String,
    pub frames: Vec<AnimationFrame>,
    pub weight: f32,
    pub blend_mode: BlendMode,
    pub enabled: bool,
}

impl AnimationLayer {
    pub fn new(name: String) -> Self {
        Self {
            name,
            frames: Vec::new(),
            weight: 1.0,
            blend_mode: BlendMode::Additive,
            enabled: true,
        }
    }

    pub fn with_weight(mut self, weight: f32) -> Self {
        self.weight = weight.max(0.0).min(1.0);
        self
    }

    pub fn with_blend_mode(mut self, blend_mode: BlendMode) -> Self {
        self.blend_mode = blend_mode;
        self
    }

    pub fn add_frame(&mut self, frame: AnimationFrame) {
        self.frames.push(frame);
    }

    pub fn get_frame(&self, index: usize) -> Option<&AnimationFrame> {
        self.frames.get(index)
    }

    pub fn get_frame_at_time(&self, time: f32) -> Option<&AnimationFrame> {
        self.frames.iter().find(|f| (f.timestamp - time).abs() < 0.001)
    }

    pub fn frame_count(&self) -> usize {
        self.frames.len()
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }
}

/// Animation stack managing multiple layers
pub struct AnimationStack {
    layers: Vec<AnimationLayer>,
    base_layer: Option<AnimationFrame>,
}

impl AnimationStack {
    pub fn new() -> Self {
        Self {
            layers: Vec::new(),
            base_layer: None,
        }
    }

    pub fn set_base_layer(&mut self, frame: AnimationFrame) {
        self.base_layer = Some(frame);
    }

    pub fn add_layer(&mut self, layer: AnimationLayer) {
        self.layers.push(layer);
    }

    pub fn get_layer_mut(&mut self, index: usize) -> Option<&mut AnimationLayer> {
        self.layers.get_mut(index)
    }

    pub fn get_layer(&self, index: usize) -> Option<&AnimationLayer> {
        self.layers.get(index)
    }

    pub fn layer_count(&self) -> usize {
        self.layers.len()
    }

    pub fn remove_layer(&mut self, index: usize) -> Option<AnimationLayer> {
        if index < self.layers.len() {
            Some(self.layers.remove(index))
        } else {
            None
        }
    }

    /// Non-destructive: blends all active layers at given time
    pub fn evaluate(&self, time: f32) -> AnimationFrame {
        let mut result = self.base_layer.clone().unwrap_or_else(|| AnimationFrame::new(time));

        for layer in &self.layers {
            if !layer.enabled {
                continue;
            }

            if let Some(frame) = layer.get_frame_at_time(time) {
                result = match layer.blend_mode {
                    BlendMode::Additive => {
                        add_frames(&result, frame, layer.weight)
                    }
                    BlendMode::Multiplicative => {
                        multiply_frames(&result, frame, layer.weight)
                    }
                    BlendMode::Override => {
                        blend_frames(&result, frame, layer.weight)
                    }
                    BlendMode::Custom(factor) => {
                        blend_frames(&result, frame, factor * layer.weight)
                    }
                };
            }
        }

        result
    }

    /// Non-destructive: applies a uniform weight to all layers
    pub fn apply_global_weight(&self, factor: f32) -> AnimationFrame {
        let mut result = self.base_layer.clone().unwrap_or_else(|| AnimationFrame::new(0.0));

        for layer in &self.layers {
            if !layer.enabled {
                continue;
            }

            for frame in &layer.frames {
                result = blend_frames(&result, frame, factor * layer.weight);
            }
        }

        result
    }

    /// Non-destructive: creates a new stack with interpolated layer weights
    pub fn interpolate_weights(&self, old_factor: f32, new_factor: f32, time: f32) -> AnimationFrame {
        let mut result = self.base_layer.clone().unwrap_or_else(|| AnimationFrame::new(time));

        for layer in &self.layers {
            if !layer.enabled {
                continue;
            }

            if let Some(frame) = layer.get_frame_at_time(time) {
                let weight_t = (time / 10.0).min(1.0);
                let interpolated_weight =
                    old_factor * (1.0 - weight_t) + new_factor * weight_t;
                result = blend_frames(&result, frame, interpolated_weight * layer.weight);
            }
        }

        result
    }
}

impl Default for AnimationStack {
    fn default() -> Self {
        Self::new()
    }
}

// Helper functions
fn blend_quaternions(q1: [f32; 4], q2: [f32; 4], t: f32) -> [f32; 4] {
    let t = t.max(0.0).min(1.0);
    [
        q1[0] * (1.0 - t) + q2[0] * t,
        q1[1] * (1.0 - t) + q2[1] * t,
        q1[2] * (1.0 - t) + q2[2] * t,
        q1[3] * (1.0 - t) + q2[3] * t,
    ]
}

fn add_frames(base: &AnimationFrame, overlay: &AnimationFrame, weight: f32) -> AnimationFrame {
    let mut result = AnimationFrame::new(base.timestamp);

    // Copy base positions and add overlay
    for (bone_name, pos) in &base.bone_positions {
        if let Some(overlay_pos) = overlay.get_bone_position(bone_name) {
            let added = *pos + (overlay_pos * weight);
            result.set_bone_position(bone_name.clone(), added);
        } else {
            result.set_bone_position(bone_name.clone(), *pos);
        }
    }

    // Copy base rotations and blend with overlay
    for (bone_name, rot) in &base.bone_rotations {
        if let Some(overlay_rot) = overlay.get_bone_rotation(bone_name) {
            let blended = blend_quaternions(*rot, overlay_rot, weight);
            result.set_bone_rotation(bone_name.clone(), blended);
        } else {
            result.set_bone_rotation(bone_name.clone(), *rot);
        }
    }

    result
}

fn multiply_frames(base: &AnimationFrame, overlay: &AnimationFrame, weight: f32) -> AnimationFrame {
    let mut result = AnimationFrame::new(base.timestamp);

    // Multiply positions
    for (bone_name, pos) in &base.bone_positions {
        if let Some(overlay_pos) = overlay.get_bone_position(bone_name) {
            let multiplied = *pos * (1.0 + (overlay_pos.length() - 1.0) * weight);
            result.set_bone_position(bone_name.clone(), multiplied);
        } else {
            result.set_bone_position(bone_name.clone(), *pos);
        }
    }

    // Copy rotations
    for (bone_name, rot) in &base.bone_rotations {
        result.set_bone_rotation(bone_name.clone(), *rot);
    }

    result
}

fn blend_frames(base: &AnimationFrame, overlay: &AnimationFrame, weight: f32) -> AnimationFrame {
    base.blend_with(overlay, weight)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_animation_frame_creation() {
        let frame = AnimationFrame::new(0.0);
        assert_eq!(frame.timestamp, 0.0);
        assert!(frame.bone_positions.is_empty());
        assert!(frame.bone_rotations.is_empty());
    }

    #[test]
    fn test_animation_frame_set_bone_position() {
        let mut frame = AnimationFrame::new(0.0);
        frame.set_bone_position("bone_1".to_string(), Vec3::new(1.0, 2.0, 3.0));
        assert_eq!(frame.get_bone_position("bone_1"), Some(Vec3::new(1.0, 2.0, 3.0)));
    }

    #[test]
    fn test_animation_frame_set_bone_rotation() {
        let mut frame = AnimationFrame::new(0.0);
        let rot = [0.0, 0.0, 0.0, 1.0];
        frame.set_bone_rotation("bone_1".to_string(), rot);
        assert_eq!(frame.get_bone_rotation("bone_1"), Some(rot));
    }

    #[test]
    fn test_animation_frame_blend() {
        let mut frame1 = AnimationFrame::new(0.0);
        frame1.set_bone_position("bone_1".to_string(), Vec3::new(0.0, 0.0, 0.0));

        let mut frame2 = AnimationFrame::new(0.0);
        frame2.set_bone_position("bone_1".to_string(), Vec3::new(2.0, 0.0, 0.0));

        let blended = frame1.blend_with(&frame2, 0.5);
        assert_eq!(blended.get_bone_position("bone_1"), Some(Vec3::new(1.0, 0.0, 0.0)));
    }

    #[test]
    fn test_animation_layer_creation() {
        let layer = AnimationLayer::new("walk".to_string());
        assert_eq!(layer.name, "walk");
        assert_eq!(layer.weight, 1.0);
        assert_eq!(layer.blend_mode, BlendMode::Additive);
        assert!(layer.enabled);
    }

    #[test]
    fn test_animation_layer_with_weight() {
        let layer = AnimationLayer::new("run".to_string()).with_weight(0.5);
        assert_eq!(layer.weight, 0.5);
    }

    #[test]
    fn test_animation_layer_weight_clamping() {
        let layer1 = AnimationLayer::new("test".to_string()).with_weight(2.0);
        assert_eq!(layer1.weight, 1.0);

        let layer2 = AnimationLayer::new("test".to_string()).with_weight(-1.0);
        assert_eq!(layer2.weight, 0.0);
    }

    #[test]
    fn test_animation_layer_with_blend_mode() {
        let layer = AnimationLayer::new("test".to_string()).with_blend_mode(BlendMode::Override);
        assert_eq!(layer.blend_mode, BlendMode::Override);
    }

    #[test]
    fn test_animation_layer_add_frame() {
        let mut layer = AnimationLayer::new("test".to_string());
        let frame = AnimationFrame::new(0.0);
        layer.add_frame(frame);
        assert_eq!(layer.frame_count(), 1);
    }

    #[test]
    fn test_animation_layer_get_frame() {
        let mut layer = AnimationLayer::new("test".to_string());
        let frame = AnimationFrame::new(0.0);
        layer.add_frame(frame);
        assert!(layer.get_frame(0).is_some());
        assert!(layer.get_frame(1).is_none());
    }

    #[test]
    fn test_animation_layer_get_frame_at_time() {
        let mut layer = AnimationLayer::new("test".to_string());
        let frame = AnimationFrame::new(1.0);
        layer.add_frame(frame);
        assert!(layer.get_frame_at_time(1.0).is_some());
        assert!(layer.get_frame_at_time(2.0).is_none());
    }

    #[test]
    fn test_animation_layer_set_enabled() {
        let mut layer = AnimationLayer::new("test".to_string());
        assert!(layer.enabled);
        layer.set_enabled(false);
        assert!(!layer.enabled);
    }

    #[test]
    fn test_animation_stack_creation() {
        let stack = AnimationStack::new();
        assert_eq!(stack.layer_count(), 0);
        assert!(stack.base_layer.is_none());
    }

    #[test]
    fn test_animation_stack_set_base_layer() {
        let mut stack = AnimationStack::new();
        let frame = AnimationFrame::new(0.0);
        stack.set_base_layer(frame);
        assert!(stack.base_layer.is_some());
    }

    #[test]
    fn test_animation_stack_add_layer() {
        let mut stack = AnimationStack::new();
        let layer = AnimationLayer::new("test".to_string());
        stack.add_layer(layer);
        assert_eq!(stack.layer_count(), 1);
    }

    #[test]
    fn test_animation_stack_remove_layer() {
        let mut stack = AnimationStack::new();
        let layer = AnimationLayer::new("test".to_string());
        stack.add_layer(layer);
        let removed = stack.remove_layer(0);
        assert!(removed.is_some());
        assert_eq!(stack.layer_count(), 0);
    }

    #[test]
    fn test_animation_stack_remove_layer_invalid_index() {
        let mut stack = AnimationStack::new();
        let removed = stack.remove_layer(0);
        assert!(removed.is_none());
    }

    #[test]
    fn test_animation_stack_evaluate_empty() {
        let stack = AnimationStack::new();
        let result = stack.evaluate(0.0);
        assert_eq!(result.timestamp, 0.0);
    }

    #[test]
    fn test_animation_stack_evaluate_with_base() {
        let mut stack = AnimationStack::new();
        let mut base = AnimationFrame::new(0.0);
        base.set_bone_position("bone_1".to_string(), Vec3::new(1.0, 0.0, 0.0));
        stack.set_base_layer(base);

        let result = stack.evaluate(0.0);
        assert_eq!(result.get_bone_position("bone_1"), Some(Vec3::new(1.0, 0.0, 0.0)));
    }

    #[test]
    fn test_animation_stack_evaluate_with_layer() {
        let mut stack = AnimationStack::new();
        let mut base = AnimationFrame::new(0.0);
        base.set_bone_position("bone_1".to_string(), Vec3::new(0.0, 0.0, 0.0));
        stack.set_base_layer(base);

        let mut layer = AnimationLayer::new("test".to_string()).with_weight(0.5);
        let mut frame = AnimationFrame::new(0.0);
        frame.set_bone_position("bone_1".to_string(), Vec3::new(2.0, 0.0, 0.0));
        layer.add_frame(frame);
        stack.add_layer(layer);

        let result = stack.evaluate(0.0);
        // With additive blend mode, should add the weighted values
        assert!(result.get_bone_position("bone_1").is_some());
    }

    #[test]
    fn test_animation_stack_apply_global_weight() {
        let mut stack = AnimationStack::new();
        let mut base = AnimationFrame::new(0.0);
        base.set_bone_position("bone_1".to_string(), Vec3::new(0.0, 0.0, 0.0));
        stack.set_base_layer(base);

        let result = stack.apply_global_weight(0.5);
        assert!(result.get_bone_position("bone_1").is_some());
    }

    #[test]
    fn test_animation_stack_interpolate_weights() {
        let mut stack = AnimationStack::new();
        let mut base = AnimationFrame::new(0.0);
        base.set_bone_position("bone_1".to_string(), Vec3::new(0.0, 0.0, 0.0));
        stack.set_base_layer(base);

        let result = stack.interpolate_weights(0.0, 1.0, 0.0);
        assert!(result.get_bone_position("bone_1").is_some());
    }

    #[test]
    fn test_animation_stack_disabled_layer() {
        let mut stack = AnimationStack::new();
        let mut base = AnimationFrame::new(0.0);
        base.set_bone_position("bone_1".to_string(), Vec3::new(0.0, 0.0, 0.0));
        stack.set_base_layer(base);

        let mut layer = AnimationLayer::new("test".to_string());
        layer.set_enabled(false);
        let mut frame = AnimationFrame::new(0.0);
        frame.set_bone_position("bone_1".to_string(), Vec3::new(10.0, 0.0, 0.0));
        layer.add_frame(frame);
        stack.add_layer(layer);

        let result = stack.evaluate(0.0);
        // Disabled layer shouldn't affect the result
        assert_eq!(result.get_bone_position("bone_1"), Some(Vec3::new(0.0, 0.0, 0.0)));
    }

    #[test]
    fn test_animation_stack_multiple_layers() {
        let mut stack = AnimationStack::new();

        let layer1 = AnimationLayer::new("layer1".to_string());
        stack.add_layer(layer1);

        let layer2 = AnimationLayer::new("layer2".to_string());
        stack.add_layer(layer2);

        let layer3 = AnimationLayer::new("layer3".to_string());
        stack.add_layer(layer3);

        assert_eq!(stack.layer_count(), 3);
    }

    #[test]
    fn test_blend_mode_custom() {
        let mode = BlendMode::Custom(0.75);
        assert_eq!(mode, BlendMode::Custom(0.75));
    }

    #[test]
    fn test_animation_frame_blend_zero_factor() {
        let mut frame1 = AnimationFrame::new(0.0);
        frame1.set_bone_position("bone_1".to_string(), Vec3::new(1.0, 2.0, 3.0));

        let frame2 = AnimationFrame::new(0.0);

        let blended = frame1.blend_with(&frame2, 0.0);
        assert_eq!(blended.get_bone_position("bone_1"), Some(Vec3::new(1.0, 2.0, 3.0)));
    }

    #[test]
    fn test_animation_frame_blend_full_factor() {
        let mut frame1 = AnimationFrame::new(0.0);
        frame1.set_bone_position("bone_1".to_string(), Vec3::new(1.0, 2.0, 3.0));

        let mut frame2 = AnimationFrame::new(0.0);
        frame2.set_bone_position("bone_1".to_string(), Vec3::new(4.0, 5.0, 6.0));

        let blended = frame1.blend_with(&frame2, 1.0);
        assert_eq!(blended.get_bone_position("bone_1"), Some(Vec3::new(4.0, 5.0, 6.0)));
    }
}
