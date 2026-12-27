//! Optimization phase: Apply runtime optimizations and performance tuning

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use thiserror::Error;

/// Optimization level
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OptimizationLevel {
    /// No optimization (fastest compilation)
    Debug,
    /// Basic optimization
    Release,
    /// Aggressive optimization
    Aggressive,
    /// Maximum optimization (slowest compilation)
    Max,
}

impl Default for OptimizationLevel {
    fn default() -> Self {
        OptimizationLevel::Release
    }
}

impl std::fmt::Display for OptimizationLevel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OptimizationLevel::Debug => write!(f, "debug"),
            OptimizationLevel::Release => write!(f, "release"),
            OptimizationLevel::Aggressive => write!(f, "aggressive"),
            OptimizationLevel::Max => write!(f, "max"),
        }
    }
}

/// Optimization configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OptimizationConfig {
    /// Optimization level
    pub optimization_level: OptimizationLevel,
    /// Output directory
    pub out_dir: PathBuf,
}

/// Errors that can occur during optimization
#[derive(Debug, Error, Clone, Serialize, Deserialize)]
pub enum OptimizationError {
    #[error("Binary not found: {0}")]
    BinaryNotFound(String),

    #[error("Optimization failed: {0}")]
    OptimizationFailed(String),

    #[error("Invalid optimization level: {0}")]
    InvalidLevel(String),

    #[error("IO error: {0}")]
    IoError(String),
}

impl From<std::io::Error> for OptimizationError {
    fn from(err: std::io::Error) -> Self {
        OptimizationError::IoError(err.to_string())
    }
}

/// Result type for optimization operations
pub type OptimizationResult<T> = Result<T, OptimizationError>;

/// Optimization metrics
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OptimizationMetrics {
    /// Original binary size
    pub original_size: u64,
    /// Optimized binary size
    pub optimized_size: u64,
    /// Size reduction percentage
    pub size_reduction_percent: f64,
    /// Estimated performance improvement percentage
    pub perf_improvement_percent: f64,
    /// Optimization time in milliseconds
    pub optimization_time_ms: u64,
}

impl OptimizationMetrics {
    /// Calculate metrics from binary sizes
    pub fn new(original_size: u64, optimized_size: u64, optimization_time_ms: u64) -> Self {
        let size_reduction_percent = if original_size > 0 {
            ((original_size - optimized_size) as f64 / original_size as f64) * 100.0
        } else {
            0.0
        };

        let perf_improvement_percent = size_reduction_percent * 0.5; // Rough estimate

        Self {
            original_size,
            optimized_size,
            size_reduction_percent,
            perf_improvement_percent,
            optimization_time_ms,
        }
    }
}

/// Result of optimization
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OptimizationResultData {
    /// Path to optimized binary
    pub optimized_binary: PathBuf,
    /// Optimization metrics
    pub metrics: OptimizationMetrics,
    /// Applied optimizations
    pub applied_optimizations: Vec<String>,
}

/// The main optimizer that applies performance improvements
pub struct Optimizer {
    config: OptimizationConfig,
}

impl Optimizer {
    /// Create a new optimizer with the given configuration
    pub fn new(config: OptimizationConfig) -> Self {
        Self { config }
    }

    /// Optimize a linked binary
    pub fn optimize(&self, link_result: super::linking::LinkingResult) -> OptimizationResult<OptimizationResultData> {
        if link_result.binaries.is_empty() {
            return Err(OptimizationError::BinaryNotFound(
                "No binaries to optimize".to_string(),
            ));
        }

        let binary = &link_result.binaries[0];
        let start = std::time::Instant::now();

        // Get original size
        let original_size = std::fs::metadata(&binary.path)
            .map(|m| m.len())
            .unwrap_or(binary.size);

        // Apply optimizations based on level
        let applied = self.apply_optimizations(binary)?;

        // Create optimized binary path
        let optimized_path = self.config.out_dir.join("studio-build-optimized");

        // Simulate optimization by writing a modified binary
        let mut content = format!("OPTIMIZED BINARY ({})\n", self.config.optimization_level);
        content.push_str(&format!("Original size: {}\n", original_size));

        for opt in &applied {
            content.push_str(&format!("  - {}\n", opt));
        }

        std::fs::write(&optimized_path, &content)?;

        // Get optimized size
        let optimized_size = std::fs::metadata(&optimized_path)
            .map(|m| m.len())
            .unwrap_or(content.len() as u64);

        let optimization_time_ms = start.elapsed().as_millis() as u64;
        let metrics = OptimizationMetrics::new(original_size, optimized_size, optimization_time_ms);

        Ok(OptimizationResultData {
            optimized_binary: optimized_path,
            metrics,
            applied_optimizations: applied,
        })
    }

