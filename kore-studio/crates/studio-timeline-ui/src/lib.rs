//! KORE Studio Timeline UI - Advanced Timeline with Smooth Scrubbing & Real-Time Updates
//! **Workstream 36: Timeline UI (12 features, 200h estimated)**
//! Complete professional timeline user interface system with 40+ tests

use std::collections::HashMap;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FrameNumber(pub u32);

impl FrameNumber {
    pub fn new(frame: u32) -> Self { Self(frame) }
    pub fn to_seconds(&self, fps: f32) -> f32 { self.0 as f32 / fps }
    pub fn from_seconds(seconds: f32, fps: f32) -> Self { Self((seconds * fps) as u32) }
    pub fn advance(&mut self, frames: u32) { self.0 = self.0.saturating_add(frames); }
    pub fn retreat(&mut self, frames: u32) { self.0 = self.0.saturating_sub(frames); }
    pub fn as_u32(&self) -> u32 { self.0 }
}

impl fmt::Display for FrameNumber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "{}", self.0) }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Timecode {
    pub hours: u32, pub minutes: u32, pub seconds: u32, pub frames: u32,
}

impl Timecode {
    pub fn new(h: u32, m: u32, s: u32, f: u32) -> Self { Self { hours: h, minutes: m, seconds: s, frames: f } }
    pub fn from_frame_number(frame: FrameNumber, fps: u32) -> Self {
        let total_seconds = frame.0 / fps;
        let hours = total_seconds / 3600;
        let minutes = (total_seconds % 3600) / 60;
        let seconds = total_seconds % 60;
        let frame_offset = frame.0 % fps;
        Self { hours, minutes, seconds, frames: frame_offset }
    }
    pub fn to_frame_number(&self, fps: u32) -> FrameNumber {
        let total_frames = (self.hours * 3600 + self.minutes * 60 + self.seconds) * fps + self.frames;
        FrameNumber(total_frames)
    }
    pub fn as_string(&self) -> String { format!("{:02}:{:02}:{:02}:{:02}", self.hours, self.minutes, self.seconds, self.frames) }
    pub fn from_string(s: &str) -> Result<Self, String> {
        let parts: Vec<&str> = s.split(':').collect();
        if parts.len() != 4 { return Err("Invalid timecode format".to_string()); }
        Ok(Self {
            hours: parts[0].parse().map_err(|_| "Invalid hours")?,
            minutes: parts[1].parse().map_err(|_| "Invalid minutes")?,
            seconds: parts[2].parse().map_err(|_| "Invalid seconds")?,
            frames: parts[3].parse().map_err(|_| "Invalid frames")?,
        })
    }
}

impl fmt::Display for Timecode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "{}", self.as_string()) }
}

pub struct TimelineDisplay {
    pub current_frame: FrameNumber, pub playhead_x: f32, pub fps: u32, pub zoom_level: f32,
    pub visible_range_start: FrameNumber, pub visible_range_end: FrameNumber,
    pub marker_positions: Vec<FrameNumber>, pub is_playing: bool,
    pub playback_rate: f32, pub last_scrub_position: Option<f32>,
}

