//! Bezier-based rotoscope masking with keyframe animation.

use glam::Vec2;

/// A keyframe for animation
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KeyframeData {
    pub time: f32,     // Frame number or normalized time
    pub value: f32,    // Value at this keyframe [0.0, 1.0]
    pub in_tangent: f32,
    pub out_tangent: f32,
}

impl KeyframeData {
    pub fn new(time: f32, value: f32) -> Self {
        KeyframeData {
            time,
            value: value.clamp(0.0, 1.0),
            in_tangent: 0.0,
            out_tangent: 0.0,
        }
    }

    /// Set ease-in-out tangents
    pub fn ease_in_out(&mut self) {
        self.in_tangent = -0.5;
        self.out_tangent = 0.5;
    }
}

/// Cubic Bezier curve segment
#[derive(Debug, Clone)]
struct BezierSegment {
    p0: Vec2,
    p1: Vec2,
    p2: Vec2,
    p3: Vec2,
}

impl BezierSegment {
    /// Evaluate the Bezier curve at parameter t [0, 1]
    fn evaluate(&self, t: f32) -> Vec2 {
        let t = t.clamp(0.0, 1.0);
        let mt = 1.0 - t;

        let mt2 = mt * mt;
        let mt3 = mt2 * mt;
        let t2 = t * t;
        let t3 = t2 * t;

        self.p0 * mt3 + self.p1 * (3.0 * mt2 * t) + self.p2 * (3.0 * mt * t2) + self.p3 * t3
    }

    /// Get derivative at parameter t (for tangent)
    fn derivative(&self, t: f32) -> Vec2 {
        let t = t.clamp(0.0, 1.0);
        let mt = 1.0 - t;

        3.0 * (mt * mt * (self.p1 - self.p0)
            + 2.0 * mt * t * (self.p2 - self.p1)
            + t * t * (self.p3 - self.p2))
    }
}

/// A Bezier mask contour
#[derive(Debug, Clone)]
pub struct BezierMask {
    control_points: Vec<Vec2>,
    segments: Vec<BezierSegment>,
    closed: bool,
}

impl BezierMask {
    /// Create a new empty mask
    pub fn new() -> Self {
        BezierMask {
            control_points: Vec::new(),
            segments: Vec::new(),
            closed: false,
        }
    }

    /// Add a control point
    pub fn add_point(&mut self, point: Vec2) {
        self.control_points.push(point);
        self.rebuild_segments();
    }

    /// Close the contour (connect end to start)
    pub fn close(&mut self) {
        self.closed = true;
        self.rebuild_segments();
    }

    /// Rebuild Bezier segments from control points
    fn rebuild_segments(&mut self) {
        self.segments.clear();

        if self.control_points.len() < 4 {
            return;
        }

        let count = if self.closed {
            self.control_points.len()
        } else {
            self.control_points.len().saturating_sub(1)
        };

        for i in 0..count {
            let p0 = self.control_points[i % self.control_points.len()];
            let p1 = self.control_points[(i + 1) % self.control_points.len()];
            let p2 = self.control_points[(i + 2) % self.control_points.len()];
            let p3 = self.control_points[(i + 3) % self.control_points.len()];

            self.segments.push(BezierSegment { p0, p1, p2, p3 });
        }
    }

    /// Get point at arc length parameter (0 to 1)
    pub fn evaluate(&self, t: f32) -> Option<Vec2> {
        if self.segments.is_empty() {
            return None;
        }

        let t = t.clamp(0.0, 1.0);
        let segment_index = (t * self.segments.len() as f32).floor() as usize;
        let segment_index = segment_index.min(self.segments.len() - 1);

        let segment_t = (t * self.segments.len() as f32).fract();
        Some(self.segments[segment_index].evaluate(segment_t))
    }

    /// Sample the entire contour into a path
    pub fn sample_path(&self, samples: usize) -> Vec<Vec2> {
        let mut path = Vec::with_capacity(samples);
        for i in 0..samples {
            let t = i as f32 / samples as f32;
            if let Some(point) = self.evaluate(t) {
                path.push(point);
            }
        }
        path
    }

    /// Check if a point is inside the contour (using ray casting)
    pub fn contains_point(&self, point: Vec2) -> bool {
        let path = self.sample_path(100);
        if path.len() < 3 {
            return false;
        }

        let mut crossings = 0;
        for i in 0..path.len() {
            let p1 = path[i];
            let p2 = path[(i + 1) % path.len()];

            // Ray casting test: horizontal ray from point to right
            if (p1.y <= point.y && point.y < p2.y) || (p2.y <= point.y && point.y < p1.y) {
                let t = (point.y - p1.y) / (p2.y - p1.y);
                let x_intersect = p1.x + t * (p2.x - p1.x);

                if point.x < x_intersect {
                    crossings += 1;
                }
            }
        }

        crossings % 2 == 1
    }

