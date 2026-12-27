//! Real-time playback engine
//!
//! Provides playback control including:
//! - Play/pause/stop controls
//! - Forward/reverse playback
//! - Playback speed (0.25x-4x)
//! - Frame-accurate scrubbing

use crate::{EditorError, Result};

/// Playback state
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackState {
    Stopped,
    Playing,
    Paused,
}

/// Playback control commands
#[derive(Debug, Clone, Copy)]
pub enum PlaybackControl {
    Play,
    Pause,
    Stop,
    TogglePlayPause,
    StepForward,
    StepBackward,
}

/// Real-time playback engine
pub struct PlaybackEngine {
    current_time: f64,
    duration: f64,
    state: PlaybackState,
    speed: f32,
    frame_rate: f32,
    looping: bool,
    loop_start: f64,
    loop_end: f64,
}

impl PlaybackEngine {
    /// Create a new playback engine
    pub fn new(frame_rate: f32, duration: f64) -> Self {
        PlaybackEngine {
            current_time: 0.0,
            duration,
            state: PlaybackState::Stopped,
            speed: 1.0,
            frame_rate,
            looping: false,
            loop_start: 0.0,
            loop_end: duration,
        }
    }

    /// Play from current position
    pub fn play(&mut self) {
        self.state = PlaybackState::Playing;
    }

    /// Pause playback
    pub fn pause(&mut self) {
        self.state = PlaybackState::Paused;
    }

    /// Stop and return to start
    pub fn stop(&mut self) {
        self.state = PlaybackState::Stopped;
        self.current_time = 0.0;
    }

    /// Toggle between play and pause
    pub fn toggle_play_pause(&mut self) {
        self.state = match self.state {
            PlaybackState::Playing => PlaybackState::Paused,
            PlaybackState::Paused => PlaybackState::Playing,
            PlaybackState::Stopped => PlaybackState::Playing,
        };
    }

    /// Execute a playback control command
    pub fn execute_control(&mut self, control: PlaybackControl) {
        match control {
            PlaybackControl::Play => self.play(),
            PlaybackControl::Pause => self.pause(),
            PlaybackControl::Stop => self.stop(),
            PlaybackControl::TogglePlayPause => self.toggle_play_pause(),
            PlaybackControl::StepForward => self.step_forward(),
            PlaybackControl::StepBackward => self.step_backward(),
        }
    }

    /// Step forward one frame
    pub fn step_forward(&mut self) {
        self.state = PlaybackState::Paused;
        self.current_time += 1.0 / self.frame_rate as f64;
        self.clamp_current_time();
    }

    /// Step backward one frame
    pub fn step_backward(&mut self) {
        self.state = PlaybackState::Paused;
        self.current_time -= 1.0 / self.frame_rate as f64;
        self.clamp_current_time();
    }

    /// Set playback speed (0.25x to 4x)
    pub fn set_speed(&mut self, speed: f32) -> Result<()> {
        if speed < 0.25 || speed > 4.0 {
            return Err(EditorError::PlaybackError("Speed must be between 0.25x and 4x".to_string()));
        }

        self.speed = speed;
        Ok(())
    }

    /// Reverse playback direction
    pub fn reverse(&mut self) {
        self.speed = -self.speed;
    }

    /// Get current playback state
    pub fn state(&self) -> PlaybackState {
        self.state
    }

    /// Get current time
    pub fn current_time(&self) -> f64 {
        self.current_time
    }

    /// Get playback speed
    pub fn speed(&self) -> f32 {
        self.speed
    }

    /// Seek to a specific time
    pub fn seek(&mut self, time: f64) -> Result<()> {
        if time < 0.0 || time > self.duration {
            return Err(EditorError::InvalidTimeRange);
        }

        self.current_time = time;
        Ok(())
    }

    /// Frame-accurate scrubbing
    pub fn scrub_to_frame(&mut self, frame: i32) -> Result<()> {
        let time = frame as f64 / self.frame_rate as f64;
        self.seek(time)
    }

