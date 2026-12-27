//! Suggestion Engine - Provides intelligent suggestions based on context

use serde::{Deserialize, Serialize};
use crate::AIError;

/// Type of suggestion
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SuggestionType {
    Performance,
    Features,
    Optimization,
    BestPractices,
    Security,
}

/// A suggestion from the AI engine
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Suggestion {
    pub id: u32,
    pub content: String,
    pub suggestion_type: SuggestionType,
    pub confidence: f64,
    pub priority: u32,
}

/// Engine for generating suggestions
pub struct SuggestionEngine {
    threshold: f64,
}

impl SuggestionEngine {
    /// Create a new suggestion engine
    pub fn new(threshold: f64) -> Self {
        Self { threshold }
    }

    /// Generate suggestions based on context
    pub fn suggest(&self, context: &str) -> Result<Vec<Suggestion>, AIError> {
        if context.is_empty() {
            return Err(AIError::InvalidInput("Context cannot be empty".to_string()));
        }

        let mut suggestions = Vec::new();
        let context_lower = context.to_lowercase();

        // Deterministic suggestion generation based on context keywords
        if context_lower.contains("animation") {
            suggestions.push(Suggestion {
                id: 1,
                content: "Consider using keyframe optimization for smoother animations".to_string(),
                suggestion_type: SuggestionType::Optimization,
                confidence: 0.85,
                priority: 1,
            });
            suggestions.push(Suggestion {
                id: 2,
                content: "Enable GPU acceleration for animation rendering".to_string(),
                suggestion_type: SuggestionType::Performance,
                confidence: 0.78,
                priority: 2,
            });
        }

        if context_lower.contains("color") || context_lower.contains("rendering") {
            suggestions.push(Suggestion {
                id: 3,
                content: "Use color space conversion for better visual accuracy".to_string(),
                suggestion_type: SuggestionType::BestPractices,
                confidence: 0.82,
                priority: 1,
            });
        }

        if context_lower.contains("audio") {
            suggestions.push(Suggestion {
                id: 4,
                content: "Apply audio compression for consistent levels".to_string(),
                suggestion_type: SuggestionType::Optimization,
                confidence: 0.80,
                priority: 2,
            });
        }

        if context_lower.contains("security") {
            suggestions.push(Suggestion {
                id: 5,
                content: "Implement input validation for all user inputs".to_string(),
                suggestion_type: SuggestionType::Security,
                confidence: 0.95,
                priority: 1,
            });
        }

        if context_lower.contains("memory") || context_lower.contains("performance") {
            suggestions.push(Suggestion {
                id: 6,
                content: "Profile memory usage and optimize allocations".to_string(),
                suggestion_type: SuggestionType::Performance,
                confidence: 0.88,
                priority: 1,
            });
        }

        // Always include a default suggestion
        suggestions.push(Suggestion {
            id: 100,
            content: "Review documentation for best practices".to_string(),
            suggestion_type: SuggestionType::BestPractices,
            confidence: self.calculate_relevance(context),
            priority: 3,
        });

        // Filter by threshold and sort by priority
        suggestions.retain(|s| s.confidence >= self.threshold);
        suggestions.sort_by_key(|s| s.priority);

        Ok(suggestions)
    }

    /// Calculate relevance score based on context
    fn calculate_relevance(&self, context: &str) -> f64 {
        let len = context.len() as f64;
        let base_score = (len.min(100.0)) / 100.0;
        (base_score * 100.0).round() / 100.0
    }
}