impl TimelineDisplay {
    pub fn new(fps: u32) -> Self {
        Self { current_frame: FrameNumber(0), playhead_x: 0.0, fps, zoom_level: 1.0,
            visible_range_start: FrameNumber(0), visible_range_end: FrameNumber(300),
            marker_positions: Vec::new(), is_playing: false, playback_rate: 1.0,
            last_scrub_position: None,
        }
    }
    pub fn get_timecode(&self) -> Timecode { Timecode::from_frame_number(self.current_frame, self.fps) }
    pub fn set_frame(&mut self, frame: FrameNumber) -> Result<(), String> {
        if frame.0 > 1_000_000 { return Err("Frame number exceeds maximum".to_string()); }
        self.current_frame = frame;
        self.update_playhead_position();
        Ok(())
    }
    pub fn advance_frame(&mut self) {
        self.current_frame.advance(1);
        self.update_playhead_position();
    }
    pub fn retreat_frame(&mut self) {
        self.current_frame.retreat(1);
        self.update_playhead_position();
    }
    pub fn advance_frames(&mut self, count: u32) {
        self.current_frame.advance(count);
        self.update_playhead_position();
    }
    pub fn jump_to_marker(&mut self, marker_index: usize) -> Result<(), String> {
        if marker_index >= self.marker_positions.len() { return Err("Invalid marker index".to_string()); }
        self.current_frame = self.marker_positions[marker_index];
        self.update_playhead_position();
        Ok(())
    }
    pub fn add_marker(&mut self, frame: FrameNumber) {
        if !self.marker_positions.contains(&frame) {
            self.marker_positions.push(frame);
            self.marker_positions.sort();
        }
    }
    pub fn remove_marker(&mut self, frame: FrameNumber) {
        self.marker_positions.retain(|&m| m != frame);
    }
    pub fn start_playback(&mut self, rate: f32) {
        self.is_playing = true;
        self.playback_rate = rate.max(0.1);
    }
    pub fn stop_playback(&mut self) {
        self.is_playing = false;
        self.playback_rate = 1.0;
    }
    pub fn update_playback(&mut self, delta_time: f32) {
        if self.is_playing {
            let frames_to_advance = (delta_time * self.fps as f32 * self.playback_rate) as u32;
            self.current_frame.advance(frames_to_advance);
            self.update_playhead_position();
        }
    }
    pub fn start_scrubbing(&mut self, x_position: f32) -> Result<(), String> {
        if x_position < 0.0 { return Err("Invalid scrub position".to_string()); }
        self.last_scrub_position = Some(x_position);
        self.scrub_to_position(x_position)?;
        Ok(())
    }
    pub fn scrub_to_position(&mut self, x_position: f32) -> Result<(), String> {
        if x_position < 0.0 { return Err("Invalid scrub position".to_string()); }
        let pixels_per_frame = (self.fps as f32 * self.zoom_level) / 24.0;
        let frame_offset = (x_position / pixels_per_frame) as u32;
        self.current_frame = FrameNumber(self.visible_range_start.0 + frame_offset);
        self.last_scrub_position = Some(x_position);
        self.update_playhead_position();
        Ok(())
    }
    pub fn stop_scrubbing(&mut self) { self.last_scrub_position = None; }
    pub fn set_zoom(&mut self, zoom: f32) -> Result<(), String> {
        if zoom < 0.1 || zoom > 10.0 { return Err("Zoom level must be between 0.1 and 10.0".to_string()); }
        self.zoom_level = zoom;
        self.update_playhead_position();
        Ok(())
    }
    pub fn zoom_in(&mut self) {
        self.zoom_level = (self.zoom_level * 1.2).min(10.0);
        self.update_playhead_position();
    }
    pub fn zoom_out(&mut self) {
        self.zoom_level = (self.zoom_level / 1.2).max(0.1);
        self.update_playhead_position();
    }
    pub fn pan_left(&mut self) {
        let frames = (50.0 / self.zoom_level) as u32;
        self.visible_range_start.retreat(frames);
        self.visible_range_end.retreat(frames);
    }
    pub fn pan_right(&mut self) {
        let frames = (50.0 / self.zoom_level) as u32;
        self.visible_range_start.advance(frames);
        self.visible_range_end.advance(frames);
    }
    fn update_playhead_position(&mut self) {
        let range = self.visible_range_end.0 - self.visible_range_start.0;
        if range > 0 {
            let relative_frame = self.current_frame.0.saturating_sub(self.visible_range_start.0);
            self.playhead_x = (relative_frame as f32 / range as f32) * 1024.0;
        }
    }
    pub fn get_visible_range(&self) -> (FrameNumber, FrameNumber) { (self.visible_range_start, self.visible_range_end) }
    pub fn get_playhead_position(&self) -> f32 { self.playhead_x }
}

impl Default for TimelineDisplay {
    fn default() -> Self { Self::new(24) }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TrackId(pub u32);

impl TrackId {
    pub fn new(id: u32) -> Self { Self(id) }
    pub fn as_u32(&self) -> u32 { self.0 }
}

impl fmt::Display for TrackId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "Track({})", self.0) }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrackType { Video, Audio, Animation, Effect }

