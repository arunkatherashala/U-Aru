use glam::Vec3;
use std::collections::HashMap;

/// Advanced eye tracking controller for realistic eye movement
#[derive(Clone, Debug)]
pub struct EyeTracker {
    pupil_position: Vec3,
    focus_distance: f32,
    convergence_angle: f32,
    blink_state: f32,
    natural_blink_frequency: f32,
    time_accumulator: f32,
}

impl EyeTracker {
    pub fn new() -> Self {
        Self {
            pupil_position: Vec3::ZERO,
            focus_distance: 1.0,
            convergence_angle: 0.0,
            blink_state: 0.0,
            natural_blink_frequency: 0.3, // blinks per second
            time_accumulator: 0.0,
        }
    }

    pub fn update(&mut self, delta_time: f32, target: Vec3) {
        self.pupil_position = target.normalize();
        self.time_accumulator += delta_time * self.natural_blink_frequency;

        // Simulate natural blink cycle
        if self.time_accumulator > 1.0 {
            self.time_accumulator = 0.0;
        }

        // Blink easing (simple parabola)
        if self.time_accumulator > 0.9 {
            let blink_phase = (self.time_accumulator - 0.9) / 0.1;
            self.blink_state = -4.0 * (blink_phase - 0.5).powi(2) + 1.0;
        } else {
            self.blink_state = 0.0;
        }
    }

    pub fn set_focus_distance(&mut self, distance: f32) {
        self.focus_distance = distance.max(0.1);
    }

    pub fn set_convergence_angle(&mut self, angle: f32) {
        self.convergence_angle = angle.max(-0.5).min(0.5);
    }

    pub fn get_blink_intensity(&self) -> f32 {
        self.blink_state.max(0.0).min(1.0)
    }
}

impl Default for EyeTracker {
    fn default() -> Self {
        Self::new()
    }
}

/// Blend shape (morph target) definition
#[derive(Clone, Debug)]
pub struct BlendShape {
    pub name: String,
    pub vertex_deltas: HashMap<usize, Vec3>,
    pub weight: f32,
}

impl BlendShape {
    pub fn new(name: String) -> Self {
        Self {
            name,
            vertex_deltas: HashMap::new(),
            weight: 0.0,
        }
    }

    pub fn add_vertex_delta(&mut self, vertex_id: usize, delta: Vec3) {
        if delta.length() > 0.0001 {
            self.vertex_deltas.insert(vertex_id, delta);
        }
    }

    pub fn set_weight(&mut self, weight: f32) {
        self.weight = weight.max(0.0).min(1.0);
    }

    pub fn delta_count(&self) -> usize {
        self.vertex_deltas.len()
    }

    pub fn get_delta(&self, vertex_id: usize) -> Option<Vec3> {
        self.vertex_deltas.get(&vertex_id).copied()
    }
}

/// Eye control rig
#[derive(Clone, Debug)]
pub struct EyeControl {
    pub name: String,
    pub look_at: Vec3,
    pub blink_weight: f32,
    pub pupil_dilation: f32,
}

impl EyeControl {
    pub fn new(name: String) -> Self {
        Self {
            name,
            look_at: Vec3::ZERO,
            blink_weight: 0.0,
            pupil_dilation: 0.5,
        }
    }

    pub fn set_look_at(&mut self, target: Vec3) {
        self.look_at = target;
    }

    pub fn set_blink(&mut self, weight: f32) {
        self.blink_weight = weight.max(0.0).min(1.0);
    }

    pub fn set_pupil_dilation(&mut self, dilation: f32) {
        self.pupil_dilation = dilation.max(0.0).min(1.0);
    }

    pub fn is_blinking(&self) -> bool {
        self.blink_weight > 0.5
    }
}

/// Lip sync controller
#[derive(Clone, Debug)]
pub struct LipSyncController {
    pub phoneme_weights: HashMap<String, f32>,
}

impl LipSyncController {
    pub fn new() -> Self {
        Self {
            phoneme_weights: HashMap::new(),
        }
    }