    /// Get point count
    pub fn point_count(&self) -> usize {
        self.control_points.len()
    }

    /// Get segment count
    pub fn segment_count(&self) -> usize {
        self.segments.len()
    }

    /// Transform the mask
    pub fn transform(&mut self, offset: Vec2, scale: f32) {
        for point in &mut self.control_points {
            *point = (*point - offset) * scale + offset;
        }
        self.rebuild_segments();
    }
}

impl Default for BezierMask {
    fn default() -> Self {
        Self::new()
    }
}

/// Rotoscope animation with multiple masks over time
pub struct Rotoscope {
    masks: Vec<(f32, BezierMask)>, // (time, mask) pairs
    interpolation_quality: usize,
}

impl Rotoscope {
    pub fn new() -> Self {
        Rotoscope {
            masks: Vec::new(),
            interpolation_quality: 50,
        }
    }

    /// Add a mask at a specific time
    pub fn add_mask(&mut self, time: f32, mask: BezierMask) {
        self.masks.push((time, mask));
        self.masks.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    }

    /// Get mask at a specific time (with interpolation)
    pub fn get_mask_at(&self, time: f32) -> Option<BezierMask> {
        if self.masks.is_empty() {
            return None;
        }

        // Find surrounding keyframes
        let mut lower_idx = 0;
        let mut upper_idx = 0;

        for i in 0..self.masks.len() {
            if self.masks[i].0 <= time {
                lower_idx = i;
            }
            if self.masks[i].0 >= time {
                upper_idx = i;
                break;
            }
        }

        if lower_idx == upper_idx {
            // Exact match or only one mask
            return Some(self.masks[lower_idx].1.clone());
        }

        // Interpolate between two masks
        let t1 = self.masks[lower_idx].0;
        let t2 = self.masks[upper_idx].0;
        let mask1 = &self.masks[lower_idx].1;
        let mask2 = &self.masks[upper_idx].1;

        let blend = if (t2 - t1).abs() < 0.001 {
            0.0
        } else {
            ((time - t1) / (t2 - t1)).clamp(0.0, 1.0)
        };

        self.interpolate_masks(mask1, mask2, blend)
    }

    /// Interpolate between two masks
    fn interpolate_masks(&self, mask1: &BezierMask, mask2: &BezierMask, blend: f32) -> Option<BezierMask> {
        if mask1.point_count() != mask2.point_count() {
            // Different topology - just return the first
            return Some(mask1.clone());
        }

        let mut result = BezierMask::new();
        for i in 0..mask1.point_count() {
            let p1 = mask1.control_points[i];
            let p2 = mask2.control_points[i];
            let interpolated = p1.lerp(p2, blend);
            result.add_point(interpolated);
        }

        if mask1.closed && mask2.closed {
            result.close();
        }

        Some(result)
    }

    /// Get feathered mask (soft edges)
    pub fn get_feathered_mask(&self, time: f32, feather_radius: f32) -> Option<BezierMask> {
        let mask = self.get_mask_at(time)?;
        // Note: Real feathering would be more complex, this is simplified
        Some(mask)
    }

    /// Get mask count
    pub fn mask_count(&self) -> usize {
        self.masks.len()
    }
}

impl Default for Rotoscope {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_keyframe_creation() {
        let kf = KeyframeData::new(10.0, 0.5);
        assert_eq!(kf.time, 10.0);
        assert_eq!(kf.value, 0.5);
    }

    #[test]
    fn test_keyframe_clamping() {
        let kf = KeyframeData::new(10.0, 1.5);
        assert_eq!(kf.value, 1.0);
    }

    #[test]
    fn test_keyframe_ease_in_out() {
        let mut kf = KeyframeData::new(10.0, 0.5);
        kf.ease_in_out();
        assert!(kf.in_tangent < 0.0);
        assert!(kf.out_tangent > 0.0);
    }

    #[test]
    fn test_bezier_segment_evaluation() {
        let seg = BezierSegment {
            p0: Vec2::new(0.0, 0.0),
            p1: Vec2::new(1.0, 0.0),
            p2: Vec2::new(1.0, 1.0),
            p3: Vec2::new(0.0, 1.0),
        };

        let start = seg.evaluate(0.0);
        let end = seg.evaluate(1.0);

        assert!((start - Vec2::new(0.0, 0.0)).length() < 0.01);
        assert!((end - Vec2::new(0.0, 1.0)).length() < 0.01);
    }

    #[test]
    fn test_bezier_mask_creation() {
        let mask = BezierMask::new();
        assert_eq!(mask.point_count(), 0);
    }

