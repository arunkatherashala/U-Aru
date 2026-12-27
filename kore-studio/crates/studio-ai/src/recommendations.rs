//! Recommendation Engine - Provides personalized recommendations

use serde::{Deserialize, Serialize};
use crate::AIError;

/// Type of recommendation
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RecommendationType {
    Tool,
    Workflow,
    Plugin,
    Setting,
    Feature,
}

/// A recommendation from the AI engine
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Recommendation {
    pub id: u32,
    pub title: String,
    pub description: String,
    pub rec_type: RecommendationType,
    pub score: f64,
    pub relevant: bool,
}

/// Engine for generating recommendations
pub struct RecommendationEngine {
    threshold: f64,
}

impl RecommendationEngine {
    /// Create a new recommendation engine
    pub fn new(threshold: f64) -> Self {
        Self { threshold }
    }

    /// Generate recommendations based on user preferences
    pub fn recommend(&self, preferences: &[String]) -> Result<Vec<Recommendation>, AIError> {
        if preferences.is_empty() {
            return Err(AIError::InvalidInput("Preferences cannot be empty".to_string()));
        }

        let mut recommendations = Vec::new();

        // Deterministic recommendations based on preferences
        for pref in preferences {
            let pref_lower = pref.to_lowercase();

            match pref_lower.as_str() {
                "animation" => {
                    recommendations.push(Recommendation {
                        id: 1,
                        title: "Advanced Timeline Editor".to_string(),
                        description: "Professional timeline editing with keyframe control".to_string(),
                        rec_type: RecommendationType::Tool,
                        score: 0.92,
                        relevant: true,
                    });
                    recommendations.push(Recommendation {
                        id: 2,
                        title: "Animation Curves Plugin".to_string(),
                        description: "Advanced curve editing for smooth animations".to_string(),
                        rec_type: RecommendationType::Plugin,
                        score: 0.88,
                        relevant: true,
                    });
                }
                "color" => {
                    recommendations.push(Recommendation {
                        id: 3,
                        title: "Color Grading Suite".to_string(),
                        description: "Professional color correction and grading tools".to_string(),
                        rec_type: RecommendationType::Tool,
                        score: 0.90,
                        relevant: true,
                    });
                    recommendations.push(Recommendation {
                        id: 4,
                        title: "LUT Manager Plugin".to_string(),
                        description: "Manage and apply color lookup tables".to_string(),
                        rec_type: RecommendationType::Plugin,
                        score: 0.85,
                        relevant: true,
                    });
                }
                "audio" => {
                    recommendations.push(Recommendation {
                        id: 5,
                        title: "Audio Mixer Tool".to_string(),
                        description: "Advanced audio mixing and EQ capabilities".to_string(),
                        rec_type: RecommendationType::Tool,
                        score: 0.91,
                        relevant: true,
                    });
                }
                "effects" => {
                    recommendations.push(Recommendation {
                        id: 6,
                        title: "Effects Chain Manager".to_string(),
                        description: "Manage complex effect chains with presets".to_string(),
                        rec_type: RecommendationType::Feature,
                        score: 0.87,
                        relevant: true,
                    });
                }
                "rendering" => {
                    recommendations.push(Recommendation {
                        id: 7,
                        title: "GPU Renderer".to_string(),
                        description: "Hardware-accelerated rendering engine".to_string(),
                        rec_type: RecommendationType::Tool,
                        score: 0.89,
                        relevant: true,
                    });
                }
                _ => {
                    recommendations.push(Recommendation {
                        id: 1000,
                        title: "General Settings".to_string(),
                        description: "Adjust general studio settings".to_string(),
                        rec_type: RecommendationType::Setting,
                        score: self.calculate_score(pref),
                        relevant: true,
                    });
                }
            }
        }

        // Filter by threshold
        recommendations.retain(|r| r.score >= self.threshold);

        // Remove duplicates by ID
        recommendations.sort_by_key(|r| r.id);
        recommendations.dedup_by_key(|r| r.id);

        Ok(recommendations)
    }