    pub fn set_phoneme_weight(&mut self, phoneme: String, weight: f32) {
        let clamped = weight.max(0.0).min(1.0);
        if clamped > 0.001 {
            self.phoneme_weights.insert(phoneme, clamped);
        } else {
            self.phoneme_weights.remove(&phoneme);
        }
    }

    pub fn get_phoneme_weight(&self, phoneme: &str) -> f32 {
        self.phoneme_weights.get(phoneme).copied().unwrap_or(0.0)
    }

    pub fn clear_weights(&mut self) {
        self.phoneme_weights.clear();
    }

    pub fn dominant_phoneme(&self) -> Option<String> {
        self.phoneme_weights.iter()
            .max_by(|a, b| a.1.partial_cmp(b.1).unwrap())
            .map(|(k, _)| k.clone())
    }

    pub fn blend_phonemes(&self, weight1: f32, weight2: f32) -> HashMap<String, f32> {
        let mut result = HashMap::new();
        let total = weight1 + weight2;

        if total > 0.0 {
            for (phoneme, weight) in &self.phoneme_weights {
                result.insert(phoneme.clone(), weight * (weight1 / total));
            }
        }

        result
    }
}

impl Default for LipSyncController {
    fn default() -> Self {
        Self::new()
    }
}

/// Complete facial rigging system with 50+ blend shapes support
pub struct FacialRig {
    blend_shapes: HashMap<String, BlendShape>,
    left_eye: EyeControl,
    right_eye: EyeControl,
    lip_sync: LipSyncController,
    left_eye_tracker: EyeTracker,
    right_eye_tracker: EyeTracker,
    blend_shape_groups: HashMap<String, Vec<String>>,
    expression_presets: HashMap<String, HashMap<String, f32>>,
}

impl FacialRig {
    pub fn new() -> Self {
        Self {
            blend_shapes: HashMap::new(),
            left_eye: EyeControl::new("left_eye".to_string()),
            right_eye: EyeControl::new("right_eye".to_string()),
            lip_sync: LipSyncController::new(),
            left_eye_tracker: EyeTracker::new(),
            right_eye_tracker: EyeTracker::new(),
            blend_shape_groups: HashMap::new(),
            expression_presets: HashMap::new(),
        }
    }

    pub fn add_blend_shape_to_group(&mut self, group: String, shape_name: String) {
        self.blend_shape_groups.entry(group).or_insert_with(Vec::new).push(shape_name);
    }

    pub fn create_expression_preset(&mut self, name: String, weights: HashMap<String, f32>) {
        self.expression_presets.insert(name, weights);
    }

    pub fn apply_expression_preset(&mut self, preset_name: &str) -> bool {
        if let Some(weights) = self.expression_presets.get(preset_name).cloned() {
            for (shape_name, weight) in weights {
                self.set_blend_shape_weight(&shape_name, weight);
            }
            true
        } else {
            false
        }
    }

    pub fn get_eye_tracker_left(&self) -> &EyeTracker {
        &self.left_eye_tracker
    }

    pub fn get_eye_tracker_left_mut(&mut self) -> &mut EyeTracker {
        &mut self.left_eye_tracker
    }

    pub fn get_eye_tracker_right(&self) -> &EyeTracker {
        &self.right_eye_tracker
    }

    pub fn get_eye_tracker_right_mut(&mut self) -> &mut EyeTracker {
        &mut self.right_eye_tracker
    }

    pub fn get_blend_shape_group(&self, group: &str) -> Vec<&BlendShape> {
        if let Some(shape_names) = self.blend_shape_groups.get(group) {
            shape_names.iter()
                .filter_map(|name| self.blend_shapes.get(name))
                .collect()
        } else {
            Vec::new()
        }
    }

    pub fn blend_shape_group_count(&self) -> usize {
        self.blend_shape_groups.len()
    }

    pub fn add_blend_shape(&mut self, shape: BlendShape) {
        self.blend_shapes.insert(shape.name.clone(), shape);
    }

    pub fn get_blend_shape(&self, name: &str) -> Option<&BlendShape> {
        self.blend_shapes.get(name)
    }

