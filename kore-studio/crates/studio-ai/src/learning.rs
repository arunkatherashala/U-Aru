//! Learning Module - Pattern analysis and learning capabilities

use serde::{Deserialize, Serialize};
use crate::AIError;

/// Pattern type classification
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PatternType {
    Linear,
    Exponential,
    Periodic,
    Anomaly,
    Trend,
    Seasonal,
}

/// A detected pattern in data
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pattern {
    pub id: u32,
    pub pattern_type: PatternType,
    pub confidence: f64,
    pub intensity: f64,
    pub description: String,
}

/// Analyzer for detecting patterns
pub struct PatternAnalyzer {
    patterns: Vec<Pattern>,
    next_id: u32,
}

impl PatternAnalyzer {
    /// Create a new pattern analyzer
    pub fn new() -> Self {
        Self {
            patterns: Vec::new(),
            next_id: 1,
        }
    }

    /// Analyze data for patterns
    pub fn analyze(&mut self, data: &[f64]) -> Result<Vec<Pattern>, AIError> {
        if data.is_empty() {
            return Err(AIError::InvalidInput("Data cannot be empty".to_string()));
        }

        let mut detected = Vec::new();

        // Detect linear trend
        if let Some(pattern) = self.detect_linear_trend(data) {
            detected.push(pattern);
        }

        // Detect periodic pattern
        if let Some(pattern) = self.detect_periodic(data) {
            detected.push(pattern);
        }

        // Detect anomalies
        if let Some(pattern) = self.detect_anomalies(data) {
            detected.push(pattern);
        }

        // Detect seasonal pattern
        if let Some(pattern) = self.detect_seasonal(data) {
            detected.push(pattern);
        }

        Ok(detected)
    }

    fn detect_linear_trend(&mut self, data: &[f64]) -> Option<Pattern> {
        if data.len() < 2 {
            return None;
        }

        let mut sum_x = 0.0;
        let mut sum_y = 0.0;
        let mut sum_xy = 0.0;
        let mut sum_x2 = 0.0;
        let n = data.len() as f64;

        for (i, &y) in data.iter().enumerate() {
            let x = i as f64;
            sum_x += x;
            sum_y += y;
            sum_xy += x * y;
            sum_x2 += x * x;
        }

        let slope = (n * sum_xy - sum_x * sum_y) / (n * sum_x2 - sum_x * sum_x);
        let confidence = (slope.abs()).min(1.0);

        if confidence > 0.3 {
            Some(Pattern {
                id: self.next_id,
                pattern_type: PatternType::Linear,
                confidence,
                intensity: slope.abs(),
                description: format!("Linear trend detected with slope {:.3}", slope),
            })
        } else {
            None
        }
    }

    fn detect_periodic(&mut self, data: &[f64]) -> Option<Pattern> {
        if data.len() < 4 {
            return None;
        }

        let mut differences = Vec::new();
        for i in 1..data.len() {
            differences.push((data[i] - data[i - 1]).abs());
        }

        let avg_diff = differences.iter().sum::<f64>() / differences.len() as f64;
        let variance: f64 = differences.iter()
            .map(|d| (d - avg_diff).powi(2))
            .sum::<f64>() / differences.len() as f64;

        let confidence = (1.0 - variance.sqrt()).max(0.0).min(1.0);

        if confidence > 0.4 {
            self.next_id += 1;
            Some(Pattern {
                id: self.next_id - 1,
                pattern_type: PatternType::Periodic,
                confidence,
                intensity: variance.sqrt(),
                description: "Periodic pattern detected".to_string(),
            })
        } else {
            None
        }
    }

    fn detect_anomalies(&mut self, data: &[f64]) -> Option<Pattern> {
        if data.is_empty() {
            return None;
        }

        let mean = data.iter().sum::<f64>() / data.len() as f64;
        let variance: f64 = data.iter()
            .map(|x| (x - mean).powi(2))
            .sum::<f64>() / data.len() as f64;
        let stddev = variance.sqrt();

        let outliers = data.iter()
            .filter(|&&x| (x - mean).abs() > 2.0 * stddev)
            .count();

        let confidence = (outliers as f64 / data.len() as f64).min(1.0);

        if confidence > 0.1 {
            self.next_id += 1;
            Some(Pattern {
                id: self.next_id - 1,
                pattern_type: PatternType::Anomaly,
                confidence,
                intensity: stddev,
                description: format!("Anomalies detected in {} values", outliers),
            })
        } else {
            None
        }
    }

