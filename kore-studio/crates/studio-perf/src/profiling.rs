//! Profiling and measurement system for KORE Studio.
//!
//! Provides tools to measure execution time, memory usage, and performance metrics.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use time::Instant;

/// A profiling scope that measures execution time.
#[derive(Debug, Clone)]
pub struct ProfileScope {
    name: String,
    start_time: Instant,
}

impl ProfileScope {
    /// Create a new profiling scope.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            start_time: Instant::now(),
        }
    }

    /// Get the elapsed time in milliseconds.
    pub fn elapsed_ms(&self) -> f64 {
        self.start_time.elapsed().as_secs_f64() * 1000.0
    }

    /// Get the name of this scope.
    pub fn name(&self) -> &str {
        &self.name
    }
}

impl Drop for ProfileScope {
    fn drop(&mut self) {
        let elapsed = self.elapsed_ms();
        eprintln!("[{}] took {:.2}ms", self.name, elapsed);
    }
}

/// Profile metrics for a named operation.
#[derive(Debug, Clone, Default)]
pub struct ProfileMetrics {
    pub count: u64,
    pub total_time_ms: f64,
    pub min_time_ms: f64,
    pub max_time_ms: f64,
}

impl ProfileMetrics {
    /// Get the average time in milliseconds.
    pub fn average_ms(&self) -> f64 {
        if self.count == 0 {
            0.0
        } else {
            self.total_time_ms / self.count as f64
        }
    }

    /// Record a measurement.
    pub fn record(&mut self, elapsed_ms: f64) {
        self.count += 1;
        self.total_time_ms += elapsed_ms;
        if self.count == 1 {
            self.min_time_ms = elapsed_ms;
            self.max_time_ms = elapsed_ms;
        } else {
            self.min_time_ms = self.min_time_ms.min(elapsed_ms);
            self.max_time_ms = self.max_time_ms.max(elapsed_ms);
        }
    }
}

/// Global profiler for collecting statistics across operations.
pub struct Profiler {
    metrics: Arc<Mutex<HashMap<String, ProfileMetrics>>>,
}

impl Profiler {
    /// Create a new profiler.
    pub fn new() -> Self {
        Self {
            metrics: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// Start measuring an operation.
    pub fn start(&self, name: impl Into<String>) -> ProfileScope {
        ProfileScope::new(name)
    }

    /// Record a measurement for an operation.
    pub fn record(&self, name: impl Into<String>, elapsed_ms: f64) {
        let name = name.into();
        let mut metrics = self.metrics.lock().unwrap();
        metrics
            .entry(name)
            .or_insert_with(ProfileMetrics::default)
            .record(elapsed_ms);
    }

    /// Get metrics for an operation.
    pub fn get_metrics(&self, name: &str) -> Option<ProfileMetrics> {
        self.metrics.lock().unwrap().get(name).cloned()
    }

    /// Get all metrics.
    pub fn all_metrics(&self) -> HashMap<String, ProfileMetrics> {
        self.metrics.lock().unwrap().clone()
    }

    /// Clear all metrics.
    pub fn clear(&self) {
        self.metrics.lock().unwrap().clear();
    }
}

impl Default for Profiler {
    fn default() -> Self {
        Self::new()
    }
}

impl Clone for Profiler {
    fn clone(&self) -> Self {
        Self {
            metrics: Arc::clone(&self.metrics),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_profile_scope_creation() {
        let scope = ProfileScope::new("test");
        assert_eq!(scope.name(), "test");
    }

    #[test]
    fn test_profile_scope_elapsed() {
        let scope = ProfileScope::new("test");
        std::thread::sleep(std::time::Duration::from_millis(10));
        let elapsed = scope.elapsed_ms();
        assert!(elapsed >= 10.0);
    }

    #[test]
    fn test_profile_metrics_single() {
        let mut metrics = ProfileMetrics::default();
        metrics.record(50.0);
        assert_eq!(metrics.count, 1);
        assert_eq!(metrics.total_time_ms, 50.0);
        assert_eq!(metrics.min_time_ms, 50.0);
        assert_eq!(metrics.max_time_ms, 50.0);
        assert_eq!(metrics.average_ms(), 50.0);
    }

    #[test]
    fn test_profile_metrics_multiple() {
        let mut metrics = ProfileMetrics::default();
        metrics.record(50.0);
        metrics.record(100.0);
        metrics.record(75.0);
        assert_eq!(metrics.count, 3);
        assert_eq!(metrics.total_time_ms, 225.0);
        assert_eq!(metrics.min_time_ms, 50.0);
        assert_eq!(metrics.max_time_ms, 100.0);
        assert!((metrics.average_ms() - 75.0).abs() < 0.01);
    }

    #[test]
    fn test_profile_metrics_zero() {
        let metrics = ProfileMetrics::default();
        assert_eq!(metrics.average_ms(), 0.0);
    }

    #[test]
    fn test_profiler_creation() {
        let profiler = Profiler::new();
        assert_eq!(profiler.all_metrics().len(), 0);
    }

    #[test]
    fn test_profiler_record() {
        let profiler = Profiler::new();
        profiler.record("op1", 50.0);
        profiler.record("op1", 100.0);
        profiler.record("op2", 75.0);

        let metrics1 = profiler.get_metrics("op1").unwrap();
        assert_eq!(metrics1.count, 2);
        assert_eq!(metrics1.total_time_ms, 150.0);

        let metrics2 = profiler.get_metrics("op2").unwrap();
        assert_eq!(metrics2.count, 1);
        assert_eq!(metrics2.total_time_ms, 75.0);
    }

    #[test]
    fn test_profiler_all_metrics() {
        let profiler = Profiler::new();
        profiler.record("op1", 50.0);
        profiler.record("op2", 100.0);
        profiler.record("op3", 75.0);

        let all = profiler.all_metrics();
        assert_eq!(all.len(), 3);
    }

    #[test]
    fn test_profiler_clear() {
        let profiler = Profiler::new();
        profiler.record("op1", 50.0);
        profiler.record("op2", 100.0);
        assert_eq!(profiler.all_metrics().len(), 2);

        profiler.clear();
        assert_eq!(profiler.all_metrics().len(), 0);
    }

    #[test]
    fn test_profiler_clone() {
        let profiler = Profiler::new();
        profiler.record("op1", 50.0);

        let cloned = profiler.clone();
        cloned.record("op2", 100.0);

        let metrics1 = profiler.all_metrics();
        let metrics2 = cloned.all_metrics();

        assert_eq!(metrics1.len(), 2);
        assert_eq!(metrics2.len(), 2);
    }

    #[test]
    fn test_profiler_nonexistent_metric() {
        let profiler = Profiler::new();
        assert!(profiler.get_metrics("nonexistent").is_none());
    }
}