    pub fn get_blend_shape_mut(&mut self, name: &str) -> Option<&mut BlendShape> {
        self.blend_shapes.get_mut(name)
    }

    pub fn set_blend_shape_weight(&mut self, name: &str, weight: f32) {
        if let Some(shape) = self.blend_shapes.get_mut(name) {
            shape.set_weight(weight);
        }
    }

    pub fn get_blend_shape_weight(&self, name: &str) -> f32 {
        self.blend_shapes.get(name)
            .map(|s| s.weight)
            .unwrap_or(0.0)
    }

    pub fn blend_shape_count(&self) -> usize {
        self.blend_shapes.len()
    }

    pub fn get_left_eye(&self) -> &EyeControl {
        &self.left_eye
    }

    pub fn get_left_eye_mut(&mut self) -> &mut EyeControl {
        &mut self.left_eye
    }

    pub fn get_right_eye(&self) -> &EyeControl {
        &self.right_eye
    }

    pub fn get_right_eye_mut(&mut self) -> &mut EyeControl {
        &mut self.right_eye
    }

    pub fn get_lip_sync(&self) -> &LipSyncController {
        &self.lip_sync
    }

    pub fn get_lip_sync_mut(&mut self) -> &mut LipSyncController {
        &mut self.lip_sync
    }

    pub fn calculate_vertex_deltas(&self, vertex_id: usize) -> Vec3 {
        let mut total_delta = Vec3::ZERO;

        for (_, shape) in &self.blend_shapes {
            if let Some(delta) = shape.get_delta(vertex_id) {
                total_delta += delta * shape.weight;
            }
        }

        total_delta
    }

    pub fn apply_facial_expression(&mut self, expression: &str) {
        match expression {
            "smile" => {
                self.set_blend_shape_weight("smile", 1.0);
                self.set_blend_shape_weight("frown", 0.0);
            }
            "frown" => {
                self.set_blend_shape_weight("frown", 1.0);
                self.set_blend_shape_weight("smile", 0.0);
            }
            "surprised" => {
                self.set_blend_shape_weight("surprised", 1.0);
                self.set_blend_shape_weight("smile", 0.0);
                self.set_blend_shape_weight("frown", 0.0);
            }
            "angry" => {
                self.set_blend_shape_weight("angry", 1.0);
            }
            "neutral" => {
                for (_, shape) in self.blend_shapes.iter_mut() {
                    shape.weight = 0.0;
                }
            }
            _ => {}
        }
    }

    pub fn all_active_shapes(&self) -> Vec<String> {
        self.blend_shapes.iter()
            .filter(|(_, shape)| shape.weight > 0.001)
            .map(|(name, _)| name.clone())
            .collect()
    }
}

impl Default for FacialRig {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_blend_shape_creation() {
        let bs = BlendShape::new("smile".to_string());
        assert_eq!(bs.name, "smile");
        assert_eq!(bs.weight, 0.0);
        assert!(bs.vertex_deltas.is_empty());
    }

    #[test]
    fn test_blend_shape_add_vertex_delta() {
        let mut bs = BlendShape::new("smile".to_string());
        bs.add_vertex_delta(0, Vec3::new(0.1, 0.0, 0.0));
        assert_eq!(bs.delta_count(), 1);
    }

    #[test]
    fn test_blend_shape_zero_delta() {
        let mut bs = BlendShape::new("smile".to_string());
        bs.add_vertex_delta(0, Vec3::ZERO);
        assert_eq!(bs.delta_count(), 0);
    }

    #[test]
    fn test_blend_shape_set_weight() {
        let mut bs = BlendShape::new("smile".to_string());
        bs.set_weight(0.5);
        assert_eq!(bs.weight, 0.5);
    }

    #[test]
    fn test_blend_shape_weight_clamped() {
        let mut bs = BlendShape::new("smile".to_string());
        bs.set_weight(1.5);
        assert_eq!(bs.weight, 1.0);
        bs.set_weight(-0.5);
        assert_eq!(bs.weight, 0.0);
    }

