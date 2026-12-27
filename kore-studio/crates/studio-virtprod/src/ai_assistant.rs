//! AI-Powered Production Assistant
//!
//! This module provides AI-driven helpers for animation suggestions, lighting setups,
//! layout recommendations, and render time estimation for virtual production.

use std::collections::HashMap;

/// Animation suggestion from AI system
#[derive(Debug, Clone, PartialEq)]
pub struct AnimationSuggestion {
    pub id: String,
    pub animation_name: String,
    pub confidence: f32,
    pub estimated_duration_frames: u32,
    pub keyframe_count: u32,
    pub complexity_score: f32,
    pub notes: String,
}

impl AnimationSuggestion {
    /// Create new animation suggestion
    pub fn new(
        id: String,
        animation_name: String,
        confidence: f32,
        duration_frames: u32,
    ) -> Self {
        AnimationSuggestion {
            id,
            animation_name,
            confidence: confidence.min(1.0).max(0.0),
            estimated_duration_frames: duration_frames,
            keyframe_count: 0,
            complexity_score: 0.0,
            notes: String::new(),
        }
    }

    /// Set keyframe count
    pub fn with_keyframes(mut self, count: u32) -> Self {
        self.keyframe_count = count;
        self.complexity_score = (count as f32 / self.estimated_duration_frames as f32).min(1.0);
        self
    }

    /// Set notes
    pub fn with_notes(mut self, notes: String) -> Self {
        self.notes = notes;
        self
    }

    /// Check if suggestion is high confidence
    pub fn is_high_confidence(&self) -> bool {
        self.confidence >= 0.75
    }
}

/// Lighting setup configuration
#[derive(Debug, Clone)]
pub struct LightingSetup {
    pub id: String,
    pub name: String,
    pub lights: Vec<Light>,
    pub ambient_intensity: f32,
    pub shadow_quality: f32,
    pub estimated_render_time_ms: f32,
}

#[derive(Debug, Clone)]
pub struct Light {
    pub light_type: LightType,
    pub position: [f32; 3],
    pub color: [f32; 3],
    pub intensity: f32,
    pub radius: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LightType {
    Directional,
    Point,
    Spot,
    Area,
}

impl LightingSetup {
    /// Create new lighting setup
    pub fn new(id: String, name: String) -> Self {
        LightingSetup {
            id,
            name,
            lights: Vec::new(),
            ambient_intensity: 0.2,
            shadow_quality: 0.8,
            estimated_render_time_ms: 0.0,
        }
    }

    /// Add light to setup
    pub fn add_light(&mut self, light: Light) {
        self.lights.push(light);
        self.update_estimated_render_time();
    }

    /// Remove light by index
    pub fn remove_light(&mut self, index: usize) {
        if index < self.lights.len() {
            self.lights.remove(index);
            self.update_estimated_render_time();
        }
    }

    /// Update estimated render time based on lights
    fn update_estimated_render_time(&mut self) {
        self.estimated_render_time_ms = 10.0 + (self.lights.len() as f32 * 2.5);
        self.estimated_render_time_ms *= (self.shadow_quality + 0.5);
    }

    /// Get total light intensity
    pub fn get_total_intensity(&self) -> f32 {
        self.ambient_intensity + self.lights.iter().map(|l| l.intensity).sum::<f32>()
    }