    /// Calculate score based on preference string length
    fn calculate_score(&self, preference: &str) -> f64 {
        let len = preference.len() as f64;
        let base_score = (len.min(50.0)) / 50.0;
        ((base_score * 80.0) + 20.0) / 100.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_engine_creation() {
        let engine = RecommendationEngine::new(0.6);
        assert!(engine.threshold > 0.5);
    }

    #[test]
    fn test_recommend_animation() {
        let engine = RecommendationEngine::new(0.6);
        let prefs = vec!["animation".to_string()];
        let recs = engine.recommend(&prefs).unwrap();
        assert!(!recs.is_empty());
    }

    #[test]
    fn test_recommend_color() {
        let engine = RecommendationEngine::new(0.6);
        let prefs = vec!["color".to_string()];
        let recs = engine.recommend(&prefs).unwrap();
        assert!(!recs.is_empty());
    }

    #[test]
    fn test_recommend_audio() {
        let engine = RecommendationEngine::new(0.6);
        let prefs = vec!["audio".to_string()];
        let recs = engine.recommend(&prefs).unwrap();
        assert!(!recs.is_empty());
    }

    #[test]
    fn test_recommend_effects() {
        let engine = RecommendationEngine::new(0.6);
        let prefs = vec!["effects".to_string()];
        let recs = engine.recommend(&prefs).unwrap();
        assert!(!recs.is_empty());
    }

    #[test]
    fn test_recommend_rendering() {
        let engine = RecommendationEngine::new(0.6);
        let prefs = vec!["rendering".to_string()];
        let recs = engine.recommend(&prefs).unwrap();
        assert!(!recs.is_empty());
    }

    #[test]
    fn test_empty_preferences_error() {
        let engine = RecommendationEngine::new(0.6);
        let result = engine.recommend(&[]);
        assert!(result.is_err());
    }

    #[test]
    fn test_multiple_preferences() {
        let engine = RecommendationEngine::new(0.6);
        let prefs = vec!["animation".to_string(), "color".to_string(), "audio".to_string()];
        let recs = engine.recommend(&prefs).unwrap();
        assert!(recs.len() >= 3);
    }

    #[test]
    fn test_threshold_filtering() {
        let engine = RecommendationEngine::new(0.9);
        let prefs = vec!["animation".to_string()];
        let recs = engine.recommend(&prefs).unwrap();
        for rec in &recs {
            assert!(rec.score >= 0.9);
        }
    }

    #[test]
    fn test_recommendation_scores_valid() {
        let engine = RecommendationEngine::new(0.6);
        let prefs = vec!["animation".to_string()];
        let recs = engine.recommend(&prefs).unwrap();
        for rec in &recs {
            assert!(rec.score > 0.0 && rec.score <= 1.0);
        }
    }

    #[test]
    fn test_deterministic_recommendations() {
        let engine = RecommendationEngine::new(0.6);
        let prefs = vec!["animation".to_string()];
        let r1 = engine.recommend(&prefs).unwrap();
        let r2 = engine.recommend(&prefs).unwrap();
        assert_eq!(r1.len(), r2.len());
        for (a, b) in r1.iter().zip(r2.iter()) {
            assert_eq!(a.id, b.id);
            assert_eq!(a.score, b.score);
        }
    }

    #[test]
    fn test_case_insensitive_preferences() {
        let engine = RecommendationEngine::new(0.6);
        let p1 = vec!["ANIMATION".to_string()];
        let p2 = vec!["animation".to_string()];
        let r1 = engine.recommend(&p1).unwrap();
        let r2 = engine.recommend(&p2).unwrap();
        assert_eq!(r1.len(), r2.len());
    }

    #[test]
    fn test_no_duplicate_recommendations() {
        let engine = RecommendationEngine::new(0.6);
        let prefs = vec!["animation".to_string(), "animation".to_string()];
        let recs = engine.recommend(&prefs).unwrap();
        let ids: Vec<u32> = recs.iter().map(|r| r.id).collect();
        for i in 0..ids.len() {
            assert_eq!(ids.iter().filter(|&&x| x == ids[i]).count(), 1);
        }
    }

    #[test]
    fn test_all_recommendations_relevant() {
        let engine = RecommendationEngine::new(0.6);
        let prefs = vec!["animation".to_string()];
        let recs = engine.recommend(&prefs).unwrap();
        for rec in &recs {
            assert!(rec.relevant);
        }
    }

    #[test]
    fn test_unknown_preference() {
        let engine = RecommendationEngine::new(0.4);
        let prefs = vec!["unknown".to_string()];
        let recs = engine.recommend(&prefs).unwrap();
        assert!(!recs.is_empty());
    }

    #[test]
    fn test_animation_has_multiple_recs() {
        let engine = RecommendationEngine::new(0.6);
        let prefs = vec!["animation".to_string()];
        let recs = engine.recommend(&prefs).unwrap();
        let animation_recs = recs.iter().filter(|r| r.rec_type == RecommendationType::Tool || r.rec_type == RecommendationType::Plugin).count();
        assert!(animation_recs >= 2);
    }

    #[test]
    fn test_color_recommendation_has_grading_suite() {
        let engine = RecommendationEngine::new(0.6);
        let prefs = vec!["color".to_string()];
        let recs = engine.recommend(&prefs).unwrap();
        assert!(recs.iter().any(|r| r.id == 3));
    }

    #[test]
    fn test_high_threshold_still_has_results() {
        let engine = RecommendationEngine::new(0.80);
        let prefs = vec!["animation".to_string()];
        let recs = engine.recommend(&prefs).unwrap();
        // Animation tool and plugin have scores >= 0.88, so they should pass
        assert!(!recs.is_empty());
    }

    #[test]
    fn test_recommendation_descriptions_not_empty() {
        let engine = RecommendationEngine::new(0.6);
        let prefs = vec!["animation".to_string()];
        let recs = engine.recommend(&prefs).unwrap();
        for rec in &recs {
            assert!(!rec.description.is_empty());
        }
    }
}
