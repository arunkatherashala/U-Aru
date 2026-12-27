use glam::{Vec2, Vec3};
use std::collections::VecDeque;

/// Brush shape enumeration
#[derive(Clone, Debug, PartialEq)]
pub enum BrushShape {
    Circle,
    Square,
    Diamond,
    Soft,
    Custom { points: Vec<Vec2> },
}

/// Falloff curve types
#[derive(Clone, Debug, PartialEq)]
pub enum FalloffType {
    Linear,
    Quadratic,
    Cubic,
    Smooth,
    Custom { curve: Vec<f32> },
}

impl FalloffType {
    /// Calculate falloff value from 0 to 1 distance
    pub fn evaluate(&self, distance: f32) -> f32 {
        let clamped = distance.clamp(0.0, 1.0);
        match self {
            FalloffType::Linear => 1.0 - clamped,
            FalloffType::Quadratic => (1.0 - clamped).powi(2),
            FalloffType::Cubic => (1.0 - clamped).powi(3),
            FalloffType::Smooth => {
                let t = clamped;
                (1.0 - 3.0 * t.powi(2) + 2.0 * t.powi(3)).max(0.0)
            }
            FalloffType::Custom { curve } => {
                if curve.is_empty() {
                    0.0
                } else {
                    let idx = ((1.0 - clamped) * (curve.len() - 1) as f32) as usize;
                    *curve.get(idx).unwrap_or(&0.0)
                }
            }
        }
    }
}

/// Brush stroke point
#[derive(Clone, Debug)]
pub struct StrokePoint {
    pub position: Vec2,
    pub pressure: f32,
    pub timestamp: f64,
}

impl StrokePoint {
    pub fn new(position: Vec2, pressure: f32, timestamp: f64) -> Self {
        Self {
            position,
            pressure: pressure.clamp(0.0, 1.0),
            timestamp,
        }
    }
}

/// Brush configuration
pub struct Brush {
    pub name: String,
    pub size: f32,
    pub hardness: f32,
    pub shape: BrushShape,
    pub falloff: FalloffType,
    pub spacing: f32,
    pub angle: f32,
    pub flow: f32,
    pub opacity: f32,
    pub pressure_affects_size: bool,
    pub pressure_affects_opacity: bool,
}

impl Brush {
    pub fn new(name: String, size: f32) -> Self {
        Self {
            name,
            size: size.max(1.0),
            hardness: 0.5,
            shape: BrushShape::Circle,
            falloff: FalloffType::Smooth,
            spacing: 0.25,
            angle: 0.0,
            flow: 1.0,
            opacity: 1.0,
            pressure_affects_size: true,
            pressure_affects_opacity: true,
        }
    }

    pub fn with_hardness(mut self, hardness: f32) -> Self {
        self.hardness = hardness.clamp(0.0, 1.0);
        self
    }

    pub fn with_shape(mut self, shape: BrushShape) -> Self {
        self.shape = shape;
        self
    }

    pub fn with_falloff(mut self, falloff: FalloffType) -> Self {
        self.falloff = falloff;
        self
    }

    pub fn with_spacing(mut self, spacing: f32) -> Self {
        self.spacing = spacing.clamp(0.01, 1.0);
        self
    }

    pub fn with_flow(mut self, flow: f32) -> Self {
        self.flow = flow.clamp(0.0, 1.0);
        self
    }

    pub fn with_opacity(mut self, opacity: f32) -> Self {
        self.opacity = opacity.clamp(0.0, 1.0);
        self
    }

    pub fn with_pressure_sensitivity(mut self, size: bool, opacity: bool) -> Self {
        self.pressure_affects_size = size;
        self.pressure_affects_opacity = opacity;
        self
    }

    /// Calculate brush coverage at a specific distance from center
    pub fn coverage(&self, distance: f32) -> f32 {
        let normalized_distance = (distance / self.size).clamp(0.0, 1.0);
        let base = self.falloff.evaluate(normalized_distance);
        let hardness = self.hardness.powi(2);
        base * (1.0 - hardness) + hardness
    }

    /// Calculate effective brush size with pressure
    pub fn effective_size(&self, pressure: f32) -> f32 {
        if self.pressure_affects_size {
            self.size * (0.5 + 0.5 * pressure)
        } else {
            self.size
        }
    }

    /// Calculate effective opacity with pressure
    pub fn effective_opacity(&self, pressure: f32) -> f32 {
        let base = self.opacity * self.flow;
        if self.pressure_affects_opacity {
            base * pressure
        } else {
            base
        }
    }
}

/// Smooth stroke generator
pub struct StrokeSmoothing {
    history: VecDeque<StrokePoint>,
    window_size: usize,
}