    /// Get current frame number
    pub fn current_frame(&self) -> i32 {
        (self.current_time * self.frame_rate as f64) as i32
    }

    /// Enable/disable looping
    pub fn set_looping(&mut self, enabled: bool) {
        self.looping = enabled;
    }

    /// Set loop range
    pub fn set_loop_range(&mut self, start: f64, end: f64) -> Result<()> {
        if start < 0.0 || end > self.duration || start >= end {
            return Err(EditorError::InvalidTimeRange);
        }

        self.loop_start = start;
        self.loop_end = end;
        Ok(())
    }

    /// Get loop range
    pub fn get_loop_range(&self) -> (f64, f64) {
        (self.loop_start, self.loop_end)
    }

    /// Is looping enabled?
    pub fn is_looping(&self) -> bool {
        self.looping
    }

    /// Update playback by delta time
    pub fn update(&mut self, delta_time: f64) {
        if self.state != PlaybackState::Playing {
            return;
        }

        self.current_time += delta_time * self.speed as f64;

        if self.looping {
            // Wrap to loop range
            if self.current_time > self.loop_end {
                self.current_time = self.loop_start + (self.current_time - self.loop_end);
            } else if self.current_time < self.loop_start {
                self.current_time = self.loop_end - (self.loop_start - self.current_time);
            }
        } else {
            // Clamp to bounds
            self.clamp_current_time();

            // Stop at end
            if self.current_time >= self.duration {
                self.state = PlaybackState::Stopped;
            }
        }
    }

    /// Clamp current time to valid range
    fn clamp_current_time(&mut self) {
        self.current_time = self.current_time.max(0.0).min(self.duration);
    }

    /// Get total duration
    pub fn duration(&self) -> f64 {
        self.duration
    }

    /// Set duration
    pub fn set_duration(&mut self, duration: f64) -> Result<()> {
        if duration <= 0.0 {
            return Err(EditorError::InvalidTimeRange);
        }

        self.duration = duration;
        self.loop_end = duration;
        self.clamp_current_time();
        Ok(())
    }

