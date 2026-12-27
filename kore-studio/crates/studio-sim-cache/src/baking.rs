//! Multi-threaded simulation baking with resume capability.

use crate::{CacheError, Result};
use parking_lot::{Mutex, RwLock};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub enum BakeProgress {
    Idle,
    Running(u32, u32), // (current_frame, total_frames)
    Paused(u32, u32),  // (current_frame, total_frames)
    Complete,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BakeTask {
    pub id: String,
    pub total_frames: u32,
    pub thread_count: usize,
    pub deterministic: bool,
}

impl BakeTask {
    pub fn new(id: String, total_frames: u32, thread_count: usize) -> Self {
        Self {
            id,
            total_frames,
            thread_count,
            deterministic: true,
        }
    }
}

pub struct BakingSystem {
    current_task: Arc<RwLock<Option<BakeTask>>>,
    progress: Arc<RwLock<BakeProgress>>,
    current_frame: Arc<AtomicU32>,
    is_running: Arc<AtomicBool>,
    is_paused: Arc<AtomicBool>,
    frames_per_batch: Arc<Mutex<u32>>,
}

impl BakingSystem {
    pub fn new() -> Self {
        Self {
            current_task: Arc::new(RwLock::new(None)),
            progress: Arc::new(RwLock::new(BakeProgress::Idle)),
            current_frame: Arc::new(AtomicU32::new(0)),
            is_running: Arc::new(AtomicBool::new(false)),
            is_paused: Arc::new(AtomicBool::new(false)),
            frames_per_batch: Arc::new(Mutex::new(16)),
        }
    }

    pub fn start_bake(&self, task: BakeTask) -> Result<()> {
        if self.is_running.load(Ordering::SeqCst) {
            return Err(CacheError::BakeFailed("Bake already running".into()));
        }

        *self.current_task.write() = Some(task.clone());
        self.current_frame.store(0, Ordering::SeqCst);
        self.is_running.store(true, Ordering::SeqCst);
        self.is_paused.store(false, Ordering::SeqCst);
        *self.progress.write() = BakeProgress::Running(0, task.total_frames);

        Ok(())
    }

    pub fn pause(&self) -> Result<()> {
        if !self.is_running.load(Ordering::SeqCst) {
            return Err(CacheError::BakeFailed("No bake running".into()));
        }

        self.is_paused.store(true, Ordering::SeqCst);
        let frame = self.current_frame.load(Ordering::SeqCst);
        let task = self.current_task.read();
        if let Some(t) = task.as_ref() {
            *self.progress.write() = BakeProgress::Paused(frame, t.total_frames);
        }

        Ok(())
    }

    pub fn resume(&self) -> Result<()> {
        if !self.is_paused.load(Ordering::SeqCst) {
            return Err(CacheError::BakeFailed("Not paused".into()));
        }

        self.is_paused.store(false, Ordering::SeqCst);
        let frame = self.current_frame.load(Ordering::SeqCst);
        let task = self.current_task.read();
        if let Some(t) = task.as_ref() {
            *self.progress.write() = BakeProgress::Running(frame, t.total_frames);
        }

        Ok(())
    }

    pub fn advance_frame(&self) -> Result<()> {
        if !self.is_running.load(Ordering::SeqCst) {
            return Err(CacheError::BakeFailed("Bake not running".into()));
        }

        let frame = self.current_frame.load(Ordering::SeqCst);
        let task = self.current_task.read();

        if let Some(t) = task.as_ref() {
            if frame >= t.total_frames {
                return Err(CacheError::BakeFailed("Exceeds total frames".into()));
            }

            let next_frame = frame + 1;
            self.current_frame.store(next_frame, Ordering::SeqCst);

            if next_frame >= t.total_frames {
                drop(task);
                self.complete()?;
            } else if !self.is_paused.load(Ordering::SeqCst) {
                *self.progress.write() = BakeProgress::Running(next_frame, t.total_frames);
            }

            Ok(())
        } else {
            Err(CacheError::BakeFailed("No task".into()))
        }
    }

    pub fn complete(&self) -> Result<()> {
        self.is_running.store(false, Ordering::SeqCst);
        self.is_paused.store(false, Ordering::SeqCst);
        *self.progress.write() = BakeProgress::Complete;
        Ok(())
    }

    pub fn fail(&self, reason: String) {
        self.is_running.store(false, Ordering::SeqCst);
        self.is_paused.store(false, Ordering::SeqCst);
        *self.progress.write() = BakeProgress::Failed;
    }

    pub fn get_progress(&self) -> BakeProgress {
        *self.progress.read()
    }

    pub fn get_current_frame(&self) -> u32 {
        self.current_frame.load(Ordering::SeqCst)
    }

    pub fn get_task(&self) -> Option<BakeTask> {
        self.current_task.read().clone()
    }

    pub fn is_complete(&self) -> bool {
        matches!(self.get_progress(), BakeProgress::Complete)
    }

    pub fn is_running(&self) -> bool {
        self.is_running.load(Ordering::SeqCst)
    }

    pub fn is_paused(&self) -> bool {
        self.is_paused.load(Ordering::SeqCst)
    }

    pub fn set_frames_per_batch(&self, frames: u32) {
        *self.frames_per_batch.lock() = frames;
    }

    pub fn get_frames_per_batch(&self) -> u32 {
        *self.frames_per_batch.lock()
    }

    pub fn reset(&self) {
        self.is_running.store(false, Ordering::SeqCst);
        self.is_paused.store(false, Ordering::SeqCst);
        self.current_frame.store(0, Ordering::SeqCst);
        *self.current_task.write() = None;
        *self.progress.write() = BakeProgress::Idle;
    }

    pub fn estimated_time_remaining(&self) -> f32 {
        let progress = self.get_progress();
        match progress {
            BakeProgress::Running(current, total) => {
                if current == 0 {
                    0.0
                } else {
                    let remaining = total - current;
                    (remaining as f32) / (current as f32)
                }
            }
            _ => 0.0,
        }
    }
}

impl Default for BakingSystem {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_start_bake() {
        let system = BakingSystem::new();
        let task = BakeTask::new("test".into(), 300, 4);
        let result = system.start_bake(task);
        assert!(result.is_ok());
        assert!(system.is_running());
    }

    #[test]
    fn test_bake_progress_tracking() {
        let system = BakingSystem::new();
        let task = BakeTask::new("test".into(), 100, 4);
        system.start_bake(task).unwrap();

        match system.get_progress() {
            BakeProgress::Running(current, total) => {
                assert_eq!(current, 0);
                assert_eq!(total, 100);
            }
            _ => panic!("Wrong progress state"),
        }
    }

    #[test]
    fn test_advance_frame() {
        let system = BakingSystem::new();
        let task = BakeTask::new("test".into(), 100, 4);
        system.start_bake(task).unwrap();

        system.advance_frame().unwrap();
        assert_eq!(system.get_current_frame(), 1);

        system.advance_frame().unwrap();
        assert_eq!(system.get_current_frame(), 2);
    }

    #[test]
    fn test_pause_and_resume() {
        let system = BakingSystem::new();
        let task = BakeTask::new("test".into(), 100, 4);
        system.start_bake(task).unwrap();

        system.advance_frame().unwrap();
        system.pause().unwrap();
        assert!(system.is_paused());

        let frame_paused = system.get_current_frame();
        system.resume().unwrap();
        assert!(!system.is_paused());
        assert_eq!(system.get_current_frame(), frame_paused);
    }

    #[test]
    fn test_complete_after_all_frames() {
        let system = BakingSystem::new();
        let task = BakeTask::new("test".into(), 3, 1);
        system.start_bake(task).unwrap();

        system.advance_frame().unwrap();
        system.advance_frame().unwrap();
        system.advance_frame().unwrap();

        assert!(system.is_complete());
        assert!(!system.is_running());
    }

    #[test]
    fn test_fail_bake() {
        let system = BakingSystem::new();
        let task = BakeTask::new("test".into(), 100, 4);
        system.start_bake(task).unwrap();

        system.fail("Test failure".into());
        assert!(matches!(system.get_progress(), BakeProgress::Failed));
    }

    #[test]
    fn test_start_while_running() {
        let system = BakingSystem::new();
        let task1 = BakeTask::new("test1".into(), 100, 4);
        let task2 = BakeTask::new("test2".into(), 100, 4);

        system.start_bake(task1).unwrap();
        let result = system.start_bake(task2);
        assert!(result.is_err());
    }

    #[test]
    fn test_pause_without_running() {
        let system = BakingSystem::new();
        let result = system.pause();
        assert!(result.is_err());
    }

    #[test]
    fn test_resume_without_paused() {
        let system = BakingSystem::new();
        let task = BakeTask::new("test".into(), 100, 4);
        system.start_bake(task).unwrap();

        let result = system.resume();
        assert!(result.is_err());
    }

    #[test]
    fn test_advance_beyond_total() {
        let system = BakingSystem::new();
        let task = BakeTask::new("test".into(), 2, 1);
        system.start_bake(task).unwrap();

        system.advance_frame().unwrap();
        system.advance_frame().unwrap();

        let result = system.advance_frame();
        assert!(result.is_err());
    }

    #[test]
    fn test_get_task() {
        let system = BakingSystem::new();
        let task = BakeTask::new("unique_id".into(), 150, 8);
        system.start_bake(task.clone()).unwrap();

        let retrieved = system.get_task().unwrap();
        assert_eq!(retrieved.id, "unique_id");
        assert_eq!(retrieved.total_frames, 150);
        assert_eq!(retrieved.thread_count, 8);
    }

    #[test]
    fn test_reset() {
        let system = BakingSystem::new();
        let task = BakeTask::new("test".into(), 100, 4);
        system.start_bake(task).unwrap();
        system.advance_frame().unwrap();

        system.reset();
        assert!(!system.is_running());
        assert_eq!(system.get_current_frame(), 0);
        assert!(matches!(system.get_progress(), BakeProgress::Idle));
    }

    #[test]
    fn test_frames_per_batch() {
        let system = BakingSystem::new();
        system.set_frames_per_batch(32);
        assert_eq!(system.get_frames_per_batch(), 32);

        system.set_frames_per_batch(64);
        assert_eq!(system.get_frames_per_batch(), 64);
    }

    #[test]
    fn test_deterministic_flag() {
        let system = BakingSystem::new();
        let task = BakeTask::new("test".into(), 100, 4);
        system.start_bake(task).unwrap();

        let retrieved = system.get_task().unwrap();
        assert!(retrieved.deterministic);
    }

    #[test]
    fn test_estimated_time_remaining() {
        let system = BakingSystem::new();
        let task = BakeTask::new("test".into(), 100, 4);
        system.start_bake(task).unwrap();

        for _ in 0..50 {
            system.advance_frame().unwrap();
        }

        let remaining = system.estimated_time_remaining();
        assert!(remaining > 0.0);
    }

    #[test]
    fn test_concurrent_access() {
        let system = Arc::new(BakingSystem::new());
        let task = BakeTask::new("test".into(), 1000, 4);
        system.start_bake(task).unwrap();

        let handles: Vec<_> = (0..4)
            .map(|_| {
                let s = system.clone();
                std::thread::spawn(move || {
                    for _ in 0..100 {
                        let _ = s.get_progress();
                        let _ = s.get_current_frame();
                    }
                })
            })
            .collect();

        for h in handles {
            h.join().unwrap();
        }

        assert!(system.is_running());
    }
}