    #[test]
    fn test_blend_shape_get_delta() {
        let mut bs = BlendShape::new("smile".to_string());
        let delta = Vec3::new(0.1, 0.0, 0.0);
        bs.add_vertex_delta(0, delta);
        assert_eq!(bs.get_delta(0), Some(delta));
    }

    #[test]
    fn test_eye_control_creation() {
        let eye = EyeControl::new("left_eye".to_string());
        assert_eq!(eye.name, "left_eye");
        assert_eq!(eye.look_at, Vec3::ZERO);
        assert_eq!(eye.blink_weight, 0.0);
        assert_eq!(eye.pupil_dilation, 0.5);
    }

    #[test]
    fn test_eye_control_set_look_at() {
        let mut eye = EyeControl::new("left_eye".to_string());
        let target = Vec3::new(1.0, 0.0, 0.0);
        eye.set_look_at(target);
        assert_eq!(eye.look_at, target);
    }

    #[test]
    fn test_eye_control_set_blink() {
        let mut eye = EyeControl::new("left_eye".to_string());
        eye.set_blink(0.8);
        assert_eq!(eye.blink_weight, 0.8);
    }

    #[test]
    fn test_eye_control_is_blinking() {
        let mut eye = EyeControl::new("left_eye".to_string());
        assert!(!eye.is_blinking());
        eye.set_blink(0.6);
        assert!(eye.is_blinking());
    }

    #[test]
    fn test_eye_control_set_pupil_dilation() {
        let mut eye = EyeControl::new("left_eye".to_string());
        eye.set_pupil_dilation(0.8);
        assert_eq!(eye.pupil_dilation, 0.8);
    }

    #[test]
    fn test_lip_sync_controller_creation() {
        let lsc = LipSyncController::new();
        assert!(lsc.phoneme_weights.is_empty());
    }

    #[test]
    fn test_lip_sync_controller_set_phoneme() {
        let mut lsc = LipSyncController::new();
        lsc.set_phoneme_weight("a".to_string(), 0.8);
        assert_eq!(lsc.get_phoneme_weight("a"), 0.8);
    }

    #[test]
    fn test_lip_sync_controller_clear_weights() {
        let mut lsc = LipSyncController::new();
        lsc.set_phoneme_weight("a".to_string(), 0.8);
        lsc.clear_weights();
        assert!(lsc.phoneme_weights.is_empty());
    }

    #[test]
    fn test_lip_sync_controller_dominant_phoneme() {
        let mut lsc = LipSyncController::new();
        lsc.set_phoneme_weight("a".to_string(), 0.3);
        lsc.set_phoneme_weight("o".to_string(), 0.8);

        let dominant = lsc.dominant_phoneme();
        assert_eq!(dominant, Some("o".to_string()));
    }

    #[test]
    fn test_lip_sync_controller_blend_phonemes() {
        let mut lsc = LipSyncController::new();
        lsc.set_phoneme_weight("a".to_string(), 1.0);

        let blended = lsc.blend_phonemes(1.0, 1.0);
        assert!(!blended.is_empty());
    }

    #[test]
    fn test_facial_rig_creation() {
        let fr = FacialRig::new();
        assert_eq!(fr.blend_shape_count(), 0);
    }

    #[test]
    fn test_facial_rig_add_blend_shape() {
        let mut fr = FacialRig::new();
        let shape = BlendShape::new("smile".to_string());
        fr.add_blend_shape(shape);
        assert_eq!(fr.blend_shape_count(), 1);
    }

    #[test]
    fn test_facial_rig_set_blend_shape_weight() {
        let mut fr = FacialRig::new();
        let shape = BlendShape::new("smile".to_string());
        fr.add_blend_shape(shape);
        fr.set_blend_shape_weight("smile", 0.8);
        assert_eq!(fr.get_blend_shape_weight("smile"), 0.8);
    }

    #[test]
    fn test_facial_rig_calculate_vertex_deltas() {
        let mut fr = FacialRig::new();
        let mut shape = BlendShape::new("smile".to_string());
        shape.add_vertex_delta(0, Vec3::new(0.1, 0.0, 0.0));
        shape.set_weight(0.5);
        fr.add_blend_shape(shape);

        let delta = fr.calculate_vertex_deltas(0);
        assert!((delta.x - 0.05).abs() < 0.0001);
    }

