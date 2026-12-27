use glam::Vec2;
use std::collections::VecDeque;

/// Brush types for sketching
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BrushType {
    Pencil,
    Charcoal,
    Marker,
    Ink,
    Watercolor,
    Custom,
}

/// Brush parameters for drawing
#[derive(Clone, Debug)]
pub struct BrushParams {
    pub brush_type: BrushType,
    pub size: f32,
    pub opacity: f32,
    pub hardness: f32,
    pub flow_rate: f32,
    pub pressure_sensitivity: f32,
}

impl BrushParams {
    pub fn new(brush_type: BrushType, size: f32) -> Self {
        Self {
            brush_type,
            size: size.max(0.1).min(500.0),
            opacity: 1.0,
            hardness: 0.5,
            flow_rate: 1.0,
            pressure_sensitivity: 0.5,
        }
    }

    pub fn with_opacity(mut self, opacity: f32) -> Self {
        self.opacity = opacity.max(0.0).min(1.0);
        self
    }

    pub fn with_hardness(mut self, hardness: f32) -> Self {
        self.hardness = hardness.max(0.0).min(1.0);
        self
    }

    pub fn with_flow_rate(mut self, flow_rate: f32) -> Self {
        self.flow_rate = flow_rate.max(0.0).min(1.0);
        self
    }

    pub fn with_pressure_sensitivity(mut self, sensitivity: f32) -> Self {
        self.pressure_sensitivity = sensitivity.max(0.0).min(1.0);
        self
    }

    pub fn scale_size(&mut self, factor: f32) {
        self.size = (self.size * factor).max(0.1).min(500.0);
    }
}

impl Default for BrushParams {
    fn default() -> Self {
        Self::new(BrushType::Pencil, 5.0)
    }
}

/// A single stroke point with position and pressure
#[derive(Clone, Debug, Copy)]
pub struct StrokePoint {
    pub position: Vec2,
    pub pressure: f32,
    pub timestamp: u64,
}

impl StrokePoint {
    pub fn new(position: Vec2, pressure: f32, timestamp: u64) -> Self {
        Self {
            position,
            pressure: pressure.max(0.0).min(1.0),
            timestamp,
        }
    }
}

/// Optimized stroke with simplified points
#[derive(Clone, Debug)]
pub struct Stroke {
    pub points: Vec<StrokePoint>,
    pub brush_params: BrushParams,
    pub color: [u8; 4],
}

impl Stroke {
    pub fn new(brush_params: BrushParams, color: [u8; 4]) -> Self {
        Self {
            points: Vec::new(),
            brush_params,
            color,
        }
    }

    pub fn add_point(&mut self, point: StrokePoint) {
        self.points.push(point);
    }

    pub fn point_count(&self) -> usize {
        self.points.len()
    }

    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    pub fn get_bounds(&self) -> Option<(Vec2, Vec2)> {
        if self.points.is_empty() {
            return None;
        }

        let mut min = self.points[0].position;
        let mut max = self.points[0].position;

        for point in &self.points {
            min = min.min(point.position);
            max = max.max(point.position);
        }

        Some((min, max))
    }

    pub fn total_distance(&self) -> f32 {
        if self.points.len() < 2 {
            return 0.0;
        }

        let mut distance = 0.0;
        for i in 1..self.points.len() {
            distance += self.points[i].position.distance_to(self.points[i - 1].position);
        }
        distance
    }
}

/// Stroke optimization engine using Ramer-Douglas-Peucker algorithm
pub struct StrokeOptimizer;

impl StrokeOptimizer {
    /// Simplify stroke using RDP algorithm
    pub fn simplify(stroke: &Stroke, epsilon: f32) -> Stroke {
        let mut optimized = Stroke::new(stroke.brush_params.clone(), stroke.color);

        if stroke.points.len() <= 2 {
            optimized.points = stroke.points.clone();
            return optimized;
        }

        let simplified = Self::rdp_simplify(&stroke.points, epsilon);
        optimized.points = simplified;
        optimized
    }

    fn rdp_simplify(points: &[StrokePoint], epsilon: f32) -> Vec<StrokePoint> {
        if points.len() < 3 {
            return points.to_vec();
        }

        let mut max_dist = 0.0;
        let mut max_index = 0;

        let start = points[0].position;
        let end = points[points.len() - 1].position;

        for i in 1..points.len() - 1 {
            let dist = Self::point_to_line_distance(points[i].position, start, end);
            if dist > max_dist {
                max_dist = dist;
                max_index = i;
            }
        }

        if max_dist > epsilon {
            let mut left = Self::rdp_simplify(&points[..=max_index], epsilon);
            let mut right = Self::rdp_simplify(&points[max_index..], epsilon);
            left.pop();
            left.append(&mut right);
            left
        } else {
            vec![points[0], points[points.len() - 1]]
        }
    }

    fn point_to_line_distance(point: Vec2, line_start: Vec2, line_end: Vec2) -> f32 {
        let line_vec = line_end - line_start;
        let point_vec = point - line_start;

        let line_len_sq = line_vec.length_squared();
        if line_len_sq < 0.0001 {
            return point_vec.length();
        }

        let t = (point_vec.dot(line_vec) / line_len_sq).max(0.0).min(1.0);
        let closest_point = line_start + line_vec * t;

        (point - closest_point).length()
    }
}

