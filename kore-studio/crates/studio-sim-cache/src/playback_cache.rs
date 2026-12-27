//! Frame-accurate seeking and interpolation for playback.

use crate::{CacheError, Result};
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum InterpolationMode {
    None,
    Linear,
    Smooth,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FrameData {
    pub frame: u32,
    pub data: Vec<f32>,
    pub timestamp: f64,
}

pub struct PlaybackCache {
    frames: Arc<RwLock<Vec<FrameData>>>,
    fps: Arc<RwLock<f32>>,
    interpolation: Arc<RwLock<InterpolationMode>>,
    last_accessed_frame: Arc<RwLock<u32>>,
}

impl PlaybackCache {
    pub fn new(fps: f32) -> Self {
        Self {
            frames: Arc::new(RwLock::new(Vec::new())),
            fps: Arc::new(RwLock::new(fps)),
            interpolation: Arc::new(RwLock::new(InterpolationMode::Linear)),
            last_accessed_frame: Arc::new(RwLock::new(0)),
        }
    }

    pub fn add_frame(&self, frame: u32, data: Vec<f32>) -> Result<()> {
        let fps = *self.fps.read();
        let timestamp = frame as f64 / fps as f64;

        let mut frames = self.frames.write();

        // Check if frame already exists
        if frames.iter().any(|f| f.frame == frame) {
            return Err(CacheError::Io("Frame already exists".into()));
        }

        frames.push(FrameData {
            frame,
            data,
            timestamp,
        });

        // Keep frames sorted by frame number
        frames.sort_by_key(|f| f.frame);
        Ok(())
    }

    pub fn get_frame(&self, frame: u32) -> Result<Vec<f32>> {
        let frames = self.frames.read();

        for f in frames.iter() {
            if f.frame == frame {
                *self.last_accessed_frame.write() = frame;
                return Ok(f.data.clone());
            }
        }

        Err(CacheError::InvalidFrame(frame))
    }

    pub fn get_frame_at_time(&self, seconds: f64) -> Result<Vec<f32>> {
        let fps = *self.fps.read();
        let frame = (seconds * fps as f64).round() as u32;
        self.get_frame(frame)
    }

    pub fn interpolate_frame(&self, frame_f32: f32) -> Result<Vec<f32>> {
        let mode = *self.interpolation.read();

        match mode {
            InterpolationMode::None => {
                let frame = frame_f32.round() as u32;
                self.get_frame(frame)
            }
            InterpolationMode::Linear => self.linear_interpolate(frame_f32),
            InterpolationMode::Smooth => self.smooth_interpolate(frame_f32),
        }
    }

    fn linear_interpolate(&self, frame_f32: f32) -> Result<Vec<f32>> {
        let frames = self.frames.read();

        if frames.is_empty() {
            return Err(CacheError::Io("No frames available".into()));
        }

        let frame = frame_f32.floor() as u32;
        let next_frame = frame + 1;
        let t = frame_f32 - frame_f32.floor();

        let frame_data = frames.iter().find(|f| f.frame == frame);
        let next_data = frames.iter().find(|f| f.frame == next_frame);

        match (frame_data, next_data) {
            (Some(f), Some(n)) => {
                if f.data.len() != n.data.len() {
                    return Err(CacheError::CorruptedData);
                }

                let interpolated: Vec<f32> = f
                    .data
                    .iter()
                    .zip(n.data.iter())
                    .map(|(a, b)| a + (b - a) * t)
                    .collect();

                Ok(interpolated)
            }
            (Some(f), None) => {
                *self.last_accessed_frame.write() = frame;
                Ok(f.data.clone())
            }
            _ => Err(CacheError::InvalidFrame(frame)),
        }
    }

    fn smooth_interpolate(&self, frame_f32: f32) -> Result<Vec<f32>> {
        let frames = self.frames.read();

        if frames.len() < 3 {
            return Err(CacheError::Io("Not enough frames for smooth interpolation".into()));
        }

        let frame = frame_f32.floor() as u32;
        let next_frame = frame + 1;
        let t = frame_f32 - frame_f32.floor();

        let frame_data = frames.iter().find(|f| f.frame == frame);
        let next_data = frames.iter().find(|f| f.frame == next_frame);

        match (frame_data, next_data) {
            (Some(f), Some(n)) => {
                if f.data.len() != n.data.len() {
                    return Err(CacheError::CorruptedData);
                }

                // Catmull-Rom-like smoothing
                let smooth_t = t * t * (3.0 - 2.0 * t);
                let interpolated: Vec<f32> = f
                    .data
                    .iter()
                    .zip(n.data.iter())
                    .map(|(a, b)| a + (b - a) * smooth_t)
                    .collect();

                Ok(interpolated)
            }
            (Some(f), None) => Ok(f.data.clone()),
            _ => Err(CacheError::InvalidFrame(frame)),
        }
    }

    pub fn seek(&self, frame: u32) -> Result<Vec<f32>> {
        self.get_frame(frame)
    }

    pub fn set_interpolation_mode(&self, mode: InterpolationMode) {
        *self.interpolation.write() = mode;
    }

    pub fn get_interpolation_mode(&self) -> InterpolationMode {
        *self.interpolation.read()
    }

    pub fn frame_count(&self) -> u32 {
        self.frames.read().len() as u32
    }

    pub fn get_last_accessed_frame(&self) -> u32 {
        *self.last_accessed_frame.read()
    }

    pub fn set_fps(&self, fps: f32) -> Result<()> {
        if fps <= 0.0 {
            return Err(CacheError::Io("FPS must be positive".into()));
        }
        *self.fps.write() = fps;
        Ok(())
    }

    pub fn get_fps(&self) -> f32 {
        *self.fps.read()
    }

    pub fn get_duration_seconds(&self) -> f64 {
        let frames = self.frames.read();
        if frames.is_empty() {
            0.0
        } else {
            let last_frame = frames[frames.len() - 1].frame;
            let fps = *self.fps.read();
            (last_frame as f64) / (fps as f64)
        }
    }

    pub fn clear(&self) {
        self.frames.write().clear();
        *self.last_accessed_frame.write() = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create_playback_cache() {
        let cache = PlaybackCache::new(30.0);
        assert_eq!(cache.get_fps(), 30.0);
        assert_eq!(cache.frame_count(), 0);
    }

    #[test]
    fn test_add_frame() {
        let cache = PlaybackCache::new(30.0);
        let data = vec![1.0, 2.0, 3.0];
        let result = cache.add_frame(0, data);
        assert!(result.is_ok());
        assert_eq!(cache.frame_count(), 1);
    }

    #[test]
    fn test_add_duplicate_frame() {
        let cache = PlaybackCache::new(30.0);
        cache.add_frame(0, vec![1.0, 2.0]).unwrap();
        let result = cache.add_frame(0, vec![3.0, 4.0]);
        assert!(result.is_err());
    }

    #[test]
    fn test_get_frame() {
        let cache = PlaybackCache::new(30.0);
        let data = vec![1.0, 2.0, 3.0];
        cache.add_frame(5, data.clone()).unwrap();

        let retrieved = cache.get_frame(5).unwrap();
        assert_eq!(retrieved, data);
    }

    #[test]
    fn test_get_nonexistent_frame() {
        let cache = PlaybackCache::new(30.0);
        let result = cache.get_frame(99);
        assert!(result.is_err());
    }

    #[test]
    fn test_seek() {
        let cache = PlaybackCache::new(30.0);
        cache.add_frame(0, vec![1.0]).unwrap();
        cache.add_frame(10, vec![2.0]).unwrap();

        let result = cache.seek(10);
        assert!(result.is_ok());
    }

    #[test]
    fn test_interpolation_mode_none() {
        let cache = PlaybackCache::new(30.0);
        cache.set_interpolation_mode(InterpolationMode::None);

        cache.add_frame(0, vec![1.0, 2.0]).unwrap();
        cache.add_frame(1, vec![2.0, 4.0]).unwrap();

        let result = cache.interpolate_frame(0.5);
        assert!(result.is_ok());
        let data = result.unwrap();
        assert_eq!(data, vec![1.0, 2.0]);
    }

    #[test]
    fn test_linear_interpolation() {
        let cache = PlaybackCache::new(30.0);
        cache.set_interpolation_mode(InterpolationMode::Linear);

        cache.add_frame(0, vec![0.0, 0.0]).unwrap();
        cache.add_frame(1, vec![10.0, 20.0]).unwrap();

        let result = cache.interpolate_frame(0.5);
        assert!(result.is_ok());
        let data = result.unwrap();
        assert!((data[0] - 5.0).abs() < 1e-5);
        assert!((data[1] - 10.0).abs() < 1e-5);
    }

    #[test]
    fn test_smooth_interpolation() {
        let cache = PlaybackCache::new(30.0);
        cache.set_interpolation_mode(InterpolationMode::Smooth);

        cache.add_frame(0, vec![0.0]).unwrap();
        cache.add_frame(1, vec![10.0]).unwrap();
        cache.add_frame(2, vec![15.0]).unwrap();

        let result = cache.interpolate_frame(0.5);
        assert!(result.is_ok());
    }

    #[test]
    fn test_set_fps() {
        let cache = PlaybackCache::new(30.0);
        let result = cache.set_fps(60.0);
        assert!(result.is_ok());
        assert_eq!(cache.get_fps(), 60.0);
    }

    #[test]
    fn test_set_invalid_fps() {
        let cache = PlaybackCache::new(30.0);
        let result = cache.set_fps(0.0);
        assert!(result.is_err());
    }

    #[test]
    fn test_duration_seconds() {
        let cache = PlaybackCache::new(30.0);
        cache.add_frame(0, vec![1.0]).unwrap();
        cache.add_frame(29, vec![2.0]).unwrap();
        cache.add_frame(59, vec![3.0]).unwrap();

        let duration = cache.get_duration_seconds();
        assert!((duration - 59.0 / 30.0).abs() < 1e-5);
    }

    #[test]
    fn test_last_accessed_frame() {
        let cache = PlaybackCache::new(30.0);
        cache.add_frame(5, vec![1.0]).unwrap();
        cache.add_frame(10, vec![2.0]).unwrap();

        cache.get_frame(5).unwrap();
        assert_eq!(cache.get_last_accessed_frame(), 5);

        cache.get_frame(10).unwrap();
        assert_eq!(cache.get_last_accessed_frame(), 10);
    }

    #[test]
    fn test_clear() {
        let cache = PlaybackCache::new(30.0);
        cache.add_frame(0, vec![1.0]).unwrap();
        cache.add_frame(1, vec![2.0]).unwrap();

        assert_eq!(cache.frame_count(), 2);
        cache.clear();
        assert_eq!(cache.frame_count(), 0);
    }

    #[test]
    fn test_get_frame_at_time() {
        let cache = PlaybackCache::new(30.0);
        cache.add_frame(30, vec![1.0, 2.0]).unwrap();

        let result = cache.get_frame_at_time(1.0);
        assert!(result.is_ok());
    }

    #[test]
    fn test_interpolation_multiple_values() {
        let cache = PlaybackCache::new(30.0);
        cache.set_interpolation_mode(InterpolationMode::Linear);

        let start = vec![0.0, 10.0, 20.0, 30.0];
        let end = vec![4.0, 14.0, 24.0, 34.0];

        cache.add_frame(0, start).unwrap();
        cache.add_frame(1, end).unwrap();

        let result = cache.interpolate_frame(0.5).unwrap();
        assert!((result[0] - 2.0).abs() < 1e-5);
        assert!((result[1] - 12.0).abs() < 1e-5);
        assert!((result[2] - 22.0).abs() < 1e-5);
        assert!((result[3] - 32.0).abs() < 1e-5);
    }

    #[test]
    fn test_interpolation_mode_switching() {
        let cache = PlaybackCache::new(30.0);

        cache.add_frame(0, vec![0.0]).unwrap();
        cache.add_frame(1, vec![10.0]).unwrap();

        cache.set_interpolation_mode(InterpolationMode::Linear);
        assert_eq!(cache.get_interpolation_mode(), InterpolationMode::Linear);

        cache.set_interpolation_mode(InterpolationMode::None);
        assert_eq!(cache.get_interpolation_mode(), InterpolationMode::None);
    }

    #[test]
    fn test_frame_ordering() {
        let cache = PlaybackCache::new(30.0);
        cache.add_frame(10, vec![1.0]).unwrap();
        cache.add_frame(0, vec![0.0]).unwrap();
        cache.add_frame(5, vec![0.5]).unwrap();

        let f0 = cache.get_frame(0).unwrap();
        let f5 = cache.get_frame(5).unwrap();
        let f10 = cache.get_frame(10).unwrap();

        assert_eq!(f0, vec![0.0]);
        assert_eq!(f5, vec![0.5]);
        assert_eq!(f10, vec![1.0]);
    }

    #[test]
    fn test_linear_interpolation_at_boundary() {
        let cache = PlaybackCache::new(30.0);
        cache.set_interpolation_mode(InterpolationMode::Linear);

        cache.add_frame(0, vec![5.0]).unwrap();
        cache.add_frame(1, vec![15.0]).unwrap();

        let result = cache.interpolate_frame(0.0).unwrap();
        assert_eq!(result, vec![5.0]);
    }

    #[test]
    fn test_negative_fps() {
        let cache = PlaybackCache::new(30.0);
        let result = cache.set_fps(-10.0);
        assert!(result.is_err());
    }
}
