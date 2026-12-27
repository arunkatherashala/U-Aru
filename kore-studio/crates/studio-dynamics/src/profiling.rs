//! Performance profiling and metrics.

use std::collections::HashMap;
use std::time::Instant;

#[derive(Clone, Debug, Default)]
pub struct PerformanceMetrics {
    pub frame_time_ms: f32,
    pub fps: f32,
    pub particle_count: usize,
    pub constraint_count: usize,
    pub memory_mb: f32,
    pub timings: HashMap<String, f32>,
}

impl PerformanceMetrics {
    pub fn new() -> Self { Self::default() }
    pub fn update_fps(&mut self) {
        self.fps = if self.frame_time_ms > 0.0 { 1000.0 / self.frame_time_ms } else { 0.0 };
    }
    pub fn total_time_ms(&self) -> f32 { self.timings.values().sum() }
}

pub struct Profiler {
    checkpoints: HashMap<String, Instant>,
    metrics: PerformanceMetrics,
}

impl Profiler {
    pub fn new() -> Self {
        Self { checkpoints: HashMap::new(), metrics: PerformanceMetrics::new() }
    }
}

impl Default for Profiler {
    fn default() -> Self { Self::new() }
}
