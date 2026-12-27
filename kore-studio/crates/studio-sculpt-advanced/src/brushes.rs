use glam::Vec3;
use std::f32::consts::PI;

/// Brush types for sculpting operations
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrushType {
    Draw,
    Smooth,
    Grab,
    Crease,
    Flatten,
    Pinch,
    Enhance,
    Erase,
    Twist,
    Clay,
}

/// Brush falloff curve
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Falloff {
    Linear,
    Smooth,
    Sphere,
    Constant,
}

/// Advanced sculpting brush
#[derive(Clone, Debug)]
pub struct Brush {
    pub brush_type: BrushType,
    pub radius: f32,
    pub strength: f32,
    pub falloff: Falloff,
    pub hardness: f32,
    pub spacing: f32,
}

impl Brush {
    pub fn new(brush_type: BrushType, radius: f32) -> Self {
        Self {
            brush_type,
            radius,
            strength: 1.0,
            falloff: Falloff::Smooth,
            hardness: 0.5,
            spacing: 0.1,
        }
    }

    pub fn with_strength(mut self, strength: f32) -> Self {
        self.strength = strength.max(0.0).min(1.0);
        self
    }

    pub fn with_falloff(mut self, falloff: Falloff) -> Self {
        self.falloff = falloff;
        self
    }

    pub fn with_hardness(mut self, hardness: f32) -> Self {
        self.hardness = hardness.max(0.0).min(1.0);
        self
    }

    pub fn with_spacing(mut self, spacing: f32) -> Self {
        self.spacing = spacing.max(0.0).min(1.0);
        self
    }

    /// Calculate falloff for a given distance from brush center
    pub fn calculate_falloff(&self, distance: f32) -> f32 {
        if distance > self.radius {
            return 0.0;
        }

        let normalized = distance / self.radius;
        let hardness_factor = self.hardness;

        match self.falloff {
            Falloff::Linear => (1.0 - normalized).max(0.0),
            Falloff::Smooth => {
                let t = normalized.max(0.0).min(1.0);
                let smooth = 1.0 - (3.0 * t * t - 2.0 * t * t * t);
                (smooth - (1.0 - hardness_factor)).max(0.0)
            }
            Falloff::Sphere => {
                let t = normalized.max(0.0).min(1.0);
                let sphere = (1.0 - t * t).sqrt();
                (sphere - (1.0 - hardness_factor)).max(0.0)
            }
            Falloff::Constant => {
                if normalized <= hardness_factor {
                    1.0
                } else {
                    ((1.0 - normalized) / (1.0 - hardness_factor)).max(0.0)
                }
            }
        }
    }

    /// Apply brush deformation to a vertex
    pub fn apply_draw(&self, vertex: Vec3, brush_center: Vec3, direction: Vec3) -> Vec3 {
        let dist = vertex.distance(brush_center);
        let falloff = self.calculate_falloff(dist);
        vertex + direction * falloff * self.strength
    }

    /// Apply smooth brush (average with neighbors)
    pub fn apply_smooth(&self, vertex: Vec3, brush_center: Vec3, neighbor_average: Vec3) -> Vec3 {
        let dist = vertex.distance(brush_center);
        let falloff = self.calculate_falloff(dist);
        vertex.lerp(neighbor_average, falloff * self.strength)
    }

    /// Apply grab brush (direct displacement)
    pub fn apply_grab(&self, vertex: Vec3, brush_center: Vec3, grab_delta: Vec3) -> Vec3 {
        let dist = vertex.distance(brush_center);
        let falloff = self.calculate_falloff(dist);
        vertex + grab_delta * falloff * self.strength
    }

    /// Apply crease brush
    pub fn apply_crease(&self, vertex: Vec3, brush_center: Vec3, direction: Vec3) -> Vec3 {
        let dist = vertex.distance(brush_center);
        let falloff = self.calculate_falloff(dist);
        let intensity = falloff * falloff * self.strength;
        vertex + direction * intensity
    }

    /// Apply flatten brush
    pub fn apply_flatten(&self, vertex: Vec3, brush_center: Vec3, flatten_plane: Vec3) -> Vec3 {
        let dist = vertex.distance(brush_center);
        let falloff = self.calculate_falloff(dist);
        let to_plane = vertex.project_onto(flatten_plane);
        vertex.lerp(to_plane, falloff * self.strength)
    }

    /// Apply pinch brush
    pub fn apply_pinch(&self, vertex: Vec3, brush_center: Vec3) -> Vec3 {
        let dist = vertex.distance(brush_center);
        if dist > self.radius {
            return vertex;
        }

        let falloff = self.calculate_falloff(dist);
        let direction = (brush_center - vertex).normalize();
        vertex + direction * falloff * self.strength * dist
    }

    /// Apply enhance brush (exaggerate displacement)
    pub fn apply_enhance(&self, vertex: Vec3, brush_center: Vec3, normal: Vec3) -> Vec3 {
        let dist = vertex.distance(brush_center);
        let falloff = self.calculate_falloff(dist);
        let intensity = falloff * falloff * falloff * self.strength;
        vertex + normal * intensity
    }