    /// Optimize lights for performance
    pub fn optimize_for_performance(&mut self, target_lights: usize) {
        while self.lights.len() > target_lights {
            if let Some(min_index) = self.lights.iter()
                .enumerate()
                .min_by(|(_, a), (_, b)| a.intensity.partial_cmp(&b.intensity).unwrap())
                .map(|(i, _)| i)
            {
                self.lights.remove(min_index);
            }
        }
        self.update_estimated_render_time();
    }
}

/// Layout recommendation for scene
#[derive(Debug, Clone)]
pub struct LayoutRecommendation {
    pub id: String,
    pub layout_name: String,
    pub objects: Vec<ObjectPlacement>,
    pub camera_positions: Vec<[f32; 3]>,
    pub overall_score: f32,
}

#[derive(Debug, Clone)]
pub struct ObjectPlacement {
    pub object_id: String,
    pub position: [f32; 3],
    pub rotation: [f32; 3],
    pub scale: f32,
}

impl LayoutRecommendation {
    /// Create new layout recommendation
    pub fn new(id: String, layout_name: String) -> Self {
        LayoutRecommendation {
            id,
            layout_name,
            objects: Vec::new(),
            camera_positions: Vec::new(),
            overall_score: 0.0,
        }
    }

    /// Add object placement
    pub fn add_object(&mut self, placement: ObjectPlacement) {
        self.objects.push(placement);
        self.recalculate_score();
    }

    /// Add camera position
    pub fn add_camera_position(&mut self, position: [f32; 3]) {
        self.camera_positions.push(position);
        self.recalculate_score();
    }

    /// Recalculate layout score
    fn recalculate_score(&mut self) {
        let obj_coverage = (self.objects.len() as f32 / 10.0).min(1.0);
        let cam_coverage = (self.camera_positions.len() as f32 / 5.0).min(1.0);
        self.overall_score = (obj_coverage + cam_coverage) / 2.0;
    }

    /// Get composition balance
    pub fn get_composition_balance(&self) -> f32 {
        if self.objects.is_empty() {
            return 0.0;
        }

        let mut center_x = 0.0;
        let mut center_y = 0.0;

        for obj in &self.objects {
            center_x += obj.position[0];
            center_y += obj.position[1];
        }

        center_x /= self.objects.len() as f32;
        center_y /= self.objects.len() as f32;

        let mut variance = 0.0;
        for obj in &self.objects {
            let dx = obj.position[0] - center_x;
            let dy = obj.position[1] - center_y;
            variance += dx * dx + dy * dy;
        }

        variance /= self.objects.len() as f32;
        1.0 / (1.0 + variance)
    }
}

/// Render time estimation result
#[derive(Debug, Clone)]
pub struct RenderTimeEstimate {
    pub estimated_time_ms: f32,
    pub confidence: f32,
    pub breakdown: HashMap<String, f32>,
}

impl RenderTimeEstimate {
    /// Create new render time estimate
    pub fn new(estimated_time_ms: f32) -> Self {
        RenderTimeEstimate {
            estimated_time_ms,
            confidence: 0.8,
            breakdown: HashMap::new(),
        }
    }

    /// Add breakdown component
    pub fn add_component(mut self, name: String, time_ms: f32) -> Self {
        self.breakdown.insert(name, time_ms);
        self
    }

    /// Get total time from breakdown
    pub fn get_total_from_breakdown(&self) -> f32 {
        self.breakdown.values().sum()
    }

    /// Adjust estimate by quality factor
    pub fn adjust_by_quality(&mut self, quality_factor: f32) {
        self.estimated_time_ms *= quality_factor;
    }
}

/// Main AI Assistant
pub struct AIAssistant {
    pub id: String,
    pub model_name: String,
    pub suggestions_cache: Vec<AnimationSuggestion>,
    pub lighting_presets: Vec<LightingSetup>,
    pub layout_recommendations: Vec<LayoutRecommendation>,
}

impl AIAssistant {
    /// Create new AI assistant
    pub fn new(id: String, model_name: String) -> Self {
        AIAssistant {
            id,
            model_name,
            suggestions_cache: Vec::new(),
            lighting_presets: Vec::new(),
            layout_recommendations: Vec::new(),
        }
    }

