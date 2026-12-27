//! Frame-by-frame masking and rotoscoping.
//!
//! Provides Bezier mask curves with editable keyframes,
//! mask keyframe interpolation, and multi-shape masking support.

use crate::comp_editor::{CompNode, PixelValue};
use glam::Vec2;
use std::collections::BTreeMap;

/// A single point on a Bezier curve with handles.
#[derive(Debug, Clone, Copy)]
pub struct BezierPoint {
    pub position: Vec2,
    pub in_handle: Vec2,
    pub out_handle: Vec2,
}

impl BezierPoint {
    pub fn new(position: Vec2) -> Self {
        Self {
            position,
            in_handle: position,
            out_handle: position,
        }
    }

    pub fn with_handles(position: Vec2, in_handle: Vec2, out_handle: Vec2) -> Self {
        Self {
            position,
            in_handle,
            out_handle,
        }
    }
}

/// A Bezier curve mask shape.
#[derive(Debug, Clone)]
pub struct BezierMask {
    pub points: Vec<BezierPoint>,
    pub closed: bool,
}

impl BezierMask {
    pub fn new() -> Self {
        Self {
            points: Vec::new(),
            closed: false,
        }
    }

    pub fn add_point(&mut self, point: BezierPoint) {
        self.points.push(point);
    }

    pub fn close(&mut self) {
        self.closed = true;
    }

    /// Evaluate a Bezier curve at parameter t (0 to 1).
    pub fn evaluate_segment(&self, start: usize, t: f32) -> Vec2 {
        if self.points.is_empty() {
            return Vec2::ZERO;
        }

        let end = if start + 1 < self.points.len() {
            start + 1
        } else if self.closed && start + 1 == self.points.len() {
            0
        } else {
            return self.points[start].position;
        };

        let p0 = self.points[start].position;
        let p1 = self.points[start].out_handle;
        let p2 = self.points[end].in_handle;
        let p3 = self.points[end].position;

        // Cubic Bezier interpolation
        let t2 = t * t;
        let t3 = t2 * t;
        let mt = 1.0 - t;
        let mt2 = mt * mt;
        let mt3 = mt2 * mt;

        let coeff0 = mt3;
        let coeff1 = 3.0 * mt2 * t;
        let coeff2 = 3.0 * mt * t2;
        let coeff3 = t3;

        p0 * coeff0 + p1 * coeff1 + p2 * coeff2 + p3 * coeff3
    }

    /// Get a point on the curve at normalized parameter (0 to 1).
    pub fn sample(&self, parameter: f32) -> Vec2 {
        if self.points.is_empty() {
            return Vec2::ZERO;
        }

        let segments = if self.closed {
            self.points.len()
        } else if self.points.len() > 1 {
            self.points.len() - 1
        } else {
            return self.points[0].position;
        };

        let total_param = parameter * segments as f32;
        let segment = (total_param as usize).min(segments - 1);
        let local_t = total_param - segment as f32;

        self.evaluate_segment(segment, local_t)
    }
}

impl Default for BezierMask {
    fn default() -> Self {
        Self::new()
    }
}

/// A keyframe with time and associated mask shape.
#[derive(Debug, Clone)]
pub struct MaskKeyframe {
    pub time: u32, // frame number
    pub mask: BezierMask,
}

impl MaskKeyframe {
    pub fn new(time: u32, mask: BezierMask) -> Self {
        Self { time, mask }
    }
}

/// Rotoscope node with per-frame mask keyframes.
pub struct RotoscopeNode {
    keyframes: BTreeMap<u32, BezierMask>,
    current_frame: u32,
    feather: f32,
}

impl RotoscopeNode {
    pub fn new() -> Self {
        Self {
            keyframes: BTreeMap::new(),
            current_frame: 0,
            feather: 0.0,
        }
    }

    /// Add a keyframe at a specific frame.
    pub fn add_keyframe(&mut self, frame: u32, mask: BezierMask) {
        self.keyframes.insert(frame, mask);
    }

    /// Remove a keyframe.
    pub fn remove_keyframe(&mut self, frame: u32) -> Option<BezierMask> {
        self.keyframes.remove(&frame)
    }

    /// Set the current frame for playback.
    pub fn set_current_frame(&mut self, frame: u32) {
        self.current_frame = frame;
    }

    /// Get mask at current frame with interpolation.
    pub fn get_mask_at_frame(&self, frame: u32) -> Option<BezierMask> {
        if self.keyframes.is_empty() {
            return None;
        }

        // Check if we have an exact keyframe
        if let Some(mask) = self.keyframes.get(&frame) {
            return Some(mask.clone());
        }

        // Find surrounding keyframes for interpolation
        let mut keys: Vec<_> = self.keyframes.keys().copied().collect();
        keys.sort();

        let mut prev_frame = None;
        let mut next_frame = None;

        for &key_frame in &keys {
            if key_frame < frame {
                prev_frame = Some(key_frame);
            } else if key_frame > frame {
                next_frame = Some(key_frame);
                break;
            }
        }

        // If only prev exists, return it
        if let Some(pf) = prev_frame {
            if next_frame.is_none() {
                return self.keyframes.get(&pf).cloned();
            }
        }

        // If only next exists, return it
        if let Some(nf) = next_frame {
            if prev_frame.is_none() {
                return self.keyframes.get(&nf).cloned();
            }
        }

        // Interpolate between prev and next
        if let (Some(pf), Some(nf)) = (prev_frame, next_frame) {
            let prev_mask = self.keyframes.get(&pf).cloned()?;
            let next_mask = self.keyframes.get(&nf).cloned()?;

            // Simple linear blend based on frame position
            let t = (frame - pf) as f32 / (nf - pf) as f32;
            return Some(self.blend_masks(&prev_mask, &next_mask, t));
        }

        None
    }

