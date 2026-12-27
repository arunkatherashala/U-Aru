//! Animation curve editor: Bezier curve manipulation for smooth animations.
//!
//! Features:
//! - Bezier curve editing
//! - Tangent control (smooth, corner)
//! - Curve presets (ease-in, ease-out, linear, etc.)
//! - Multi-curve editing
//! - Deterministic interpolation

use glam::Vec2;

/// Tangent type for curve control points
#[derive(Clone, Debug, PartialEq)]
pub enum TangentType {
    Linear,
    Smooth,
    Corner,
}

/// A keyframe point on the animation curve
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
            time,
            value,
            in_tangent: Vec2::ZERO,
            out_tangent: Vec2::ZERO,
            tangent_type: TangentType::Linear,
        }
    }

    pub fn with_smooth_tangents(mut self) -> Self {
        self.tangent_type = TangentType::Smooth;
        self
    }

    pub fn with_corner_tangents(mut self) -> Self {
        self.tangent_type = TangentType::Corner;
        self
    }
}

/// Bezier curve for animation keyframe interpolation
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

        // Clamp to keyframe range
        if time <= self.keyframes[0].time {
            return self.keyframes[0].value;
        }
        if time >= self.keyframes[self.keyframes.len() - 1].time {
            return self.keyframes[self.keyframes.len() - 1].value;
        }

        // Find surrounding keyframes
        for i in 0..self.keyframes.len() - 1 {
            let k0 = &self.keyframes[i];
            let k1 = &self.keyframes[i + 1];

            if time >= k0.time && time <= k1.time {
                return self.cubic_bezier_interpolate(k0, k1, time);
            }
        }

        self.keyframes[self.keyframes.len() - 1].value
    }

    fn cubic_bezier_interpolate(&self, k0: &Keyframe, k1: &Keyframe, time: f32) -> f32 {
        let t = (time - k0.time) / (k1.time - k0.time);

        // Cubic Bezier control points
        // P0 = k0.value, P3 = k1.value
        // P1 = k0.value + k0.out_tangent.y
        // P2 = k1.value - k1.in_tangent.y
        let p0 = k0.value;
        let p1 = k0.value + k0.out_tangent.y;
        let p2 = k1.value - k1.in_tangent.y;
        let p3 = k1.value;

        let mt = 1.0 - t;
        let mt2 = mt * mt;
        let mt3 = mt2 * mt;
        let t2 = t * t;
        let t3 = t2 * t;

        mt3 * p0 + 3.0 * mt2 * t * p1 + 3.0 * mt * t2 * p2 + t3 * p3
    }

    pub fn set_tangent_smooth(&mut self, keyframe_idx: usize) {
        if keyframe_idx >= self.keyframes.len() {
            return;
        }

        self.keyframes[keyframe_idx].tangent_type = TangentType::Smooth;
        self.auto_smooth_tangent(keyframe_idx);
    }

    pub fn set_tangent_corner(&mut self, keyframe_idx: usize) {
        if keyframe_idx >= self.keyframes.len() {
            return;
        }

        self.keyframes[keyframe_idx].tangent_type = TangentType::Corner;
        self.keyframes[keyframe_idx].in_tangent = Vec2::ZERO;
        self.keyframes[keyframe_idx].out_tangent = Vec2::ZERO;
    }

    fn auto_smooth_tangent(&mut self, idx: usize) {
        if idx == 0 || idx == self.keyframes.len() - 1 {
            return;
        }

        let prev = &self.keyframes[idx - 1];
        let curr = &self.keyframes[idx];
        let next = &self.keyframes[idx + 1];

        let slope = (next.value - prev.value) / (next.time - prev.time + 1e-6);
        let time_delta = (curr.time - prev.time).max(1e-6);

        self.keyframes[idx].in_tangent = Vec2::new(time_delta, slope * time_delta);
        self.keyframes[idx].out_tangent = Vec2::new(time_delta, slope * time_delta);
    }

    pub fn get_curve_name(&self) -> &str {
        &self.name
    }
}