    /// Generate animation suggestions
    pub fn suggest_animations(&mut self, context: &str, count: usize) -> Vec<AnimationSuggestion> {
        let mut suggestions = Vec::new();

        for i in 0..count {
            let suggestion = AnimationSuggestion::new(
                format!("anim_{}", i),
                format!("Animation {}", i + 1),
                0.75 + (i as f32 * 0.05).min(0.25),
                120 + (i * 10) as u32,
            ).with_keyframes(15 + (i * 2) as u32);

            suggestions.push(suggestion.clone());
            self.suggestions_cache.push(suggestion);
        }

        suggestions
    }

    /// Create lighting setup
    pub fn create_lighting_setup(&mut self, scene_type: &str) -> LightingSetup {
        let mut setup = LightingSetup::new(
            format!("lighting_{}", self.lighting_presets.len()),
            format!("{} Lighting", scene_type),
        );

        // Add default lights based on scene type
        match scene_type {
            "outdoor" => {
                setup.add_light(Light {
                    light_type: LightType::Directional,
                    position: [100.0, 100.0, 100.0],
                    color: [1.0, 0.95, 0.8],
                    intensity: 0.9,
                    radius: 50.0,
                });
                setup.ambient_intensity = 0.3;
            }
            "indoor" => {
                setup.add_light(Light {
                    light_type: LightType::Point,
                    position: [0.0, 10.0, 0.0],
                    color: [1.0, 1.0, 1.0],
                    intensity: 0.7,
                    radius: 20.0,
                });
                setup.ambient_intensity = 0.2;
            }
            "studio" => {
                setup.add_light(Light {
                    light_type: LightType::Area,
                    position: [5.0, 10.0, 0.0],
                    color: [1.0, 1.0, 1.0],
                    intensity: 0.8,
                    radius: 10.0,
                });
                setup.add_light(Light {
                    light_type: LightType::Area,
                    position: [-5.0, 8.0, 0.0],
                    color: [0.8, 0.8, 1.0],
                    intensity: 0.5,
                    radius: 8.0,
                });
                setup.ambient_intensity = 0.15;
            }
            _ => {
                setup.add_light(Light {
                    light_type: LightType::Point,
                    position: [0.0, 5.0, 0.0],
                    color: [1.0, 1.0, 1.0],
                    intensity: 0.5,
                    radius: 10.0,
                });
            }
        }

        self.lighting_presets.push(setup.clone());
        setup
    }

    /// Recommend layout
    pub fn recommend_layout(&mut self, num_objects: usize, num_cameras: usize) -> LayoutRecommendation {
        let mut layout = LayoutRecommendation::new(
            format!("layout_{}", self.layout_recommendations.len()),
            format!("Layout with {} objects", num_objects),
        );

        // Add object placements
        for i in 0..num_objects {
            let angle = (i as f32 / num_objects as f32) * std::f32::consts::TAU;
            let radius = 5.0;
            layout.add_object(ObjectPlacement {
                object_id: format!("obj_{}", i),
                position: [angle.cos() * radius, 0.0, angle.sin() * radius],
                rotation: [0.0, 0.0, 0.0],
                scale: 1.0,
            });
        }

        // Add camera positions
        for i in 0..num_cameras {
            let angle = (i as f32 / num_cameras as f32) * std::f32::consts::TAU;
            let radius = 10.0;
            layout.add_camera_position([
                angle.cos() * radius,
                3.0,
                angle.sin() * radius,
            ]);
        }

        self.layout_recommendations.push(layout.clone());
        layout
    }

    /// Estimate render time
    pub fn estimate_render_time(&self, scene_complexity: f32, resolution: (u32, u32)) -> RenderTimeEstimate {
        let base_time = 16.67; // ~60fps baseline
        let complexity_factor = scene_complexity * 10.0;
        let resolution_factor = (resolution.0 as f32 / 1920.0) * (resolution.1 as f32 / 1080.0);

        let estimated_time = base_time + complexity_factor * resolution_factor;

        let mut estimate = RenderTimeEstimate::new(estimated_time);
        estimate.add_component("base".to_string(), base_time);
        estimate.add_component("complexity".to_string(), complexity_factor);
        estimate.add_component("resolution".to_string(), resolution_factor);
        estimate.confidence = (1.0 - scene_complexity / 2.0).max(0.5);

        estimate
    }