    /// Get playback rate as percentage
    pub fn get_rate_percentage(&self) -> i32 {
        (self.speed * 100.0) as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create_playback_engine() {
        let engine = PlaybackEngine::new(24.0, 10.0);
        assert_eq!(engine.frame_rate, 24.0);
        assert_eq!(engine.duration(), 10.0);
        assert_eq!(engine.state(), PlaybackState::Stopped);
    }

    #[test]
    fn test_play() {
        let mut engine = PlaybackEngine::new(24.0, 10.0);
        engine.play();
        assert_eq!(engine.state(), PlaybackState::Playing);
    }

    #[test]
    fn test_pause() {
        let mut engine = PlaybackEngine::new(24.0, 10.0);
        engine.play();
        engine.pause();
        assert_eq!(engine.state(), PlaybackState::Paused);
    }

    #[test]
    fn test_stop() {
        let mut engine = PlaybackEngine::new(24.0, 10.0);
        engine.seek(5.0).unwrap();
        engine.play();
        engine.stop();
        assert_eq!(engine.state(), PlaybackState::Stopped);
        assert_eq!(engine.current_time(), 0.0);
    }

    #[test]
    fn test_toggle_play_pause() {
        let mut engine = PlaybackEngine::new(24.0, 10.0);
        engine.toggle_play_pause();
        assert_eq!(engine.state(), PlaybackState::Playing);

        engine.toggle_play_pause();
        assert_eq!(engine.state(), PlaybackState::Paused);
    }

    #[test]
    fn test_set_speed() {
        let mut engine = PlaybackEngine::new(24.0, 10.0);
        engine.set_speed(2.0).unwrap();
        assert_eq!(engine.speed(), 2.0);
    }

    #[test]
    fn test_set_speed_invalid() {
        let mut engine = PlaybackEngine::new(24.0, 10.0);
        assert!(engine.set_speed(0.1).is_err());
        assert!(engine.set_speed(5.0).is_err());
    }

    #[test]
    fn test_reverse() {
        let mut engine = PlaybackEngine::new(24.0, 10.0);
        engine.set_speed(1.0).unwrap();
        engine.reverse();
        assert_eq!(engine.speed(), -1.0);
    }

    #[test]
    fn test_seek() {
        let mut engine = PlaybackEngine::new(24.0, 10.0);
        engine.seek(5.0).unwrap();
        assert_eq!(engine.current_time(), 5.0);
    }

    #[test]
    fn test_seek_invalid() {
        let mut engine = PlaybackEngine::new(24.0, 10.0);
        assert!(engine.seek(-1.0).is_err());
        assert!(engine.seek(11.0).is_err());
    }

    #[test]
    fn test_step_forward() {
        let mut engine = PlaybackEngine::new(24.0, 10.0);
        engine.step_forward();
        assert!((engine.current_time() - 1.0 / 24.0).abs() < 0.00001);
        assert_eq!(engine.state(), PlaybackState::Paused);
    }

    #[test]
    fn test_step_backward() {
        let mut engine = PlaybackEngine::new(24.0, 10.0);
        engine.seek(5.0).unwrap();
        engine.step_backward();
        assert!((engine.current_time() - (5.0 - 1.0 / 24.0)).abs() < 0.00001);
    }

    #[test]
    fn test_current_frame() {
        let mut engine = PlaybackEngine::new(24.0, 10.0);
        engine.seek(1.0).unwrap();
        assert_eq!(engine.current_frame(), 24);
    }

    #[test]
    fn test_scrub_to_frame() {
        let mut engine = PlaybackEngine::new(24.0, 10.0);
        engine.scrub_to_frame(48).unwrap();
        assert!((engine.current_time() - 2.0).abs() < 0.00001);
    }

    #[test]
    fn test_looping() {
        let mut engine = PlaybackEngine::new(24.0, 10.0);
        engine.set_looping(true);
        assert!(engine.is_looping());
    }

    #[test]
    fn test_loop_range() {
        let mut engine = PlaybackEngine::new(24.0, 10.0);
        engine.set_loop_range(2.0, 8.0).unwrap();
        let (start, end) = engine.get_loop_range();
        assert_eq!(start, 2.0);
        assert_eq!(end, 8.0);
    }

    #[test]
    fn test_update_playing() {
        let mut engine = PlaybackEngine::new(24.0, 10.0);
        engine.play();
        engine.update(1.0);  // 1 second
        assert_eq!(engine.current_time(), 1.0);
    }

    #[test]
    fn test_update_with_speed() {
        let mut engine = PlaybackEngine::new(24.0, 10.0);
        engine.set_speed(2.0).unwrap();
        engine.play();
        engine.update(1.0);  // 1 second, but at 2x speed
        assert_eq!(engine.current_time(), 2.0);
    }

    #[test]
    fn test_update_looping() {
        let mut engine = PlaybackEngine::new(24.0, 10.0);
        engine.set_loop_range(0.0, 5.0).unwrap();
        engine.set_looping(true);
        engine.seek(4.5).unwrap();
        engine.play();
        engine.update(1.0);  // Should wrap to loop start
        assert!(engine.current_time() < 1.0);
    }

    #[test]
    fn test_set_duration() {
        let mut engine = PlaybackEngine::new(24.0, 10.0);
        engine.set_duration(20.0).unwrap();
        assert_eq!(engine.duration(), 20.0);
    }

    #[test]
    fn test_get_rate_percentage() {
        let mut engine = PlaybackEngine::new(24.0, 10.0);
        engine.set_speed(2.0).unwrap();
        assert_eq!(engine.get_rate_percentage(), 200);
    }

    #[test]
    fn test_execute_control() {
        let mut engine = PlaybackEngine::new(24.0, 10.0);
        engine.execute_control(PlaybackControl::Play);
        assert_eq!(engine.state(), PlaybackState::Playing);

        engine.execute_control(PlaybackControl::Pause);
        assert_eq!(engine.state(), PlaybackState::Paused);
    }
}
