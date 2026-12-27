//! Keyframe track management with insertion, deletion, and tangent control.
use crate::interpolation::{interpolate_value, InterpolationMode};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TangentMode { Linear, Smooth, Stepped }

#[derive(Debug, Clone, PartialEq)]
pub struct Keyframe {
    pub time: f32, pub value: f32, pub tangent_mode: TangentMode,
    pub in_tangent: f32, pub out_tangent: f32,
}

impl Keyframe {
    pub fn new(time: f32, value: f32, tangent_mode: TangentMode) -> Self {
        Self { time, value, tangent_mode, in_tangent: 0.0, out_tangent: 0.0 }
    }
}

#[derive(Debug, Clone)]
pub struct KeyframeTrack { keyframes: Vec<Keyframe> }

impl KeyframeTrack {
    pub fn new() -> Self { Self { keyframes: Vec::new() } }

    pub fn insert_keyframe(&mut self, time: f32, value: f32, tangent_mode: TangentMode) {
        let keyframe = Keyframe::new(time, value, tangent_mode);
        match self.keyframes.binary_search_by(|k| k.time.partial_cmp(&time).unwrap()) {
            Ok(idx) => { self.keyframes[idx] = keyframe; }
            Err(idx) => { self.keyframes.insert(idx, keyframe); }
        }
        self.update_tangents();
    }

    pub fn delete_keyframe(&mut self, index: usize) {
        if index < self.keyframes.len() {
            self.keyframes.remove(index);
            self.update_tangents();
        }
    }

    pub fn delete_keyframe_at_time(&mut self, time: f32, tolerance: f32) {
        if let Some(idx) = self.keyframes.iter().position(|k| (k.time - time).abs() < tolerance) {
            self.delete_keyframe(idx);
        }
    }

    pub fn keyframe_count(&self) -> usize { self.keyframes.len() }
    pub fn get_keyframe(&self, index: usize) -> Option<&Keyframe> { self.keyframes.get(index) }
    pub fn get_keyframe_mut(&mut self, index: usize) -> Option<&mut Keyframe> { self.keyframes.get_mut(index) }
    pub fn keyframes(&self) -> &[Keyframe] { &self.keyframes }

    fn find_bracketing_keyframes(&self, time: f32) -> Option<(usize, usize)> {
        if self.keyframes.is_empty() { return None; }
        match self.keyframes.binary_search_by(|k| k.time.partial_cmp(&time).unwrap()) {
            Ok(idx) => if idx > 0 { Some((idx - 1, idx)) } else { None }
            Err(idx) => if idx > 0 && idx < self.keyframes.len() { Some((idx - 1, idx)) } else { None }
        }
    }

    pub fn evaluate(&self, time: f32) -> f32 {
        if self.keyframes.is_empty() { return 0.0; }
        if time <= self.keyframes[0].time { return self.keyframes[0].value; }
        if time >= self.keyframes[self.keyframes.len() - 1].time { return self.keyframes[self.keyframes.len() - 1].value; }

        if let Some((idx0, idx1)) = self.find_bracketing_keyframes(time) {
            let k0 = &self.keyframes[idx0];
            let k1 = &self.keyframes[idx1];
            let mode = match k0.tangent_mode {
                TangentMode::Linear => InterpolationMode::Linear,
                TangentMode::Smooth => InterpolationMode::Smooth,
                TangentMode::Stepped => InterpolationMode::Stepped,
            };
            let local_t = (time - k0.time) / (k1.time - k0.time);
            interpolate_value(k0.value, k1.value, local_t, mode, k0.out_tangent, k1.in_tangent)
        } else {
            self.keyframes[0].value
        }
    }