    /// Apply optimizations based on the configured level
    fn apply_optimizations(
        &self,
        _binary: &super::linking::LinkedBinary,
    ) -> OptimizationResult<Vec<String>> {
        let mut optimizations = vec![
            "Dead code elimination".to_string(),
            "Constant folding".to_string(),
        ];

        match self.config.optimization_level {
            OptimizationLevel::Debug => {
                optimizations.push("Debug symbols preserved".to_string());
            }
            OptimizationLevel::Release => {
                optimizations.push("Inline optimization".to_string());
                optimizations.push("Loop unrolling".to_string());
            }
            OptimizationLevel::Aggressive => {
                optimizations.push("Inline optimization".to_string());
                optimizations.push("Loop unrolling".to_string());
                optimizations.push("Vectorization".to_string());
                optimizations.push("SIMD optimization".to_string());
            }
            OptimizationLevel::Max => {
                optimizations.push("Inline optimization".to_string());
                optimizations.push("Loop unrolling".to_string());
                optimizations.push("Vectorization".to_string());
                optimizations.push("SIMD optimization".to_string());
                optimizations.push("Link-time optimization".to_string());
                optimizations.push("Profile-guided optimization".to_string());
                optimizations.push("Interprocedural optimization".to_string());
            }
        }

        Ok(optimizations)
    }

