use glam::Vec3;
use std::collections::HashMap;

/// Individual blend shape for facial animation
#[derive(Clone, Debug)]
pub struct BlendShape {
    pub name: String,
    pub vertex_deltas: Vec<Vec3>,
    pub weight: f32,
    pub enabled: bool,
}

impl BlendShape {
    pub fn new(name: String, vertex_count: usize) -> Self {
        Self {
            name,
            vertex_deltas: vec![Vec3::ZERO; vertex_count],
            weight: 0.0,
            enabled: true,
        }
    }

    pub fn set_weight(&mut self, weight: f32) {
        self.weight = weight.max(0.0).min(1.0);
    }

    pub fn add_delta(&mut self, vertex_index: usize, delta: Vec3) {
        if vertex_index < self.vertex_deltas.len() {
            self.vertex_deltas[vertex_index] += delta;
        }
    }

    pub fn scale_deltas(&mut self, factor: f32) {
        for delta in &mut self.vertex_deltas {
            *delta *= factor;
        }
    }

    pub fn get_active_deltas(&self) -> Vec<Vec3> {
        if self.enabled {
            self.vertex_deltas
                .iter()
                .map(|d| *d * self.weight)
                .collect()
        } else {
            vec![Vec3::ZERO; self.vertex_deltas.len()]
        }
    }

    pub fn delta_magnitude(&self) -> f32 {
        self.vertex_deltas.iter().map(|d| d.length()).sum::<f32>()
    }
}

/// Eye control system
#[derive(Clone, Debug)]
pub struct EyeControl {
    pub look_direction: Vec3,
    pub pupil_dilation: f32,
    pub blink_progress: f32,
    pub left_eye_weight: f32,
    pub right_eye_weight: f32,
}

impl EyeControl {
    pub fn new() -> Self {
        Self {
            look_direction: Vec3::Z,
            pupil_dilation: 1.0,
            blink_progress: 0.0,
            left_eye_weight: 1.0,
            right_eye_weight: 1.0,
        }
    }

    pub fn set_look_direction(&mut self, direction: Vec3) {
        self.look_direction = direction.normalize();
    }

    pub fn set_pupil_dilation(&mut self, dilation: f32) {
        self.pupil_dilation = dilation.max(0.5).min(2.0);
    }

    pub fn set_blink_progress(&mut self, progress: f32) {
        self.blink_progress = progress.max(0.0).min(1.0);
    }

    pub fn is_blinking(&self) -> bool {
        self.blink_progress > 0.0
    }
}

impl Default for EyeControl {
    fn default() -> Self {
        Self::new()
    }
}

/// Lip sync and speech control
#[derive(Clone, Debug)]
pub struct LipSyncController {
    pub phoneme: String,
    pub intensity: f32,
    pub mouth_open: f32,
    pub smile_strength: f32,
}

impl LipSyncController {
    pub fn new() -> Self {
        Self {
            phoneme: "neutral".to_string(),
            intensity: 0.0,
            mouth_open: 0.0,
            smile_strength: 0.0,
        }
    }

    pub fn set_phoneme(&mut self, phoneme: String) {
        self.phoneme = phoneme;
    }

    pub fn set_intensity(&mut self, intensity: f32) {
        self.intensity = intensity.max(0.0).min(1.0);
    }

    pub fn set_mouth_open(&mut self, open: f32) {
        self.mouth_open = open.max(0.0).min(1.0);
    }

    pub fn set_smile_strength(&mut self, strength: f32) {
        self.smile_strength = strength.max(0.0).min(1.0);
    }

    pub fn is_speaking(&self) -> bool {
        self.intensity > 0.0 && self.phoneme != "neutral"
    }
}

impl Default for LipSyncController {
    fn default() -> Self {
        Self::new()
    }
}

/// Predefined facial expression
#[derive(Clone, Debug)]
pub struct ExpressionPreset {
    pub name: String,
    pub blend_shape_weights: HashMap<String, f32>,
    pub eye_control: EyeControl,
    pub lip_sync: LipSyncController,
}