/// Real-time brush engine for live drawing
pub struct BrushEngine {
    current_stroke: Option<Stroke>,
    stroke_history: VecDeque<Stroke>,
    max_history: usize,
}

impl BrushEngine {
    pub fn new(max_history: usize) -> Self {
        Self {
            current_stroke: None,
            stroke_history: VecDeque::with_capacity(max_history),
            max_history,
        }
    }

    pub fn start_stroke(&mut self, params: BrushParams, color: [u8; 4]) {
        self.current_stroke = Some(Stroke::new(params, color));
    }

    pub fn add_point(&mut self, point: StrokePoint) {
        if let Some(ref mut stroke) = self.current_stroke {
            stroke.add_point(point);
        }
    }

    pub fn end_stroke(&mut self) -> Option<Stroke> {
        if let Some(stroke) = self.current_stroke.take() {
            if !stroke.is_empty() {
                if self.stroke_history.len() >= self.max_history {
                    self.stroke_history.pop_front();
                }
                self.stroke_history.push_back(stroke.clone());
                return Some(stroke);
            }
        }
        None
    }

    pub fn undo(&mut self) -> bool {
        self.stroke_history.pop_back().is_some()
    }

    pub fn redo(&mut self) -> bool {
        false // TODO: implement full redo stack
    }

    pub fn get_strokes(&self) -> Vec<&Stroke> {
        self.stroke_history.iter().collect()
    }

    pub fn stroke_count(&self) -> usize {
        self.stroke_history.len()
    }