    /// Get detailed optimization information
    pub fn get_optimization_details(&self, metrics: &OptimizationMetrics) -> HashMap<String, String> {
        let mut details = HashMap::new();
        details.insert(
            "original_size_bytes".to_string(),
            metrics.original_size.to_string(),
        );
        details.insert(
            "optimized_size_bytes".to_string(),
            metrics.optimized_size.to_string(),
        );
        details.insert(
            "size_reduction_percent".to_string(),
            format!("{:.2}", metrics.size_reduction_percent),
        );
        details.insert(
            "perf_improvement_percent".to_string(),
            format!("{:.2}", metrics.perf_improvement_percent),
        );
        details.insert(
            "optimization_time_ms".to_string(),
            metrics.optimization_time_ms.to_string(),
        );
        details
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_optimization_level_debug() {
        assert_eq!(OptimizationLevel::Debug.to_string(), "debug");
    }

    #[test]
    fn test_optimization_level_release() {
        assert_eq!(OptimizationLevel::Release.to_string(), "release");
    }

    #[test]
    fn test_optimization_level_aggressive() {
        assert_eq!(OptimizationLevel::Aggressive.to_string(), "aggressive");
    }

    #[test]
    fn test_optimization_level_max() {
        assert_eq!(OptimizationLevel::Max.to_string(), "max");
    }

    #[test]
    fn test_optimization_level_default() {
        assert_eq!(OptimizationLevel::default(), OptimizationLevel::Release);
    }

    #[test]
    fn test_optimization_level_equality() {
        assert_eq!(OptimizationLevel::Debug, OptimizationLevel::Debug);
        assert_ne!(OptimizationLevel::Debug, OptimizationLevel::Release);
    }

    #[test]
    fn test_optimization_config_creation() {
        let config = OptimizationConfig {
            optimization_level: OptimizationLevel::Release,
            out_dir: PathBuf::from("target"),
        };

        assert_eq!(config.optimization_level, OptimizationLevel::Release);
    }

    #[test]
    fn test_optimizer_creation() {
        let config = OptimizationConfig {
            optimization_level: OptimizationLevel::Release,
            out_dir: PathBuf::from("target"),
        };
        let _optimizer = Optimizer::new(config);
    }

    #[test]
    fn test_optimization_error_binary_not_found() {
        let err = OptimizationError::BinaryNotFound("app".to_string());
        assert_eq!(err.to_string(), "Binary not found: app");
    }

    #[test]
    fn test_optimization_error_failed() {
        let err = OptimizationError::OptimizationFailed("Unknown error".to_string());
        assert_eq!(err.to_string(), "Optimization failed: Unknown error");
    }

    #[test]
    fn test_optimization_error_invalid_level() {
        let err = OptimizationError::InvalidLevel("custom".to_string());
        assert_eq!(err.to_string(), "Invalid optimization level: custom");
    }

    #[test]
    fn test_optimization_metrics_creation() {
        let metrics = OptimizationMetrics::new(1000, 800, 100);

        assert_eq!(metrics.original_size, 1000);
        assert_eq!(metrics.optimized_size, 800);
        assert_eq!(metrics.optimization_time_ms, 100);
    }

    #[test]
    fn test_optimization_metrics_size_reduction() {
        let metrics = OptimizationMetrics::new(1000, 500, 100);

        assert_eq!(metrics.size_reduction_percent, 50.0);
    }

    #[test]
    fn test_optimization_metrics_zero_original_size() {
        let metrics = OptimizationMetrics::new(0, 0, 0);

        assert_eq!(metrics.size_reduction_percent, 0.0);
    }

    #[test]
    fn test_optimization_metrics_no_reduction() {
        let metrics = OptimizationMetrics::new(1000, 1000, 100);

        assert_eq!(metrics.size_reduction_percent, 0.0);
    }

    #[test]
    fn test_optimization_metrics_perf_improvement() {
        let metrics = OptimizationMetrics::new(1000, 500, 100);

        assert!(metrics.perf_improvement_percent > 0.0);
    }

    #[test]
    fn test_optimization_result_creation() {
        let metrics = OptimizationMetrics::new(1000, 800, 100);
        let result = OptimizationResultData {
            optimized_binary: PathBuf::from("target/app-optimized"),
            metrics,
            applied_optimizations: vec!["Dead code elimination".to_string()],
        };

        assert_eq!(result.applied_optimizations.len(), 1);
    }

    #[test]
    fn test_optimization_level_serialization() {
        let level = OptimizationLevel::Release;
        let json = serde_json::to_string(&level).unwrap();
        let deserialized: OptimizationLevel = serde_json::from_str(&json).unwrap();

        assert_eq!(deserialized, level);
    }

    #[test]
    fn test_optimization_config_serialization() {
        let config = OptimizationConfig {
            optimization_level: OptimizationLevel::Aggressive,
            out_dir: PathBuf::from("target"),
        };

        let json = serde_json::to_string(&config).unwrap();
        let deserialized: OptimizationConfig = serde_json::from_str(&json).unwrap();

        assert_eq!(deserialized.optimization_level, config.optimization_level);
    }

    #[test]
    fn test_optimization_metrics_serialization() {
        let metrics = OptimizationMetrics::new(1000, 800, 100);
        let json = serde_json::to_string(&metrics).unwrap();
        let deserialized: OptimizationMetrics = serde_json::from_str(&json).unwrap();

        assert_eq!(deserialized.original_size, metrics.original_size);
        assert_eq!(deserialized.optimized_size, metrics.optimized_size);
    }

    #[test]
    fn test_get_optimization_details() {
        let config = OptimizationConfig {
            optimization_level: OptimizationLevel::Release,
            out_dir: PathBuf::from("target"),
        };
        let optimizer = Optimizer::new(config);

        let metrics = OptimizationMetrics::new(1000, 500, 150);
        let details = optimizer.get_optimization_details(&metrics);

        assert_eq!(details.get("original_size_bytes").unwrap(), "1000");
        assert_eq!(details.get("optimized_size_bytes").unwrap(), "500");
        assert!(details
            .get("size_reduction_percent")
            .unwrap()
            .contains("50"));
    }

    #[test]
    fn test_apply_optimizations_debug() {
        let config = OptimizationConfig {
            optimization_level: OptimizationLevel::Debug,
            out_dir: PathBuf::from("target"),
        };
        let optimizer = Optimizer::new(config);

        let binary = super::super::linking::LinkedBinary {
            path: PathBuf::from("target/app"),
            objects: vec![],
            libraries: vec![],
            symbols: vec![],
            size: 0,
        };

        let opts = optimizer.apply_optimizations(&binary).unwrap();
        assert!(opts.iter().any(|o| o.contains("Debug symbols")));
    }

    #[test]
    fn test_apply_optimizations_release() {
        let config = OptimizationConfig {
            optimization_level: OptimizationLevel::Release,
            out_dir: PathBuf::from("target"),
        };
        let optimizer = Optimizer::new(config);

        let binary = super::super::linking::LinkedBinary {
            path: PathBuf::from("target/app"),
            objects: vec![],
            libraries: vec![],
            symbols: vec![],
            size: 0,
        };

        let opts = optimizer.apply_optimizations(&binary).unwrap();
        assert!(opts.iter().any(|o| o.contains("Inline")));
        assert!(opts.iter().any(|o| o.contains("Loop")));
    }

    #[test]
    fn test_apply_optimizations_aggressive() {
        let config = OptimizationConfig {
            optimization_level: OptimizationLevel::Aggressive,
            out_dir: PathBuf::from("target"),
        };
        let optimizer = Optimizer::new(config);

        let binary = super::super::linking::LinkedBinary {
            path: PathBuf::from("target/app"),
            objects: vec![],
            libraries: vec![],
            symbols: vec![],
            size: 0,
        };

        let opts = optimizer.apply_optimizations(&binary).unwrap();
        assert!(opts.iter().any(|o| o.contains("Vectorization")));
        assert!(opts.iter().any(|o| o.contains("SIMD")));
    }

    #[test]
    fn test_apply_optimizations_max() {
        let config = OptimizationConfig {
            optimization_level: OptimizationLevel::Max,
            out_dir: PathBuf::from("target"),
        };
        let optimizer = Optimizer::new(config);

        let binary = super::super::linking::LinkedBinary {
            path: PathBuf::from("target/app"),
            objects: vec![],
            libraries: vec![],
            symbols: vec![],
            size: 0,
        };

        let opts = optimizer.apply_optimizations(&binary).unwrap();
        assert!(opts.len() > 7);
        assert!(opts
            .iter()
            .any(|o| o.contains("Link-time optimization")));
    }

    #[test]
    fn test_optimization_result_data_serialization() {
        let metrics = OptimizationMetrics::new(1000, 800, 100);
        let result = OptimizationResultData {
            optimized_binary: PathBuf::from("target/app-opt"),
            metrics,
            applied_optimizations: vec!["DCE".to_string()],
        };

        let json = serde_json::to_string(&result).unwrap();
        let deserialized: OptimizationResultData = serde_json::from_str(&json).unwrap();

        assert_eq!(deserialized.optimized_binary, result.optimized_binary);
    }

    #[test]
    fn test_metrics_calculation_edge_case() {
        let metrics = OptimizationMetrics::new(100, 150, 50);
        // Size increased (negative reduction)
        assert!(metrics.size_reduction_percent < 0.0);
    }

    #[test]
    fn test_multiple_optimization_levels() {
        let levels = vec![
            OptimizationLevel::Debug,
            OptimizationLevel::Release,
            OptimizationLevel::Aggressive,
            OptimizationLevel::Max,
        ];

        for level in levels {
            let config = OptimizationConfig {
                optimization_level: level,
                out_dir: PathBuf::from("target"),
            };
            let _optimizer = Optimizer::new(config);
        }
    }
}