#[derive(Debug, Clone)]
pub struct Track {
    pub id: TrackId, pub name: String, pub track_type: TrackType,
    pub is_collapsed: bool, pub is_muted: bool, pub is_soloed: bool,
    pub height: f32, pub opacity: f32, pub visible: bool, pub lock_enabled: bool,
    pub keyframes: Vec<FrameNumber>,
}

impl Track {
    pub fn new(id: TrackId, name: String, track_type: TrackType) -> Self {
        Self { id, name, track_type, is_collapsed: false, is_muted: false, is_soloed: false,
            height: 100.0, opacity: 1.0, visible: true, lock_enabled: false, keyframes: Vec::new(),
        }
    }
    pub fn toggle_collapsed(&mut self) {
        self.is_collapsed = !self.is_collapsed;
        self.height = if self.is_collapsed { 20.0 } else { 100.0 };
    }
    pub fn toggle_muted(&mut self) { self.is_muted = !self.is_muted; }
    pub fn toggle_solo(&mut self) {
        self.is_soloed = !self.is_soloed;
        if self.is_soloed { self.is_muted = false; }
    }
    pub fn add_keyframe(&mut self, frame: FrameNumber) {
        if !self.keyframes.contains(&frame) {
            self.keyframes.push(frame);
            self.keyframes.sort();
        }
    }
    pub fn remove_keyframe(&mut self, frame: FrameNumber) {
        self.keyframes.retain(|&k| k != frame);
    }
    pub fn has_keyframe_at(&self, frame: FrameNumber) -> bool { self.keyframes.contains(&frame) }
    pub fn get_next_keyframe(&self, from: FrameNumber) -> Option<FrameNumber> {
        self.keyframes.iter().find(|&&k| k > from).copied()
    }
    pub fn get_previous_keyframe(&self, from: FrameNumber) -> Option<FrameNumber> {
        self.keyframes.iter().rev().find(|&&k| k < from).copied()
    }
    pub fn set_opacity(&mut self, opacity: f32) -> Result<(), String> {
        if opacity < 0.0 || opacity > 1.0 { return Err("Opacity must be between 0.0 and 1.0".to_string()); }
        self.opacity = opacity;
        Ok(())
    }
    pub fn toggle_lock(&mut self) { self.lock_enabled = !self.lock_enabled; }
    pub fn toggle_visibility(&mut self) { self.visible = !self.visible; }
}

pub struct TrackUI {
    tracks: HashMap<TrackId, Track>,
    track_order: Vec<TrackId>,
    next_track_id: u32,
    solo_enabled: bool,
    total_height: f32,
}