impl ExpressionPreset {
    pub fn new(name: String) -> Self {
        Self {
            name,
            blend_shape_weights: HashMap::new(),
            eye_control: EyeControl::new(),
            lip_sync: LipSyncController::new(),
        }
    }

    pub fn add_blend_shape(&mut self, name: String, weight: f32) {
        self.blend_shape_weights.insert(name, weight.clamp(0.0, 1.0));
    }

    pub fn get_blend_shape_weight(&self, name: &str) -> Option<f32> {
        self.blend_shape_weights.get(name).copied()
    }

    pub fn intensity(&self) -> f32 {
        self.blend_shape_weights
            .values()
            .cloned()
            .fold(0.0, f32::max)
    }
}

/// Complete facial animation system
pub struct FacialAnimationSystem {
    pub blend_shapes: HashMap<String, BlendShape>,
    pub eye_control: EyeControl,
    pub lip_sync: LipSyncController,
    pub expression_presets: HashMap<String, ExpressionPreset>,
    pub vertex_count: usize,
}

impl FacialAnimationSystem {
    pub fn new(vertex_count: usize) -> Self {
        Self {
            blend_shapes: HashMap::new(),
            eye_control: EyeControl::new(),
            lip_sync: LipSyncController::new(),
            expression_presets: HashMap::new(),
            vertex_count,
        }
    }

    pub fn add_blend_shape(&mut self, name: String) -> bool {
        if self.blend_shapes.contains_key(&name) {
            return false;
        }
        self.blend_shapes
            .insert(name, BlendShape::new(name.clone(), self.vertex_count));
        true
    }

    pub fn get_blend_shape(&self, name: &str) -> Option<&BlendShape> {
        self.blend_shapes.get(name)
    }

    pub fn get_blend_shape_mut(&mut self, name: &str) -> Option<&mut BlendShape> {
        self.blend_shapes.get_mut(name)
    }

    pub fn set_blend_shape_weight(&mut self, name: &str, weight: f32) -> bool {
        if let Some(bs) = self.get_blend_shape_mut(name) {
            bs.set_weight(weight);
            true
        } else {
            false
        }
    }

    pub fn blend_shape_count(&self) -> usize {
        self.blend_shapes.len()
    }

    pub fn add_expression_preset(&mut self, preset: ExpressionPreset) {
        self.expression_presets
            .insert(preset.name.clone(), preset);
    }

    pub fn get_expression_preset(&self, name: &str) -> Option<&ExpressionPreset> {
        self.expression_presets.get(name)
    }

    pub fn apply_expression_preset(&mut self, name: &str) -> bool {
        if let Some(preset) = self.expression_presets.get(name).cloned() {
            for (blend_name, weight) in &preset.blend_shape_weights {
                self.set_blend_shape_weight(blend_name, *weight);
            }
            self.eye_control = preset.eye_control.clone();
            self.lip_sync = preset.lip_sync.clone();
            true
        } else {
            false
        }
    }

    pub fn compute_final_shape(&self) -> Vec<Vec3> {
        let mut result = vec![Vec3::ZERO; self.vertex_count];
        
        for blend_shape in self.blend_shapes.values() {
            let deltas = blend_shape.get_active_deltas();
            for (i, delta) in deltas.iter().enumerate() {
                if i < result.len() {
                    result[i] += delta;
                }
            }
        }
        
        result
    }

    pub fn get_active_blend_shapes(&self) -> Vec<&BlendShape> {
        self.blend_shapes
            .values()
            .filter(|bs| bs.enabled && bs.weight > 0.0)
            .collect()
    }
}

impl Default for FacialAnimationSystem {
    fn default() -> Self {
        Self::new(1000)
    }
}

/// Animated facial expression
#[derive(Clone, Debug)]
pub struct FacialExpression {
    pub expression: String,
    pub intensity: f32,
    pub blend_shape_contributions: HashMap<String, f32>,
}

impl FacialExpression {
    pub fn new(expression: String) -> Self {
        Self {
            expression,
            intensity: 1.0,
            blend_shape_contributions: HashMap::new(),
        }
    }

    pub fn with_intensity(mut self, intensity: f32) -> Self {
        self.intensity = intensity.max(0.0).min(1.0);
        self
    }