/// Preset curve configurations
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

    pub fn ease_out() -> BezierCurve {
        let mut curve = BezierCurve::new("ease_out".to_string());
        let mut k0 = Keyframe::new(0.0, 0.0).with_smooth_tangents();
        k0.out_tangent = Vec2::new(0.1, 1.0);
        curve.add_keyframe(k0);

        let mut k1 = Keyframe::new(1.0, 1.0).with_smooth_tangents();
        k1.in_tangent = Vec2::new(0.1, 0.0);
        curve.add_keyframe(k1);

        curve
    }

    pub fn ease_in_out() -> BezierCurve {
        let mut curve = BezierCurve::new("ease_in_out".to_string());
        let mut k0 = Keyframe::new(0.0, 0.0).with_smooth_tangents();
        k0.out_tangent = Vec2::new(0.2, 0.0);
        curve.add_keyframe(k0);

        let mut k1 = Keyframe::new(1.0, 1.0).with_smooth_tangents();
        k1.in_tangent = Vec2::new(0.2, 1.0);
        curve.add_keyframe(k1);

        curve
    }
}

/// Multi-curve editor for complex animations
pub struct MultiCurveEditor {
    curves: std::collections::HashMap<String, BezierCurve>,
}

impl MultiCurveEditor {
    pub fn new() -> Self {
        MultiCurveEditor {
            curves: std::collections::HashMap::new(),
        }
    }

    pub fn add_curve(&mut self, name: String) {
        self.curves.insert(name.clone(), BezierCurve::new(name));
    }

    pub fn get_curve_mut(&mut self, name: &str) -> Option<&mut BezierCurve> {
        self.curves.get_mut(name)
    }

    pub fn get_curve(&self, name: &str) -> Option<&BezierCurve> {
        self.curves.get(name)
    }

    pub fn evaluate_all(&self, time: f32) -> std::collections::HashMap<String, f32> {
        let mut results = std::collections::HashMap::new();
        for (name, curve) in &self.curves {
            results.insert(name.clone(), curve.evaluate(time));
        }
        results
    }

    pub fn has_curve(&self, name: &str) -> bool {
        self.curves.contains_key(name)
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
        assert_eq!(kf.tangent_type, TangentType::Linear);
    }

    #[test]
    fn test_keyframe_with_smooth_tangents() {
        let kf = Keyframe::new(0.5, 0.75).with_smooth_tangents();
        assert_eq!(kf.tangent_type, TangentType::Smooth);
    }

    #[test]
    fn test_keyframe_with_corner_tangents() {
        let kf = Keyframe::new(0.5, 0.75).with_corner_tangents();
        assert_eq!(kf.tangent_type, TangentType::Corner);
    }

    #[test]
    fn test_create_bezier_curve() {
        let curve = BezierCurve::new("test_curve".to_string());
        assert_eq!(curve.get_curve_name(), "test_curve");
        assert!(curve.get_keyframes().is_empty());
    }

    #[test]
    fn test_add_keyframe_to_curve() {
        let mut curve = BezierCurve::new("test".to_string());
        curve.add_keyframe(Keyframe::new(0.0, 0.0));
        assert_eq!(curve.get_keyframes().len(), 1);
    }

    #[test]
    fn test_keyframes_sorted_by_time() {
        let mut curve = BezierCurve::new("test".to_string());
        curve.add_keyframe(Keyframe::new(0.5, 0.5));
        curve.add_keyframe(Keyframe::new(0.0, 0.0));
        curve.add_keyframe(Keyframe::new(1.0, 1.0));

        let keyframes = curve.get_keyframes();
        assert_eq!(keyframes[0].time, 0.0);
        assert_eq!(keyframes[1].time, 0.5);
        assert_eq!(keyframes[2].time, 1.0);
    }

    #[test]
    fn test_evaluate_empty_curve() {
        let curve = BezierCurve::new("empty".to_string());
        assert_eq!(curve.evaluate(0.5), 0.0);
    }

    #[test]
    fn test_evaluate_single_keyframe() {
        let mut curve = BezierCurve::new("test".to_string());
        curve.add_keyframe(Keyframe::new(0.5, 0.75));

        let val1 = curve.evaluate(0.3);
        let val2 = curve.evaluate(0.5);
        let val3 = curve.evaluate(0.8);

        assert_eq!(val1, 0.75);
        assert_eq!(val2, 0.75);
        assert_eq!(val3, 0.75);
    }