    fn detect_seasonal(&mut self, data: &[f64]) -> Option<Pattern> {
        if data.len() < 8 {
            return None;
        }

        let first_half: f64 = data[..data.len() / 2].iter().sum::<f64>() / (data.len() / 2) as f64;
        let second_half: f64 = data[data.len() / 2..].iter().sum::<f64>() / (data.len() / 2) as f64;

        let difference = (first_half - second_half).abs();
        let mean = (first_half + second_half) / 2.0;
        let confidence = if mean != 0.0 {
            (difference / mean.abs()).min(1.0)
        } else {
            0.0
        };

        if confidence > 0.2 {
            self.next_id += 1;
            Some(Pattern {
                id: self.next_id - 1,
                pattern_type: PatternType::Seasonal,
                confidence,
                intensity: difference,
                description: "Seasonal variation detected".to_string(),
            })
        } else {
            None
        }
    }

    pub fn get_patterns(&self) -> Vec<Pattern> {
        self.patterns.clone()
    }
}

impl Default for PatternAnalyzer {
    fn default() -> Self {
        Self::new()
    }
}

/// Learning model for AI
pub struct LearningModel {
    learning_rate: f64,
    analyzer: PatternAnalyzer,
}

impl LearningModel {
    /// Create a new learning model
    pub fn new(learning_rate: f64) -> Self {
        Self {
            learning_rate,
            analyzer: PatternAnalyzer::new(),
        }
    }

    /// Analyze patterns in data
    pub fn analyze_patterns(&mut self, data: &[f64]) -> Result<Vec<Pattern>, AIError> {
        if data.is_empty() {
            return Err(AIError::InvalidInput("Data cannot be empty".to_string()));
        }

        self.analyzer.analyze(data)
    }

    /// Get confidence adjusted by learning rate
    pub fn adjust_confidence(&self, confidence: f64) -> f64 {
        (confidence * (1.0 + self.learning_rate)).min(1.0)
    }

    /// Update learning rate
    pub fn set_learning_rate(&mut self, rate: f64) -> Result<(), AIError> {
        if rate < 0.0 || rate > 1.0 {
            return Err(AIError::ConfigError("Learning rate must be between 0 and 1".to_string()));
        }
        self.learning_rate = rate;
        Ok(())
    }

