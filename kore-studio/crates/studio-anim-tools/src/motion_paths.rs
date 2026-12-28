//! Motion path animation: Spline-based paths.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vec3 {
    pub fn new(x: f32, y: f32, z: f32) -> Self {
        Vec3 { x, y, z }
    }

    pub const ZERO: Self = Vec3 { x: 0.0, y: 0.0, z: 0.0 };
    pub const X: Self = Vec3 { x: 1.0, y: 0.0, z: 0.0 };
    pub const Y: Self = Vec3 { x: 0.0, y: 1.0, z: 0.0 };
    pub const Z: Self = Vec3 { x: 0.0, y: 0.0, z: 1.0 };

    pub fn length(&self) -> f32 {
        (self.x * self.x + self.y * self.y + self.z * self.z).sqrt()
    }

    pub fn normalize_or_zero(&self) -> Self {
        let len = self.length();
        if len > 1e-6 {
            Vec3 {
                x: self.x / len,
                y: self.y / len,
                z: self.z / len,
            }
        } else {
            Vec3::ZERO
        }
    }

    pub fn lerp(&self, other: Vec3, t: f32) -> Self {
        Vec3 {
            x: self.x + (other.x - self.x) * t,
            y: self.y + (other.y - self.y) * t,
            z: self.z + (other.z - self.z) * t,
        }
    }
}

impl std::ops::Sub for Vec3 {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        Vec3 {
            x: self.x - other.x,
            y: self.y - other.y,
            z: self.z - other.z,
        }
    }
}

#[derive(Clone, Debug)]
pub struct PathControlPoint {
    pub position: Vec3,
}

impl PathControlPoint {
    pub fn new(position: Vec3) -> Self {
        PathControlPoint { position }
    }
}

pub struct MotionPath {
    control_points: Vec<PathControlPoint>,
    total_length: f32,
}

impl MotionPath {
    pub fn new() -> Self {
        MotionPath {
            control_points: Vec::new(),
            total_length: 0.0,
        }
    }

    pub fn add_position(&mut self, position: Vec3) {
        self.control_points.push(PathControlPoint::new(position));
        self.recompute_length();
    }

    fn recompute_length(&mut self) {
        self.total_length = 0.0;
        for i in 0..self.control_points.len() - 1 {
            let p0 = self.control_points[i].position;
            let p1 = self.control_points[i + 1].position;
            self.total_length += (p1 - p0).length();
        }
    }

    pub fn evaluate_position(&self, distance: f32) -> Vec3 {
        if self.control_points.is_empty() {
            return Vec3::ZERO;
        }

        let clamped = distance.clamp(0.0, self.total_length);
        let mut accumulated = 0.0;

        for i in 0..self.control_points.len() - 1 {
            let p0 = self.control_points[i].position;
            let p1 = self.control_points[i + 1].position;
            let seg_len = (p1 - p0).length();

            if accumulated + seg_len >= clamped {
                let t = if seg_len > 1e-6 {
                    (clamped - accumulated) / seg_len
                } else {
                    0.0
                };
                return p0.lerp(p1, t);
            }

            accumulated += seg_len;
        }

        self.control_points[self.control_points.len() - 1].position
    }

    pub fn evaluate_tangent(&self, distance: f32) -> Vec3 {
        if self.control_points.len() < 2 {
            return Vec3::Z;
        }

        let eps = 0.001;
        let p1 = self.evaluate_position(distance - eps);
        let p2 = self.evaluate_position(distance + eps);

        (p2 - p1).normalize_or_zero()
    }

    pub fn get_total_length(&self) -> f32 {
        self.total_length
    }