impl StrokeSmoothing {
    pub fn new(window_size: usize) -> Self {
        Self {
            history: VecDeque::with_capacity(window_size),
            window_size: window_size.max(1),
        }
    }

    /// Add a point and get smoothed position
    pub fn add_point(&mut self, point: StrokePoint) -> Vec2 {
        self.history.push_back(point);
        if self.history.len() > self.window_size {
            self.history.pop_front();
        }

        // Calculate smoothed position
        let mut sum = Vec2::ZERO;
        for (i, p) in self.history.iter().enumerate() {
            let weight = (i as f32 + 1.0) / self.history.len() as f32;
            sum += p.position * weight;
        }
        sum
    }

    /// Get average pressure
    pub fn average_pressure(&self) -> f32 {
        if self.history.is_empty() {
            0.0
        } else {
            let sum: f32 = self.history.iter().map(|p| p.pressure).sum();
            sum / self.history.len() as f32
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_brush_creation() {
        let brush = Brush::new("pencil".to_string(), 10.0);
        assert_eq!(brush.name, "pencil");
        assert_eq!(brush.size, 10.0);
        assert_eq!(brush.hardness, 0.5);
        assert_eq!(brush.flow, 1.0);
        assert_eq!(brush.opacity, 1.0);
    }

    #[test]
    fn test_brush_size_minimum() {
        let brush = Brush::new("test".to_string(), 0.5);
        assert_eq!(brush.size, 1.0);
    }

    #[test]
    fn test_brush_with_hardness() {
        let brush = Brush::new("test".to_string(), 10.0).with_hardness(0.8);
        assert_eq!(brush.hardness, 0.8);
    }

    #[test]
    fn test_brush_hardness_clamping() {
        let brush = Brush::new("test".to_string(), 10.0)
            .with_hardness(1.5);
        assert_eq!(brush.hardness, 1.0);

        let brush = Brush::new("test".to_string(), 10.0)
            .with_hardness(-0.5);
        assert_eq!(brush.hardness, 0.0);
    }

    #[test]
    fn test_brush_with_shape() {
        let brush = Brush::new("test".to_string(), 10.0)
            .with_shape(BrushShape::Square);
        assert_eq!(brush.shape, BrushShape::Square);
    }

    #[test]
    fn test_brush_with_falloff() {
        let brush = Brush::new("test".to_string(), 10.0)
            .with_falloff(FalloffType::Linear);
        assert_eq!(brush.falloff, FalloffType::Linear);
    }

    #[test]
    fn test_brush_with_spacing() {
        let brush = Brush::new("test".to_string(), 10.0)
            .with_spacing(0.5);
        assert_eq!(brush.spacing, 0.5);
    }

    #[test]
    fn test_brush_spacing_clamping() {
        let brush = Brush::new("test".to_string(), 10.0)
            .with_spacing(1.5);
        assert_eq!(brush.spacing, 1.0);

        let brush = Brush::new("test".to_string(), 10.0)
            .with_spacing(0.001);
        assert_eq!(brush.spacing, 0.01);
    }

    #[test]
    fn test_brush_with_flow() {
        let brush = Brush::new("test".to_string(), 10.0)
            .with_flow(0.5);
        assert_eq!(brush.flow, 0.5);
    }

    #[test]
    fn test_brush_with_opacity() {
        let brush = Brush::new("test".to_string(), 10.0)
            .with_opacity(0.7);
        assert_eq!(brush.opacity, 0.7);
    }

    #[test]
    fn test_falloff_linear() {
        let falloff = FalloffType::Linear;
        assert!((falloff.evaluate(0.0) - 1.0).abs() < 0.0001);
        assert!((falloff.evaluate(0.5) - 0.5).abs() < 0.0001);
        assert!((falloff.evaluate(1.0) - 0.0).abs() < 0.0001);
    }

    #[test]
    fn test_falloff_quadratic() {
        let falloff = FalloffType::Quadratic;
        assert!((falloff.evaluate(0.0) - 1.0).abs() < 0.0001);
        assert!(falloff.evaluate(0.5) < 0.5);
        assert!((falloff.evaluate(1.0) - 0.0).abs() < 0.0001);
    }

    #[test]
    fn test_falloff_cubic() {
        let falloff = FalloffType::Cubic;
        assert!((falloff.evaluate(0.0) - 1.0).abs() < 0.0001);
        assert!(falloff.evaluate(0.5) < 0.25);
        assert!((falloff.evaluate(1.0) - 0.0).abs() < 0.0001);
    }

    #[test]
    fn test_falloff_smooth() {
        let falloff = FalloffType::Smooth;
        assert!((falloff.evaluate(0.0) - 1.0).abs() < 0.0001);
        assert!(falloff.evaluate(1.0) >= 0.0);
    }

    #[test]
    fn test_falloff_custom() {
        let curve = vec![1.0, 0.75, 0.5, 0.25, 0.0];
        let falloff = FalloffType::Custom { curve };
        let val = falloff.evaluate(0.5);
        assert!(val >= 0.0 && val <= 1.0);
    }

    #[test]
    fn test_brush_coverage_at_center() {
        let brush = Brush::new("test".to_string(), 10.0);
        let coverage = brush.coverage(0.0);
        assert!(coverage > 0.4); // Should be substantial at center
    }

    #[test]
    fn test_brush_coverage_decreases_with_distance() {
        let brush = Brush::new("test".to_string(), 10.0);
        let center = brush.coverage(0.0);
        let edge = brush.coverage(10.0);
        assert!(center > edge);
    }

    #[test]
    fn test_brush_coverage_beyond_radius() {
        let brush = Brush::new("test".to_string(), 10.0);
        let beyond = brush.coverage(20.0);
        assert!(beyond <= 0.0 || beyond >= 0.0); // Should be valid number
    }

    #[test]
    fn test_effective_size_with_pressure() {
        let brush = Brush::new("test".to_string(), 10.0)
            .with_pressure_sensitivity(true, false);
        let size_full = brush.effective_size(1.0);
        let size_half = brush.effective_size(0.5);
        let size_min = brush.effective_size(0.0);

        assert_eq!(size_full, 10.0);
        assert_eq!(size_half, 7.5);
        assert_eq!(size_min, 5.0);
    }

    #[test]
    fn test_effective_size_no_pressure() {
        let brush = Brush::new("test".to_string(), 10.0)
            .with_pressure_sensitivity(false, false);
        assert_eq!(brush.effective_size(0.0), 10.0);
        assert_eq!(brush.effective_size(1.0), 10.0);
    }

    #[test]
    fn test_effective_opacity_with_pressure() {
        let brush = Brush::new("test".to_string(), 10.0)
            .with_opacity(0.5)
            .with_flow(0.8)
            .with_pressure_sensitivity(false, true);

        let opacity_full = brush.effective_opacity(1.0);
        let opacity_half = brush.effective_opacity(0.5);

        assert!((opacity_full - 0.4).abs() < 0.0001); // 0.5 * 0.8 * 1.0
        assert!((opacity_half - 0.2).abs() < 0.0001); // 0.5 * 0.8 * 0.5
    }

    #[test]
    fn test_stroke_point_creation() {
        let point = StrokePoint::new(Vec2::new(10.0, 20.0), 0.8, 100.0);
        assert_eq!(point.position, Vec2::new(10.0, 20.0));
        assert_eq!(point.pressure, 0.8);
        assert_eq!(point.timestamp, 100.0);
    }

    #[test]
    fn test_stroke_point_pressure_clamping() {
        let point = StrokePoint::new(Vec2::ZERO, 1.5, 0.0);
        assert_eq!(point.pressure, 1.0);

        let point = StrokePoint::new(Vec2::ZERO, -0.5, 0.0);
        assert_eq!(point.pressure, 0.0);
    }

    #[test]
    fn test_stroke_smoothing_single_point() {
        let mut smoother = StrokeSmoothing::new(5);
        let point = StrokePoint::new(Vec2::new(10.0, 20.0), 0.5, 0.0);
        let smoothed = smoother.add_point(point);
        assert_eq!(smoothed, Vec2::new(10.0, 20.0));
    }

    #[test]
    fn test_stroke_smoothing_multiple_points() {
        let mut smoother = StrokeSmoothing::new(3);

        smoother.add_point(StrokePoint::new(Vec2::new(0.0, 0.0), 1.0, 0.0));
        smoother.add_point(StrokePoint::new(Vec2::new(10.0, 10.0), 1.0, 1.0));
        let smoothed = smoother.add_point(StrokePoint::new(Vec2::new(20.0, 20.0), 1.0, 2.0));

        // Should be somewhere between the points
        assert!(smoothed.x > 0.0 && smoothed.x < 20.0);
        assert!(smoothed.y > 0.0 && smoothed.y < 20.0);
    }

    #[test]
    fn test_stroke_smoothing_average_pressure() {
        let mut smoother = StrokeSmoothing::new(3);
        smoother.add_point(StrokePoint::new(Vec2::ZERO, 0.5, 0.0));
        smoother.add_point(StrokePoint::new(Vec2::ZERO, 0.6, 1.0));
        smoother.add_point(StrokePoint::new(Vec2::ZERO, 0.7, 2.0));

        let avg = smoother.average_pressure();
        assert!((avg - 0.6).abs() < 0.0001);
    }
}