    #[test]
    fn test_facial_rig_apply_expression_smile() {
        let mut fr = FacialRig::new();
        fr.add_blend_shape(BlendShape::new("smile".to_string()));
        fr.add_blend_shape(BlendShape::new("frown".to_string()));

        fr.apply_facial_expression("smile");
        assert_eq!(fr.get_blend_shape_weight("smile"), 1.0);
        assert_eq!(fr.get_blend_shape_weight("frown"), 0.0);
    }

    #[test]
    fn test_facial_rig_apply_expression_neutral() {
        let mut fr = FacialRig::new();
        fr.add_blend_shape(BlendShape::new("smile".to_string()));
        fr.set_blend_shape_weight("smile", 1.0);

        fr.apply_facial_expression("neutral");
        assert_eq!(fr.get_blend_shape_weight("smile"), 0.0);
    }

    #[test]
    fn test_facial_rig_all_active_shapes() {
        let mut fr = FacialRig::new();
        let mut smile = BlendShape::new("smile".to_string());
        smile.set_weight(0.8);
        fr.add_blend_shape(smile);

        let active = fr.all_active_shapes();
        assert!(active.contains(&"smile".to_string()));
    }

    #[test]
    fn test_facial_rig_get_eyes() {
        let mut fr = FacialRig::new();
        fr.get_left_eye_mut().set_blink(0.5);

        assert_eq!(fr.get_left_eye().blink_weight, 0.5);
    }

    #[test]
    fn test_facial_rig_get_lip_sync() {
        let mut fr = FacialRig::new();
        fr.get_lip_sync_mut().set_phoneme_weight("a".to_string(), 0.8);

        assert_eq!(fr.get_lip_sync().get_phoneme_weight("a"), 0.8);
    }

    #[test]
    fn test_facial_rig_default() {
        let fr = FacialRig::default();
        assert_eq!(fr.blend_shape_count(), 0);
    }

    #[test]
    fn test_lip_sync_controller_default() {
        let lsc = LipSyncController::default();
        assert!(lsc.phoneme_weights.is_empty());
    }

    #[test]
    fn test_eye_control_default_dilation() {
        let eye = EyeControl::new("test".to_string());
        assert_eq!(eye.pupil_dilation, 0.5);
    }

    #[test]
    fn test_blend_shape_multiple_deltas() {
        let mut bs = BlendShape::new("test".to_string());
        for i in 0..10 {
            bs.add_vertex_delta(i, Vec3::new(0.1, 0.0, 0.0));
        }
        assert_eq!(bs.delta_count(), 10);
    }

    #[test]
    fn test_blend_shape_weight_zero_delta() {
        let mut bs = BlendShape::new("test".to_string());
        bs.add_vertex_delta(0, Vec3::new(0.1, 0.0, 0.0));
        bs.set_weight(0.0);

        let delta = bs.weight * bs.get_delta(0).unwrap();
        assert_eq!(delta, Vec3::ZERO);
    }

    #[test]
    fn test_eye_tracker_creation() {
        let tracker = EyeTracker::new();
        assert_eq!(tracker.pupil_position, Vec3::ZERO);
        assert_eq!(tracker.focus_distance, 1.0);
    }

    #[test]
    fn test_eye_tracker_update() {
        let mut tracker = EyeTracker::new();
        tracker.update(0.1, Vec3::new(1.0, 0.0, 0.0));
        assert!(tracker.pupil_position.length() > 0.0);
    }

    #[test]
    fn test_eye_tracker_set_focus_distance() {
        let mut tracker = EyeTracker::new();
        tracker.set_focus_distance(5.0);
        assert_eq!(tracker.focus_distance, 5.0);
    }

    #[test]
    fn test_eye_tracker_set_focus_distance_minimum() {
        let mut tracker = EyeTracker::new();
        tracker.set_focus_distance(0.0);
        assert!(tracker.focus_distance >= 0.1);
    }

