use glam::Vec2;
use std::collections::HashMap;

/// Audio clip effect types
#[derive(Clone, Debug, Copy, PartialEq)]
pub enum ClipEffect {
    Fade,
    Normalize,
    Reverse,
    TimeStretch,
}

/// Represents a single audio clip
#[derive(Clone, Debug)]
pub struct Clip {
    pub id: String,
    pub name: String,
    pub start_time: f64,
    pub duration: f64,
    pub volume: f32,
    pub pan: f32,
    pub sample_rate: u32,
    pub channels: u32,
    pub data: Vec<f32>,
    pub effects: Vec<ClipEffect>,
}

impl Clip {
    pub fn new(id: String, name: String, sample_rate: u32, channels: u32) -> Self {
        Self {
            id,
            name,
            start_time: 0.0,
            duration: 0.0,
            volume: 1.0,
            pan: 0.0,
            sample_rate,
            channels,
            data: Vec::new(),
            effects: Vec::new(),
        }
    }

    pub fn with_duration(mut self, duration: f64) -> Self {
        self.duration = duration;
        self
    }

    pub fn with_start_time(mut self, start: f64) -> Self {
        self.start_time = start;
        self
    }

    pub fn set_volume(&mut self, volume: f32) {
        self.volume = volume.max(0.0).min(1.0);
    }

    pub fn set_pan(&mut self, pan: f32) {
        self.pan = pan.max(-1.0).min(1.0);
    }

    pub fn add_effect(&mut self, effect: ClipEffect) {
        if !self.effects.contains(&effect) {
            self.effects.push(effect);
        }
    }

    pub fn add_samples(&mut self, samples: Vec<f32>) {
        self.data.extend(samples);
        self.duration = self.data.len() as f64 / (self.sample_rate as f64 * self.channels as f64);
    }

    pub fn apply_volume(&mut self) {
        for sample in &mut self.data {
            *sample *= self.volume;
        }
    }

    pub fn apply_pan(&mut self) -> (Vec<f32>, Vec<f32>) {
        let mut left = Vec::new();
        let mut right = Vec::new();

        for (i, sample) in self.data.iter().enumerate() {
            let pan_val = (self.pan + 1.0) / 2.0;
            if i % (self.channels as usize) == 0 {
                left.push(*sample * (1.0 - pan_val));
            } else {
                right.push(*sample * pan_val);
            }
        }
        (left, right)
    }

    pub fn get_end_time(&self) -> f64 {
        self.start_time + self.duration
    }

    pub fn is_muted(&self) -> bool {
        self.volume < 0.001
    }
}

/// Audio track containing multiple clips
#[derive(Clone, Debug)]
pub struct Track {
    pub id: String,
    pub name: String,
    pub clips: Vec<Clip>,
    pub height: f32,
    pub visible: bool,
    pub locked: bool,
    pub solo: bool,
    pub muted: bool,
    pub metadata: HashMap<String, String>,
}

impl Track {
    pub fn new(id: String, name: String) -> Self {
        Self {
            id,
            name,
            clips: Vec::new(),
            height: 60.0,
            visible: true,
            locked: false,
            solo: false,
            muted: false,
            metadata: HashMap::new(),
        }
    }

    pub fn add_clip(&mut self, mut clip: Clip) {
        clip.start_time = self.clips.last().map(|c| c.get_end_time()).unwrap_or(0.0);
        self.clips.push(clip);
    }

    pub fn insert_clip(&mut self, mut clip: Clip, position: usize) {
        if position <= self.clips.len() {
            clip.start_time = position as f64 * 0.1;
            self.clips.insert(position, clip);
        }
    }

    pub fn remove_clip(&mut self, index: usize) -> bool {
        if index < self.clips.len() {
            self.clips.remove(index);
            true
        } else {
            false
        }
    }

    pub fn get_clip(&self, index: usize) -> Option<&Clip> {
        self.clips.get(index)
    }

    pub fn get_clip_mut(&mut self, index: usize) -> Option<&mut Clip> {
        self.clips.get_mut(index)
    }

    pub fn clip_count(&self) -> usize {
        self.clips.len()
    }

    pub fn get_clips_in_range(&self, start: f64, end: f64) -> Vec<&Clip> {
        self.clips.iter()
            .filter(|c| c.start_time < end && c.get_end_time() > start)
            .collect()
    }

    pub fn set_mute(&mut self, muted: bool) {
        self.muted = muted;
    }

    pub fn set_solo(&mut self, solo: bool) {
        self.solo = solo;
    }

    pub fn get_duration(&self) -> f64 {
        self.clips.iter()
            .map(|c| c.get_end_time())
            .fold(0.0, f64::max)
    }
}

/// Multitrack audio editor
pub struct MultitrackEditor {
    pub project_name: String,
    pub sample_rate: u32,
    pub bit_depth: u32,
    pub channels: u32,
    pub tempo: f32,
    pub tracks: Vec<Track>,
    pub timeline_position: f64,
    pub zoom_level: f32,
    pub grid_enabled: bool,
    pub grid_size: f64,
}