    #[test]
    fn test_evaluate_linear_interpolation() {
        let mut curve = BezierCurve::new("test".to_string());
        curve.add_keyframe(Keyframe::new(0.0, 0.0));
        curve.add_keyframe(Keyframe::new(1.0, 1.0));

        let val = curve.evaluate(0.5);
        assert!((val - 0.5).abs() < 0.1); // Allow some variance due to bezier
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
    fn test_set_tangent_smooth() {
        let mut curve = BezierCurve::new("test".to_string());
        curve.add_keyframe(Keyframe::new(0.0, 0.0));
        curve.add_keyframe(Keyframe::new(0.5, 0.5));
        curve.add_keyframe(Keyframe::new(1.0, 1.0));

        curve.set_tangent_smooth(1);
        assert_eq!(curve.get_keyframes()[1].tangent_type, TangentType::Smooth);
    }

    #[test]
    fn test_set_tangent_corner() {
        let mut curve = BezierCurve::new("test".to_string());
        curve.add_keyframe(Keyframe::new(0.0, 0.0));
        curve.add_keyframe(Keyframe::new(0.5, 0.5));

        curve.set_tangent_corner(1);
        assert_eq!(curve.get_keyframes()[1].tangent_type, TangentType::Corner);
        assert_eq!(curve.get_keyframes()[1].in_tangent, Vec2::ZERO);
    }

    #[test]
    fn test_linear_preset() {
        let curve = CurvePreset::linear();
        assert_eq!(curve.get_curve_name(), "linear");
        let val = curve.evaluate(0.5);
        assert!((val - 0.5).abs() < 0.1);
    }

    #[test]
    fn test_ease_in_preset() {
        let curve = CurvePreset::ease_in();
        assert_eq!(curve.get_curve_name(), "ease_in");
        let start = curve.evaluate(0.0);
        let mid = curve.evaluate(0.5);
        let end = curve.evaluate(1.0);
        assert!(start <= mid);
        assert!(mid <= end);
    }

    #[test]
    fn test_ease_out_preset() {
        let curve = CurvePreset::ease_out();
        assert_eq!(curve.get_curve_name(), "ease_out");
        let val = curve.evaluate(0.5);
        assert!(val >= 0.0 && val <= 1.0);
    }

    #[test]
    fn test_ease_in_out_preset() {
        let curve = CurvePreset::ease_in_out();
        assert_eq!(curve.get_curve_name(), "ease_in_out");
        let val = curve.evaluate(0.5);
        assert!(val >= 0.0 && val <= 1.0);
    }

    #[test]
    fn test_multi_curve_editor_new() {
        let editor = MultiCurveEditor::new();
        assert!(!editor.has_curve("test"));
    }

    #[test]
    fn test_multi_curve_editor_add_curve() {
        let mut editor = MultiCurveEditor::new();
        editor.add_curve("x_position".to_string());
        assert!(editor.has_curve("x_position"));
    }

    #[test]
    fn test_multi_curve_editor_get_curve_mut() {
        let mut editor = MultiCurveEditor::new();
        editor.add_curve("test_curve".to_string());
        
        if let Some(curve) = editor.get_curve_mut("test_curve") {
            curve.add_keyframe(Keyframe::new(0.0, 0.0));
        }

        assert_eq!(editor.get_curve("test_curve").unwrap().get_keyframes().len(), 1);
    }

    #[test]
    fn test_deterministic_curve_evaluation() {
        let mut curve = BezierCurve::new("test".to_string());
        curve.add_keyframe(Keyframe::new(0.0, 0.0));
        curve.add_keyframe(Keyframe::new(1.0, 1.0));

        let val1 = curve.evaluate(0.3);
        let val2 = curve.evaluate(0.3);
        
        assert_eq!(val1, val2);
    }

    #[test]
    fn test_multiple_keyframe_curve() {
        let mut curve = BezierCurve::new("test".to_string());
        curve.add_keyframe(Keyframe::new(0.0, 0.0));
        curve.add_keyframe(Keyframe::new(0.5, 1.0));
        curve.add_keyframe(Keyframe::new(1.0, 0.0));

        let v1 = curve.evaluate(0.25);
        let v2 = curve.evaluate(0.5);
        let v3 = curve.evaluate(0.75);

        assert!(v1 >= 0.0 && v1 <= 1.0);
        assert!(v2 >= 0.0 && v2 <= 1.0);
        assert!(v3 >= 0.0 && v3 <= 1.0);
    }
}
