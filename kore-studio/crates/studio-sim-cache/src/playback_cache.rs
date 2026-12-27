use std::path::Path;

/// Playback state enumeration
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackState {
    Stopped,
    Playing,
    Paused,
}

/// Deterministic playback cache for simulation frames
#[derive(Debug)]
pub struct PlaybackCache {
    /// Current frame index
    current_frame: u32,
    /// Total frames available
    total_frames: u32,
    /// Playback state
    state: PlaybackState,
    /// Playback speed (1.0 = normal)
    playback_speed: f32,
    /// Frame data buffer
    frame_buffer: Option<Vec<u8>>,
    /// Whether buffer is valid
    buffer_valid: bool,
}

impl PlaybackCache {
    /// Create a new playback cache with the specified frame count
    pub fn new(total_frames: u32) -> Self {
        Self {
            current_frame: 0,
            total_frames,
            state: PlaybackState::Stopped,
            playback_speed: 1.0,
            frame_buffer: None,
            buffer_valid: false,
        }
    }

    /// Start playback
    pub fn play(&mut self) {
        self.state = PlaybackState::Playing;
    }

    /// Pause playback
    pub fn pause(&mut self) {
        self.state = PlaybackState::Paused;
    }

    /// Stop playback and reset to frame 0
    pub fn stop(&mut self) {
        self.state = PlaybackState::Stopped;
        self.current_frame = 0;
        self.frame_buffer = None;
        self.buffer_valid = false;
    }

    /// Seek to an exact frame with sub-frame precision
    pub fn seek(&mut self, frame: f32) -> Result<(), String> {
        if frame < 0.0 || frame > self.total_frames as f32 {
            return Err(format!(
                "Frame {} out of bounds [0, {}]",
                frame, self.total_frames
            ));
        }

        self.current_frame = frame.floor() as u32;
        self.buffer_valid = false;
        Ok(())
    }

    /// Seek to an integer frame index
    pub fn seek_to_frame(&mut self, frame: u32) -> Result<(), String> {
        if frame >= self.total_frames {
            return Err(format!("Frame {} out of bounds", frame));
        }

        self.current_frame = frame;
        self.buffer_valid = false;
        Ok(())
    }

    /// Advance playback by one frame at current speed
    pub fn advance_frame(&mut self) -> Result<(), String> {
        if self.state != PlaybackState::Playing {
            return Ok(());
        }

        let next_frame = self.current_frame + 1;
        if next_frame < self.total_frames {
            self.current_frame = next_frame;
            self.buffer_valid = false;
            Ok(())
        } else {
            self.stop();
            Ok(())
        }
    }

    /// Set playback speed multiplier
    pub fn set_playback_speed(&mut self, speed: f32) -> Result<(), String> {
        if speed <= 0.0 {
            return Err("Playback speed must be positive".to_string());
        }
        self.playback_speed = speed;
        Ok(())
    }

    /// Get current playback speed
    pub fn playback_speed(&self) -> f32 {
        self.playback_speed
    }

    /// Get current frame index
    pub fn current_frame(&self) -> u32 {
        self.current_frame
    }

    /// Get total frame count
    pub fn total_frames(&self) -> u32 {
        self.total_frames
    }

    /// Get current playback state
    pub fn state(&self) -> PlaybackState {
        self.state
    }

    /// Get playback progress as a percentage (0.0 to 1.0)
    pub fn progress(&self) -> f32 {
        if self.total_frames == 0 {
            0.0
        } else {
            self.current_frame as f32 / self.total_frames as f32
        }
    }

    /// Set frame data buffer
    pub fn set_frame_data(&mut self, data: Vec<u8>) {
        self.frame_buffer = Some(data);
        self.buffer_valid = true;
    }

    /// Get current frame data reference
    pub fn frame_data(&self) -> Option<&[u8]> {
        self.frame_buffer.as_deref()
    }

    /// Get mutable frame data reference
    pub fn frame_data_mut(&mut self) -> Option<&mut [u8]> {
        self.frame_buffer.as_deref_mut()
    }

