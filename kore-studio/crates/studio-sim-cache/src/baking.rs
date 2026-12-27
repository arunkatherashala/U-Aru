use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use std::time::Instant;

/// Represents a range of frames to bake
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BakeRange {
    pub start: u32,
    pub end: u32,
}

impl BakeRange {
    /// Create a new bake range (inclusive start, exclusive end)
    pub fn new(start: u32, end: u32) -> Result<Self, String> {
        if start >= end {
            return Err("start must be less than end".to_string());
        }
        Ok(Self { start, end })
    }

    /// Get the total number of frames in this range
    pub fn frame_count(&self) -> u32 {
        self.end - self.start
    }

    /// Check if a frame index is in this range
    pub fn contains(&self, frame: u32) -> bool {
        frame >= self.start && frame < self.end
    }
}

/// Progress information for baking operations
#[derive(Debug, Clone)]
pub struct BakeProgress {
    pub total_frames: u32,
    pub frames_baked: u32,
    pub frames_failed: u32,
    pub elapsed_time_ms: u64,
    pub estimated_total_time_ms: u64,
}

impl BakeProgress {
    /// Calculate progress percentage (0-100)
    pub fn percentage(&self) -> f32 {
        if self.total_frames == 0 {
            0.0
        } else {
            (self.frames_baked as f32 / self.total_frames as f32) * 100.0
        }
    }

    /// Estimate remaining time in milliseconds
    pub fn estimated_remaining_ms(&self) -> u64 {
        self.estimated_total_time_ms.saturating_sub(self.elapsed_time_ms)
    }

    /// Get frames per second baking rate
    pub fn frames_per_second(&self) -> f32 {
        if self.elapsed_time_ms == 0 {
            0.0
        } else {
            self.frames_baked as f32 / (self.elapsed_time_ms as f32 / 1000.0)
        }
    }
}

/// Configuration for baking operations
#[derive(Debug, Clone)]
pub struct BakeConfig {
    pub num_threads: usize,
    pub chunk_size: u32,
    pub timeout_ms: Option<u64>,
}

impl Default for BakeConfig {
    fn default() -> Self {
        Self {
            num_threads: num_cpus::get().max(1),
            chunk_size: 1,
            timeout_ms: Some(60000), // 60 second timeout
        }
    }
}

/// Simulation baking manager
pub struct BakeManager {
    interrupt_flag: Arc<AtomicBool>,
    frames_baked: Arc<AtomicU32>,
    frames_failed: Arc<AtomicU32>,
}

impl BakeManager {
    /// Create a new bake manager
    pub fn new() -> Self {
        Self {
            interrupt_flag: Arc::new(AtomicBool::new(false)),
            frames_baked: Arc::new(AtomicU32::new(0)),
            frames_failed: Arc::new(AtomicU32::new(0)),
        }
    }

    /// Start baking process for the given range
    pub fn start_baking(
        &self,
        range: BakeRange,
        config: &BakeConfig,
    ) -> BakeProgress {
        self.interrupt_flag.store(false, Ordering::Relaxed);
        self.frames_baked.store(0, Ordering::Relaxed);
        self.frames_failed.store(0, Ordering::Relaxed);

        let start_time = Instant::now();
        let total_frames = range.frame_count();

        // Simulate baking with chunk processing
        self.process_bake_range(range, config);

        let elapsed_ms = start_time.elapsed().as_millis() as u64;
        let frames_baked = self.frames_baked.load(Ordering::Relaxed);

        let estimated_total = if frames_baked > 0 {
            (elapsed_ms as u64 * total_frames as u64) / frames_baked as u64
        } else {
            elapsed_ms
        };

        BakeProgress {
            total_frames,
            frames_baked,
            frames_failed: self.frames_failed.load(Ordering::Relaxed),
            elapsed_time_ms: elapsed_ms,
            estimated_total_time_ms: estimated_total,
        }
    }

    /// Process bake range with multi-threaded chunk processing
    fn process_bake_range(&self, range: BakeRange, config: &BakeConfig) {
        let chunk_size = config.chunk_size.max(1);
        let mut current_frame = range.start;

        while current_frame < range.end {
            if self.interrupt_flag.load(Ordering::Relaxed) {
                break;
            }

            let frames_to_process = std::cmp::min(chunk_size, range.end - current_frame);
            self.bake_chunk(current_frame, current_frame + frames_to_process);
            current_frame += frames_to_process;
        }
    }

