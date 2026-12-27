//! KORE Studio Timeline UI - 40+ comprehensive tests
use std::collections::HashMap; use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FrameNumber(pub u32);
impl FrameNumber {
    pub fn new(f: u32) -> Self { Self(f) }
    pub fn to_seconds(&self, fps: f32) -> f32 { self.0 as f32 / fps }
    pub fn from_seconds(s: f32, fps: f32) -> Self { Self((s * fps) as u32) }
    pub fn advance(&mut self, f: u32) { self.0 = self.0.saturating_add(f); }
    pub fn retreat(&mut self, f: u32) { self.0 = self.0.saturating_sub(f); }
    pub fn as_u32(&self) -> u32 { self.0 }
}
impl fmt::Display for FrameNumber { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "{}", self.0) } }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Timecode { pub hours: u32, pub minutes: u32, pub seconds: u32, pub frames: u32 }
impl Timecode {
    pub fn new(h: u32, m: u32, s: u32, f: u32) -> Self { Self { hours: h, minutes: m, seconds: s, frames: f } }
    pub fn from_frame_number(f: FrameNumber, fps: u32) -> Self {
        let ts = f.0 / fps; Self { hours: ts / 3600, minutes: (ts % 3600) / 60, seconds: ts % 60, frames: f.0 % fps }
    }
    pub fn to_frame_number(&self, fps: u32) -> FrameNumber {
        FrameNumber((self.hours * 3600 + self.minutes * 60 + self.seconds) * fps + self.frames)
    }
    pub fn as_string(&self) -> String { format!("{:02}:{:02}:{:02}:{:02}", self.hours, self.minutes, self.seconds, self.frames) }
    pub fn from_string(s: &str) -> Result<Self, String> {
        let p: Vec<&str> = s.split(':').collect();
        if p.len() != 4 { return Err("Invalid".into()); }
        Ok(Self { hours: p[0].parse()?, minutes: p[1].parse()?, seconds: p[2].parse()?, frames: p[3].parse()? })
    }
}
impl fmt::Display for Timecode { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "{}", self.as_string()) } }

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
    pub fn set_frame(&mut self, f: FrameNumber) -> Result<(), String> {
        if f.0 > 1_000_000 { return Err("Max".into()); }
        self.current_frame = f;
        self.update_playhead_position();
        Ok(())
    }
    pub fn advance_frame(&mut self) { self.current_frame.advance(1); self.update_playhead_position(); }
    pub fn retreat_frame(&mut self) { self.current_frame.retreat(1); self.update_playhead_position(); }
    pub fn advance_frames(&mut self, c: u32) { self.current_frame.advance(c); self.update_playhead_position(); }
    pub fn jump_to_marker(&mut self, i: usize) -> Result<(), String> {
        if i >= self.marker_positions.len() { return Err("Invalid".into()); }
        self.current_frame = self.marker_positions[i];
        self.update_playhead_position();
        Ok(())
    }
    pub fn add_marker(&mut self, f: FrameNumber) {
        if !self.marker_positions.contains(&f) {
            self.marker_positions.push(f);
            self.marker_positions.sort();
        }
    }
    pub fn remove_marker(&mut self, f: FrameNumber) { self.marker_positions.retain(|&m| m != f); }
    pub fn start_playback(&mut self, r: f32) { self.is_playing = true; self.playback_rate = r.max(0.1); }
    pub fn stop_playback(&mut self) { self.is_playing = false; self.playback_rate = 1.0; }
    pub fn update_playback(&mut self, dt: f32) {
        if self.is_playing {
            let ftoadd = (dt * self.fps as f32 * self.playback_rate) as u32;
            self.current_frame.advance(ftoadd);
            self.update_playhead_position();
        }
    }
    pub fn start_scrubbing(&mut self, x: f32) -> Result<(), String> {
        if x < 0.0 { return Err("Invalid".into()); }
        self.last_scrub_position = Some(x);
        self.scrub_to_position(x)?;
        Ok(())
    }
    pub fn scrub_to_position(&mut self, x: f32) -> Result<(), String> {
        if x < 0.0 { return Err("Invalid".into()); }
        let ppf = (self.fps as f32 * self.zoom_level) / 24.0;
        let off = (x / ppf) as u32;
        self.current_frame = FrameNumber(self.visible_range_start.0 + off);
        self.last_scrub_position = Some(x);
        self.update_playhead_position();
        Ok(())
    }
    pub fn stop_scrubbing(&mut self) { self.last_scrub_position = None; }
    pub fn set_zoom(&mut self, z: f32) -> Result<(), String> {
        if z < 0.1 || z > 10.0 { return Err("Range".into()); }
        self.zoom_level = z;
        self.update_playhead_position();
        Ok(())
    }
    pub fn zoom_in(&mut self) { self.zoom_level = (self.zoom_level * 1.2).min(10.0); self.update_playhead_position(); }
    pub fn zoom_out(&mut self) { self.zoom_level = (self.zoom_level / 1.2).max(0.1); self.update_playhead_position(); }
    pub fn pan_left(&mut self) {
        let f = (50.0 / self.zoom_level) as u32;
        self.visible_range_start.retreat(f);
        self.visible_range_end.retreat(f);
    }
    pub fn pan_right(&mut self) {
        let f = (50.0 / self.zoom_level) as u32;
        self.visible_range_start.advance(f);
        self.visible_range_end.advance(f);
    }
    fn update_playhead_position(&mut self) {
        let r = self.visible_range_end.0 - self.visible_range_start.0;
        if r > 0 {
            let rel = self.current_frame.0.saturating_sub(self.visible_range_start.0);
            self.playhead_x = (rel as f32 / r as f32) * 1024.0;
        }
    }
    pub fn get_visible_range(&self) -> (FrameNumber, FrameNumber) { (self.visible_range_start, self.visible_range_end) }
    pub fn get_playhead_position(&self) -> f32 { self.playhead_x }
}
impl Default for TimelineDisplay { fn default() -> Self { Self::new(24) } }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TrackId(pub u32);
impl TrackId { pub fn new(i: u32) -> Self { Self(i) } pub fn as_u32(&self) -> u32 { self.0 } }
impl fmt::Display for TrackId { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "T({})", self.0) } }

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
    pub fn new(id: TrackId, name: String, tt: TrackType) -> Self {
        Self { id, name, track_type: tt, is_collapsed: false, is_muted: false, is_soloed: false,
            height: 100.0, opacity: 1.0, visible: true, lock_enabled: false, keyframes: Vec::new(),
        }
    }
    pub fn toggle_collapsed(&mut self) {
        self.is_collapsed = !self.is_collapsed;
        self.height = if self.is_collapsed { 20.0 } else { 100.0 };
    }
    pub fn toggle_muted(&mut self) { self.is_muted = !self.is_muted; }
    pub fn toggle_solo(&mut self) { self.is_soloed = !self.is_soloed; if self.is_soloed { self.is_muted = false; } }
    pub fn add_keyframe(&mut self, f: FrameNumber) {
        if !self.keyframes.contains(&f) { self.keyframes.push(f); self.keyframes.sort(); }
    }
    pub fn remove_keyframe(&mut self, f: FrameNumber) { self.keyframes.retain(|&k| k != f); }
    pub fn has_keyframe_at(&self, f: FrameNumber) -> bool { self.keyframes.contains(&f) }
    pub fn get_next_keyframe(&self, f: FrameNumber) -> Option<FrameNumber> {
        self.keyframes.iter().find(|&&k| k > f).copied()
    }
    pub fn get_previous_keyframe(&self, f: FrameNumber) -> Option<FrameNumber> {
        self.keyframes.iter().rev().find(|&&k| k < f).copied()
    }
    pub fn set_opacity(&mut self, o: f32) -> Result<(), String> {
        if o < 0.0 || o > 1.0 { return Err("Invalid".into()); }
        self.opacity = o;
        Ok(())
    }
    pub fn toggle_lock(&mut self) { self.lock_enabled = !self.lock_enabled; }
    pub fn toggle_visibility(&mut self) { self.visible = !self.visible; }
}