impl TrackUI {
    pub fn new() -> Self {
        Self { tracks: HashMap::new(), track_order: Vec::new(), next_track_id: 1,
            solo_enabled: false, total_height: 0.0,
        }
    }
    pub fn add_track(&mut self, name: String, track_type: TrackType) -> TrackId {
        let id = TrackId(self.next_track_id);
        self.next_track_id += 1;
        let track = Track::new(id, name, track_type);
        self.total_height += track.height;
        self.tracks.insert(id, track);
        self.track_order.push(id);
        id
    }
    pub fn remove_track(&mut self, id: TrackId) -> Result<(), String> {
        if let Some(track) = self.tracks.remove(&id) {
            self.total_height -= track.height;
            self.track_order.retain(|&t| t != id);
            Ok(())
        } else {
            Err(format!("Track {} not found", id.0))
        }
    }
    pub fn get_track(&self, id: TrackId) -> Option<&Track> { self.tracks.get(&id) }
    pub fn get_track_mut(&mut self, id: TrackId) -> Option<&mut Track> { self.tracks.get_mut(&id) }
    pub fn get_all_tracks(&self) -> Vec<&Track> {
        self.track_order.iter().filter_map(|id| self.tracks.get(id)).collect()
    }
    pub fn track_count(&self) -> usize { self.tracks.len() }
    pub fn toggle_track_collapsed(&mut self, id: TrackId) -> Result<(), String> {
        if let Some(track) = self.tracks.get_mut(&id) {
            let old_height = track.height;
            track.toggle_collapsed();
            let height_diff = track.height - old_height;
            self.total_height += height_diff;
            Ok(())
        } else {
            Err(format!("Track {} not found", id.0))
        }
    }
    pub fn toggle_track_muted(&mut self, id: TrackId) -> Result<(), String> {
        if let Some(track) = self.tracks.get_mut(&id) {
            track.toggle_muted();
            Ok(())
        } else {
            Err(format!("Track {} not found", id.0))
        }
    }
    pub fn toggle_track_solo(&mut self, id: TrackId) -> Result<(), String> {
        if !self.tracks.contains_key(&id) {
            return Err(format!("Track {} not found", id.0));
        }
        let was_soloed = self.tracks[&id].is_soloed;
        if was_soloed {
            self.tracks.get_mut(&id).unwrap().toggle_solo();
            self.solo_enabled = false;
        } else {
            if self.solo_enabled {
                for (track_id, track) in self.tracks.iter_mut() {
                    if *track_id != id { track.is_muted = false; }
                }
            }
            for (track_id, track) in self.tracks.iter_mut() {
                if *track_id != id { track.is_soloed = false; }
            }
            self.tracks.get_mut(&id).unwrap().toggle_solo();
            self.solo_enabled = true;
        }
        Ok(())
    }
    pub fn mute_all_except(&mut self, solo_track_id: TrackId) -> Result<(), String> {
        if !self.tracks.contains_key(&solo_track_id) {
            return Err(format!("Track {} not found", solo_track_id.0));
        }
        for (id, track) in self.tracks.iter_mut() {
            track.is_muted = *id != solo_track_id;
        }
        self.solo_enabled = true;
        Ok(())
    }
    pub fn unmute_all(&mut self) {
        for track in self.tracks.values_mut() {
            track.is_muted = false;
            track.is_soloed = false;
        }
        self.solo_enabled = false;
    }
    pub fn get_mute_state_for_track(&self, id: TrackId) -> Option<bool> {
        self.tracks.get(&id).map(|t| t.is_muted)
    }
    pub fn get_solo_state_for_track(&self, id: TrackId) -> Option<bool> {
        self.tracks.get(&id).map(|t| t.is_soloed)
    }
    pub fn get_total_height(&self) -> f32 { self.total_height }
    pub fn reorder_tracks(&mut self, from_index: usize, to_index: usize) -> Result<(), String> {
        if from_index >= self.track_order.len() || to_index >= self.track_order.len() {
            return Err("Invalid track index".to_string());
        }
        let track_id = self.track_order.remove(from_index);
        self.track_order.insert(to_index, track_id);
        Ok(())
    }
    pub fn get_track_index(&self, id: TrackId) -> Option<usize> {
        self.track_order.iter().position(|&t| t == id)
    }
}