impl MultitrackEditor {
    pub fn new(project_name: String, sample_rate: u32, channels: u32) -> Self {
        Self {
            project_name,
            sample_rate,
            bit_depth: 24,
            channels,
            tempo: 120.0,
            tracks: Vec::new(),
            timeline_position: 0.0,
            zoom_level: 1.0,
            grid_enabled: true,
            grid_size: 0.5,
        }
    }

    pub fn add_track(&mut self, track: Track) -> usize {
        let index = self.tracks.len();
        self.tracks.push(track);
        index
    }

    pub fn get_track(&self, index: usize) -> Option<&Track> {
        self.tracks.get(index)
    }

    pub fn get_track_mut(&mut self, index: usize) -> Option<&mut Track> {
        self.tracks.get_mut(index)
    }

    pub fn track_count(&self) -> usize {
        self.tracks.len()
    }

    pub fn remove_track(&mut self, index: usize) -> bool {
        if index < self.tracks.len() {
            self.tracks.remove(index);
            true
        } else {
            false
        }
    }

    pub fn set_tempo(&mut self, tempo: f32) {
        self.tempo = tempo.max(10.0).min(300.0);
    }

    pub fn set_zoom(&mut self, zoom: f32) {
        self.zoom_level = zoom.max(0.1).min(10.0);
    }

    pub fn get_project_duration(&self) -> f64 {
        self.tracks.iter()
            .map(|t| t.get_duration())
            .fold(0.0, f64::max)
    }

    pub fn get_all_clips(&self) -> Vec<&Clip> {
        self.tracks.iter()
            .flat_map(|t| &t.clips)
            .collect()
    }

    pub fn get_muted_tracks(&self) -> Vec<usize> {
        self.tracks.iter()
            .enumerate()
            .filter(|(_, t)| t.muted)
            .map(|(i, _)| i)
            .collect()
    }

    pub fn get_soloed_tracks(&self) -> Vec<usize> {
        self.tracks.iter()
            .enumerate()
            .filter(|(_, t)| t.solo)
            .map(|(i, _)| i)
            .collect()
    }

    pub fn has_clips(&self) -> bool {
        self.tracks.iter().any(|t| !t.clips.is_empty())
    }
}