    fn update_tangents(&mut self) {
        let len = self.keyframes.len();
        for i in 0..len {
            match self.keyframes[i].tangent_mode {
                TangentMode::Linear => {
                    if i > 0 && i < len - 1 {
                        let slope_in = (self.keyframes[i].value - self.keyframes[i-1].value) / (self.keyframes[i].time - self.keyframes[i-1].time);
                        let slope_out = (self.keyframes[i+1].value - self.keyframes[i].value) / (self.keyframes[i+1].time - self.keyframes[i].time);
                        self.keyframes[i].in_tangent = slope_in;
                        self.keyframes[i].out_tangent = slope_out;
                    }
                }
                TangentMode::Smooth => {
                    if i > 0 && i < len - 1 {
                        let slope_in = (self.keyframes[i].value - self.keyframes[i-1].value) / (self.keyframes[i].time - self.keyframes[i-1].time);
                        let slope_out = (self.keyframes[i+1].value - self.keyframes[i].value) / (self.keyframes[i+1].time - self.keyframes[i].time);
                        let avg = (slope_in + slope_out) * 0.5;
                        self.keyframes[i].in_tangent = avg;
                        self.keyframes[i].out_tangent = avg;
                    }
                }
                TangentMode::Stepped => {
                    self.keyframes[i].in_tangent = 0.0;
                    self.keyframes[i].out_tangent = 0.0;
                }
            }
        }
    }

    pub fn set_tangent_mode(&mut self, index: usize, mode: TangentMode) {
        if index < self.keyframes.len() {
            self.keyframes[index].tangent_mode = mode;
            self.update_tangents();
        }
    }

    pub fn set_tangents(&mut self, index: usize, in_tangent: f32, out_tangent: f32) {
        if index < self.keyframes.len() {
            self.keyframes[index].in_tangent = in_tangent;
            self.keyframes[index].out_tangent = out_tangent;
        }
    }

    pub fn clear(&mut self) { self.keyframes.clear(); }

    pub fn time_range(&self) -> Option<(f32, f32)> {
        if self.keyframes.is_empty() { None } else {
            Some((self.keyframes[0].time, self.keyframes[self.keyframes.len()-1].time))
        }
    }

    pub fn value_range(&self) -> Option<(f32, f32)> {
        if self.keyframes.is_empty() { None } else {
            let mut min = f32::INFINITY; let mut max = f32::NEG_INFINITY;
            for k in &self.keyframes { min = min.min(k.value); max = max.max(k.value); }
            Some((min, max))
        }
    }
}