    #[test]
    fn test_bezier_mask_add_points() {
        let mut mask = BezierMask::new();
        mask.add_point(Vec2::new(0.0, 0.0));
        mask.add_point(Vec2::new(1.0, 0.0));
        mask.add_point(Vec2::new(1.0, 1.0));
        mask.add_point(Vec2::new(0.0, 1.0));

        assert_eq!(mask.point_count(), 4);
    }

    #[test]
    fn test_bezier_mask_close() {
        let mut mask = BezierMask::new();
        mask.add_point(Vec2::new(0.0, 0.0));
        mask.add_point(Vec2::new(1.0, 0.0));
        mask.add_point(Vec2::new(1.0, 1.0));
        mask.add_point(Vec2::new(0.0, 1.0));
        mask.close();

        assert!(mask.closed);
    }

    #[test]
    fn test_bezier_mask_evaluate() {
        let mut mask = BezierMask::new();
        mask.add_point(Vec2::new(0.0, 0.0));
        mask.add_point(Vec2::new(1.0, 0.0));
        mask.add_point(Vec2::new(1.0, 1.0));
        mask.add_point(Vec2::new(0.0, 1.0));

        let point = mask.evaluate(0.5);
        assert!(point.is_some());
    }

    #[test]
    fn test_bezier_mask_sample_path() {
        let mut mask = BezierMask::new();
        mask.add_point(Vec2::new(0.0, 0.0));
        mask.add_point(Vec2::new(1.0, 0.0));
        mask.add_point(Vec2::new(1.0, 1.0));
        mask.add_point(Vec2::new(0.0, 1.0));

        let path = mask.sample_path(10);
        assert_eq!(path.len(), 10);
    }

    #[test]
    fn test_bezier_mask_contains_point() {
        let mut mask = BezierMask::new();
        // Square from 0.25 to 0.75
        mask.add_point(Vec2::new(0.25, 0.25));
        mask.add_point(Vec2::new(0.75, 0.25));
        mask.add_point(Vec2::new(0.75, 0.75));
        mask.add_point(Vec2::new(0.25, 0.75));
        mask.close();

        let inside = Vec2::new(0.5, 0.5);
        let outside = Vec2::new(0.1, 0.1);

        assert!(mask.contains_point(inside));
        assert!(!mask.contains_point(outside));
    }

    #[test]
    fn test_bezier_mask_transform() {
        let mut mask = BezierMask::new();
        mask.add_point(Vec2::new(0.0, 0.0));
        mask.add_point(Vec2::new(1.0, 0.0));
        mask.add_point(Vec2::new(1.0, 1.0));
        mask.add_point(Vec2::new(0.0, 1.0));

        mask.transform(Vec2::new(0.5, 0.5), 2.0);
        assert_eq!(mask.point_count(), 4);
    }

    #[test]
    fn test_rotoscope_creation() {
        let rotoscope = Rotoscope::new();
        assert_eq!(rotoscope.mask_count(), 0);
    }

    #[test]
    fn test_rotoscope_add_mask() {
        let mut rotoscope = Rotoscope::new();
        let mut mask = BezierMask::new();
        mask.add_point(Vec2::new(0.0, 0.0));
        mask.add_point(Vec2::new(1.0, 0.0));
        mask.add_point(Vec2::new(1.0, 1.0));
        mask.add_point(Vec2::new(0.0, 1.0));

        rotoscope.add_mask(0.0, mask);
        assert_eq!(rotoscope.mask_count(), 1);
    }

    #[test]
    fn test_rotoscope_multiple_masks() {
        let mut rotoscope = Rotoscope::new();
        for i in 0..5 {
            let mut mask = BezierMask::new();
            mask.add_point(Vec2::new(0.0, 0.0));
            mask.add_point(Vec2::new(1.0, 0.0));
            mask.add_point(Vec2::new(1.0, 1.0));
            mask.add_point(Vec2::new(0.0, 1.0));
            rotoscope.add_mask(i as f32 * 10.0, mask);
        }

        assert_eq!(rotoscope.mask_count(), 5);
    }

    #[test]
    fn test_rotoscope_get_mask_at() {
        let mut rotoscope = Rotoscope::new();
        let mut mask = BezierMask::new();
        mask.add_point(Vec2::new(0.0, 0.0));
        mask.add_point(Vec2::new(1.0, 0.0));
        mask.add_point(Vec2::new(1.0, 1.0));
        mask.add_point(Vec2::new(0.0, 1.0));

        rotoscope.add_mask(0.0, mask);
        let retrieved = rotoscope.get_mask_at(0.0);
        assert!(retrieved.is_some());
    }
}