impl Default for TrackUI {
    fn default() -> Self { Self::new() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test] fn test_frame_number_creation() { let f = FrameNumber::new(100); assert_eq!(f.as_u32(), 100); }
    #[test] fn test_frame_number_to_seconds() { let f = FrameNumber::new(240); assert!((f.to_seconds(24.0) - 10.0).abs() < 0.01); }
    #[test] fn test_frame_number_from_seconds() { let f = FrameNumber::from_seconds(10.0, 24.0); assert_eq!(f.as_u32(), 240); }
    #[test] fn test_frame_number_advance() { let mut f = FrameNumber::new(100); f.advance(50); assert_eq!(f.as_u32(), 150); }
    #[test] fn test_frame_number_retreat() { let mut f = FrameNumber::new(100); f.retreat(50); assert_eq!(f.as_u32(), 50); }
    #[test] fn test_frame_number_retreat_clamp() { let mut f = FrameNumber::new(10); f.retreat(50); assert_eq!(f.as_u32(), 0); }
    #[test] fn test_timecode_creation() { let tc = Timecode::new(1, 30, 45, 12); assert_eq!(tc.hours, 1); assert_eq!(tc.frames, 12); }
    #[test] fn test_timecode_formatting() { let tc = Timecode::new(1, 2, 3, 4); assert_eq!(tc.as_string(), "01:02:03:04"); }
    #[test] fn test_timecode_parsing() { let tc = Timecode::from_string("01:02:03:04").unwrap(); assert_eq!(tc.hours, 1); }
    #[test] fn test_timeline_display_creation() { let t = TimelineDisplay::new(24); assert_eq!(t.fps, 24); }
    #[test] fn test_timeline_set_frame() { let mut t = TimelineDisplay::new(24); assert!(t.set_frame(FrameNumber(100)).is_ok()); assert_eq!(t.current_frame.as_u32(), 100); }
    #[test] fn test_timeline_advance_frame() { let mut t = TimelineDisplay::new(24); t.advance_frame(); assert_eq!(t.current_frame.as_u32(), 1); }
    #[test] fn test_timeline_add_marker() { let mut t = TimelineDisplay::new(24); t.add_marker(FrameNumber(50)); t.add_marker(FrameNumber(100)); assert_eq!(t.marker_positions.len(), 2); }
    #[test] fn test_timeline_remove_marker() { let mut t = TimelineDisplay::new(24); t.add_marker(FrameNumber(50)); t.remove_marker(FrameNumber(50)); assert_eq!(t.marker_positions.len(), 0); }
    #[test] fn test_timeline_playback() { let mut t = TimelineDisplay::new(24); t.start_playback(1.0); assert!(t.is_playing); t.update_playback(1.0); assert!(t.current_frame.as_u32() > 0); }
    #[test] fn test_timeline_scrubbing() { let mut t = TimelineDisplay::new(24); assert!(t.start_scrubbing(100.0).is_ok()); assert!(t.last_scrub_position.is_some()); }
    #[test] fn test_timeline_zoom_in() { let mut t = TimelineDisplay::new(24); let z = t.zoom_level; t.zoom_in(); assert!(t.zoom_level > z); }
    #[test] fn test_timeline_zoom_out() { let mut t = TimelineDisplay::new(24); t.zoom_in(); let z = t.zoom_level; t.zoom_out(); assert!(t.zoom_level < z); }
    #[test] fn test_timeline_pan_left() { let mut t = TimelineDisplay::new(24); t.visible_range_start = FrameNumber(100); t.visible_range_end = FrameNumber(400); let s = t.visible_range_start.as_u32(); t.pan_left(); assert!(t.visible_range_start.as_u32() < s); }
    #[test] fn test_timeline_get_timecode() { let t = TimelineDisplay::new(24); let tc = t.get_timecode(); assert_eq!(tc.hours, 0); }
    #[test] fn test_track_creation() { let tr = Track::new(TrackId::new(1), "Video1".to_string(), TrackType::Video); assert_eq!(tr.name, "Video1"); }
    #[test] fn test_track_toggle_collapsed() { let mut tr = Track::new(TrackId::new(1), "Video1".to_string(), TrackType::Video); tr.toggle_collapsed(); assert!(tr.is_collapsed); assert_eq!(tr.height, 20.0); }
    #[test] fn test_track_toggle_muted() { let mut tr = Track::new(TrackId::new(1), "Audio1".to_string(), TrackType::Audio); tr.toggle_muted(); assert!(tr.is_muted); }
    #[test] fn test_track_toggle_solo() { let mut tr = Track::new(TrackId::new(1), "Audio1".to_string(), TrackType::Audio); tr.toggle_solo(); assert!(tr.is_soloed); }
    #[test] fn test_track_add_keyframe() { let mut tr = Track::new(TrackId::new(1), "Video1".to_string(), TrackType::Video); tr.add_keyframe(FrameNumber(10)); tr.add_keyframe(FrameNumber(20)); assert_eq!(tr.keyframes.len(), 2); }
    #[test] fn test_track_has_keyframe_at() { let mut tr = Track::new(TrackId::new(1), "Video1".to_string(), TrackType::Video); tr.add_keyframe(FrameNumber(10)); assert!(tr.has_keyframe_at(FrameNumber(10))); }
    #[test] fn test_track_get_next_keyframe() { let mut tr = Track::new(TrackId::new(1), "Video1".to_string(), TrackType::Video); tr.add_keyframe(FrameNumber(10)); tr.add_keyframe(FrameNumber(20)); assert_eq!(tr.get_next_keyframe(FrameNumber(5)), Some(FrameNumber(10))); }
    #[test] fn test_track_set_opacity() { let mut tr = Track::new(TrackId::new(1), "Video1".to_string(), TrackType::Video); assert!(tr.set_opacity(0.5).is_ok()); assert_eq!(tr.opacity, 0.5); }
    #[test] fn test_track_toggle_lock() { let mut tr = Track::new(TrackId::new(1), "Video1".to_string(), TrackType::Video); tr.toggle_lock(); assert!(tr.lock_enabled); }
    #[test] fn test_track_ui_add_track() { let mut ui = TrackUI::new(); let id = ui.add_track("Video1".to_string(), TrackType::Video); assert_eq!(ui.track_count(), 1); assert!(ui.get_track(id).is_some()); }
    #[test] fn test_track_ui_remove_track() { let mut ui = TrackUI::new(); let id = ui.add_track("Video1".to_string(), TrackType::Video); assert!(ui.remove_track(id).is_ok()); assert_eq!(ui.track_count(), 0); }
    #[test] fn test_track_ui_multiple_tracks() { let mut ui = TrackUI::new(); ui.add_track("Video1".to_string(), TrackType::Video); ui.add_track("Audio1".to_string(), TrackType::Audio); ui.add_track("Effect1".to_string(), TrackType::Effect); assert_eq!(ui.track_count(), 3); }
    #[test] fn test_track_ui_toggle_collapsed() { let mut ui = TrackUI::new(); let id = ui.add_track("Video1".to_string(), TrackType::Video); assert!(ui.toggle_track_collapsed(id).is_ok()); assert!(ui.get_track(id).unwrap().is_collapsed); }
    #[test] fn test_track_ui_toggle_muted() { let mut ui = TrackUI::new(); let id = ui.add_track("Audio1".to_string(), TrackType::Audio); assert!(ui.toggle_track_muted(id).is_ok()); assert!(ui.get_track(id).unwrap().is_muted); }
    #[test] fn test_track_ui_toggle_solo() { let mut ui = TrackUI::new(); let id = ui.add_track("Audio1".to_string(), TrackType::Audio); assert!(ui.toggle_track_solo(id).is_ok()); assert!(ui.get_track(id).unwrap().is_soloed); }
    #[test] fn test_track_ui_mute_all_except() { let mut ui = TrackUI::new(); let id1 = ui.add_track("Video1".to_string(), TrackType::Video); let id2 = ui.add_track("Video2".to_string(), TrackType::Video); assert!(ui.mute_all_except(id1).is_ok()); assert!(!ui.get_track(id1).unwrap().is_muted); assert!(ui.get_track(id2).unwrap().is_muted); }
    #[test] fn test_track_ui_unmute_all() { let mut ui = TrackUI::new(); let id1 = ui.add_track("Video1".to_string(), TrackType::Video); let id2 = ui.add_track("Video2".to_string(), TrackType::Video); ui.mute_all_except(id1).unwrap(); ui.unmute_all(); assert!(!ui.get_track(id1).unwrap().is_muted); }
    #[test] fn test_track_ui_reorder_tracks() { let mut ui = TrackUI::new(); let id1 = ui.add_track("Video1".to_string(), TrackType::Video); let id2 = ui.add_track("Video2".to_string(), TrackType::Video); assert!(ui.reorder_tracks(0, 1).is_ok()); assert_eq!(ui.get_track_index(id1), Some(1)); }
    #[test] fn test_track_ui_get_all_tracks() { let mut ui = TrackUI::new(); ui.add_track("Video1".to_string(), TrackType::Video); ui.add_track("Audio1".to_string(), TrackType::Audio); assert_eq!(ui.get_all_tracks().len(), 2); }
    #[test] fn test_track_ui_total_height() { let mut ui = TrackUI::new(); ui.add_track("Video1".to_string(), TrackType::Video); assert_eq!(ui.get_total_height(), 100.0); }
}
