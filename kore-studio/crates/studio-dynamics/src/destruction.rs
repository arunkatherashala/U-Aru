//! Destruction and fracture caching for reproducible playback.

use glam::{Quat, Vec3};
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
pub struct DestructionFrame {
    pub time: f32,
    pub fragments: Vec<(Vec3, Quat)>,
}

#[derive(Debug)]
pub struct DestructionCache {
    frames: BTreeMap<u32, DestructionFrame>,
    max_frames: usize,
    frame_time: f32,
}

impl DestructionCache {
    pub fn new(frame_time: f32, max_frames: usize) -> Self {
        Self { frames: BTreeMap::new(), max_frames, frame_time }
    }

    pub fn cache_frame(&mut self, time: f32, fragments: Vec<(Vec3, Quat)>) {
        let frame_idx = (time / self.frame_time).round() as u32;
        self.frames.insert(frame_idx, DestructionFrame { time, fragments });
        if self.frames.len() > self.max_frames {
            if let Some(&first_key) = self.frames.keys().next() { self.frames.remove(&first_key); }
        }
    }

    pub fn get_frame(&self, time: f32) -> Option<&DestructionFrame> {
        let frame_idx = (time / self.frame_time).round() as u32;
        self.frames.get(&frame_idx)
    }

    pub fn interpolate_frame(&self, time: f32) -> Option<DestructionFrame> {
        let frame_idx = (time / self.frame_time).round() as u32;
        if let Some(frame) = self.frames.get(&frame_idx) { return Some(frame.clone()); }
        let frame_time_precise = time / self.frame_time;
        let frame_floor = frame_time_precise.floor() as u32;
        let frame_ceil = frame_floor + 1;
        let t = frame_time_precise.fract();
        let frame_a = self.frames.get(&frame_floor)?;
        let frame_b = self.frames.get(&frame_ceil)?;
        let fragments = frame_a.fragments.iter()
            .zip(frame_b.fragments.iter())
            .map(|((pos_a, rot_a), (pos_b, rot_b))| {
                let pos = pos_a.lerp(*pos_b, t);
                let rot = rot_a.lerp(*rot_b, t).normalize();
                (pos, rot)
            })
            .collect();
        Some(DestructionFrame { time, fragments })
    }

    pub fn roundtrip(&self, original_frame: &DestructionFrame) -> bool {
        self.cache_frame(original_frame.time, original_frame.fragments.clone());
        if let Some(cached) = self.get_frame(original_frame.time) {
            original_frame.fragments.iter()
                .zip(cached.fragments.iter())
                .all(|((pos_a, rot_a), (pos_b, rot_b))| {
                    pos_a.distance(*pos_b) < 1e-6 && rot_a.dot(*rot_b).abs() > 0.9999
                })
        } else {
            false
        }
    }

    pub fn stats(&self) -> (usize, f32, f32) {
        (self.frames.len(), 0.0, (self.frames.len() * std::mem::size_of::<DestructionFrame>()) as f32 / 1_000_000.0)
    }

    pub fn clear(&mut self) { self.frames.clear(); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn destruction_cache_roundtrip() {
        let mut cache = DestructionCache::new(1.0 / 60.0, 100);
        let orig = DestructionFrame { time: 1.0, fragments: vec![(Vec3::new(1.0, 2.0, 3.0), Quat::IDENTITY)] };
        cache.cache_frame(1.0, orig.fragments.clone());
        let retr = cache.get_frame(1.0).unwrap();
        assert_eq!(retr.time, 1.0);
    }
}
