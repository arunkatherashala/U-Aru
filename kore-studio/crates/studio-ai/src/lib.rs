//! Studio AI - AI-powered assistant for KORE Studio
//! Provides suggestions, recommendations, automation, and learning capabilities

pub mod suggestions;
pub mod recommendations;
pub mod automation;
pub mod learning;

pub use suggestions::{Suggestion, SuggestionEngine, SuggestionType, calculate_relevance_score};
pub use recommendations::{Recommendation, RecommendationEngine, RecommendationType};
pub use automation::{AutomationTask, AutomationEngine, TaskStatus, TaskPriority};
pub use learning::{LearningModel, PatternAnalyzer, Pattern, PatternType};

use std::fmt;

/// Configuration for the AI assistant
#[derive(Debug, Clone, PartialEq)]
pub struct AIConfig {
    pub suggestion_threshold: f64,
    pub recommendation_threshold: f64,
    pub learning_rate: f64,
    pub max_patterns: usize,
}

impl Default for AIConfig {
    fn default() -> Self {
        Self {
            suggestion_threshold: 0.5,
            recommendation_threshold: 0.6,
            learning_rate: 0.1,
            max_patterns: 1000,
        }
    }
}

/// Error type for AI operations
#[derive(Debug, Clone, PartialEq)]
pub enum AIError {
    InvalidInput(String),
    ProcessingError(String),
    ConfigError(String),
}

impl fmt::Display for AIError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidInput(msg) => write!(f, "Invalid input: {}", msg),
            Self::ProcessingError(msg) => write!(f, "Processing error: {}", msg),
            Self::ConfigError(msg) => write!(f, "Config error: {}", msg),
        }
    }
}

impl std::error::Error for AIError {}

/// Main AI Assistant for KORE Studio
pub struct AIAssistant {
    config: AIConfig,
    suggestion_engine: SuggestionEngine,
    recommendation_engine: RecommendationEngine,
    automation_engine: AutomationEngine,
    learning_model: LearningModel,
}

impl AIAssistant {
    /// Create a new AI Assistant with default configuration
    pub fn new() -> Self {
        Self::with_config(AIConfig::default())
    }

    /// Create a new AI Assistant with custom configuration
    pub fn with_config(config: AIConfig) -> Self {
        Self {
            config: config.clone(),
            suggestion_engine: SuggestionEngine::new(config.suggestion_threshold),
            recommendation_engine: RecommendationEngine::new(config.recommendation_threshold),
            automation_engine: AutomationEngine::new(),
            learning_model: LearningModel::new(config.learning_rate),
        }
    }

    /// Get suggestions based on context
    pub fn get_suggestions(&self, context: &str) -> Result<Vec<Suggestion>, AIError> {
        self.suggestion_engine.suggest(context)
    }

    /// Get recommendations based on user preferences
    pub fn get_recommendations(&self, preferences: &[String]) -> Result<Vec<Recommendation>, AIError> {
        self.recommendation_engine.recommend(preferences)
    }

    /// Create automation task
    pub fn create_task(&mut self, name: String, priority: TaskPriority) -> Result<AutomationTask, AIError> {
        self.automation_engine.create_task(name, priority)
    }

    /// Analyze patterns in data
    pub fn analyze_patterns(&mut self, data: &[f64]) -> Result<Vec<Pattern>, AIError> {
        self.learning_model.analyze_patterns(data)
    }
}

impl Default for AIAssistant {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod integration_tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let config = AIConfig::default();
        assert_eq!(config.suggestion_threshold, 0.5);
        assert_eq!(config.recommendation_threshold, 0.6);
        assert_eq!(config.learning_rate, 0.1);
        assert_eq!(config.max_patterns, 1000);
    }

    #[test]
    fn test_custom_config() {
        let config = AIConfig {
            suggestion_threshold: 0.7,
            recommendation_threshold: 0.8,
            learning_rate: 0.2,
            max_patterns: 500,
        };
        assert_eq!(config.suggestion_threshold, 0.7);
    }

    #[test]
    fn test_assistant_creation() {
        let assistant = AIAssistant::new();
        assert_eq!(assistant.config.suggestion_threshold, 0.5);
    }

    #[test]
    fn test_assistant_with_config() {
        let config = AIConfig {
            suggestion_threshold: 0.75,
            ..Default::default()
        };
        let assistant = AIAssistant::with_config(config.clone());
        assert_eq!(assistant.config, config);
    }

    #[test]
    fn test_assistant_default_impl() {
        let a1 = AIAssistant::new();
        let a2 = AIAssistant::default();
        assert_eq!(a1.config, a2.config);
    }

    #[test]
    fn test_ai_error_display() {
        let err = AIError::InvalidInput("test".to_string());
        assert_eq!(err.to_string(), "Invalid input: test");
    }

    #[test]
    fn test_get_suggestions_basic() {
        let assistant = AIAssistant::new();
        let suggestions = assistant.get_suggestions("animation").unwrap();
        assert!(!suggestions.is_empty());
    }

    #[test]
    fn test_get_recommendations_basic() {
        let assistant = AIAssistant::new();
        let prefs = vec!["color".to_string(), "animation".to_string()];
        let recs = assistant.get_recommendations(&prefs).unwrap();
        assert!(!recs.is_empty());
    }

    #[test]
    fn test_config_cloning() {
        let config1 = AIConfig::default();
        let config2 = config1.clone();
        assert_eq!(config1, config2);
    }

    #[test]
    fn test_suggestion_threshold_zero() {
        let config = AIConfig {
            suggestion_threshold: 0.0,
            ..Default::default()
        };
        let assistant = AIAssistant::with_config(config);
        let suggestions = assistant.get_suggestions("test").unwrap();
        assert!(!suggestions.is_empty());
    }

    #[test]
    fn test_suggestion_threshold_very_high() {
        let config = AIConfig {
            suggestion_threshold: 0.95,
            ..Default::default()
        };
        let assistant = AIAssistant::with_config(config);
        let suggestions = assistant.get_suggestions("security").unwrap();
        // Security suggestions have 0.95 confidence, so they should pass
        assert!(!suggestions.is_empty());
    }
}