    /// Apply twist brush
    pub fn apply_twist(&self, vertex: Vec3, brush_center: Vec3, axis: Vec3) -> Vec3 {
        let relative = vertex - brush_center;
        let dist = relative.length();

        if dist > self.radius || dist < 0.001 {
            return vertex;
        }

        let falloff = self.calculate_falloff(dist);
        let angle = falloff * PI * 0.5 * self.strength;

        let radial = relative - relative.project_onto(axis);
        let tangent = axis.cross(radial).normalize();

        let cos_a = angle.cos();
        let sin_a = angle.sin();

        let rotated = radial * cos_a + tangent * radial.length() * sin_a;
        brush_center + rotated + relative.project_onto(axis)
    }

    /// Apply clay brush (layering)
    pub fn apply_clay(&self, vertex: Vec3, brush_center: Vec3, normal: Vec3) -> Vec3 {
        let dist = vertex.distance(brush_center);
        let falloff = self.calculate_falloff(dist);
        let thickness = falloff * self.strength * self.radius * 0.1;
        vertex + normal * thickness
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_brush_creation() {
        let brush = Brush::new(BrushType::Draw, 1.0);
        assert_eq!(brush.brush_type, BrushType::Draw);
        assert_eq!(brush.radius, 1.0);
        assert_eq!(brush.strength, 1.0);
    }

    #[test]
    fn test_brush_builder_pattern() {
        let brush = Brush::new(BrushType::Smooth, 2.0)
            .with_strength(0.5)
            .with_falloff(Falloff::Linear)
            .with_hardness(0.7);

        assert_eq!(brush.strength, 0.5);
        assert_eq!(brush.falloff, Falloff::Linear);
        assert_eq!(brush.hardness, 0.7);
    }

    #[test]
    fn test_falloff_linear() {
        let brush = Brush::new(BrushType::Draw, 10.0).with_falloff(Falloff::Linear);
        assert!(brush.calculate_falloff(0.0) > 0.99);
        assert!(brush.calculate_falloff(5.0) > 0.4);
        assert!(brush.calculate_falloff(9.9) > 0.0);
        assert_eq!(brush.calculate_falloff(10.0), 0.0);
    }

    #[test]
    fn test_falloff_sphere() {
        let brush = Brush::new(BrushType::Draw, 10.0).with_falloff(Falloff::Sphere);
        assert!(brush.calculate_falloff(0.0) > 0.0);
        assert!(brush.calculate_falloff(5.0) > brush.calculate_falloff(8.0));
        assert!(brush.calculate_falloff(10.0) >= 0.0);
    }

    #[test]
    fn test_falloff_smooth() {
        let brush = Brush::new(BrushType::Draw, 10.0).with_falloff(Falloff::Smooth);
        let f0 = brush.calculate_falloff(0.0);
        let f5 = brush.calculate_falloff(5.0);
        let f9 = brush.calculate_falloff(9.0);
        assert!(f0 > f5);
        assert!(f5 > f9);
        assert!(brush.calculate_falloff(10.0) >= 0.0);
    }

    #[test]
    fn test_falloff_constant() {
        let brush = Brush::new(BrushType::Draw, 10.0)
            .with_falloff(Falloff::Constant)
            .with_hardness(0.5);
        assert!(brush.calculate_falloff(4.9) > 0.99);
        assert!(brush.calculate_falloff(5.0) >= 0.0);
        assert!(brush.calculate_falloff(10.0) >= 0.0);
    }

    #[test]
    fn test_apply_draw() {
        let brush = Brush::new(BrushType::Draw, 10.0).with_strength(1.0);
        let vertex = Vec3::new(0.0, 0.0, 0.0);
        let brush_center = Vec3::new(0.0, 0.0, 10.0);
        let direction = Vec3::new(0.0, 0.0, 1.0);

        let result = brush.apply_draw(vertex, brush_center, direction);
        assert!(result.z > 0.0);
    }

    #[test]
    fn test_apply_grab() {
        let brush = Brush::new(BrushType::Grab, 5.0).with_strength(1.0);
        let vertex = Vec3::new(0.0, 0.0, 0.0);
        let brush_center = Vec3::new(2.5, 0.0, 0.0);
        let grab_delta = Vec3::new(1.0, 0.0, 0.0);

        let result = brush.apply_grab(vertex, brush_center, grab_delta);
        assert!(result.x > vertex.x);
    }

    #[test]
    fn test_apply_smooth() {
        let brush = Brush::new(BrushType::Smooth, 5.0).with_strength(0.5);
        let vertex = Vec3::new(0.0, 0.0, 0.0);
        let brush_center = Vec3::new(0.0, 0.0, 2.5);
        let neighbor_avg = Vec3::new(1.0, 1.0, 1.0);

        let result = brush.apply_smooth(vertex, brush_center, neighbor_avg);
        assert!(result.x > 0.0 && result.x < neighbor_avg.x);
    }

    #[test]
    fn test_apply_pinch() {
        let brush = Brush::new(BrushType::Pinch, 10.0).with_strength(1.0);
        let vertex = Vec3::new(10.0, 0.0, 0.0);
        let brush_center = Vec3::new(0.0, 0.0, 0.0);

        let result = brush.apply_pinch(vertex, brush_center);
        assert!(result.distance(brush_center) < vertex.distance(brush_center));
    }

    #[test]
    fn test_apply_twist() {
        let brush = Brush::new(BrushType::Twist, 10.0).with_strength(0.5);
        let vertex = Vec3::new(10.0, 0.0, 0.0);
        let brush_center = Vec3::new(0.0, 0.0, 0.0);
        let axis = Vec3::new(0.0, 0.0, 1.0);

        let result = brush.apply_twist(vertex, brush_center, axis);
        assert!(result.distance(brush_center) > 0.0);
    }

    #[test]
    fn test_apply_clay() {
        let brush = Brush::new(BrushType::Clay, 5.0).with_strength(0.5);
        let vertex = Vec3::new(0.0, 0.0, 0.0);
        let brush_center = Vec3::new(0.0, 0.0, 2.5);
        let normal = Vec3::new(0.0, 0.0, 1.0);

        let result = brush.apply_clay(vertex, brush_center, normal);
        assert!(result.z > vertex.z);
    }

    #[test]
    fn test_apply_crease() {
        let brush = Brush::new(BrushType::Crease, 10.0).with_strength(1.0);
        let vertex = Vec3::new(0.0, 0.0, 0.0);
        let brush_center = Vec3::new(5.0, 0.0, 0.0);
        let direction = Vec3::new(0.0, 1.0, 0.0);

        let result = brush.apply_crease(vertex, brush_center, direction);
        assert!(result.y > vertex.y);
    }

    #[test]
    fn test_apply_enhance() {
        let brush = Brush::new(BrushType::Enhance, 10.0).with_strength(0.5);
        let vertex = Vec3::new(0.0, 0.0, 0.0);
        let brush_center = Vec3::new(5.0, 0.0, 0.0);
        let normal = Vec3::new(0.0, 0.0, 1.0);

        let result = brush.apply_enhance(vertex, brush_center, normal);
        assert!(result.z > vertex.z);
    }

    #[test]
    fn test_brush_strength_clipping() {
        let brush = Brush::new(BrushType::Draw, 1.0).with_strength(2.0);
        assert_eq!(brush.strength, 1.0);

        let brush = Brush::new(BrushType::Draw, 1.0).with_strength(-0.5);
        assert_eq!(brush.strength, 0.0);
    }

    #[test]
    fn test_brush_all_types() {
        let types = vec![
            BrushType::Draw,
            BrushType::Smooth,
            BrushType::Grab,
            BrushType::Crease,
            BrushType::Flatten,
            BrushType::Pinch,
            BrushType::Enhance,
            BrushType::Erase,
            BrushType::Twist,
            BrushType::Clay,
        ];

        for brush_type in types {
            let brush = Brush::new(brush_type, 5.0);
            assert_eq!(brush.brush_type, brush_type);
        }
    }

    #[test]
    fn test_brush_spacing() {
        let brush = Brush::new(BrushType::Draw, 1.0).with_spacing(0.05);
        assert_eq!(brush.spacing, 0.05);
    }

    #[test]
    fn test_brush_hardness_variation() {
        let brush_soft = Brush::new(BrushType::Draw, 10.0)
            .with_falloff(Falloff::Smooth)
            .with_hardness(0.2);
        let brush_hard = Brush::new(BrushType::Draw, 10.0)
            .with_falloff(Falloff::Smooth)
            .with_hardness(0.8);

        let soft_falloff = brush_soft.calculate_falloff(5.0);
        let hard_falloff = brush_hard.calculate_falloff(5.0);
        assert_ne!(soft_falloff, hard_falloff);
    }

    #[test]
    fn test_falloff_symmetry() {
        let brush = Brush::new(BrushType::Draw, 10.0);
        let f1 = brush.calculate_falloff(3.0);
        let f2 = brush.calculate_falloff(3.0);
        assert_eq!(f1, f2);
    }

    #[test]
    fn test_brush_persistence() {
        let mut brush = Brush::new(BrushType::Draw, 5.0);
        brush = brush.with_strength(0.75).with_hardness(0.6);

        let f1 = brush.calculate_falloff(2.5);
        brush = brush.with_strength(0.75);
        let f2 = brush.calculate_falloff(2.5);
        assert_eq!(f1, f2);
    }

    #[test]
    fn test_brush_zero_radius() {
        let brush = Brush::new(BrushType::Draw, 0.0001);
        assert_eq!(brush.calculate_falloff(0.0), 0.0);
    }

    #[test]
    fn test_brush_large_radius() {
        let brush = Brush::new(BrushType::Draw, 1000.0);
        assert!(brush.calculate_falloff(500.0) > 0.0);
        assert!(brush.calculate_falloff(999.0) > 0.0);
    }
}