    /// Get cached animations
    pub fn get_cached_animations(&self) -> &[AnimationSuggestion] {
        &self.suggestions_cache
    }

    /// Clear cache
    pub fn clear_cache(&mut self) {
        self.suggestions_cache.clear();
    }
}

/// Suggest animation sequences
pub fn suggest_animations(
    character_type: &str,
    action: &str,
    intensity: f32,
) -> Vec<AnimationSuggestion> {
    let mut suggestions = Vec::new();

    let base_animations = match character_type {
        "humanoid" => vec!["walk", "run", "jump", "idle", "dance"],
        "quadruped" => vec!["trot", "canter", "gallop", "pounce", "rest"],
        "creature" => vec!["slither", "hop", "crawl", "fly", "hover"],
        _ => vec!["move", "action", "idle"],
    };

    for (i, anim) in base_animations.iter().enumerate() {
        let confidence = if anim.contains(&action.to_lowercase().as_str()) {
            0.9
        } else {
            0.5 + (i as f32 * 0.08)
        };

        let duration = match action {
            "fast" => 60,
            "slow" => 240,
            _ => 120,
        };

        suggestions.push(
            AnimationSuggestion::new(
                format!("{}_{}", character_type, anim),
                anim.to_string(),
                (confidence * intensity).min(1.0),
                duration,
            ).with_keyframes((duration / 8) as u32)
        );
    }

    suggestions
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_animation_suggestion_creation() {
        let sugg = AnimationSuggestion::new(
            "anim_1".to_string(),
            "walk".to_string(),
            0.9,
            120,
        );
        assert_eq!(sugg.animation_name, "walk");
        assert_eq!(sugg.confidence, 0.9);
        assert_eq!(sugg.estimated_duration_frames, 120);
    }

    #[test]
    fn test_animation_suggestion_confidence_clamped() {
        let sugg = AnimationSuggestion::new(
            "anim_1".to_string(),
            "walk".to_string(),
            1.5,
            120,
        );
        assert_eq!(sugg.confidence, 1.0);
    }

    #[test]
    fn test_animation_suggestion_with_keyframes() {
        let sugg = AnimationSuggestion::new(
            "anim_1".to_string(),
            "walk".to_string(),
            0.9,
            120,
        ).with_keyframes(15);

        assert_eq!(sugg.keyframe_count, 15);
        assert!(sugg.complexity_score > 0.0);
    }

    #[test]
    fn test_animation_suggestion_high_confidence() {
        let sugg = AnimationSuggestion::new(
            "anim_1".to_string(),
            "walk".to_string(),
            0.8,
            120,
        );
        assert!(sugg.is_high_confidence());
    }

    #[test]
    fn test_animation_suggestion_low_confidence() {
        let sugg = AnimationSuggestion::new(
            "anim_1".to_string(),
            "walk".to_string(),
            0.6,
            120,
        );
        assert!(!sugg.is_high_confidence());
    }

    #[test]
    fn test_lighting_setup_creation() {
        let setup = LightingSetup::new("light_1".to_string(), "Studio".to_string());
        assert_eq!(setup.name, "Studio");
        assert_eq!(setup.lights.len(), 0);
    }

    #[test]
    fn test_lighting_setup_add_light() {
        let mut setup = LightingSetup::new("light_1".to_string(), "Studio".to_string());
        setup.add_light(Light {
            light_type: LightType::Point,
            position: [0.0, 5.0, 0.0],
            color: [1.0, 1.0, 1.0],
            intensity: 0.8,
            radius: 10.0,
        });
        assert_eq!(setup.lights.len(), 1);
    }

    #[test]
    fn test_lighting_setup_total_intensity() {
        let mut setup = LightingSetup::new("light_1".to_string(), "Studio".to_string());
        setup.ambient_intensity = 0.2;
        setup.add_light(Light {
            light_type: LightType::Point,
            position: [0.0, 5.0, 0.0],
            color: [1.0, 1.0, 1.0],
            intensity: 0.8,
            radius: 10.0,
        });
        assert_eq!(setup.get_total_intensity(), 1.0);
    }

    #[test]
    fn test_lighting_setup_remove_light() {
        let mut setup = LightingSetup::new("light_1".to_string(), "Studio".to_string());
        setup.add_light(Light {
            light_type: LightType::Point,
            position: [0.0, 5.0, 0.0],
            color: [1.0, 1.0, 1.0],
            intensity: 0.8,
            radius: 10.0,
        });
        setup.remove_light(0);
        assert_eq!(setup.lights.len(), 0);
    }

    #[test]
    fn test_lighting_setup_optimize() {
        let mut setup = LightingSetup::new("light_1".to_string(), "Studio".to_string());
        for i in 0..10 {
            setup.add_light(Light {
                light_type: LightType::Point,
                position: [0.0, 5.0, 0.0],
                color: [1.0, 1.0, 1.0],
                intensity: (i as f32) * 0.1,
                radius: 10.0,
            });
        }
        setup.optimize_for_performance(3);
        assert_eq!(setup.lights.len(), 3);
    }

    #[test]
    fn test_layout_recommendation_creation() {
        let layout = LayoutRecommendation::new("layout_1".to_string(), "Main".to_string());
        assert_eq!(layout.objects.len(), 0);
        assert_eq!(layout.camera_positions.len(), 0);
    }

    #[test]
    fn test_layout_recommendation_add_object() {
        let mut layout = LayoutRecommendation::new("layout_1".to_string(), "Main".to_string());
        layout.add_object(ObjectPlacement {
            object_id: "obj_1".to_string(),
            position: [0.0, 0.0, 0.0],
            rotation: [0.0, 0.0, 0.0],
            scale: 1.0,
        });
        assert_eq!(layout.objects.len(), 1);
    }

    #[test]
    fn test_layout_recommendation_add_camera() {
        let mut layout = LayoutRecommendation::new("layout_1".to_string(), "Main".to_string());
        layout.add_camera_position([0.0, 1.0, 10.0]);
        assert_eq!(layout.camera_positions.len(), 1);
    }

    #[test]
    fn test_layout_recommendation_score() {
        let mut layout = LayoutRecommendation::new("layout_1".to_string(), "Main".to_string());
        layout.add_object(ObjectPlacement {
            object_id: "obj_1".to_string(),
            position: [0.0, 0.0, 0.0],
            rotation: [0.0, 0.0, 0.0],
            scale: 1.0,
        });
        assert!(layout.overall_score > 0.0);
    }

    #[test]
    fn test_layout_recommendation_composition_balance() {
        let mut layout = LayoutRecommendation::new("layout_1".to_string(), "Main".to_string());
        layout.add_object(ObjectPlacement {
            object_id: "obj_1".to_string(),
            position: [0.0, 0.0, 0.0],
            rotation: [0.0, 0.0, 0.0],
            scale: 1.0,
        });
        let balance = layout.get_composition_balance();
        assert!(balance > 0.0 && balance <= 1.0);
    }

    #[test]
    fn test_render_time_estimate_creation() {
        let estimate = RenderTimeEstimate::new(20.0);
        assert_eq!(estimate.estimated_time_ms, 20.0);
        assert_eq!(estimate.confidence, 0.8);
    }

    #[test]
    fn test_render_time_estimate_add_component() {
        let estimate = RenderTimeEstimate::new(20.0)
            .add_component("geometry".to_string(), 5.0)
            .add_component("shading".to_string(), 10.0);
        assert_eq!(estimate.breakdown.len(), 2);
    }

    #[test]
    fn test_render_time_estimate_total() {
        let estimate = RenderTimeEstimate::new(20.0)
            .add_component("a".to_string(), 5.0)
            .add_component("b".to_string(), 10.0);
        assert_eq!(estimate.get_total_from_breakdown(), 15.0);
    }

    #[test]
    fn test_render_time_estimate_adjust() {
        let mut estimate = RenderTimeEstimate::new(20.0);
        estimate.adjust_by_quality(0.5);
        assert_eq!(estimate.estimated_time_ms, 10.0);
    }

    #[test]
    fn test_ai_assistant_creation() {
        let assistant = AIAssistant::new("ai_1".to_string(), "GPT-4".to_string());
        assert_eq!(assistant.id, "ai_1");
        assert_eq!(assistant.model_name, "GPT-4");
    }

    #[test]
    fn test_ai_assistant_suggest_animations() {
        let mut assistant = AIAssistant::new("ai_1".to_string(), "GPT-4".to_string());
        let suggestions = assistant.suggest_animations("character", 3);
        assert_eq!(suggestions.len(), 3);
        assert_eq!(assistant.suggestions_cache.len(), 3);
    }

    #[test]
    fn test_ai_assistant_create_lighting_outdoor() {
        let mut assistant = AIAssistant::new("ai_1".to_string(), "GPT-4".to_string());
        let setup = assistant.create_lighting_setup("outdoor");
        assert!(setup.lights.len() > 0);
    }

    #[test]
    fn test_ai_assistant_create_lighting_indoor() {
        let mut assistant = AIAssistant::new("ai_1".to_string(), "GPT-4".to_string());
        let setup = assistant.create_lighting_setup("indoor");
        assert!(setup.lights.len() > 0);
    }

    #[test]
    fn test_ai_assistant_create_lighting_studio() {
        let mut assistant = AIAssistant::new("ai_1".to_string(), "GPT-4".to_string());
        let setup = assistant.create_lighting_setup("studio");
        assert_eq!(setup.lights.len(), 2);
    }

    #[test]
    fn test_ai_assistant_recommend_layout() {
        let mut assistant = AIAssistant::new("ai_1".to_string(), "GPT-4".to_string());
        let layout = assistant.recommend_layout(5, 3);
        assert_eq!(layout.objects.len(), 5);
        assert_eq!(layout.camera_positions.len(), 3);
    }

    #[test]
    fn test_ai_assistant_estimate_render_time() {
        let assistant = AIAssistant::new("ai_1".to_string(), "GPT-4".to_string());
        let estimate = assistant.estimate_render_time(0.5, (1920, 1080));
        assert!(estimate.estimated_time_ms > 0.0);
    }

    #[test]
    fn test_ai_assistant_clear_cache() {
        let mut assistant = AIAssistant::new("ai_1".to_string(), "GPT-4".to_string());
        assistant.suggest_animations("character", 3);
        assistant.clear_cache();
        assert_eq!(assistant.suggestions_cache.len(), 0);
    }

    #[test]
    fn test_suggest_animations_humanoid() {
        let suggestions = suggest_animations("humanoid", "walk", 1.0);
        assert!(suggestions.len() > 0);
        assert!(suggestions[0].animation_name == "walk");
    }

    #[test]
    fn test_suggest_animations_quadruped() {
        let suggestions = suggest_animations("quadruped", "gallop", 0.8);
        assert!(suggestions.len() > 0);
    }

    #[test]
    fn test_suggest_animations_creature() {
        let suggestions = suggest_animations("creature", "fly", 0.9);
        assert!(suggestions.len() > 0);
    }

    #[test]
    fn test_suggest_animations_intensity() {
        let sugg1 = suggest_animations("humanoid", "run", 1.0);
        let sugg2 = suggest_animations("humanoid", "run", 0.5);
        assert!(sugg1[0].confidence > sugg2[0].confidence);
    }
}