impl Default for MultitrackEditor {
    fn default() -> Self {
        Self::new("Untitled".to_string(), 48000, 2)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_clip_creation() {
        let clip = Clip::new("clip1".to_string(), "Voice".to_string(), 48000, 2);
        assert_eq!(clip.name, "Voice");
        assert_eq!(clip.sample_rate, 48000);
        assert_eq!(clip.channels, 2);
        assert_eq!(clip.volume, 1.0);
    }

    #[test]
    fn test_clip_with_duration() {
        let clip = Clip::new("clip1".to_string(), "Music".to_string(), 48000, 2)
            .with_duration(5.0);
        assert_eq!(clip.duration, 5.0);
    }

    #[test]
    fn test_clip_with_start_time() {
        let clip = Clip::new("clip1".to_string(), "SFX".to_string(), 48000, 2)
            .with_start_time(2.5);
        assert_eq!(clip.start_time, 2.5);
    }

    #[test]
    fn test_clip_set_volume() {
        let mut clip = Clip::new("clip1".to_string(), "Audio".to_string(), 48000, 2);
        clip.set_volume(0.5);
        assert_eq!(clip.volume, 0.5);

        clip.set_volume(1.5);
        assert_eq!(clip.volume, 1.0);

        clip.set_volume(-0.5);
        assert_eq!(clip.volume, 0.0);
    }

    #[test]
    fn test_clip_set_pan() {
        let mut clip = Clip::new("clip1".to_string(), "Audio".to_string(), 48000, 2);
        clip.set_pan(-1.0);
        assert_eq!(clip.pan, -1.0);

        clip.set_pan(0.0);
        assert_eq!(clip.pan, 0.0);

        clip.set_pan(1.0);
        assert_eq!(clip.pan, 1.0);
    }

    #[test]
    fn test_clip_add_effect() {
        let mut clip = Clip::new("clip1".to_string(), "Audio".to_string(), 48000, 2);
        clip.add_effect(ClipEffect::Fade);
        assert!(clip.effects.contains(&ClipEffect::Fade));

        clip.add_effect(ClipEffect::Fade);
        assert_eq!(clip.effects.len(), 1);
    }

    #[test]
    fn test_clip_add_samples() {
        let mut clip = Clip::new("clip1".to_string(), "Audio".to_string(), 48000, 2);
        clip.add_samples(vec![0.1, 0.2, 0.3, 0.4]);
        assert_eq!(clip.data.len(), 4);
    }

    #[test]
    fn test_clip_apply_volume() {
        let mut clip = Clip::new("clip1".to_string(), "Audio".to_string(), 48000, 2);
        clip.add_samples(vec![1.0, 1.0, 1.0, 1.0]);
        clip.set_volume(0.5);
        clip.apply_volume();
        for sample in &clip.data {
            assert!((sample - 0.5).abs() < 0.001);
        }
    }

    #[test]
    fn test_clip_get_end_time() {
        let clip = Clip::new("clip1".to_string(), "Audio".to_string(), 48000, 2)
            .with_start_time(1.0)
            .with_duration(2.0);
        assert_eq!(clip.get_end_time(), 3.0);
    }

    #[test]
    fn test_clip_is_muted() {
        let mut clip = Clip::new("clip1".to_string(), "Audio".to_string(), 48000, 2);
        assert!(!clip.is_muted());

        clip.set_volume(0.0);
        assert!(clip.is_muted());
    }

    #[test]
    fn test_track_creation() {
        let track = Track::new("track1".to_string(), "Vocal".to_string());
        assert_eq!(track.name, "Vocal");
        assert!(track.visible);
        assert!(!track.locked);
        assert_eq!(track.clip_count(), 0);
    }

    #[test]
    fn test_track_add_clip() {
        let mut track = Track::new("track1".to_string(), "Music".to_string());
        let clip = Clip::new("clip1".to_string(), "Voice".to_string(), 48000, 2);
        track.add_clip(clip);
        assert_eq!(track.clip_count(), 1);
    }

    #[test]
    fn test_track_insert_clip() {
        let mut track = Track::new("track1".to_string(), "Audio".to_string());
        let clip1 = Clip::new("clip1".to_string(), "Voice1".to_string(), 48000, 2);
        let clip2 = Clip::new("clip2".to_string(), "Voice2".to_string(), 48000, 2);

        track.add_clip(clip1);
        track.insert_clip(clip2, 0);
        assert_eq!(track.clip_count(), 2);
    }

    #[test]
    fn test_track_remove_clip() {
        let mut track = Track::new("track1".to_string(), "Audio".to_string());
        let clip = Clip::new("clip1".to_string(), "Voice".to_string(), 48000, 2);
        track.add_clip(clip);
        assert!(track.remove_clip(0));
        assert_eq!(track.clip_count(), 0);
    }

    #[test]
    fn test_track_get_clip() {
        let mut track = Track::new("track1".to_string(), "Audio".to_string());
        let clip = Clip::new("clip1".to_string(), "Voice".to_string(), 48000, 2);
        track.add_clip(clip);
        assert!(track.get_clip(0).is_some());
    }

    #[test]
    fn test_track_set_mute() {
        let mut track = Track::new("track1".to_string(), "Audio".to_string());
        track.set_mute(true);
        assert!(track.muted);
    }

    #[test]
    fn test_track_set_solo() {
        let mut track = Track::new("track1".to_string(), "Audio".to_string());
        track.set_solo(true);
        assert!(track.solo);
    }

    #[test]
    fn test_multitrack_editor_creation() {
        let editor = MultitrackEditor::new("Project".to_string(), 48000, 2);
        assert_eq!(editor.sample_rate, 48000);
        assert_eq!(editor.channels, 2);
        assert_eq!(editor.tempo, 120.0);
    }

    #[test]
    fn test_multitrack_add_track() {
        let mut editor = MultitrackEditor::new("Project".to_string(), 48000, 2);
        let track = Track::new("track1".to_string(), "Vocal".to_string());
        editor.add_track(track);
        assert_eq!(editor.track_count(), 1);
    }

    #[test]
    fn test_multitrack_set_tempo() {
        let mut editor = MultitrackEditor::new("Project".to_string(), 48000, 2);
        editor.set_tempo(140.0);
        assert_eq!(editor.tempo, 140.0);

        editor.set_tempo(500.0);
        assert_eq!(editor.tempo, 300.0);
    }

    #[test]
    fn test_multitrack_set_zoom() {
        let mut editor = MultitrackEditor::new("Project".to_string(), 48000, 2);
        editor.set_zoom(2.0);
        assert_eq!(editor.zoom_level, 2.0);
    }

    #[test]
    fn test_multitrack_get_muted_tracks() {
        let mut editor = MultitrackEditor::new("Project".to_string(), 48000, 2);
        let mut track1 = Track::new("track1".to_string(), "Vocal".to_string());
        let mut track2 = Track::new("track2".to_string(), "Music".to_string());

        track1.set_mute(true);
        editor.add_track(track1);
        editor.add_track(track2);

        let muted = editor.get_muted_tracks();
        assert_eq!(muted.len(), 1);
    }

    #[test]
    fn test_multitrack_get_soloed_tracks() {
        let mut editor = MultitrackEditor::new("Project".to_string(), 48000, 2);
        let mut track1 = Track::new("track1".to_string(), "Vocal".to_string());

        track1.set_solo(true);
        editor.add_track(track1);

        let soloed = editor.get_soloed_tracks();
        assert_eq!(soloed.len(), 1);
    }

    #[test]
    fn test_multitrack_has_clips() {
        let mut editor = MultitrackEditor::new("Project".to_string(), 48000, 2);
        assert!(!editor.has_clips());

        let mut track = Track::new("track1".to_string(), "Vocal".to_string());
        let clip = Clip::new("clip1".to_string(), "Voice".to_string(), 48000, 2);
        track.add_clip(clip);
        editor.add_track(track);

        assert!(editor.has_clips());
    }
}