    pub fn add_contribution(&mut self, blend_shape: String, weight: f32) {
        self.blend_shape_contributions
            .insert(blend_shape, weight.clamp(0.0, 1.0));
    }

    pub fn get_contribution(&self, blend_shape: &str) -> Option<f32> {
        self.blend_shape_contributions.get(blend_shape).copied()
    }

    pub fn total_contributions(&self) -> f32 {
        self.blend_shape_contributions
            .values()
            .cloned()
            .fold(0.0, f32::max)
    }
}

/// Animate facial expression
pub fn animate_facial_expression(
    system: &mut FacialAnimationSystem,
    expression: &FacialExpression,
) -> bool {
    for (blend_shape, weight) in &expression.blend_shape_contributions {
        if !system.set_blend_shape_weight(blend_shape, weight * expression.intensity) {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_blend_shape_new() {
        let bs = BlendShape::new("smile".to_string(), 100);
        assert_eq!(bs.name, "smile");
        assert_eq!(bs.vertex_deltas.len(), 100);
        assert_eq!(bs.weight, 0.0);
        assert!(bs.enabled);
    }

    #[test]
    fn test_blend_shape_set_weight() {
        let mut bs = BlendShape::new("smile".to_string(), 100);
        bs.set_weight(0.75);
        assert_eq!(bs.weight, 0.75);
    }

    #[test]
    fn test_blend_shape_clamp_weight() {
        let mut bs = BlendShape::new("smile".to_string(), 100);
        bs.set_weight(1.5);
        assert_eq!(bs.weight, 1.0);
        bs.set_weight(-0.5);
        assert_eq!(bs.weight, 0.0);
    }

    #[test]
    fn test_blend_shape_add_delta() {
        let mut bs = BlendShape::new("smile".to_string(), 100);
        bs.add_delta(0, Vec3::new(0.1, 0.2, 0.3));
        assert_eq!(bs.vertex_deltas[0], Vec3::new(0.1, 0.2, 0.3));
    }

    #[test]
    fn test_blend_shape_scale_deltas() {
        let mut bs = BlendShape::new("smile".to_string(), 100);
        bs.add_delta(0, Vec3::ONE);
        bs.scale_deltas(2.0);
        assert_eq!(bs.vertex_deltas[0], Vec3::splat(2.0));
    }

    #[test]
    fn test_blend_shape_get_active_deltas() {
        let mut bs = BlendShape::new("smile".to_string(), 100);
        bs.add_delta(0, Vec3::ONE);
        bs.set_weight(0.5);
        let deltas = bs.get_active_deltas();
        assert_eq!(deltas[0], Vec3::splat(0.5));
    }

    #[test]
    fn test_blend_shape_delta_magnitude() {
        let mut bs = BlendShape::new("smile".to_string(), 100);
        bs.add_delta(0, Vec3::ONE);
        let mag = bs.delta_magnitude();
        assert!(mag > 0.0);
    }

    #[test]
    fn test_eye_control_new() {
        let ec = EyeControl::new();
        assert_eq!(ec.pupil_dilation, 1.0);
        assert_eq!(ec.blink_progress, 0.0);
        assert!(!ec.is_blinking());
    }

    #[test]
    fn test_eye_control_set_look_direction() {
        let mut ec = EyeControl::new();
        ec.set_look_direction(Vec3::ONE);
        assert!(ec.look_direction.length_squared() > 0.9);
    }

    #[test]
    fn test_eye_control_set_pupil_dilation() {
        let mut ec = EyeControl::new();
        ec.set_pupil_dilation(1.5);
        assert_eq!(ec.pupil_dilation, 1.5);
    }

    #[test]
    fn test_eye_control_set_blink_progress() {
        let mut ec = EyeControl::new();
        ec.set_blink_progress(0.5);
        assert!(ec.is_blinking());
    }

    #[test]
    fn test_lip_sync_controller_new() {
        let lc = LipSyncController::new();
        assert_eq!(lc.phoneme, "neutral");
        assert!(!lc.is_speaking());
    }

    #[test]
    fn test_lip_sync_controller_set_phoneme() {
        let mut lc = LipSyncController::new();
        lc.set_phoneme("a".to_string());
        assert_eq!(lc.phoneme, "a");
    }

    #[test]
    fn test_lip_sync_controller_set_intensity() {
        let mut lc = LipSyncController::new();
        lc.set_intensity(0.8);
        assert_eq!(lc.intensity, 0.8);
    }

    #[test]
    fn test_lip_sync_controller_is_speaking() {
        let mut lc = LipSyncController::new();
        lc.set_phoneme("a".to_string());
        lc.set_intensity(0.5);
        assert!(lc.is_speaking());
    }

    #[test]
    fn test_expression_preset_new() {
        let ep = ExpressionPreset::new("happy".to_string());
        assert_eq!(ep.name, "happy");
    }

    #[test]
    fn test_expression_preset_add_blend_shape() {
        let mut ep = ExpressionPreset::new("happy".to_string());
        ep.add_blend_shape("smile".to_string(), 0.8);
        assert_eq!(ep.get_blend_shape_weight("smile"), Some(0.8));
    }

    #[test]
    fn test_expression_preset_intensity() {
        let mut ep = ExpressionPreset::new("happy".to_string());
        ep.add_blend_shape("smile".to_string(), 0.6);
        ep.add_blend_shape("eye_squint".to_string(), 0.4);
        assert_eq!(ep.intensity(), 0.6);
    }

    #[test]
    fn test_facial_animation_system_new() {
        let fas = FacialAnimationSystem::new(1000);
        assert_eq!(fas.vertex_count, 1000);
        assert_eq!(fas.blend_shape_count(), 0);
    }

    #[test]
    fn test_facial_animation_system_add_blend_shape() {
        let mut fas = FacialAnimationSystem::new(1000);
        assert!(fas.add_blend_shape("smile".to_string()));
        assert_eq!(fas.blend_shape_count(), 1);
    }

    #[test]
    fn test_facial_animation_system_duplicate_blend_shape() {
        let mut fas = FacialAnimationSystem::new(1000);
        fas.add_blend_shape("smile".to_string());
        assert!(!fas.add_blend_shape("smile".to_string()));
    }

    #[test]
    fn test_facial_animation_system_set_weight() {
        let mut fas = FacialAnimationSystem::new(1000);
        fas.add_blend_shape("smile".to_string());
        assert!(fas.set_blend_shape_weight("smile", 0.5));
    }

    #[test]
    fn test_facial_animation_system_add_expression() {
        let mut fas = FacialAnimationSystem::new(1000);
        let ep = ExpressionPreset::new("happy".to_string());
        fas.add_expression_preset(ep);
        assert!(fas.get_expression_preset("happy").is_some());
    }

    #[test]
    fn test_facial_animation_system_compute_shape() {
        let mut fas = FacialAnimationSystem::new(10);
        fas.add_blend_shape("smile".to_string());
        if let Some(bs) = fas.get_blend_shape_mut("smile") {
            bs.add_delta(0, Vec3::ONE);
            bs.set_weight(0.5);
        }
        let shape = fas.compute_final_shape();
        assert_eq!(shape.len(), 10);
    }

    #[test]
    fn test_facial_expression_new() {
        let fe = FacialExpression::new("happy".to_string());
        assert_eq!(fe.expression, "happy");
        assert_eq!(fe.intensity, 1.0);
    }

    #[test]
    fn test_facial_expression_with_intensity() {
        let fe = FacialExpression::new("sad".to_string()).with_intensity(0.7);
        assert_eq!(fe.intensity, 0.7);
    }

    #[test]
    fn test_facial_expression_add_contribution() {
        let mut fe = FacialExpression::new("happy".to_string());
        fe.add_contribution("smile".to_string(), 0.8);
        assert_eq!(fe.get_contribution("smile"), Some(0.8));
    }

    #[test]
    fn test_animate_facial_expression() {
        let mut fas = FacialAnimationSystem::new(1000);
        fas.add_blend_shape("smile".to_string());
        
        let mut fe = FacialExpression::new("happy".to_string());
        fe.add_contribution("smile".to_string(), 0.8);
        
        assert!(animate_facial_expression(&mut fas, &fe));
    }
}