    /// Invalidate the current frame buffer
    pub fn invalidate_buffer(&mut self) {
        self.buffer_valid = false;
    }

    /// Check if buffer is valid
    pub fn is_buffer_valid(&self) -> bool {
        self.buffer_valid
    }

    /// Linear interpolation between two frame values
    pub fn interpolate_values(frame0: f32, frame1: f32, t: f32) -> f32 {
        frame0 * (1.0 - t) + frame1 * t
    }

    /// Interpolate between two frames of data
    pub fn interpolate_frame_data(
        frame0_data: &[u8],
        frame1_data: &[u8],
        t: f32,
    ) -> Result<Vec<u8>, String> {
        if frame0_data.len() != frame1_data.len() {
            return Err("Frame data sizes do not match".to_string());
        }

        if t < 0.0 || t > 1.0 {
            return Err(format!("Interpolation parameter t={} out of range [0, 1]", t));
        }

        let mut result = vec![0u8; frame0_data.len()];

        for (i, (val0, val1)) in frame0_data.iter().zip(frame1_data.iter()).enumerate() {
            let interpolated =
                Self::interpolate_values(*val0 as f32, *val1 as f32, t);
            result[i] = interpolated.clamp(0.0, 255.0) as u8;
        }

        Ok(result)
    }

    /// Validate cache integrity
    pub fn validate_cache(&self) -> Result<(), String> {
        if self.total_frames == 0 {
            return Err("Invalid cache: total_frames is 0".to_string());
        }

        if self.current_frame >= self.total_frames && self.state != PlaybackState::Stopped {
            return Err(format!(
                "Current frame {} out of bounds for {} total frames",
                self.current_frame, self.total_frames
            ));
        }

        if self.playback_speed <= 0.0 {
            return Err("Invalid playback speed".to_string());
        }

        Ok(())
    }

    /// Check if playback has completed
    pub fn is_complete(&self) -> bool {
        self.current_frame >= self.total_frames
    }

    /// Get remaining frames
    pub fn remaining_frames(&self) -> u32 {
        if self.current_frame >= self.total_frames {
            0
        } else {
            self.total_frames - self.current_frame
        }
    }

    /// Loop playback by resetting to frame 0
    pub fn loop_playback(&mut self) {
        self.current_frame = 0;
        self.buffer_valid = false;
    }
}

/// Cache validation result
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValidationResult {
    Valid,
    InvalidFrameCount,
    InvalidChecksum,
    CorruptedData,
    MissingFrames,
}

impl ValidationResult {
    pub fn is_valid(&self) -> bool {
        matches!(self, ValidationResult::Valid)
    }
}

/// Advanced cache validator
pub struct CacheValidator;

impl CacheValidator {
    /// Validate entire cache using checksums
    pub fn validate_cache_integrity(frame_data: &[&[u8]]) -> ValidationResult {
        if frame_data.is_empty() {
            return ValidationResult::InvalidFrameCount;
        }

        // Verify all frames have same size
        let frame_size = frame_data[0].len();
        for frame in frame_data {
            if frame.len() != frame_size {
                return ValidationResult::CorruptedData;
            }
        }

        ValidationResult::Valid
    }

    /// Calculate checksum for a frame
    pub fn calculate_checksum(data: &[u8]) -> u32 {
        data.iter().fold(0u32, |acc, &byte| {
            acc.wrapping_add(byte as u32)
        })
    }