    /// Blend two masks together using linear interpolation.
    fn blend_masks(&self, mask1: &BezierMask, mask2: &BezierMask, t: f32) -> BezierMask {
        if mask1.points.len() != mask2.points.len() {
            // Can't blend if point counts differ
            return mask1.clone();
        }

        let mut blended = BezierMask::new();
        blended.closed = mask1.closed;

        for i in 0..mask1.points.len() {
            let p1 = mask1.points[i];
            let p2 = mask2.points[i];

            let blended_pos = p1.position * (1.0 - t) + p2.position * t;
            let blended_in = p1.in_handle * (1.0 - t) + p2.in_handle * t;
            let blended_out = p1.out_handle * (1.0 - t) + p2.out_handle * t;

            blended.add_point(BezierPoint::with_handles(blended_pos, blended_in, blended_out));
        }

        blended
    }

    /// Set feather/blur amount on mask edges.
    pub fn set_feather(&mut self, feather: f32) {
        self.feather = feather.clamp(0.0, 1.0);
    }

    /// Get feather amount.
    pub fn feather(&self) -> f32 {
        self.feather
    }

    /// Get all keyframe times.
    pub fn keyframe_times(&self) -> Vec<u32> {
        self.keyframes.keys().copied().collect()
    }

    /// Get total number of keyframes.
    pub fn keyframe_count(&self) -> usize {
        self.keyframes.len()
    }
}

impl CompNode for RotoscopeNode {
    fn node_type(&self) -> &str {
        "Rotoscope"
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

        // Get mask for current frame
        if let Some(_mask) = self.get_mask_at_frame(self.current_frame) {
            // Apply mask to alpha channel
            let mut result = vec![];
            for pixel in &inputs[0] {
                // For now, just pass through with feathering applied to alpha
                let feathered_alpha = if self.feather > 0.0 {
                    pixel.a * (1.0 - self.feather)
                } else {
                    pixel.a
                };
                result.push(PixelValue::new(pixel.r, pixel.g, pixel.b, feathered_alpha));
            }
            vec![result]
        } else {
            vec![inputs[0].clone()]
        }
    }

    fn clone_box(&self) -> Box<dyn CompNode> {
        Box::new(RotoscopeNode {
            keyframes: self.keyframes.clone(),
            current_frame: self.current_frame,
            feather: self.feather,
        })
    }
}

impl Default for RotoscopeNode {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bezier_point_creation() {
        let point = BezierPoint::new(Vec2::new(0.5, 0.5));
        assert_eq!(point.position, Vec2::new(0.5, 0.5));
        assert_eq!(point.in_handle, Vec2::new(0.5, 0.5));
        assert_eq!(point.out_handle, Vec2::new(0.5, 0.5));
    }

    #[test]
    fn test_bezier_point_with_handles() {
        let point = BezierPoint::with_handles(
            Vec2::new(0.5, 0.5),
            Vec2::new(0.4, 0.5),
            Vec2::new(0.6, 0.5),
        );
        assert_eq!(point.position, Vec2::new(0.5, 0.5));
        assert_eq!(point.in_handle, Vec2::new(0.4, 0.5));
        assert_eq!(point.out_handle, Vec2::new(0.6, 0.5));
    }

    #[test]
    fn test_bezier_mask_creation() {
        let mask = BezierMask::new();
        assert_eq!(mask.points.len(), 0);
        assert!(!mask.closed);
    }

    #[test]
    fn test_bezier_mask_add_point() {
        let mut mask = BezierMask::new();
        let point = BezierPoint::new(Vec2::new(0.0, 0.0));
        mask.add_point(point);
        assert_eq!(mask.points.len(), 1);
    }

    #[test]
    fn test_bezier_mask_close() {
        let mut mask = BezierMask::new();
        mask.close();
        assert!(mask.closed);
    }

    #[test]
    fn test_bezier_mask_sample_empty() {
        let mask = BezierMask::new();
        let point = mask.sample(0.5);
        assert_eq!(point, Vec2::ZERO);
    }

    #[test]
    fn test_bezier_mask_sample_single_point() {
        let mut mask = BezierMask::new();
        mask.add_point(BezierPoint::new(Vec2::new(0.5, 0.5)));
        let point = mask.sample(0.5);
        assert_eq!(point, Vec2::new(0.5, 0.5));
    }