    #[test]
    fn test_eye_tracker_set_convergence_angle() {
        let mut tracker = EyeTracker::new();
        tracker.set_convergence_angle(0.3);
        assert!((tracker.convergence_angle - 0.3).abs() < 0.0001);
    }

    #[test]
    fn test_eye_tracker_convergence_angle_clamped() {
        let mut tracker = EyeTracker::new();
        tracker.set_convergence_angle(1.0);
        assert!(tracker.convergence_angle <= 0.5);
        tracker.set_convergence_angle(-1.0);
        assert!(tracker.convergence_angle >= -0.5);
    }

    #[test]
    fn test_eye_tracker_blink_intensity() {
        let mut tracker = EyeTracker::new();
        tracker.update(1.0, Vec3::ZERO); // Update to trigger blink cycle
        let intensity = tracker.get_blink_intensity();
        assert!(intensity >= 0.0 && intensity <= 1.0);
    }

    #[test]
    fn test_eye_tracker_default() {
        let tracker = EyeTracker::default();
        assert_eq!(tracker.focus_distance, 1.0);
    }

    #[test]
    fn test_facial_rig_add_blend_shape_to_group() {
        let mut fr = FacialRig::new();
        fr.add_blend_shape(BlendShape::new("smile".to_string()));
        fr.add_blend_shape_to_group("mouth".to_string(), "smile".to_string());

        assert!(fr.blend_shape_groups.contains_key("mouth"));
    }

    #[test]
    fn test_facial_rig_create_expression_preset() {
        let mut fr = FacialRig::new();
        let mut weights = HashMap::new();
        weights.insert("smile".to_string(), 1.0);
        fr.create_expression_preset("happy".to_string(), weights);

        assert!(fr.expression_presets.contains_key("happy"));
    }

    #[test]
    fn test_facial_rig_apply_expression_preset() {
        let mut fr = FacialRig::new();
        fr.add_blend_shape(BlendShape::new("smile".to_string()));

        let mut weights = HashMap::new();
        weights.insert("smile".to_string(), 0.8);
        fr.create_expression_preset("happy".to_string(), weights);

        assert!(fr.apply_expression_preset("happy"));
        assert!((fr.get_blend_shape_weight("smile") - 0.8).abs() < 0.0001);
    }

    #[test]
    fn test_facial_rig_get_eye_tracker_left() {
        let fr = FacialRig::new();
        let tracker = fr.get_eye_tracker_left();
        assert_eq!(tracker.focus_distance, 1.0);
    }

    #[test]
    fn test_facial_rig_get_eye_tracker_left_mut() {
        let mut fr = FacialRig::new();
        fr.get_eye_tracker_left_mut().set_focus_distance(3.0);

        assert_eq!(fr.get_eye_tracker_left().focus_distance, 3.0);
    }

    #[test]
    fn test_facial_rig_get_blend_shape_group() {
        let mut fr = FacialRig::new();
        fr.add_blend_shape(BlendShape::new("smile".to_string()));
        fr.add_blend_shape(BlendShape::new("frown".to_string()));
        fr.add_blend_shape_to_group("mouth".to_string(), "smile".to_string());
        fr.add_blend_shape_to_group("mouth".to_string(), "frown".to_string());

        let group_shapes = fr.get_blend_shape_group("mouth");
        assert_eq!(group_shapes.len(), 2);
    }

    #[test]
    fn test_facial_rig_blend_shape_group_count() {
        let mut fr = FacialRig::new();
        fr.add_blend_shape_to_group("mouth".to_string(), "smile".to_string());
        fr.add_blend_shape_to_group("eyes".to_string(), "blink".to_string());

        assert_eq!(fr.blend_shape_group_count(), 2);
    }

    #[test]
    fn test_facial_rig_multiple_blend_shapes_50_plus() {
        let mut fr = FacialRig::new();
        for i in 0..55 {
            fr.add_blend_shape(BlendShape::new(format!("shape_{}", i)));
        }
        assert_eq!(fr.blend_shape_count(), 55);
    }
}