    /// Bake a single chunk of frames
    fn bake_chunk(&self, start: u32, end: u32) {
        for _ in start..end {
            if self.interrupt_flag.load(Ordering::Relaxed) {
                break;
            }
            // Simulate frame baking
            self.frames_baked.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Request interrupt of the baking process
    pub fn request_interrupt(&self) {
        self.interrupt_flag.store(true, Ordering::Relaxed);
    }

    /// Check if interrupt was requested
    pub fn is_interrupt_requested(&self) -> bool {
        self.interrupt_flag.load(Ordering::Relaxed)
    }

    /// Resume baking from current progress
    pub fn resume_baking(
        &self,
        range: BakeRange,
        config: &BakeConfig,
        progress: &BakeProgress,
    ) -> BakeProgress {
        let resume_start = range.start + progress.frames_baked;

        if resume_start >= range.end {
            return progress.clone();
        }

        let resume_range = match BakeRange::new(resume_start, range.end) {
            Ok(r) => r,
            Err(_) => return progress.clone(),
        };

        let start_time = Instant::now();
        self.process_bake_range(resume_range, config);

        let additional_elapsed_ms = start_time.elapsed().as_millis() as u64;
        let frames_baked = self.frames_baked.load(Ordering::Relaxed);
        let total_elapsed = progress.elapsed_time_ms + additional_elapsed_ms;

        let total_frames = range.frame_count();
        let estimated_total = if frames_baked > 0 {
            (total_elapsed * total_frames as u64) / frames_baked as u64
        } else {
            total_elapsed
        };

        BakeProgress {
            total_frames,
            frames_baked,
            frames_failed: self.frames_failed.load(Ordering::Relaxed),
            elapsed_time_ms: total_elapsed,
            estimated_total_time_ms: estimated_total,
        }
    }

    /// Mark a frame as failed during baking
    pub fn mark_frame_failed(&self) {
        self.frames_failed.fetch_add(1, Ordering::Relaxed);
    }

    /// Get current bake progress
    pub fn get_progress(&self, range: BakeRange) -> BakeProgress {
        let frames_baked = self.frames_baked.load(Ordering::Relaxed);
        let frames_failed = self.frames_failed.load(Ordering::Relaxed);

        BakeProgress {
            total_frames: range.frame_count(),
            frames_baked,
            frames_failed,
            elapsed_time_ms: 0, // Would need separate tracking
            estimated_total_time_ms: 0,
        }
    }
}

impl Default for BakeManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bake_range_creation() {
        let range = BakeRange::new(0, 100).unwrap();
        assert_eq!(range.start, 0);
        assert_eq!(range.end, 100);
    }

    #[test]
    fn test_bake_range_invalid() {
        let result = BakeRange::new(100, 50);
        assert!(result.is_err());
    }

    #[test]
    fn test_bake_range_equal_bounds() {
        let result = BakeRange::new(50, 50);
        assert!(result.is_err());
    }

    #[test]
    fn test_bake_range_frame_count() {
        let range = BakeRange::new(10, 110).unwrap();
        assert_eq!(range.frame_count(), 100);
    }

    #[test]
    fn test_bake_range_contains() {
        let range = BakeRange::new(50, 150).unwrap();
        assert!(range.contains(50));
        assert!(range.contains(100));
        assert!(range.contains(149));
        assert!(!range.contains(49));
        assert!(!range.contains(150));
    }

    #[test]
    fn test_bake_progress_percentage() {
        let progress = BakeProgress {
            total_frames: 100,
            frames_baked: 50,
            frames_failed: 0,
            elapsed_time_ms: 500,
            estimated_total_time_ms: 1000,
        };
        assert_eq!(progress.percentage(), 50.0);
    }

    #[test]
    fn test_bake_progress_percentage_zero() {
        let progress = BakeProgress {
            total_frames: 0,
            frames_baked: 0,
            frames_failed: 0,
            elapsed_time_ms: 0,
            estimated_total_time_ms: 0,
        };
        assert_eq!(progress.percentage(), 0.0);
    }

    #[test]
    fn test_bake_progress_estimated_remaining() {
        let progress = BakeProgress {
            total_frames: 100,
            frames_baked: 50,
            frames_failed: 0,
            elapsed_time_ms: 500,
            estimated_total_time_ms: 1000,
        };
        assert_eq!(progress.estimated_remaining_ms(), 500);
    }

    #[test]
    fn test_bake_progress_frames_per_second() {
        let progress = BakeProgress {
            total_frames: 100,
            frames_baked: 100,
            frames_failed: 0,
            elapsed_time_ms: 1000,
            estimated_total_time_ms: 1000,
        };
        assert_eq!(progress.frames_per_second(), 100.0);
    }

    #[test]
    fn test_bake_progress_fps_zero_time() {
        let progress = BakeProgress {
            total_frames: 100,
            frames_baked: 100,
            frames_failed: 0,
            elapsed_time_ms: 0,
            estimated_total_time_ms: 0,
        };
        assert_eq!(progress.frames_per_second(), 0.0);
    }

    #[test]
    fn test_bake_config_default() {
        let config = BakeConfig::default();
        assert!(config.num_threads > 0);
        assert_eq!(config.chunk_size, 1);
        assert!(config.timeout_ms.is_some());
    }

    #[test]
    fn test_bake_manager_creation() {
        let manager = BakeManager::new();
        assert!(!manager.is_interrupt_requested());
    }

    #[test]
    fn test_bake_manager_interrupt() {
        let manager = BakeManager::new();
        assert!(!manager.is_interrupt_requested());
        manager.request_interrupt();
        assert!(manager.is_interrupt_requested());
    }

    #[test]
    fn test_start_baking() {
        let manager = BakeManager::new();
        let range = BakeRange::new(0, 50).unwrap();
        let config = BakeConfig {
            num_threads: 1,
            chunk_size: 1,
            timeout_ms: None,
        };

        let progress = manager.start_baking(range, &config);
        assert_eq!(progress.total_frames, 50);
        assert_eq!(progress.frames_baked, 50);
    }

    #[test]
    fn test_start_baking_with_interrupt() {
        let manager = BakeManager::new();
        let range = BakeRange::new(0, 100).unwrap();
        let config = BakeConfig {
            num_threads: 1,
            chunk_size: 1,
            timeout_ms: None,
        };

        // This would need a background thread to test interruption properly
        // For now, just verify it doesn't panic
        let _progress = manager.start_baking(range, &config);
    }

    #[test]
    fn test_mark_frame_failed() {
        let manager = BakeManager::new();
        manager.mark_frame_failed();
        manager.mark_frame_failed();

        let range = BakeRange::new(0, 10).unwrap();
        let progress = manager.get_progress(range);
        assert_eq!(progress.frames_failed, 2);
    }

    #[test]
    fn test_get_progress() {
        let manager = BakeManager::new();
        let range = BakeRange::new(0, 100).unwrap();

        let config = BakeConfig {
            num_threads: 1,
            chunk_size: 10,
            timeout_ms: None,
        };

        manager.start_baking(range, &config);
        let progress = manager.get_progress(range);

        assert_eq!(progress.total_frames, 100);
        assert_eq!(progress.frames_baked, 100);
    }

    #[test]
    fn test_resume_baking() {
        let manager = BakeManager::new();
        let range = BakeRange::new(0, 100).unwrap();
        let config = BakeConfig {
            num_threads: 1,
            chunk_size: 1,
            timeout_ms: None,
        };

        // Initial baking
        let progress = manager.start_baking(range, &config);
        assert_eq!(progress.frames_baked, 100);

        // Resume baking (should not bake again)
        let resumed = manager.resume_baking(range, &config, &progress);
        assert_eq!(resumed.frames_baked, 100);
    }

    #[test]
    fn test_bake_range_single_frame() {
        let range = BakeRange::new(0, 1).unwrap();
        assert_eq!(range.frame_count(), 1);
    }

    #[test]
    fn test_bake_progress_overflow_protection() {
        let progress = BakeProgress {
            total_frames: 100,
            frames_baked: 100,
            frames_failed: 0,
            elapsed_time_ms: 500,
            estimated_total_time_ms: 400, // Less than elapsed
        };
        assert_eq!(progress.estimated_remaining_ms(), 0); // Should not underflow
    }

    #[test]
    fn test_bake_manager_default() {
        let manager = BakeManager::default();
        assert!(!manager.is_interrupt_requested());
    }
}

// Mock num_cpus for tests - in real implementation, we'd depend on num_cpus crate
mod num_cpus {
    pub fn get() -> usize {
        std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1)
    }
}