    pub fn get_control_points(&self) -> &[PathControlPoint] {
        &self.control_points
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create_path() {
        let path = MotionPath::new();
        assert!(path.control_points.is_empty());
    }

    #[test]
    fn test_add_point() {
        let mut path = MotionPath::new();
        path.add_position(Vec3::ZERO);
        path.add_position(Vec3::X);
        assert_eq!(path.get_control_points().len(), 2);
    }

    #[test]
    fn test_path_length() {
        let mut path = MotionPath::new();
        path.add_position(Vec3::ZERO);
        path.add_position(Vec3::new(1.0, 0.0, 0.0));
        assert!((path.get_total_length() - 1.0).abs() < 1e-6);
    }

    #[test]
    fn test_evaluate_at_start() {
        let mut path = MotionPath::new();
        path.add_position(Vec3::ZERO);
        path.add_position(Vec3::X);
        let pos = path.evaluate_position(0.0);
        assert_eq!(pos, Vec3::ZERO);
    }

    #[test]
    fn test_evaluate_at_end() {
        let mut path = MotionPath::new();
        path.add_position(Vec3::ZERO);
        path.add_position(Vec3::new(10.0, 0.0, 0.0));
        let len = path.get_total_length();
        let pos = path.evaluate_position(len);
        assert!((pos.x - 10.0).abs() < 1e-6);
    }

    #[test]
    fn test_evaluate_mid() {
        let mut path = MotionPath::new();
        path.add_position(Vec3::ZERO);
        path.add_position(Vec3::new(10.0, 0.0, 0.0));
        let len = path.get_total_length();
        let pos = path.evaluate_position(len / 2.0);
        assert!((pos.x - 5.0).abs() < 1e-6);
    }

    #[test]
    fn test_evaluate_tangent() {
        let mut path = MotionPath::new();
        path.add_position(Vec3::ZERO);
        path.add_position(Vec3::X);
        let tang = path.evaluate_tangent(0.0);
        assert!(tang.x > 0.9);
    }

    #[test]
    fn test_deterministic() {
        let mut path = MotionPath::new();
        path.add_position(Vec3::ZERO);
        path.add_position(Vec3::X);
        let p1 = path.evaluate_position(0.5);
        let p2 = path.evaluate_position(0.5);
        assert_eq!(p1, p2);
    }

    #[test]
    fn test_curved_path() {
        let mut path = MotionPath::new();
        path.add_position(Vec3::ZERO);
        path.add_position(Vec3::new(1.0, 1.0, 0.0));
        path.add_position(Vec3::new(2.0, 0.0, 0.0));
        assert!(path.get_total_length() > 2.0);
    }

    #[test]
    fn test_clamped_distance() {
        let mut path = MotionPath::new();
        path.add_position(Vec3::ZERO);
        path.add_position(Vec3::new(1.0, 0.0, 0.0));
        let pos = path.evaluate_position(100.0);
        assert!((pos.x - 1.0).abs() < 1e-6);
    }

    #[test]
    fn test_negative_distance_clamped() {
        let mut path = MotionPath::new();
        path.add_position(Vec3::ZERO);
        path.add_position(Vec3::new(1.0, 0.0, 0.0));
        let pos = path.evaluate_position(-10.0);
        assert_eq!(pos, Vec3::ZERO);
    }

    #[test]
    fn test_3d_path() {
        let mut path = MotionPath::new();
        path.add_position(Vec3::ZERO);
        path.add_position(Vec3::new(1.0, 1.0, 1.0));

        let len = path.get_total_length();
        let expected = (3.0_f32).sqrt();
        assert!((len - expected).abs() < 1e-6);
    }

    #[test]
    fn test_3d_evaluation() {
        let mut path = MotionPath::new();
        path.add_position(Vec3::ZERO);
        path.add_position(Vec3::new(2.0, 2.0, 2.0));

        let len = path.get_total_length();
        let pos = path.evaluate_position(len / 2.0);
        assert!((pos.x - 1.0).abs() < 1e-6);
        assert!((pos.y - 1.0).abs() < 1e-6);
        assert!((pos.z - 1.0).abs() < 1e-6);
    }

    #[test]
    fn test_zero_length_segment() {
        let mut path = MotionPath::new();
        path.add_position(Vec3::ZERO);
        path.add_position(Vec3::ZERO);
        path.add_position(Vec3::new(1.0, 0.0, 0.0));

        // Should handle zero-length segment gracefully
        let pos = path.evaluate_position(0.5);
        assert_eq!(pos, Vec3::new(0.5, 0.0, 0.0));
    }

    #[test]
    fn test_tangent_at_end() {
        let mut path = MotionPath::new();
        path.add_position(Vec3::ZERO);
        path.add_position(Vec3::new(10.0, 0.0, 0.0));

        let len = path.get_total_length();
        let tang = path.evaluate_tangent(len);
        assert!(tang.x > 0.9);
    }

    #[test]
    fn test_control_point_construction() {
        let cp = PathControlPoint::new(Vec3::new(1.0, 2.0, 3.0));
        assert_eq!(cp.position.x, 1.0);
        assert_eq!(cp.position.y, 2.0);
        assert_eq!(cp.position.z, 3.0);
    }

    #[test]
    fn test_vec3_length() {
        let v = Vec3::new(3.0, 4.0, 0.0);
        assert!((v.length() - 5.0).abs() < 1e-6);
    }

    #[test]
    fn test_vec3_normalize() {
        let v = Vec3::new(3.0, 4.0, 0.0).normalize_or_zero();
        assert!((v.x - 0.6).abs() < 1e-6);
        assert!((v.y - 0.8).abs() < 1e-6);
        assert!((v.z - 0.0).abs() < 1e-6);
    }

    #[test]
    fn test_vec3_lerp() {
        let v1 = Vec3::ZERO;
        let v2 = Vec3::new(10.0, 10.0, 10.0);
        let v = v1.lerp(v2, 0.5);
        assert!((v.x - 5.0).abs() < 1e-6);
        assert!((v.y - 5.0).abs() < 1e-6);
        assert!((v.z - 5.0).abs() < 1e-6);
    }

    #[test]
    fn test_vec3_operations() {
        let v1 = Vec3::new(5.0, 5.0, 5.0);
        let v2 = Vec3::new(2.0, 2.0, 2.0);
        let v = v1 - v2;
        assert_eq!(v.x, 3.0);
        assert_eq!(v.y, 3.0);
        assert_eq!(v.z, 3.0);
    }
}