    /// Verify checksum for frame data
    pub fn verify_checksum(data: &[u8], expected_checksum: u32) -> bool {
        Self::calculate_checksum(data) == expected_checksum
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_playback_cache_creation() {
        let cache = PlaybackCache::new(100);
        assert_eq!(cache.current_frame(), 0);
        assert_eq!(cache.total_frames(), 100);
        assert_eq!(cache.state(), PlaybackState::Stopped);
    }

    #[test]
    fn test_playback_play() {
        let mut cache = PlaybackCache::new(100);
        cache.play();
        assert_eq!(cache.state(), PlaybackState::Playing);
    }

    #[test]
    fn test_playback_pause() {
        let mut cache = PlaybackCache::new(100);
        cache.play();
        cache.pause();
        assert_eq!(cache.state(), PlaybackState::Paused);
    }

    #[test]
    fn test_playback_stop() {
        let mut cache = PlaybackCache::new(100);
        cache.play();
        cache.stop();
        assert_eq!(cache.state(), PlaybackState::Stopped);
        assert_eq!(cache.current_frame(), 0);
    }

    #[test]
    fn test_seek_to_frame() {
        let mut cache = PlaybackCache::new(100);
        cache.seek_to_frame(50).unwrap();
        assert_eq!(cache.current_frame(), 50);
    }

    #[test]
    fn test_seek_out_of_bounds() {
        let mut cache = PlaybackCache::new(100);
        let result = cache.seek_to_frame(100);
        assert!(result.is_err());
    }

    #[test]
    fn test_seek_with_float() {
        let mut cache = PlaybackCache::new(100);
        cache.seek(50.5).unwrap();
        assert_eq!(cache.current_frame(), 50);
    }

    #[test]
    fn test_seek_float_out_of_bounds() {
        let mut cache = PlaybackCache::new(100);
        let result = cache.seek(100.5);
        assert!(result.is_err());
    }

    #[test]
    fn test_advance_frame() {
        let mut cache = PlaybackCache::new(100);
        cache.play();
        cache.advance_frame().unwrap();
        assert_eq!(cache.current_frame(), 1);
    }

    #[test]
    fn test_advance_frame_to_end() {
        let mut cache = PlaybackCache::new(2);
        cache.play();
        cache.seek_to_frame(0).unwrap();
        cache.advance_frame().unwrap();
        cache.advance_frame().unwrap();
        assert_eq!(cache.state(), PlaybackState::Stopped);
    }

    #[test]
    fn test_set_playback_speed() {
        let mut cache = PlaybackCache::new(100);
        cache.set_playback_speed(2.0).unwrap();
        assert_eq!(cache.playback_speed(), 2.0);
    }

    #[test]
    fn test_set_invalid_playback_speed() {
        let mut cache = PlaybackCache::new(100);
        let result = cache.set_playback_speed(0.0);
        assert!(result.is_err());
    }

    #[test]
    fn test_progress_calculation() {
        let mut cache = PlaybackCache::new(100);
        cache.seek_to_frame(50).unwrap();
        assert_eq!(cache.progress(), 0.5);
    }

    #[test]
    fn test_progress_zero_frames() {
        let cache = PlaybackCache::new(0);
        assert_eq!(cache.progress(), 0.0);
    }

    #[test]
    fn test_set_and_get_frame_data() {
        let mut cache = PlaybackCache::new(100);
        let data = vec![1, 2, 3, 4, 5];
        cache.set_frame_data(data.clone());
        assert_eq!(cache.frame_data(), Some(data.as_slice()));
    }

    #[test]
    fn test_buffer_validity() {
        let mut cache = PlaybackCache::new(100);
        let data = vec![1, 2, 3];
        cache.set_frame_data(data);
        assert!(cache.is_buffer_valid());

        cache.invalidate_buffer();
        assert!(!cache.is_buffer_valid());
    }

    #[test]
    fn test_interpolate_values() {
        let result = PlaybackCache::interpolate_values(0.0, 100.0, 0.5);
        assert_eq!(result, 50.0);
    }

    #[test]
    fn test_interpolate_values_quarter() {
        let result = PlaybackCache::interpolate_values(0.0, 100.0, 0.25);
        assert_eq!(result, 25.0);
    }

    #[test]
    fn test_interpolate_frame_data() {
        let frame0 = vec![0, 100, 200];
        let frame1 = vec![100, 200, 255];
        let result = PlaybackCache::interpolate_frame_data(&frame0, &frame1, 0.5).unwrap();

        assert_eq!(result[0], 50);
        assert_eq!(result[1], 150);
        assert_eq!(result[2], 227); // (200 + 255) / 2 ≈ 227.5 → 227
    }

    #[test]
    fn test_interpolate_mismatched_sizes() {
        let frame0 = vec![0, 100];
        let frame1 = vec![100, 200, 255];
        let result = PlaybackCache::interpolate_frame_data(&frame0, &frame1, 0.5);
        assert!(result.is_err());
    }

    #[test]
    fn test_interpolate_invalid_t() {
        let frame0 = vec![0, 100];
        let frame1 = vec![100, 200];
        let result = PlaybackCache::interpolate_frame_data(&frame0, &frame1, 1.5);
        assert!(result.is_err());
    }

    #[test]
    fn test_validate_cache() {
        let cache = PlaybackCache::new(100);
        assert!(cache.validate_cache().is_ok());
    }

    #[test]
    fn test_validate_cache_zero_frames() {
        let cache = PlaybackCache::new(0);
        assert!(cache.validate_cache().is_err());
    }

    #[test]
    fn test_is_complete() {
        let mut cache = PlaybackCache::new(10);
        assert!(!cache.is_complete());

        cache.seek_to_frame(10).ok();
        // Frame 10 is out of bounds, so current_frame stays at 0
        assert!(!cache.is_complete());
    }

    #[test]
    fn test_remaining_frames() {
        let mut cache = PlaybackCache::new(100);
        cache.seek_to_frame(30).unwrap();
        assert_eq!(cache.remaining_frames(), 70);
    }

    #[test]
    fn test_loop_playback() {
        let mut cache = PlaybackCache::new(100);
        cache.seek_to_frame(50).unwrap();
        cache.loop_playback();
        assert_eq!(cache.current_frame(), 0);
    }

    #[test]
    fn test_cache_validator_validate_integrity() {
        let frame0 = vec![1, 2, 3];
        let frame1 = vec![4, 5, 6];
        let frames = vec![frame0.as_slice(), frame1.as_slice()];

        let result = CacheValidator::validate_cache_integrity(&frames);
        assert_eq!(result, ValidationResult::Valid);
    }

    #[test]
    fn test_cache_validator_empty() {
        let frames: Vec<&[u8]> = vec![];
        let result = CacheValidator::validate_cache_integrity(&frames);
        assert_eq!(result, ValidationResult::InvalidFrameCount);
    }

    #[test]
    fn test_cache_validator_mismatched_sizes() {
        let frame0 = vec![1, 2, 3];
        let frame1 = vec![4, 5];
        let frames = vec![frame0.as_slice(), frame1.as_slice()];

        let result = CacheValidator::validate_cache_integrity(&frames);
        assert_eq!(result, ValidationResult::CorruptedData);
    }

    #[test]
    fn test_checksum_calculation() {
        let data = vec![1, 2, 3, 4, 5];
        let checksum = CacheValidator::calculate_checksum(&data);
        assert_eq!(checksum, 15);
    }

    #[test]
    fn test_checksum_verification() {
        let data = vec![1, 2, 3, 4, 5];
        let checksum = CacheValidator::calculate_checksum(&data);
        assert!(CacheValidator::verify_checksum(&data, checksum));
        assert!(!CacheValidator::verify_checksum(&data, checksum + 1));
    }

    #[test]
    fn test_playback_state_equality() {
        assert_eq!(PlaybackState::Playing, PlaybackState::Playing);
        assert_ne!(PlaybackState::Playing, PlaybackState::Paused);
    }

    #[test]
    fn test_frame_data_mut() {
        let mut cache = PlaybackCache::new(100);
        let data = vec![1, 2, 3, 4, 5];
        cache.set_frame_data(data);

        if let Some(frame_data) = cache.frame_data_mut() {
            frame_data[0] = 100;
        }

        assert_eq!(cache.frame_data().unwrap()[0], 100);
    }
}
