//! Multitrack audio editing with track and clip management.

use crate::{AudioError, Result};
use std::collections::HashMap;

/// A clip of audio on a track at a specific time.
#[derive(Clone, Debug, PartialEq)]
pub struct AudioClip {
    pub id: u32,
    pub name: String,
    pub start_sample: u64,
    pub duration_samples: u64,
    pub sample_rate: u32,
    pub channels: u32,
    pub data: Vec<f32>,
}

impl AudioClip {
    pub fn new(id: u32, name: String, sample_rate: u32, channels: u32, data: Vec<f32>) -> Self {
        let duration_samples = (data.len() / channels as usize) as u64;
        AudioClip { id, name, start_sample: 0, duration_samples, sample_rate, channels, data }
    }

    /// Get end sample position
    pub fn end_sample(&self) -> u64 {
        self.start_sample + self.duration_samples
    }

    /// Check if clip overlaps with another
    pub fn overlaps(&self, other: &AudioClip) -> bool {
        self.start_sample < other.end_sample() && other.start_sample < self.end_sample()
    }

    /// Cut clip at sample position, return the second part
    pub fn cut(&mut self, at_sample: u64) -> Result<AudioClip> {
        if at_sample >= self.duration_samples {
            return Err(AudioError::Invalid("Cut position beyond clip end".to_string()));
        }
        if at_sample == 0 {
            return Err(AudioError::Invalid("Cut position at start".to_string()));
        }

        let cut_index = (at_sample * self.channels as u64) as usize;
        let second_data = self.data[cut_index..].to_vec();
        self.data.truncate(cut_index);
        self.duration_samples = at_sample;

        Ok(AudioClip {
            id: u32::MAX,
            name: format!("{}_cut", self.name),
            start_sample: self.start_sample + at_sample,
            duration_samples: (second_data.len() / self.channels as usize) as u64,
            sample_rate: self.sample_rate,
            channels: self.channels,
            data: second_data,
        })
    }

    /// Time-shift clip by samples
    pub fn shift(&mut self, offset_samples: i64) {
        if offset_samples >= 0 {
            self.start_sample += offset_samples as u64;
        } else {
            self.start_sample = self.start_sample.saturating_sub((-offset_samples) as u64);
        }
    }

    /// Create a crossfade with another clip
    pub fn crossfade(&self, other: &AudioClip, fade_samples: u64) -> Result<Vec<f32>> {
        if fade_samples > self.duration_samples || fade_samples > other.duration_samples {
            return Err(AudioError::Invalid("Fade duration exceeds clip length".to_string()));
        }

        let mut result = Vec::new();
        let fade_index = (fade_samples * self.channels as u64) as usize;
        
        result.extend_from_slice(&self.data[..self.data.len() - fade_index]);
        
        for i in 0..fade_index {
            let t = i as f32 / fade_index as f32;
            let from_sample = self.data[self.data.len() - fade_index + i];
            let to_sample = other.data[i];
            result.push(from_sample * (1.0 - t) + to_sample * t);
        }
        
        result.extend_from_slice(&other.data[fade_index..]);
        
        Ok(result)
    }
}

/// One track in the multitrack editor
#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    pub id: u32,
    pub name: String,
    pub muted: bool,
    pub solo: bool,
    pub volume_db: f32,
    pub pan: f32,
    pub clips: HashMap<u32, AudioClip>,
}

impl Track {
    pub fn new(id: u32, name: String, _sample_rate: u32) -> Self {
        Track { id, name, muted: false, solo: false, volume_db: 0.0, pan: 0.0, clips: HashMap::new() }
    }

    /// Add a clip to track
    pub fn add_clip(&mut self, clip: AudioClip) -> Result<u32> {
        if self.clips.contains_key(&clip.id) {
            return Err(AudioError::Invalid("Clip ID already exists".to_string()));
        }
        let id = clip.id;
        self.clips.insert(id, clip);
        Ok(id)
    }

    /// Remove a clip from track
    pub fn remove_clip(&mut self, clip_id: u32) -> Result<AudioClip> {
        self.clips.remove(&clip_id).ok_or_else(|| AudioError::Invalid("Clip not found".to_string()))
    }

    /// Get volume as linear factor
    pub fn volume_factor(&self) -> f64 {
        if self.volume_db <= -80.0 {
            0.0
        } else {
            libm::pow(10.0, self.volume_db as f64 / 20.0)
        }
    }

    /// Get pan factors for left and right
    pub fn pan_factors(&self) -> [f64; 2] {
        let angle = (self.pan * std::f32::consts::PI / 2.0) as f64;
        let left = libm::cos(angle);
        let right = libm::sin(angle);
        [left, right]
    }
}