    pub fn clear(&mut self) {
        self.stroke_history.clear();
        self.current_stroke = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_brush_params_creation() {
        let params = BrushParams::new(BrushType::Pencil, 5.0);
        assert_eq!(params.brush_type, BrushType::Pencil);
        assert_eq!(params.size, 5.0);
        assert_eq!(params.opacity, 1.0);
        assert_eq!(params.hardness, 0.5);
    }

    #[test]
    fn test_brush_params_clamping() {
        let params = BrushParams::new(BrushType::Marker, 1000.0);
        assert_eq!(params.size, 500.0);

        let params2 = BrushParams::new(BrushType::Pencil, -5.0);
        assert_eq!(params2.size, 0.1);
    }

    #[test]
    fn test_brush_params_with_opacity() {
        let params = BrushParams::new(BrushType::Watercolor, 10.0).with_opacity(0.5);
        assert_eq!(params.opacity, 0.5);
        assert_eq!(params.brush_type, BrushType::Watercolor);
    }

    #[test]
    fn test_brush_params_with_hardness() {
        let params = BrushParams::new(BrushType::Charcoal, 8.0).with_hardness(0.8);
        assert_eq!(params.hardness, 0.8);
    }

    #[test]
    fn test_brush_params_with_flow_rate() {
        let params = BrushParams::new(BrushType::Ink, 3.0).with_flow_rate(0.7);
        assert_eq!(params.flow_rate, 0.7);
    }

    #[test]
    fn test_brush_params_with_pressure_sensitivity() {
        let params = BrushParams::new(BrushType::Pencil, 5.0).with_pressure_sensitivity(0.9);
        assert_eq!(params.pressure_sensitivity, 0.9);
    }

    #[test]
    fn test_brush_params_scale_size() {
        let mut params = BrushParams::new(BrushType::Pencil, 10.0);
        params.scale_size(2.0);
        assert_eq!(params.size, 20.0);
    }

    #[test]
    fn test_brush_params_scale_size_clamping() {
        let mut params = BrushParams::new(BrushType::Pencil, 500.0);
        params.scale_size(2.0);
        assert_eq!(params.size, 500.0);
    }

    #[test]
    fn test_stroke_point_creation() {
        let point = StrokePoint::new(Vec2::new(10.0, 20.0), 0.8, 1000);
        assert_eq!(point.position, Vec2::new(10.0, 20.0));
        assert_eq!(point.pressure, 0.8);
        assert_eq!(point.timestamp, 1000);
    }

    #[test]
    fn test_stroke_point_pressure_clamping() {
        let point = StrokePoint::new(Vec2::ZERO, 2.0, 0);
        assert_eq!(point.pressure, 1.0);

        let point2 = StrokePoint::new(Vec2::ZERO, -1.0, 0);
        assert_eq!(point2.pressure, 0.0);
    }

    #[test]
    fn test_stroke_creation() {
        let params = BrushParams::new(BrushType::Pencil, 5.0);
        let stroke = Stroke::new(params, [0, 0, 0, 255]);
        assert!(stroke.is_empty());
        assert_eq!(stroke.point_count(), 0);
    }

    #[test]
    fn test_stroke_add_point() {
        let params = BrushParams::new(BrushType::Pencil, 5.0);
        let mut stroke = Stroke::new(params, [0, 0, 0, 255]);

        let point = StrokePoint::new(Vec2::new(10.0, 20.0), 0.5, 1000);
        stroke.add_point(point);

        assert_eq!(stroke.point_count(), 1);
        assert!(!stroke.is_empty());
    }

    #[test]
    fn test_stroke_get_bounds() {
        let params = BrushParams::new(BrushType::Pencil, 5.0);
        let mut stroke = Stroke::new(params, [0, 0, 0, 255]);

        stroke.add_point(StrokePoint::new(Vec2::new(0.0, 0.0), 0.5, 1000));
        stroke.add_point(StrokePoint::new(Vec2::new(10.0, 20.0), 0.5, 2000));
        stroke.add_point(StrokePoint::new(Vec2::new(5.0, -5.0), 0.5, 3000));

        let (min, max) = stroke.get_bounds().unwrap();
        assert_eq!(min, Vec2::new(0.0, -5.0));
        assert_eq!(max, Vec2::new(10.0, 20.0));
    }

    #[test]
    fn test_stroke_total_distance() {
        let params = BrushParams::new(BrushType::Pencil, 5.0);
        let mut stroke = Stroke::new(params, [0, 0, 0, 255]);

        stroke.add_point(StrokePoint::new(Vec2::new(0.0, 0.0), 0.5, 1000));
        stroke.add_point(StrokePoint::new(Vec2::new(3.0, 4.0), 0.5, 2000));

        assert!((stroke.total_distance() - 5.0).abs() < 0.0001);
    }

    #[test]
    fn test_stroke_optimizer_simple() {
        let params = BrushParams::new(BrushType::Pencil, 5.0);
        let mut stroke = Stroke::new(params, [0, 0, 0, 255]);

        stroke.add_point(StrokePoint::new(Vec2::new(0.0, 0.0), 0.5, 1000));
        stroke.add_point(StrokePoint::new(Vec2::new(1.0, 0.0), 0.5, 2000));

        let optimized = StrokeOptimizer::simplify(&stroke, 0.1);
        assert_eq!(optimized.point_count(), 2);
    }

    #[test]
    fn test_stroke_optimizer_rdp() {
        let params = BrushParams::new(BrushType::Pencil, 5.0);
        let mut stroke = Stroke::new(params, [0, 0, 0, 255]);

        for i in 0..11 {
            let x = i as f32;
            let y = if i % 2 == 0 { 0.0 } else { 1.0 };
            stroke.add_point(StrokePoint::new(Vec2::new(x, y), 0.5, i as u64));
        }

        let optimized = StrokeOptimizer::simplify(&stroke, 0.5);
        assert!(optimized.point_count() < stroke.point_count());
    }

    #[test]
    fn test_brush_engine_creation() {
        let engine = BrushEngine::new(100);
        assert_eq!(engine.stroke_count(), 0);
    }

    #[test]
    fn test_brush_engine_start_stroke() {
        let mut engine = BrushEngine::new(100);
        let params = BrushParams::new(BrushType::Pencil, 5.0);
        engine.start_stroke(params, [0, 0, 0, 255]);

        assert!(engine.current_stroke.is_some());
    }

    #[test]
    fn test_brush_engine_add_point() {
        let mut engine = BrushEngine::new(100);
        let params = BrushParams::new(BrushType::Pencil, 5.0);
        engine.start_stroke(params, [0, 0, 0, 255]);

        let point = StrokePoint::new(Vec2::new(10.0, 20.0), 0.5, 1000);
        engine.add_point(point);

        // Current stroke should have the point
        if let Some(ref stroke) = engine.current_stroke {
            assert_eq!(stroke.point_count(), 1);
        }
    }

    #[test]
    fn test_brush_engine_end_stroke() {
        let mut engine = BrushEngine::new(100);
        let params = BrushParams::new(BrushType::Pencil, 5.0);
        engine.start_stroke(params, [0, 0, 0, 255]);

        let point = StrokePoint::new(Vec2::new(10.0, 20.0), 0.5, 1000);
        engine.add_point(point);

        let stroke = engine.end_stroke();
        assert!(stroke.is_some());
        assert_eq!(engine.stroke_count(), 1);
    }

    #[test]
    fn test_brush_engine_undo() {
        let mut engine = BrushEngine::new(100);
        let params = BrushParams::new(BrushType::Pencil, 5.0);

        engine.start_stroke(params.clone(), [0, 0, 0, 255]);
        engine.add_point(StrokePoint::new(Vec2::new(10.0, 20.0), 0.5, 1000));
        engine.end_stroke();

        assert_eq!(engine.stroke_count(), 1);
        assert!(engine.undo());
        assert_eq!(engine.stroke_count(), 0);
    }

    #[test]
    fn test_brush_engine_clear() {
        let mut engine = BrushEngine::new(100);
        let params = BrushParams::new(BrushType::Pencil, 5.0);

        engine.start_stroke(params, [0, 0, 0, 255]);
        engine.add_point(StrokePoint::new(Vec2::new(10.0, 20.0), 0.5, 1000));
        engine.end_stroke();

        assert_eq!(engine.stroke_count(), 1);
        engine.clear();
        assert_eq!(engine.stroke_count(), 0);
    }
}
