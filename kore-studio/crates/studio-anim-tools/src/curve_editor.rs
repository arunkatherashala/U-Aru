//! Animation curve editor: Bezier curve manipulation.
#[derive(Clone, Debug)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

impl Vec2 {
    pub fn new(x: f32, y: f32) -> Self {
        Vec2 { x, y }
    }

    pub const ZERO: Self = Vec2 { x: 0.0, y: 0.0 };
}

#[derive(Clone, Debug, PartialEq)]
pub enum TangentType {
    Linear, Smooth, Corner,
}

#[derive(Clone, Debug)]
pub struct Keyframe {
    pub time: f32,
    pub value: f32,
    pub in_tangent: Vec2,
    pub out_tangent: Vec2,
    pub tangent_type: TangentType,
}

impl Keyframe {
    pub fn new(time: f32, value: f32) -> Self {
        Keyframe {
            time, value,
            in_tangent: Vec2::ZERO,
            out_tangent: Vec2::ZERO,
            tangent_type: TangentType::Linear,
        }
    }

    pub fn with_smooth_tangents(mut self) -> Self {
        self.tangent_type = TangentType::Smooth;
        self
    }
}

pub struct BezierCurve {
    keyframes: Vec<Keyframe>,
    name: String,
}

impl BezierCurve {
    pub fn new(name: String) -> Self {
        BezierCurve {
            keyframes: Vec::new(),
            name,
        }
    }

    pub fn add_keyframe(&mut self, keyframe: Keyframe) {
        self.keyframes.push(keyframe);
        self.keyframes.sort_by(|a, b| a.time.partial_cmp(&b.time).unwrap_or(std::cmp::Ordering::Equal));
    }

    pub fn get_keyframes(&self) -> &[Keyframe] {
        &self.keyframes
    }

    pub fn evaluate(&self, time: f32) -> f32 {
        if self.keyframes.is_empty() {
            return 0.0;
        }

        if time <= self.keyframes[0].time {
            return self.keyframes[0].value;
        }
        if time >= self.keyframes[self.keyframes.len() - 1].time {
            return self.keyframes[self.keyframes.len() - 1].value;
        }

        for i in 0..self.keyframes.len() - 1 {
            let k0 = &self.keyframes[i];
            let k1 = &self.keyframes[i + 1];

            if time >= k0.time && time <= k1.time {
                let t = (time - k0.time) / (k1.time - k0.time);
                let p0 = k0.value;
                let p1 = k0.value + k0.out_tangent.y;
                let p2 = k1.value - k1.in_tangent.y;
                let p3 = k1.value;

                let mt = 1.0 - t;
                let mt2 = mt * mt;
                let mt3 = mt2 * mt;
                let t2 = t * t;
                let t3 = t2 * t;

                return mt3 * p0 + 3.0 * mt2 * t * p1 + 3.0 * mt * t2 * p2 + t3 * p3;
            }
        }

        self.keyframes[self.keyframes.len() - 1].value
    }

    pub fn get_curve_name(&self) -> &str {
        &self.name
    }
}

pub struct CurvePreset;

impl CurvePreset {
    pub fn linear() -> BezierCurve {
        let mut curve = BezierCurve::new("linear".to_string());
        curve.add_keyframe(Keyframe::new(0.0, 0.0));
        curve.add_keyframe(Keyframe::new(1.0, 1.0));
        curve
    }