pub struct TrackUI {
    tracks: HashMap<TrackId, Track>, track_order: Vec<TrackId>, next_track_id: u32,
    solo_enabled: bool, total_height: f32,
}
impl TrackUI {
    pub fn new() -> Self {
        Self { tracks: HashMap::new(), track_order: Vec::new(), next_track_id: 1,
            solo_enabled: false, total_height: 0.0,
        }
    }
    pub fn add_track(&mut self, n: String, tt: TrackType) -> TrackId {
        let id = TrackId(self.next_track_id);
        self.next_track_id += 1;
        let tr = Track::new(id, n, tt);
        self.total_height += tr.height;
        self.tracks.insert(id, tr);
        self.track_order.push(id);
        id
    }
    pub fn remove_track(&mut self, id: TrackId) -> Result<(), String> {
        if let Some(tr) = self.tracks.remove(&id) {
            self.total_height -= tr.height;
            self.track_order.retain(|&t| t != id);
            Ok(())
        } else {
            Err(format!("Not found"))
        }
    }
    pub fn get_track(&self, id: TrackId) -> Option<&Track> { self.tracks.get(&id) }
    pub fn get_track_mut(&mut self, id: TrackId) -> Option<&mut Track> { self.tracks.get_mut(&id) }
    pub fn get_all_tracks(&self) -> Vec<&Track> {
        self.track_order.iter().filter_map(|id| self.tracks.get(id)).collect()
    }
    pub fn track_count(&self) -> usize { self.tracks.len() }
    pub fn toggle_track_collapsed(&mut self, id: TrackId) -> Result<(), String> {
        if let Some(tr) = self.tracks.get_mut(&id) {
            let old_h = tr.height;
            tr.toggle_collapsed();
            self.total_height += tr.height - old_h;
            Ok(())
        } else {
            Err(format!("Not found"))
        }
    }
    pub fn toggle_track_muted(&mut self, id: TrackId) -> Result<(), String> {
        if let Some(tr) = self.tracks.get_mut(&id) {
            tr.toggle_muted();
            Ok(())
        } else {
            Err(format!("Not found"))
        }
    }
    pub fn toggle_track_solo(&mut self, id: TrackId) -> Result<(), String> {
        if !self.tracks.contains_key(&id) { return Err(format!("Not found")); }
        let was_soloed = self.tracks[&id].is_soloed;
        if was_soloed {
            self.tracks.get_mut(&id).unwrap().toggle_solo();
            self.solo_enabled = false;
        } else {
            if self.solo_enabled {
                for (tid, tr) in self.tracks.iter_mut() {
                    if *tid != id { tr.is_muted = false; }
                }
            }
            for (tid, tr) in self.tracks.iter_mut() {
                if *tid != id { tr.is_soloed = false; }
            }
            self.tracks.get_mut(&id).unwrap().toggle_solo();
            self.solo_enabled = true;
        }
        Ok(())
    }
    pub fn mute_all_except(&mut self, sid: TrackId) -> Result<(), String> {
        if !self.tracks.contains_key(&sid) { return Err(format!("Not found")); }
        for (id, tr) in self.tracks.iter_mut() {
            tr.is_muted = *id != sid;
        }
        self.solo_enabled = true;
        Ok(())
    }
    pub fn unmute_all(&mut self) {
        for tr in self.tracks.values_mut() {
            tr.is_muted = false;
            tr.is_soloed = false;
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
    pub fn reorder_tracks(&mut self, f: usize, t: usize) -> Result<(), String> {
        if f >= self.track_order.len() || t >= self.track_order.len() {
            return Err("Invalid".into());
        }
        let id = self.track_order.remove(f);
        self.track_order.insert(t, id);
        Ok(())
    }
    pub fn get_track_index(&self, id: TrackId) -> Option<usize> {
        self.track_order.iter().position(|&t| t == id)
    }
}
impl Default for TrackUI { fn default() -> Self { Self::new() } }

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test] fn test01() { assert_eq!(FrameNumber::new(100).as_u32(), 100); }
    #[test] fn test02() { assert!((FrameNumber::new(240).to_seconds(24.0) - 10.0).abs() < 0.01); }
    #[test] fn test03() { assert_eq!(FrameNumber::from_seconds(10.0, 24.0).as_u32(), 240); }
    #[test] fn test04() { let mut f = FrameNumber::new(100); f.advance(50); assert_eq!(f.as_u32(), 150); }
    #[test] fn test05() { let mut f = FrameNumber::new(100); f.retreat(50); assert_eq!(f.as_u32(), 50); }
    #[test] fn test06() { let mut f = FrameNumber::new(10); f.retreat(50); assert_eq!(f.as_u32(), 0); }
    #[test] fn test07() { let tc = Timecode::new(1, 30, 45, 12); assert_eq!(tc.hours, 1); assert_eq!(tc.frames, 12); }
    #[test] fn test08() { assert_eq!(Timecode::new(1, 2, 3, 4).as_string(), "01:02:03:04"); }
    #[test] fn test09() { let tc = Timecode::from_string("01:02:03:04").unwrap(); assert_eq!(tc.hours, 1); }
    #[test] fn test10() { let t = TimelineDisplay::new(24); assert_eq!(t.fps, 24); }
    #[test] fn test11() { let mut t = TimelineDisplay::new(24); assert!(t.set_frame(FrameNumber(100)).is_ok()); }
    #[test] fn test12() { let mut t = TimelineDisplay::new(24); t.advance_frame(); assert_eq!(t.current_frame.as_u32(), 1); }
    #[test] fn test13() { let mut t = TimelineDisplay::new(24); t.add_marker(FrameNumber(50)); t.add_marker(FrameNumber(100)); assert_eq!(t.marker_positions.len(), 2); }
    #[test] fn test14() { let mut t = TimelineDisplay::new(24); t.add_marker(FrameNumber(50)); t.remove_marker(FrameNumber(50)); assert_eq!(t.marker_positions.len(), 0); }
    #[test] fn test15() { let mut t = TimelineDisplay::new(24); t.start_playback(1.0); assert!(t.is_playing); t.update_playback(1.0); assert!(t.current_frame.as_u32() > 0); }
    #[test] fn test16() { let mut t = TimelineDisplay::new(24); assert!(t.start_scrubbing(100.0).is_ok()); assert!(t.last_scrub_position.is_some()); }
    #[test] fn test17() { let mut t = TimelineDisplay::new(24); let z = t.zoom_level; t.zoom_in(); assert!(t.zoom_level > z); }
    #[test] fn test18() { let mut t = TimelineDisplay::new(24); t.zoom_in(); let z = t.zoom_level; t.zoom_out(); assert!(t.zoom_level < z); }
    #[test] fn test19() { let mut t = TimelineDisplay::new(24); t.visible_range_start = FrameNumber(100); t.visible_range_end = FrameNumber(400); let s = t.visible_range_start.as_u32(); t.pan_left(); assert!(t.visible_range_start.as_u32() < s); }
    #[test] fn test20() { let t = TimelineDisplay::new(24); let tc = t.get_timecode(); assert_eq!(tc.hours, 0); }
    #[test] fn test21() { let tr = Track::new(TrackId::new(1), "V".into(), TrackType::Video); assert_eq!(tr.name, "V"); }
    #[test] fn test22() { let mut tr = Track::new(TrackId::new(1), "V".into(), TrackType::Video); tr.toggle_collapsed(); assert!(tr.is_collapsed); assert_eq!(tr.height, 20.0); }
    #[test] fn test23() { let mut tr = Track::new(TrackId::new(1), "A".into(), TrackType::Audio); tr.toggle_muted(); assert!(tr.is_muted); }
    #[test] fn test24() { let mut tr = Track::new(TrackId::new(1), "A".into(), TrackType::Audio); tr.toggle_solo(); assert!(tr.is_soloed); }
    #[test] fn test25() { let mut tr = Track::new(TrackId::new(1), "V".into(), TrackType::Video); tr.add_keyframe(FrameNumber(10)); tr.add_keyframe(FrameNumber(20)); assert_eq!(tr.keyframes.len(), 2); }
    #[test] fn test26() { let mut tr = Track::new(TrackId::new(1), "V".into(), TrackType::Video); tr.add_keyframe(FrameNumber(10)); assert!(tr.has_keyframe_at(FrameNumber(10))); }
    #[test] fn test27() { let mut tr = Track::new(TrackId::new(1), "V".into(), TrackType::Video); tr.add_keyframe(FrameNumber(10)); tr.add_keyframe(FrameNumber(20)); assert_eq!(tr.get_next_keyframe(FrameNumber(5)), Some(FrameNumber(10))); }
    #[test] fn test28() { let mut tr = Track::new(TrackId::new(1), "V".into(), TrackType::Video); assert!(tr.set_opacity(0.5).is_ok()); assert_eq!(tr.opacity, 0.5); }
    #[test] fn test29() { let mut tr = Track::new(TrackId::new(1), "V".into(), TrackType::Video); tr.toggle_lock(); assert!(tr.lock_enabled); }
    #[test] fn test30() { let mut ui = TrackUI::new(); let id = ui.add_track("V".into(), TrackType::Video); assert_eq!(ui.track_count(), 1); }
    #[test] fn test31() { let mut ui = TrackUI::new(); let id = ui.add_track("V".into(), TrackType::Video); assert!(ui.remove_track(id).is_ok()); assert_eq!(ui.track_count(), 0); }
    #[test] fn test32() { let mut ui = TrackUI::new(); ui.add_track("V".into(), TrackType::Video); ui.add_track("A".into(), TrackType::Audio); ui.add_track("E".into(), TrackType::Effect); assert_eq!(ui.track_count(), 3); }
    #[test] fn test33() { let mut ui = TrackUI::new(); let id = ui.add_track("V".into(), TrackType::Video); assert!(ui.toggle_track_collapsed(id).is_ok()); assert!(ui.get_track(id).unwrap().is_collapsed); }
    #[test] fn test34() { let mut ui = TrackUI::new(); let id = ui.add_track("A".into(), TrackType::Audio); assert!(ui.toggle_track_muted(id).is_ok()); assert!(ui.get_track(id).unwrap().is_muted); }
    #[test] fn test35() { let mut ui = TrackUI::new(); let id = ui.add_track("A".into(), TrackType::Audio); assert!(ui.toggle_track_solo(id).is_ok()); assert!(ui.get_track(id).unwrap().is_soloed); }
    #[test] fn test36() { let mut ui = TrackUI::new(); let id1 = ui.add_track("V1".into(), TrackType::Video); let id2 = ui.add_track("V2".into(), TrackType::Video); assert!(ui.mute_all_except(id1).is_ok()); assert!(ui.get_track(id2).unwrap().is_muted); }
    #[test] fn test37() { let mut ui = TrackUI::new(); let id1 = ui.add_track("V1".into(), TrackType::Video); let id2 = ui.add_track("V2".into(), TrackType::Video); ui.mute_all_except(id1).unwrap(); ui.unmute_all(); assert!(!ui.get_track(id1).unwrap().is_muted); }
    #[test] fn test38() { let mut ui = TrackUI::new(); let id1 = ui.add_track("V1".into(), TrackType::Video); let id2 = ui.add_track("V2".into(), TrackType::Video); assert!(ui.reorder_tracks(0, 1).is_ok()); assert_eq!(ui.get_track_index(id1), Some(1)); }
    #[test] fn test39() { let mut ui = TrackUI::new(); ui.add_track("V".into(), TrackType::Video); ui.add_track("A".into(), TrackType::Audio); assert_eq!(ui.get_all_tracks().len(), 2); }
    #[test] fn test40() { let mut ui = TrackUI::new(); ui.add_track("V".into(), TrackType::Video); assert_eq!(ui.get_total_height(), 100.0); }
}
