//! Audio sync to timeline with frame-accurate playback and timecode handling.

use crate::{AudioError, Result};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timecode {
    pub hours: u8,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
}

impl Timecode {
    pub fn new(hours: u8, minutes: u8, seconds: u8, frames: u8) -> Result<Self> {
        if hours > 23 || minutes > 59 || seconds > 59 || frames > 29 {
            return Err(AudioError::Invalid("Invalid timecode".to_string()));
        }
        Ok(Timecode { hours, minutes, seconds, frames })
    }

    pub fn to_frames(&self, fps: u32) -> u64 {
        let total_secs = (self.hours as u64) * 3600 + (self.minutes as u64) * 60 + (self.seconds as u64);
        total_secs * fps as u64 + self.frames as u64
    }

    pub fn from_frames(total: u64, fps: u32) -> Timecode {
        let fps = fps as u64;
        let hours = (total / (fps * 3600)) as u8;
        let rem = total % (fps * 3600);
        let minutes = (rem / (fps * 60)) as u8;
        let rem = rem % (fps * 60);
        let seconds = (rem / fps) as u8;
        let frames = (rem % fps) as u8;
        Timecode { hours, minutes, seconds, frames }
    }

    pub fn format(&self) -> String {
        format!("{:02}:{:02}:{:02}:{:02}", self.hours, self.minutes, self.seconds, self.frames)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FrameRate {
    F23_976, F24, F25, F29_97, F30, F50, F59_94, F60,
}

impl FrameRate {
    pub fn fps(&self) -> f64 {
        match self {
            FrameRate::F23_976 => 23.976,
            FrameRate::F24 => 24.0,
            FrameRate::F25 => 25.0,
            FrameRate::F29_97 => 29.97,
            FrameRate::F30 => 30.0,
            FrameRate::F50 => 50.0,
            FrameRate::F59_94 => 59.94,
            FrameRate::F60 => 60.0,
        }
    }

    pub fn fps_int(&self) -> u32 {
        match self {
            FrameRate::F23_976 => 24,
            FrameRate::F24 => 24,
            FrameRate::F25 => 25,
            FrameRate::F29_97 => 30,
            FrameRate::F30 => 30,
            FrameRate::F50 => 50,
            FrameRate::F59_94 => 60,
            FrameRate::F60 => 60,
        }
    }

    pub fn is_pulldown(&self) -> bool {
        matches!(self, FrameRate::F23_976 | FrameRate::F29_97 | FrameRate::F59_94)
    }
}

#[derive(Clone, Debug)]
pub struct AudioSync {
    pub sample_rate: u32,
    pub source_fps: FrameRate,
    pub timeline_fps: FrameRate,
}

impl AudioSync {
    pub fn new(sample_rate: u32, source_fps: FrameRate, timeline_fps: FrameRate) -> Self {
        AudioSync { sample_rate, source_fps, timeline_fps }
    }

    pub fn sample_at_frame(&self, frame: u64, timeline_fps: FrameRate) -> u64 {
        let fps = timeline_fps.fps_int() as u128;
        ((frame as u128 * self.sample_rate as u128 * 2 + fps) / (2 * fps)) as u64
    }

    pub fn frame_at_sample(&self, sample: u64, timeline_fps: FrameRate) -> u64 {
        let fps = timeline_fps.fps_int() as u128;
        ((sample as u128 * fps * 2 + self.sample_rate as u128) / (2 * self.sample_rate as u128)) as u64
    }

    pub fn pulldown_correct(&self, frame_count: u64, from_fps: FrameRate, to_fps: FrameRate) -> u64 {
        if from_fps == to_fps { return frame_count; }
        let from_rate = from_fps.fps() as f64;
        let to_rate = to_fps.fps() as f64;
        ((frame_count as f64 * to_rate) / from_rate).round() as u64
    }

    pub fn resample_frames(&self, samples: &[[f32; 2]], from_fps: FrameRate, to_fps: FrameRate) -> Result<Vec<[f32; 2]>> {
        if from_fps == to_fps { return Ok(samples.to_vec()); }
        let scale = to_fps.fps() / from_fps.fps();
        let new_len = (samples.len() as f64 * scale).ceil() as usize;
        let mut result = Vec::with_capacity(new_len);
        for i in 0..new_len {
            let pos = i as f64 / scale;
            let idx = pos.floor() as usize;
            if idx >= samples.len() {
                result.push([0.0, 0.0]);
            } else if idx + 1 >= samples.len() {
                result.push(samples[idx]);
            } else {
                let t = pos.fract() as f32;
                let [l1, r1] = samples[idx];
                let [l2, r2] = samples[idx + 1];
                result.push([l1 * (1.0 - t) + l2 * t, r1 * (1.0 - t) + r2 * t]);
            }
        }
        Ok(result)
    }

    pub fn sync_to_timeline(&self, samples: &[[f32; 2]], start_frame: u64, timeline_fps: FrameRate) -> Result<Vec<[f32; 2]>> {
        let samples_per_frame = self.sample_rate as f64 / timeline_fps.fps();
        let start_sample = (start_frame as f64 * samples_per_frame).round() as usize;
        if start_sample == 0 {
            Ok(samples.to_vec())
        } else {
            let mut result = vec![[0.0, 0.0]; start_sample];
            result.extend_from_slice(samples);
            Ok(result)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_timecode() {
        let tc = Timecode::new(1, 2, 3, 4).unwrap();
        assert_eq!(tc.hours, 1);
    }

    #[test]
    fn test_timecode_to_frames() {
        let tc = Timecode::new(0, 0, 1, 0).unwrap();
        assert_eq!(tc.to_frames(30), 30);
    }

    #[test]
    fn test_timecode_format() {
        let tc = Timecode::new(1, 2, 3, 4).unwrap();
        assert_eq!(tc.format(), "01:02:03:04");
    }

    #[test]
    fn test_frame_rate() {
        assert_eq!(FrameRate::F24.fps(), 24.0);
        assert!(FrameRate::F23_976.is_pulldown());
    }

    #[test]
    fn test_audio_sync() {
        let sync = AudioSync::new(48_000, FrameRate::F24, FrameRate::F30);
        let sample = sync.sample_at_frame(0, FrameRate::F24);
        assert_eq!(sample, 0);
    }

    #[test]
    fn test_pulldown() {
        let sync = AudioSync::new(48_000, FrameRate::F24, FrameRate::F30);
        let corrected = sync.pulldown_correct(100, FrameRate::F24, FrameRate::F24);
        assert_eq!(corrected, 100);
    }

    #[test]
    fn test_resample_frames() {
        let sync = AudioSync::new(48_000, FrameRate::F30, FrameRate::F30);
        let samples = vec![[0.5, 0.5]; 100];
        let result = sync.resample_frames(&samples, FrameRate::F30, FrameRate::F30).unwrap();
        assert_eq!(result.len(), 100);
    }

    #[test]
    fn test_sync_to_timeline() {
        let sync = AudioSync::new(48_000, FrameRate::F30, FrameRate::F30);
        let samples = vec![[0.5, 0.5]; 100];
        let result = sync.sync_to_timeline(&samples, 0, FrameRate::F30).unwrap();
        assert_eq!(result.len(), 100);
    }
}
