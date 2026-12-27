//! Brush painting system for real-time texture painting with color, normal, and roughness support.

use glam::Vec2;
use std::collections::VecDeque;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrushShape { Circular, Square, Triangle }

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FalloffType {
    Linear, Quadratic, Exponential, Custom(f32),
}

impl FalloffType {
    pub fn evaluate(&self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        match self {
            FalloffType::Linear => 1.0 - t,
            FalloffType::Quadratic => (1.0 - t) * (1.0 - t),
            FalloffType::Exponential => (-t * 3.0).exp(),
            FalloffType::Custom(exp) => (1.0 - t).powf(*exp),
        }
    }
}

impl Default for FalloffType {
    fn default() -> Self { FalloffType::Quadratic }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color {
    pub r: f32, pub g: f32, pub b: f32, pub a: f32,
}

impl Color {
    pub fn new(r: f32, g: f32, b: f32, a: f32) -> Self { Self { r, g, b, a } }
    pub fn from_rgb(r: f32, g: f32, b: f32) -> Self { Self { r, g, b, a: 1.0 } }
    pub fn blend_over(&self, bg: Color, opacity: f32) -> Color {
        let alpha = self.a * opacity;
        let inv_alpha = 1.0 - alpha;
        Color {
            r: self.r * alpha + bg.r * inv_alpha,
            g: self.g * alpha + bg.g * inv_alpha,
            b: self.b * alpha + bg.b * inv_alpha,
            a: alpha + bg.a * inv_alpha,
        }
    }
    pub fn clamp(&self) -> Self {
        Self {
            r: self.r.clamp(0.0, 1.0),
            g: self.g.clamp(0.0, 1.0),
            b: self.b.clamp(0.0, 1.0),
            a: self.a.clamp(0.0, 1.0),
        }
    }
}

impl Default for Color { fn default() -> Self { Color::from_rgb(1.0, 1.0, 1.0) } }

#[derive(Debug, Clone)]
pub struct Brush {
    pub shape: BrushShape, pub radius: f32, pub falloff: FalloffType,
    pub hardness: f32, pub opacity: f32, pub flow: f32,
    pub color: Color, pub roughness: f32, pub normal_strength: f32,
}

impl Brush {
    pub fn new() -> Self {
        Self {
            shape: BrushShape::Circular, radius: 10.0, falloff: FalloffType::Quadratic,
            hardness: 0.8, opacity: 1.0, flow: 1.0, color: Color::default(),
            roughness: 0.5, normal_strength: 1.0,
        }
    }
    pub fn intensity_at(&self, distance: f32) -> f32 {
        if distance > self.radius { return 0.0; }
        let normalized_dist = distance / self.radius;
        let base_falloff = self.falloff.evaluate(normalized_dist);
        if distance < self.radius * self.hardness { 1.0 } else { base_falloff }
    }
    pub fn get_footprint(&self, center: Vec2) -> BrushFootprint {
        let radius = self.radius;
        match self.shape {
            BrushShape::Circular => BrushFootprint::Circle { center, radius },
            BrushShape::Square => BrushFootprint::Square { center, half_size: radius },
            BrushShape::Triangle => BrushFootprint::Triangle { center, radius },
        }
    }
}

impl Default for Brush { fn default() -> Self { Self::new() } }

#[derive(Debug, Clone)]
pub enum BrushFootprint {
    Circle { center: Vec2, radius: f32 },
    Square { center: Vec2, half_size: f32 },
    Triangle { center: Vec2, radius: f32 },
}

impl BrushFootprint {
    pub fn contains(&self, point: Vec2) -> bool {
        match self {
            BrushFootprint::Circle { center, radius } => center.distance(point) <= *radius,
            BrushFootprint::Square { center, half_size } => {
                let diff = (point - center).abs();
                diff.x <= *half_size && diff.y <= *half_size
            },
            BrushFootprint::Triangle { center, radius } => {
                let diff = point - center;
                (diff.x * diff.x + diff.y * diff.y).sqrt() <= *radius
            }
        }
    }
    pub fn distance_to_center(&self, point: Vec2) -> f32 {
        match self {
            BrushFootprint::Circle { center, .. } => center.distance(point),
            BrushFootprint::Square { center, .. } => (point - center).abs().x.max((point - center).abs().y),
            BrushFootprint::Triangle { center, .. } => center.distance(point),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Stroke {
    pub points: Vec<StrokePoint>, pub brush: Brush, pub layer_id: u32, pub timestamp: u64,
}

impl Stroke {
    pub fn new(brush: Brush, layer_id: u32) -> Self {
        Self { points: Vec::new(), brush, layer_id, timestamp: 0 }
    }
    pub fn add_point(&mut self, pos: Vec2, pressure: f32) {
        self.points.push(StrokePoint {
            position: pos, pressure: pressure.clamp(0.0, 1.0),
        });
    }
    pub fn point_count(&self) -> usize { self.points.len() }
}

#[derive(Debug, Clone, Copy)]
pub struct StrokePoint { pub position: Vec2, pub pressure: f32 }

#[derive(Debug, Clone)]
pub enum PaintOperation {
    Stroke(Stroke),
    LayerOpacity { layer_id: u32, old: f32, new: f32 },
    ColorChange { old: Color, new: Color },
    BrushChange { old: Brush, new: Brush },
}

pub struct BrushPaintingEngine {
    undo_stack: VecDeque<PaintOperation>,
    redo_stack: VecDeque<PaintOperation>,
    current_stroke: Option<Stroke>,
    brush: Brush,
    max_undo_depth: usize,
}

impl BrushPaintingEngine {
    pub fn new(brush: Brush) -> Self {
        Self {
            undo_stack: VecDeque::new(),
            redo_stack: VecDeque::new(),
            current_stroke: None,
            brush,
            max_undo_depth: 100,
        }
    }
    pub fn set_brush(&mut self, brush: Brush) { self.brush = brush; }
    pub fn get_brush(&self) -> &Brush { &self.brush }
    pub fn start_stroke(&mut self, layer_id: u32) {
        self.current_stroke = Some(Stroke::new(self.brush.clone(), layer_id));
        self.redo_stack.clear();
    }
    pub fn add_point(&mut self, pos: Vec2, pressure: f32) {
        if let Some(ref mut stroke) = self.current_stroke {
            stroke.add_point(pos, pressure);
        }
    }
    pub fn end_stroke(&mut self) {
        if let Some(stroke) = self.current_stroke.take() {
            if stroke.point_count() > 0 {
                self.undo_stack.push_back(PaintOperation::Stroke(stroke));
                if self.undo_stack.len() > self.max_undo_depth {
                    self.undo_stack.pop_front();
                }
            }
        }
    }
    pub fn undo(&mut self) -> Option<PaintOperation> {
        if let Some(op) = self.undo_stack.pop_back() {
            self.redo_stack.push_back(op.clone());
            Some(op)
        } else { None }
    }
    pub fn redo(&mut self) -> Option<PaintOperation> {
        if let Some(op) = self.redo_stack.pop_back() {
            self.undo_stack.push_back(op.clone());
            Some(op)
        } else { None }
    }
    pub fn undo_count(&self) -> usize { self.undo_stack.len() }
    pub fn redo_count(&self) -> usize { self.redo_stack.len() }
    pub fn can_undo(&self) -> bool { !self.undo_stack.is_empty() }
    pub fn can_redo(&self) -> bool { !self.redo_stack.is_empty() }
    pub fn clear_history(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
    }
    pub fn set_max_undo_depth(&mut self, depth: usize) { self.max_undo_depth = depth; }
}

impl Default for BrushPaintingEngine { fn default() -> Self { Self::new(Brush::default()) } }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_color() {
        let c = Color::new(0.5, 0.6, 0.7, 1.0);
        assert_eq!(c.r, 0.5);
    }

    #[test]
    fn test_falloff_linear() {
        assert_eq!(FalloffType::Linear.evaluate(0.0), 1.0);
        assert_eq!(FalloffType::Linear.evaluate(1.0), 0.0);
    }

    #[test]
    fn test_brush() {
        let b = Brush::new();
        assert!(b.radius > 0.0);
        assert_eq!(b.intensity_at(0.0), 1.0);
        assert_eq!(b.intensity_at(b.radius * 2.0), 0.0);
    }

    #[test]
    fn test_stroke() {
        let b = Brush::new();
        let mut s = Stroke::new(b, 1);
        s.add_point(Vec2::new(0.0, 0.0), 1.0);
        assert_eq!(s.point_count(), 1);
    }

    #[test]
    fn test_engine() {
        let mut e = BrushPaintingEngine::new(Brush::new());
        e.start_stroke(1);
        e.add_point(Vec2::new(0.0, 0.0), 1.0);
        e.end_stroke();
        assert!(e.can_undo());
    }

    #[test]
    fn test_undo_redo() {
        let mut e = BrushPaintingEngine::new(Brush::new());
        e.start_stroke(1);
        e.add_point(Vec2::new(0.0, 0.0), 1.0);
        e.end_stroke();
        e.undo();
        assert!(e.can_redo());
    }

    #[test]
    fn test_footprint() {
        let f = BrushFootprint::Circle { center: Vec2::ZERO, radius: 10.0 };
        assert!(f.contains(Vec2::ZERO));
        assert!(!f.contains(Vec2::new(20.0, 0.0)));
    }

    #[test]
    fn test_color_clamp() {
        let c = Color::new(1.5, -0.5, 0.5, 2.0);
        let clamped = c.clamp();
        assert!(clamped.r <= 1.0 && clamped.r >= 0.0);
    }

    #[test]
    fn test_brush_shapes() {
        let _c = BrushShape::Circular;
        let _s = BrushShape::Square;
        let _t = BrushShape::Triangle;
    }

    #[test]
    fn test_color_blend() {
        let fg = Color::new(1.0, 0.0, 0.0, 1.0);
        let bg = Color::new(0.0, 1.0, 0.0, 1.0);
        let result = fg.blend_over(bg, 1.0);
        assert!(result.r > 0.5);
    }

    #[test]
    fn test_pressure_clamp() {
        let b = Brush::new();
        let mut s = Stroke::new(b, 1);
        s.add_point(Vec2::ZERO, 1.5);
        s.add_point(Vec2::ZERO, -0.5);
        assert!(s.points[0].pressure <= 1.0);
        assert!(s.points[1].pressure >= 0.0);
    }

    #[test]
    fn test_max_undo() {
        let mut e = BrushPaintingEngine::new(Brush::new());
        e.set_max_undo_depth(5);
        for i in 0..10 {
            e.start_stroke(i);
            e.add_point(Vec2::ZERO, 1.0);
            e.end_stroke();
        }
        assert_eq!(e.undo_count(), 5);
    }

    #[test]
    fn test_falloff_quadratic() {
        let mid = FalloffType::Quadratic.evaluate(0.5);
        let quarter = FalloffType::Quadratic.evaluate(0.25);
        assert!(quarter > mid);
    }

    #[test]
    fn test_brush_footprint_square() {
        let mut b = Brush::new();
        b.shape = BrushShape::Square;
        let fp = b.get_footprint(Vec2::ZERO);
        match fp {
            BrushFootprint::Square { .. } => {},
            _ => panic!("Expected square"),
        }
    }
}