/// Multitrack audio editor
#[derive(Clone, Debug)]
pub struct AudioEditor {
    pub tracks: HashMap<u32, Track>,
    pub sample_rate: u32,
    pub timeline_duration_samples: u64,
    pub next_track_id: u32,
}

impl AudioEditor {
    pub fn new(sample_rate: u32, timeline_duration_samples: u64) -> Self {
        AudioEditor { tracks: HashMap::new(), sample_rate, timeline_duration_samples, next_track_id: 0 }
    }

    /// Add a new track
    pub fn add_track(&mut self, name: String) -> u32 {
        let id = self.next_track_id;
        self.next_track_id += 1;
        self.tracks.insert(id, Track::new(id, name, self.sample_rate));
        id
    }

    /// Remove a track
    pub fn remove_track(&mut self, track_id: u32) -> Result<Track> {
        self.tracks.remove(&track_id).ok_or_else(|| AudioError::Invalid("Track not found".to_string()))
    }

    /// Add clip to track
    pub fn add_clip_to_track(&mut self, track_id: u32, clip: AudioClip) -> Result<u32> {
        self.tracks
            .get_mut(&track_id)
            .ok_or_else(|| AudioError::Invalid("Track not found".to_string()))?
            .add_clip(clip)
    }

    /// Mute track
    pub fn mute_track(&mut self, track_id: u32) -> Result<()> {
        self.tracks
            .get_mut(&track_id)
            .ok_or_else(|| AudioError::Invalid("Track not found".to_string()))?
            .muted = true;
        Ok(())
    }

    /// Solo track
    pub fn solo_track(&mut self, track_id: u32) -> Result<()> {
        for track in self.tracks.values_mut() {
            track.solo = track.id == track_id;
        }
        Ok(())
    }

    /// Set track volume
    pub fn set_track_volume(&mut self, track_id: u32, volume_db: f32) -> Result<()> {
        self.tracks
            .get_mut(&track_id)
            .ok_or_else(|| AudioError::Invalid("Track not found".to_string()))?
            .volume_db = volume_db;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_audio_clip_creation() {
        let clip = AudioClip::new(1, "clip_1".to_string(), 48_000, 2, vec![0.5; 1000]);
        assert_eq!(clip.id, 1);
        assert_eq!(clip.duration_samples, 500);
    }

    #[test]
    fn test_audio_clip_end_sample() {
        let mut clip = AudioClip::new(1, "clip_1".to_string(), 48_000, 2, vec![0.5; 1000]);
        clip.start_sample = 500;
        assert_eq!(clip.end_sample(), 1000);
    }

    #[test]
    fn test_clip_overlap() {
        let mut clip1 = AudioClip::new(1, "c1".to_string(), 48_000, 2, vec![0.5; 1000]);
        let mut clip2 = AudioClip::new(2, "c2".to_string(), 48_000, 2, vec![0.5; 1000]);
        clip1.start_sample = 0;
        clip2.start_sample = 500;
        assert!(clip1.overlaps(&clip2));
        clip2.start_sample = 1000;
        assert!(!clip1.overlaps(&clip2));
    }

    #[test]
    fn test_track_creation() {
        let track = Track::new(1, "Main".to_string(), 48_000);
        assert_eq!(track.id, 1);
        assert!(!track.muted);
    }

    #[test]
    fn test_editor_add_track() {
        let mut editor = AudioEditor::new(48_000, 1_000_000);
        let t1 = editor.add_track("T1".to_string());
        assert!(editor.tracks.contains_key(&t1));
    }

    #[test]
    fn test_editor_mute() {
        let mut editor = AudioEditor::new(48_000, 1_000_000);
        let t = editor.add_track("T".to_string());
        editor.mute_track(t).unwrap();
        assert!(editor.tracks[&t].muted);
    }

    #[test]
    fn test_volume_factor() {
        let mut track = Track::new(1, "T".to_string(), 48_000);
        track.volume_db = 0.0;
        assert!((track.volume_factor() - 1.0).abs() < 1e-6);
    }

    #[test]
    fn test_pan_factors() {
        let mut track = Track::new(1, "T".to_string(), 48_000);
        track.pan = 0.0;
        let [l, r] = track.pan_factors();
        assert!((l - 1.0).abs() < 1e-6 && r.abs() < 1e-6);
    }

    #[test]
    fn test_clip_cut() {
        let mut clip = AudioClip::new(1, "c".to_string(), 48_000, 1, vec![0.5; 100]);
        let cut = clip.cut(50).unwrap();
        assert_eq!(clip.duration_samples, 50);
        assert_eq!(cut.duration_samples, 50);
    }

    #[test]
    fn test_clip_shift() {
        let mut clip = AudioClip::new(1, "c".to_string(), 48_000, 1, vec![0.5; 100]);
        clip.start_sample = 500;
        clip.shift(100);
        assert_eq!(clip.start_sample, 600);
    }
}