    pub fn ease_in() -> BezierCurve {
        let mut curve = BezierCurve::new("ease_in".to_string());
        let mut k0 = Keyframe::new(0.0, 0.0).with_smooth_tangents();
        k0.out_tangent = Vec2::new(0.1, 0.0);
        curve.add_keyframe(k0);
        let mut k1 = Keyframe::new(1.0, 1.0).with_smooth_tangents();
        k1.in_tangent = Vec2::new(0.1, 1.0);
        curve.add_keyframe(k1);
        curve
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create_keyframe() {
        let kf = Keyframe::new(0.5, 0.75);
        assert_eq!(kf.time, 0.5);
        assert_eq!(kf.value, 0.75);
    }

    #[test]
    fn test_add_keyframe() {
        let mut curve = BezierCurve::new("test".to_string());
        curve.add_keyframe(Keyframe::new(0.0, 0.0));
        assert_eq!(curve.get_keyframes().len(), 1);
    }

    #[test]
    fn test_sorted_keyframes() {
        let mut curve = BezierCurve::new("test".to_string());
        curve.add_keyframe(Keyframe::new(0.5, 0.5));
        curve.add_keyframe(Keyframe::new(0.0, 0.0));
        curve.add_keyframe(Keyframe::new(1.0, 1.0));
        let kfs = curve.get_keyframes();
        assert_eq!(kfs[0].time, 0.0);
        assert_eq!(kfs[2].time, 1.0);
    }

    #[test]
    fn test_evaluate_empty() {
        let curve = BezierCurve::new("empty".to_string());
        assert_eq!(curve.evaluate(0.5), 0.0);
    }

    #[test]
    fn test_evaluate_clamped_low() {
        let mut curve = BezierCurve::new("test".to_string());
        curve.add_keyframe(Keyframe::new(0.5, 0.5));
        curve.add_keyframe(Keyframe::new(1.0, 1.0));
        let val = curve.evaluate(0.0);
        assert_eq!(val, 0.5);
    }

    #[test]
    fn test_evaluate_clamped_high() {
        let mut curve = BezierCurve::new("test".to_string());
        curve.add_keyframe(Keyframe::new(0.0, 0.0));
        curve.add_keyframe(Keyframe::new(0.5, 0.5));
        let val = curve.evaluate(1.0);
        assert_eq!(val, 0.5);
    }

    #[test]
    fn test_linear_preset() {
        let curve = CurvePreset::linear();
        assert_eq!(curve.get_curve_name(), "linear");
    }

    #[test]
    fn test_ease_in_preset() {
        let curve = CurvePreset::ease_in();
        assert_eq!(curve.get_curve_name(), "ease_in");
    }

    #[test]
    fn test_deterministic_eval() {
        let mut curve = BezierCurve::new("test".to_string());
        curve.add_keyframe(Keyframe::new(0.0, 0.0));
        curve.add_keyframe(Keyframe::new(1.0, 1.0));
        let v1 = curve.evaluate(0.5);
        let v2 = curve.evaluate(0.5);
        assert_eq!(v1, v2);
    }

    #[test]
    fn test_multiple_keyframes() {
        let mut curve = BezierCurve::new("test".to_string());
        curve.add_keyframe(Keyframe::new(0.0, 0.0));
        curve.add_keyframe(Keyframe::new(0.5, 1.0));
        curve.add_keyframe(Keyframe::new(1.0, 0.0));
        let v = curve.evaluate(0.5);
        assert!(v >= 0.0 && v <= 1.0);
    }

    #[test]
    fn test_keyframe_with_smooth_tangents() {
        let kf = Keyframe::new(0.5, 0.75).with_smooth_tangents();
        assert_eq!(kf.tangent_type, TangentType::Smooth);
    }

    #[test]
    fn test_linear_tangent_type() {
        let kf = Keyframe::new(0.5, 0.75);
        assert_eq!(kf.tangent_type, TangentType::Linear);
    }

    #[test]
    fn test_corner_tangent_type() {
        let mut kf = Keyframe::new(0.5, 0.75);
        kf.tangent_type = TangentType::Corner;
        assert_eq!(kf.tangent_type, TangentType::Corner);
    }

    #[test]
    fn test_set_tangent_values() {
        let mut kf = Keyframe::new(0.5, 0.75);
        kf.in_tangent = Vec2::new(0.1, 0.2);
        kf.out_tangent = Vec2::new(0.3, 0.4);
        assert_eq!(kf.in_tangent.x, 0.1);
        assert_eq!(kf.out_tangent.y, 0.4);
    }

    #[test]
    fn test_bezier_curve_name() {
        let curve = BezierCurve::new("my_curve".to_string());
        assert_eq!(curve.get_curve_name(), "my_curve");
    }

    #[test]
    fn test_linear_curve_evaluation() {
        let curve = CurvePreset::linear();
        let v0 = curve.evaluate(0.0);
        let v1 = curve.evaluate(1.0);
        assert_eq!(v0, 0.0);
        assert_eq!(v1, 1.0);
    }

    #[test]
    fn test_linear_interpolation() {
        let curve = CurvePreset::linear();
        let v = curve.evaluate(0.5);
        assert!((v - 0.5).abs() < 0.01);
    }

    #[test]
    fn test_curve_monotonic() {
        let mut curve = BezierCurve::new("mono".to_string());
        curve.add_keyframe(Keyframe::new(0.0, 0.0));
        curve.add_keyframe(Keyframe::new(1.0, 1.0));

        let v1 = curve.evaluate(0.25);
        let v2 = curve.evaluate(0.5);
        let v3 = curve.evaluate(0.75);
        assert!(v1 < v2);
        assert!(v2 < v3);
    }

    #[test]
    fn test_keyframe_clamping() {
        let mut curve = BezierCurve::new("test".to_string());
        curve.add_keyframe(Keyframe::new(0.2, 0.3));
        curve.add_keyframe(Keyframe::new(0.8, 0.9));

        // Before first keyframe
        assert_eq!(curve.evaluate(-1.0), 0.3);
        // After last keyframe
        assert_eq!(curve.evaluate(2.0), 0.9);
    }

    #[test]
    fn test_interpolation_bounds() {
        let mut curve = BezierCurve::new("test".to_string());
        curve.add_keyframe(Keyframe::new(0.0, 0.0));
        curve.add_keyframe(Keyframe::new(1.0, 2.0));

        for t in [0.0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0].iter() {
            let v = curve.evaluate(*t);
            assert!(v >= 0.0 && v <= 2.0);
        }
    }

    #[test]
    fn test_deterministic_multiple_evals() {
        let mut curve = BezierCurve::new("test".to_string());
        curve.add_keyframe(Keyframe::new(0.0, 0.0));
        curve.add_keyframe(Keyframe::new(1.0, 1.0));

        let samples: Vec<f32> = (0..100)
            .map(|i| curve.evaluate(i as f32 / 100.0))
            .collect();

        let samples2: Vec<f32> = (0..100)
            .map(|i| curve.evaluate(i as f32 / 100.0))
            .collect();

        for (v1, v2) in samples.iter().zip(samples2.iter()) {
            assert!((v1 - v2).abs() < 1e-6);
        }
    }

    #[test]
    fn test_edge_case_single_keyframe() {
        let mut curve = BezierCurve::new("single".to_string());
        curve.add_keyframe(Keyframe::new(0.5, 0.75));

        // Before, at, and after the single keyframe should all return its value
        assert_eq!(curve.evaluate(0.0), 0.75);
        assert_eq!(curve.evaluate(0.5), 0.75);
        assert_eq!(curve.evaluate(1.0), 0.75);
    }

    #[test]
    fn test_negative_values() {
        let mut curve = BezierCurve::new("test".to_string());
        curve.add_keyframe(Keyframe::new(0.0, -1.0));
        curve.add_keyframe(Keyframe::new(1.0, 1.0));

        let v = curve.evaluate(0.5);
        assert!(v >= -1.0 && v <= 1.0);
    }

    #[test]
    fn test_large_values() {
        let mut curve = BezierCurve::new("test".to_string());
        curve.add_keyframe(Keyframe::new(0.0, 0.0));
        curve.add_keyframe(Keyframe::new(1.0, 1000.0));

        let v = curve.evaluate(0.5);
        assert!(v > 0.0 && v < 1000.0);
    }

    #[test]
    fn test_vec2_zero() {
        let v = Vec2::ZERO;
        assert_eq!(v.x, 0.0);
        assert_eq!(v.y, 0.0);
    }

    #[test]
    fn test_vec2_construction() {
        let v = Vec2::new(3.0, 4.0);
        assert_eq!(v.x, 3.0);
        assert_eq!(v.y, 4.0);
    }
}