impl Default for KeyframeTrack { fn default() -> Self { Self::new() } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn test_new_empty() { assert_eq!(KeyframeTrack::new().keyframe_count(), 0); }
    #[test] fn test_insert_single() { let mut t = KeyframeTrack::new(); t.insert_keyframe(0.0, 50.0, TangentMode::Linear); assert_eq!(t.keyframe_count(), 1); }
    #[test] fn test_insert_multiple() { let mut t = KeyframeTrack::new(); t.insert_keyframe(0.0, 0.0, TangentMode::Linear); t.insert_keyframe(10.0, 100.0, TangentMode::Linear); assert_eq!(t.keyframe_count(), 2); }
    #[test] fn test_insert_sorted() { let mut t = KeyframeTrack::new(); t.insert_keyframe(10.0, 100.0, TangentMode::Linear); t.insert_keyframe(0.0, 0.0, TangentMode::Linear); assert_eq!(t.get_keyframe(0).unwrap().time, 0.0); }
    #[test] fn test_replace() { let mut t = KeyframeTrack::new(); t.insert_keyframe(0.0, 50.0, TangentMode::Linear); t.insert_keyframe(0.0, 75.0, TangentMode::Linear); assert_eq!(t.keyframe_count(), 1); assert_eq!(t.get_keyframe(0).unwrap().value, 75.0); }
    #[test] fn test_delete() { let mut t = KeyframeTrack::new(); t.insert_keyframe(0.0, 0.0, TangentMode::Linear); t.insert_keyframe(10.0, 100.0, TangentMode::Linear); t.delete_keyframe(0); assert_eq!(t.keyframe_count(), 1); }
    #[test] fn test_delete_at_time() { let mut t = KeyframeTrack::new(); t.insert_keyframe(0.0, 0.0, TangentMode::Linear); t.insert_keyframe(10.0, 100.0, TangentMode::Linear); t.delete_keyframe_at_time(10.0, 0.1); assert_eq!(t.keyframe_count(), 1); }
    #[test] fn test_eval_before() { let mut t = KeyframeTrack::new(); t.insert_keyframe(10.0, 50.0, TangentMode::Linear); assert_eq!(t.evaluate(5.0), 50.0); }
    #[test] fn test_eval_after() { let mut t = KeyframeTrack::new(); t.insert_keyframe(0.0, 50.0, TangentMode::Linear); assert_eq!(t.evaluate(100.0), 50.0); }
    #[test] fn test_eval_exact() { let mut t = KeyframeTrack::new(); t.insert_keyframe(0.0, 0.0, TangentMode::Linear); t.insert_keyframe(10.0, 100.0, TangentMode::Linear); assert_eq!(t.evaluate(0.0), 0.0); assert_eq!(t.evaluate(10.0), 100.0); }
    #[test] fn test_linear() { let mut t = KeyframeTrack::new(); t.insert_keyframe(0.0, 0.0, TangentMode::Linear); t.insert_keyframe(10.0, 100.0, TangentMode::Linear); assert!((t.evaluate(5.0) - 50.0).abs() < 0.01); }
    #[test] fn test_smooth() { let mut t = KeyframeTrack::new(); t.insert_keyframe(0.0, 0.0, TangentMode::Smooth); t.insert_keyframe(10.0, 100.0, TangentMode::Smooth); assert!(t.evaluate(5.0) > 40.0 && t.evaluate(5.0) < 60.0); }
    #[test] fn test_stepped() { let mut t = KeyframeTrack::new(); t.insert_keyframe(0.0, 0.0, TangentMode::Stepped); t.insert_keyframe(10.0, 100.0, TangentMode::Stepped); assert_eq!(t.evaluate(5.0), 0.0); }
    #[test] fn test_set_mode() { let mut t = KeyframeTrack::new(); t.insert_keyframe(0.0, 0.0, TangentMode::Linear); t.set_tangent_mode(0, TangentMode::Smooth); assert_eq!(t.get_keyframe(0).unwrap().tangent_mode, TangentMode::Smooth); }
    #[test] fn test_set_tangents() { let mut t = KeyframeTrack::new(); t.insert_keyframe(0.0, 0.0, TangentMode::Linear); t.set_tangents(0, 1.5, 2.5); assert_eq!(t.get_keyframe(0).unwrap().in_tangent, 1.5); }
    #[test] fn test_clear() { let mut t = KeyframeTrack::new(); t.insert_keyframe(0.0, 0.0, TangentMode::Linear); t.clear(); assert_eq!(t.keyframe_count(), 0); }
    #[test] fn test_time_range() { let mut t = KeyframeTrack::new(); t.insert_keyframe(5.0, 50.0, TangentMode::Linear); t.insert_keyframe(15.0, 100.0, TangentMode::Linear); let (min, max) = t.time_range().unwrap(); assert_eq!(min, 5.0); assert_eq!(max, 15.0); }
    #[test] fn test_value_range() { let mut t = KeyframeTrack::new(); t.insert_keyframe(0.0, 25.0, TangentMode::Linear); t.insert_keyframe(10.0, 150.0, TangentMode::Linear); let (min, max) = t.value_range().unwrap(); assert_eq!(min, 25.0); assert_eq!(max, 150.0); }
    #[test] fn test_negative_times() { let mut t = KeyframeTrack::new(); t.insert_keyframe(-10.0, 0.0, TangentMode::Linear); t.insert_keyframe(0.0, 50.0, TangentMode::Linear); assert_eq!(t.evaluate(-10.0), 0.0); }
    #[test] fn test_duplicate_times() { let mut t = KeyframeTrack::new(); t.insert_keyframe(0.0, 50.0, TangentMode::Linear); t.insert_keyframe(0.0, 150.0, TangentMode::Linear); assert_eq!(t.keyframe_count(), 1); }
    #[test] fn test_subframe_accuracy() { let mut t = KeyframeTrack::new(); t.insert_keyframe(0.0, 0.0, TangentMode::Linear); t.insert_keyframe(1.0, 10.0, TangentMode::Linear); let v1 = t.evaluate(0.1); let v2 = t.evaluate(0.2); assert!(v1 > 0.0); assert!(v2 > v1); }
}