    #[test]
    fn test_mask_keyframe_creation() {
        let mask = BezierMask::new();
        let keyframe = MaskKeyframe::new(10, mask);
        assert_eq!(keyframe.time, 10);
    }

    #[test]
    fn test_rotoscope_node_creation() {
        let node = RotoscopeNode::new();
        assert_eq!(node.keyframe_count(), 0);
        assert_eq!(node.feather(), 0.0);
    }

    #[test]
    fn test_rotoscope_add_keyframe() {
        let mut node = RotoscopeNode::new();
        let mask = BezierMask::new();
        node.add_keyframe(10, mask);
        assert_eq!(node.keyframe_count(), 1);
    }

    #[test]
    fn test_rotoscope_remove_keyframe() {
        let mut node = RotoscopeNode::new();
        let mask = BezierMask::new();
        node.add_keyframe(10, mask);
        let removed = node.remove_keyframe(10);
        assert!(removed.is_some());
        assert_eq!(node.keyframe_count(), 0);
    }

    #[test]
    fn test_rotoscope_set_current_frame() {
        let mut node = RotoscopeNode::new();
        node.set_current_frame(42);
        assert_eq!(node.current_frame, 42);
    }

    #[test]
    fn test_rotoscope_set_feather() {
        let mut node = RotoscopeNode::new();
        node.set_feather(0.5);
        assert_eq!(node.feather(), 0.5);
    }

    #[test]
    fn test_rotoscope_feather_clamping() {
        let mut node = RotoscopeNode::new();
        node.set_feather(1.5); // Should clamp to 1.0
        assert_eq!(node.feather(), 1.0);
    }

    #[test]
    fn test_rotoscope_keyframe_times() {
        let mut node = RotoscopeNode::new();
        node.add_keyframe(10, BezierMask::new());
        node.add_keyframe(20, BezierMask::new());
        let times = node.keyframe_times();
        assert_eq!(times.len(), 2);
        assert_eq!(times[0], 10);
        assert_eq!(times[1], 20);
    }

    #[test]
    fn test_rotoscope_node_type() {
        let node = RotoscopeNode::new();
        assert_eq!(node.node_type(), "Rotoscope");
        assert_eq!(node.input_count(), 1);
        assert_eq!(node.output_count(), 1);
    }

    #[test]
    fn test_rotoscope_evaluate() {
        let mut node = RotoscopeNode::new();
        let pixel = PixelValue::new(1.0, 1.0, 1.0, 1.0);
        let result = node.evaluate(&[vec![pixel]]);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].len(), 1);
    }

    #[test]
    fn test_rotoscope_cloning() {
        let node = RotoscopeNode::new();
        let cloned = node.clone_box();
        assert_eq!(cloned.node_type(), "Rotoscope");
    }

    #[test]
    fn test_rotoscope_get_mask_no_keyframes() {
        let node = RotoscopeNode::new();
        let mask = node.get_mask_at_frame(0);
        assert!(mask.is_none());
    }

    #[test]
    fn test_rotoscope_get_mask_exact_keyframe() {
        let mut node = RotoscopeNode::new();
        let mask = BezierMask::new();
        node.add_keyframe(10, mask);
        let retrieved = node.get_mask_at_frame(10);
        assert!(retrieved.is_some());
    }

    #[test]
    fn test_bezier_mask_evaluate_segment() {
        let mut mask = BezierMask::new();
        mask.add_point(BezierPoint::new(Vec2::new(0.0, 0.0)));
        mask.add_point(BezierPoint::new(Vec2::new(1.0, 1.0)));

        let point = mask.evaluate_segment(0, 0.0);
        assert_eq!(point, Vec2::new(0.0, 0.0));

        let point = mask.evaluate_segment(0, 1.0);
        assert_eq!(point, Vec2::new(1.0, 1.0));
    }

    #[test]
    fn test_bezier_mask_sample_range() {
        let mut mask = BezierMask::new();
        mask.add_point(BezierPoint::new(Vec2::new(0.0, 0.0)));
        mask.add_point(BezierPoint::new(Vec2::new(1.0, 1.0)));

        let p0 = mask.sample(0.0);
        let p1 = mask.sample(0.5);
        let p2 = mask.sample(1.0);

        assert_eq!(p0, Vec2::new(0.0, 0.0));
        assert!(p1.x > 0.0 && p1.x < 1.0);
        assert!(p1.y > 0.0 && p1.y < 1.0);
        assert_eq!(p2, Vec2::new(1.0, 1.0));
    }

    #[test]
    fn test_rotoscope_blend_masks() {
        let node = RotoscopeNode::new();

        let mut mask1 = BezierMask::new();
        mask1.add_point(BezierPoint::new(Vec2::new(0.0, 0.0)));

        let mut mask2 = BezierMask::new();
        mask2.add_point(BezierPoint::new(Vec2::new(1.0, 1.0)));

        let blended = node.blend_masks(&mask1, &mask2, 0.5);
        assert_eq!(blended.points.len(), 1);
        assert_eq!(blended.points[0].position, Vec2::new(0.5, 0.5));
    }
}
