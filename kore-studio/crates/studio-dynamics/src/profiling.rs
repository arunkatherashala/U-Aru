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
    pub fn record_timing(&mut self, name: &str, ms: f32) {
        self.timings.insert(name.to_string(), ms);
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
    pub fn start(&mut self, name: &str) {
        self.checkpoints.insert(name.to_string(), Instant::now());
    }
    pub fn end(&mut self, name: &str) {
        if let Some(start) = self.checkpoints.remove(name) {
            let ms = start.elapsed().as_secs_f32() * 1000.0;
            self.metrics.record_timing(name, ms);
        }
    }
    pub fn metrics(&self) -> PerformanceMetrics { self.metrics.clone() }
    pub fn finish_frame(&mut self) {
        self.metrics.frame_time_ms = self.metrics.total_time_ms();
        self.metrics.update_fps();
    }
    pub fn clear_frame(&mut self) {
        self.metrics.timings.clear();
    }
}

impl Default for Profiler {
    fn default() -> Self { Self::new() }
}