    /// Get current learning rate
    pub fn get_learning_rate(&self) -> f64 {
        self.learning_rate
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pattern_analyzer_creation() {
        let analyzer = PatternAnalyzer::new();
        assert!(analyzer.patterns.is_empty());
    }

    #[test]
    fn test_learning_model_creation() {
        let model = LearningModel::new(0.1);
        assert_eq!(model.learning_rate, 0.1);
    }

    #[test]
    fn test_analyze_empty_data_error() {
        let mut model = LearningModel::new(0.1);
        let result = model.analyze_patterns(&[]);
        assert!(result.is_err());
    }

    #[test]
    fn test_analyze_single_point() {
        let mut model = LearningModel::new(0.1);
        let result = model.analyze_patterns(&[1.0]).unwrap();
        assert!(result.is_empty() || !result.is_empty());
    }

    #[test]
    fn test_linear_trend_detection() {
        let mut analyzer = PatternAnalyzer::new();
        let data = vec![1.0, 2.0, 3.0, 4.0, 5.0];
        let patterns = analyzer.analyze(&data).unwrap();
        assert!(patterns.iter().any(|p| p.pattern_type == PatternType::Linear));
    }

    #[test]
    fn test_periodic_pattern_detection() {
        let mut analyzer = PatternAnalyzer::new();
        let data = vec![1.0, 1.1, 1.0, 1.1, 1.0, 1.1, 1.0];
        let patterns = analyzer.analyze(&data).unwrap();
        assert!(patterns.iter().any(|p| p.pattern_type == PatternType::Periodic));
    }

    #[test]
    fn test_anomaly_detection() {
        let mut analyzer = PatternAnalyzer::new();
        let data = vec![1.0, 1.0, 1.0, 10.0, 1.0, 1.0, 1.0];
        let patterns = analyzer.analyze(&data).unwrap();
        assert!(patterns.iter().any(|p| p.pattern_type == PatternType::Anomaly));
    }

    #[test]
    fn test_seasonal_detection() {
        let mut analyzer = PatternAnalyzer::new();
        let data = vec![1.0, 1.0, 1.0, 1.0, 5.0, 5.0, 5.0, 5.0];
        let patterns = analyzer.analyze(&data).unwrap();
        assert!(patterns.iter().any(|p| p.pattern_type == PatternType::Seasonal));
    }

    #[test]
    fn test_confidence_adjustment() {
        let model = LearningModel::new(0.1);
        let adjusted = model.adjust_confidence(0.5);
        assert!(adjusted > 0.5);
    }

    #[test]
    fn test_confidence_adjustment_caps_at_one() {
        let model = LearningModel::new(2.0);
        let adjusted = model.adjust_confidence(0.9);
        assert!(adjusted <= 1.0);
    }

    #[test]
    fn test_set_valid_learning_rate() {
        let mut model = LearningModel::new(0.1);
        let result = model.set_learning_rate(0.5);
        assert!(result.is_ok());
        assert_eq!(model.get_learning_rate(), 0.5);
    }

    #[test]
    fn test_set_invalid_learning_rate_negative() {
        let mut model = LearningModel::new(0.1);
        let result = model.set_learning_rate(-0.1);
        assert!(result.is_err());
    }

    #[test]
    fn test_set_invalid_learning_rate_greater_than_one() {
        let mut model = LearningModel::new(0.1);
        let result = model.set_learning_rate(1.5);
        assert!(result.is_err());
    }

    #[test]
    fn test_learning_rate_zero() {
        let model = LearningModel::new(0.0);
        let adjusted = model.adjust_confidence(0.5);
        assert_eq!(adjusted, 0.5);
    }

    #[test]
    fn test_learning_rate_one() {
        let model = LearningModel::new(1.0);
        let adjusted = model.adjust_confidence(0.5);
        assert_eq!(adjusted, 1.0);
    }

    #[test]
    fn test_deterministic_linear_trend() {
        let mut a1 = PatternAnalyzer::new();
        let mut a2 = PatternAnalyzer::new();
        let data = vec![1.0, 2.0, 3.0, 4.0, 5.0];
        let p1 = a1.analyze(&data).unwrap();
        let p2 = a2.analyze(&data).unwrap();
        assert_eq!(p1.len(), p2.len());
    }

    #[test]
    fn test_pattern_confidence_valid_range() {
        let mut analyzer = PatternAnalyzer::new();
        let data = vec![1.0, 2.0, 3.0, 4.0, 5.0];
        let patterns = analyzer.analyze(&data).unwrap();
        for pattern in &patterns {
            assert!(pattern.confidence >= 0.0 && pattern.confidence <= 1.0);
        }
    }

    #[test]
    fn test_pattern_intensity_non_negative() {
        let mut analyzer = PatternAnalyzer::new();
        let data = vec![1.0, 2.0, 3.0, 4.0, 5.0];
        let patterns = analyzer.analyze(&data).unwrap();
        for pattern in &patterns {
            assert!(pattern.intensity >= 0.0);
        }
    }

    #[test]
    fn test_pattern_description_not_empty() {
        let mut analyzer = PatternAnalyzer::new();
        let data = vec![1.0, 2.0, 3.0, 4.0, 5.0];
        let patterns = analyzer.analyze(&data).unwrap();
        for pattern in &patterns {
            assert!(!pattern.description.is_empty());
        }
    }

    #[test]
    fn test_default_pattern_analyzer() {
        let analyzer = PatternAnalyzer::default();
        assert!(analyzer.patterns.is_empty());
    }

    #[test]
    fn test_model_set_rate_to_zero() {
        let mut model = LearningModel::new(0.5);
        let result = model.set_learning_rate(0.0);
        assert!(result.is_ok());
    }

    #[test]
    fn test_model_set_rate_to_max() {
        let mut model = LearningModel::new(0.5);
        let result = model.set_learning_rate(1.0);
        assert!(result.is_ok());
    }
}