/// Calculate relevance score for given text (exported function)
pub fn calculate_relevance_score(text: &str) -> f64 {
    let len = text.len() as f64;
    let base_score = (len.min(100.0)) / 100.0;
    (base_score * 100.0).round() / 100.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_engine_creation() {
        let engine = SuggestionEngine::new(0.5);
        assert!(engine.threshold > 0.4);
    }

    #[test]
    fn test_suggest_animation_context() {
        let engine = SuggestionEngine::new(0.5);
        let suggestions = engine.suggest("animation").unwrap();
        assert!(suggestions.len() >= 2);
    }

    #[test]
    fn test_suggest_color_context() {
        let engine = SuggestionEngine::new(0.5);
        let suggestions = engine.suggest("color").unwrap();
        assert!(!suggestions.is_empty());
    }

    #[test]
    fn test_suggest_audio_context() {
        let engine = SuggestionEngine::new(0.5);
        let suggestions = engine.suggest("audio").unwrap();
        assert!(!suggestions.is_empty());
    }

    #[test]
    fn test_suggest_security_context() {
        let engine = SuggestionEngine::new(0.5);
        let suggestions = engine.suggest("security").unwrap();
        assert!(!suggestions.is_empty());
    }

    #[test]
    fn test_suggest_memory_context() {
        let engine = SuggestionEngine::new(0.5);
        let suggestions = engine.suggest("memory").unwrap();
        assert!(!suggestions.is_empty());
    }

    #[test]
    fn test_empty_context_error() {
        let engine = SuggestionEngine::new(0.5);
        let result = engine.suggest("");
        assert!(result.is_err());
    }

    #[test]
    fn test_threshold_filtering() {
        let engine = SuggestionEngine::new(0.9);
        let suggestions = engine.suggest("animation").unwrap();
        for suggestion in &suggestions {
            assert!(suggestion.confidence >= 0.9);
        }
    }

    #[test]
    fn test_relevance_calculation_short() {
        let score = calculate_relevance_score("hi");
        assert!(score > 0.0 && score < 1.0);
    }

    #[test]
    fn test_relevance_calculation_long() {
        let score = calculate_relevance_score(&"a".repeat(100));
        assert_eq!(score, 1.0);
    }

    #[test]
    fn test_relevance_calculation_very_long() {
        let score = calculate_relevance_score(&"a".repeat(200));
        assert_eq!(score, 1.0);
    }

    #[test]
    fn test_relevance_calculation_deterministic() {
        let score1 = calculate_relevance_score("test");
        let score2 = calculate_relevance_score("test");
        assert_eq!(score1, score2);
    }

    #[test]
    fn test_suggestion_id_uniqueness() {
        let engine = SuggestionEngine::new(0.5);
        let suggestions = engine.suggest("animation color audio security").unwrap();
        let ids: Vec<u32> = suggestions.iter().map(|s| s.id).collect();
        for id in &ids {
            assert!(ids.iter().filter(|&x| x == id).count() <= 1);
        }
    }

    #[test]
    fn test_suggestion_confidence_values() {
        let engine = SuggestionEngine::new(0.5);
        let suggestions = engine.suggest("animation").unwrap();
        for suggestion in &suggestions {
            assert!(suggestion.confidence > 0.0 && suggestion.confidence <= 1.0);
        }
    }

    #[test]
    fn test_suggestion_priority_sorted() {
        let engine = SuggestionEngine::new(0.5);
        let suggestions = engine.suggest("animation").unwrap();
        for i in 0..suggestions.len() - 1 {
            assert!(suggestions[i].priority <= suggestions[i + 1].priority);
        }
    }

    #[test]
    fn test_rendering_keyword_produces_color_suggestion() {
        let engine = SuggestionEngine::new(0.5);
        let suggestions = engine.suggest("rendering").unwrap();
        assert!(suggestions.iter().any(|s| s.id == 3));
    }

    #[test]
    fn test_deterministic_suggestion_generation() {
        let engine = SuggestionEngine::new(0.5);
        let s1 = engine.suggest("animation").unwrap();
        let s2 = engine.suggest("animation").unwrap();
        assert_eq!(s1.len(), s2.len());
        for (a, b) in s1.iter().zip(s2.iter()) {
            assert_eq!(a.id, b.id);
            assert_eq!(a.confidence, b.confidence);
        }
    }

    #[test]
    fn test_case_insensitive_matching() {
        let engine = SuggestionEngine::new(0.5);
        let s1 = engine.suggest("ANIMATION").unwrap();
        let s2 = engine.suggest("animation").unwrap();
        assert_eq!(s1.len(), s2.len());
    }

    #[test]
    fn test_multiple_keywords() {
        let engine = SuggestionEngine::new(0.5);
        let suggestions = engine.suggest("animation color audio").unwrap();
        assert!(suggestions.len() >= 4);
    }

    #[test]
    fn test_default_suggestion_low_threshold() {
        let engine = SuggestionEngine::new(0.01);
        let suggestions = engine.suggest("xyz").unwrap();
        // With very low threshold, the default suggestion should always be present
        assert!(suggestions.iter().any(|s| s.id == 100));
    }

    #[test]
    fn test_high_threshold() {
        let engine = SuggestionEngine::new(0.99);
        let suggestions = engine.suggest("animation").unwrap();
        for suggestion in &suggestions {
            assert!(suggestion.confidence >= 0.99 || suggestion.id == 100);
        }
    }
}
