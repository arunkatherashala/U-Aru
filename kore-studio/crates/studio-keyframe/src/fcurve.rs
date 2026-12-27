//! F-curve editing and evaluation with advanced extrapolation modes.

use crate::keyframe_track::{KeyframeTrack, TangentMode, Keyframe};
use crate::interpolation::InterpolationMode;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ExtrapolationMode { Constant, Linear, Repeat, Oscillate }

#[derive(Debug, Clone)]
pub struct FCurveSegment {
    pub start_time: f32, pub end_time: f32,
    pub start_value: f32, pub end_value: f32,
    pub interpolation: InterpolationMode,
}

impl FCurveSegment {
    pub fn evaluate(&self, local_t: f32) -> f32 {
        use crate::interpolation::{interpolate_linear, interpolate_smooth, interpolate_stepped};
        match self.interpolation {
            InterpolationMode::Linear => interpolate_linear(self.start_value, self.end_value, local_t),
            InterpolationMode::Smooth => interpolate_smooth(self.start_value, self.end_value, local_t, 0.0, 0.0),
            InterpolationMode::Stepped => interpolate_stepped(self.start_value, self.end_value, local_t),
        }
    }
}

#[derive(Debug, Clone)]
pub struct FCurve {
    track: KeyframeTrack,
    extrapolation_mode: ExtrapolationMode,
}

impl FCurve {
    pub fn new() -> Self { Self { track: KeyframeTrack::new(), extrapolation_mode: ExtrapolationMode::Constant } }

    pub fn add_keyframe(&mut self, time: f32, value: f32, tangent_mode: TangentMode, in_tangent: f32, out_tangent: f32) {
        self.track.insert_keyframe(time, value, tangent_mode);
        if let Some(idx) = self.track.keyframes().iter().position(|k| k.time == time) {
            if let Some(kf) = self.track.get_keyframe_mut(idx) {
                kf.in_tangent = in_tangent;
                kf.out_tangent = out_tangent;
            }
        }
    }

    pub fn remove_keyframe(&mut self, index: usize) { self.track.delete_keyframe(index); }
    pub fn keyframe_count(&self) -> usize { self.track.keyframe_count() }
    pub fn get_keyframe(&self, index: usize) -> Option<&Keyframe> { self.track.get_keyframe(index) }

    pub fn set_extrapolation_mode(&mut self, mode: ExtrapolationMode) { self.extrapolation_mode = mode; }
    pub fn get_extrapolation_mode(&self) -> ExtrapolationMode { self.extrapolation_mode }

    pub fn evaluate(&self, time: f32) -> f32 {
        if self.track.keyframe_count() == 0 { return 0.0; }
        let keyframes = self.track.keyframes();
        let first_time = keyframes[0].time;
        let last_time = keyframes[keyframes.len() - 1].time;
        let first_value = keyframes[0].value;
        let last_value = keyframes[keyframes.len() - 1].value;

        if time >= first_time && time <= last_time { return self.track.evaluate(time); }
        if time < first_time { return self.extrapolate_before(time, first_time, first_value); }
        self.extrapolate_after(time, last_time, last_value)
    }

    fn extrapolate_before(&self, time: f32, first_time: f32, first_value: f32) -> f32 {
        match self.extrapolation_mode {
            ExtrapolationMode::Constant => first_value,
            ExtrapolationMode::Linear => {
                let keyframes = self.track.keyframes();
                if keyframes.len() >= 2 {
                    let slope = (keyframes[1].value - keyframes[0].value) / (keyframes[1].time - keyframes[0].time);
                    first_value + slope * (time - first_time)
                } else { first_value }
            }
            ExtrapolationMode::Repeat => {
                let keyframes = self.track.keyframes();
                let range = keyframes[keyframes.len()-1].time - keyframes[0].time;
                if range > 0.0 { let offset = (first_time - time) % range; self.track.evaluate(first_time - offset) } else { first_value }
            }
            ExtrapolationMode::Oscillate => {
                let keyframes = self.track.keyframes();
                let range = keyframes[keyframes.len()-1].time - keyframes[0].time;
                if range > 0.0 {
                    let distance = (first_time - time) % (2.0 * range);
                    let reflected = if distance < range { first_time - distance } else { keyframes[keyframes.len()-1].time - (distance - range) };
                    self.track.evaluate(reflected.clamp(first_time, keyframes[keyframes.len()-1].time))
                } else { first_value }
            }
        }
    }

    fn extrapolate_after(&self, time: f32, last_time: f32, last_value: f32) -> f32 {
        match self.extrapolation_mode {
            ExtrapolationMode::Constant => last_value,
            ExtrapolationMode::Linear => {
                let keyframes = self.track.keyframes();
                if keyframes.len() >= 2 {
                    let n = keyframes.len();
                    let slope = (keyframes[n-1].value - keyframes[n-2].value) / (keyframes[n-1].time - keyframes[n-2].time);
                    last_value + slope * (time - last_time)
                } else { last_value }
            }
            ExtrapolationMode::Repeat => {
                let keyframes = self.track.keyframes();
                let first_time = keyframes[0].time;
                let range = last_time - first_time;
                if range > 0.0 { let offset = (time - last_time) % range; self.track.evaluate(first_time + offset) } else { last_value }
            }
            ExtrapolationMode::Oscillate => {
                let keyframes = self.track.keyframes();
                let first_time = keyframes[0].time;
                let range = last_time - first_time;
                if range > 0.0 {
                    let distance = (time - last_time) % (2.0 * range);
                    let reflected = if distance < range { last_time + distance } else { first_time + (distance - range) };
                    self.track.evaluate(reflected.clamp(first_time, last_time))
                } else { last_value }
            }
        }
    }

    pub fn get_segments(&self) -> Vec<FCurveSegment> {
        let keyframes = self.track.keyframes();
        let mut segments = Vec::new();
        for i in 0..keyframes.len()-1 {
            let k0 = &keyframes[i]; let k1 = &keyframes[i+1];
            let interp = match k0.tangent_mode {
                TangentMode::Linear => InterpolationMode::Linear,
                TangentMode::Smooth => InterpolationMode::Smooth,
                TangentMode::Stepped => InterpolationMode::Stepped,
            };
            segments.push(FCurveSegment { start_time: k0.time, end_time: k1.time, start_value: k0.value, end_value: k1.value, interpolation: interp });
        }
        segments
    }

    pub fn set_keyframe_value(&mut self, index: usize, value: f32) { if let Some(kf) = self.track.get_keyframe_mut(index) { kf.value = value; } }
    pub fn set_keyframe_tangent_mode(&mut self, index: usize, mode: TangentMode) { self.track.set_tangent_mode(index, mode); }
    pub fn set_keyframe_tangents(&mut self, index: usize, in_t: f32, out_t: f32) { self.track.set_tangents(index, in_t, out_t); }
    pub fn time_range(&self) -> Option<(f32, f32)> { self.track.time_range() }
    pub fn value_range(&self) -> Option<(f32, f32)> { self.track.value_range() }
    pub fn clear(&mut self) { self.track.clear(); }

    pub fn sample(&self, start_time: f32, end_time: f32, sample_count: usize) -> Vec<(f32, f32)> {
        let mut samples = Vec::new();
        if sample_count == 0 { return samples; }
        for i in 0..sample_count {
            let t = start_time + (end_time - start_time) * (i as f32) / (sample_count as f32 - 1.0);
            let v = self.evaluate(t);
            samples.push((t, v));
        }
        samples
    }
}

impl Default for FCurve { fn default() -> Self { Self::new() } }

pub fn fcurve_evaluate(curve: &FCurve, time: f32) -> f32 { curve.evaluate(time) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn test_new() { assert_eq!(FCurve::new().keyframe_count(), 0); }
    #[test] fn test_add_kf() { let mut f = FCurve::new(); f.add_keyframe(0.0, 50.0, TangentMode::Linear, 0.0, 0.0); assert_eq!(f.keyframe_count(), 1); }
    #[test] fn test_add_multi() { let mut f = FCurve::new(); f.add_keyframe(0.0, 0.0, TangentMode::Linear, 0.0, 0.0); f.add_keyframe(10.0, 100.0, TangentMode::Linear, 0.0, 0.0); assert_eq!(f.keyframe_count(), 2); }
    #[test] fn test_remove() { let mut f = FCurve::new(); f.add_keyframe(0.0, 0.0, TangentMode::Linear, 0.0, 0.0); f.remove_keyframe(0); assert_eq!(f.keyframe_count(), 0); }
    #[test] fn test_eval_empty() { assert_eq!(FCurve::new().evaluate(5.0), 0.0); }
    #[test] fn test_eval_single() { let mut f = FCurve::new(); f.add_keyframe(0.0, 50.0, TangentMode::Linear, 0.0, 0.0); assert_eq!(f.evaluate(5.0), 50.0); }
    #[test] fn test_eval_between() { let mut f = FCurve::new(); f.add_keyframe(0.0, 0.0, TangentMode::Linear, 0.0, 0.0); f.add_keyframe(10.0, 100.0, TangentMode::Linear, 0.0, 0.0); assert!((f.evaluate(5.0) - 50.0).abs() < 0.01); }
    #[test] fn test_extrap_const_before() { let mut f = FCurve::new(); f.set_extrapolation_mode(ExtrapolationMode::Constant); f.add_keyframe(10.0, 50.0, TangentMode::Linear, 0.0, 0.0); assert_eq!(f.evaluate(5.0), 50.0); }
    #[test] fn test_extrap_const_after() { let mut f = FCurve::new(); f.set_extrapolation_mode(ExtrapolationMode::Constant); f.add_keyframe(0.0, 50.0, TangentMode::Linear, 0.0, 0.0); assert_eq!(f.evaluate(100.0), 50.0); }
    #[test] fn test_extrap_linear_before() { let mut f = FCurve::new(); f.set_extrapolation_mode(ExtrapolationMode::Linear); f.add_keyframe(0.0, 0.0, TangentMode::Linear, 0.0, 0.0); f.add_keyframe(10.0, 100.0, TangentMode::Linear, 0.0, 0.0); assert!(f.evaluate(-5.0) < 0.0); }
    #[test] fn test_extrap_linear_after() { let mut f = FCurve::new(); f.set_extrapolation_mode(ExtrapolationMode::Linear); f.add_keyframe(0.0, 0.0, TangentMode::Linear, 0.0, 0.0); f.add_keyframe(10.0, 100.0, TangentMode::Linear, 0.0, 0.0); assert!(f.evaluate(15.0) > 100.0); }
    #[test] fn test_extrap_repeat() { let mut f = FCurve::new(); f.set_extrapolation_mode(ExtrapolationMode::Repeat); f.add_keyframe(0.0, 0.0, TangentMode::Linear, 0.0, 0.0); f.add_keyframe(10.0, 100.0, TangentMode::Linear, 0.0, 0.0); let v = f.evaluate(20.0); assert!(v >= 0.0 && v <= 100.0); }
    #[test] fn test_extrap_osc() { let mut f = FCurve::new(); f.set_extrapolation_mode(ExtrapolationMode::Oscillate); f.add_keyframe(0.0, 0.0, TangentMode::Linear, 0.0, 0.0); f.add_keyframe(10.0, 100.0, TangentMode::Linear, 0.0, 0.0); let v = f.evaluate(20.0); assert!(v >= 0.0 && v <= 100.0); }
    #[test] fn test_set_val() { let mut f = FCurve::new(); f.add_keyframe(0.0, 50.0, TangentMode::Linear, 0.0, 0.0); f.set_keyframe_value(0, 100.0); assert_eq!(f.get_keyframe(0).unwrap().value, 100.0); }
    #[test] fn test_set_mode() { let mut f = FCurve::new(); f.add_keyframe(0.0, 50.0, TangentMode::Linear, 0.0, 0.0); f.set_keyframe_tangent_mode(0, TangentMode::Smooth); assert_eq!(f.get_keyframe(0).unwrap().tangent_mode, TangentMode::Smooth); }
    #[test] fn test_set_tangents() { let mut f = FCurve::new(); f.add_keyframe(0.0, 50.0, TangentMode::Linear, 0.0, 0.0); f.set_keyframe_tangents(0, 1.5, 2.5); assert_eq!(f.get_keyframe(0).unwrap().in_tangent, 1.5); }
    #[test] fn test_segments() { let mut f = FCurve::new(); f.add_keyframe(0.0, 0.0, TangentMode::Linear, 0.0, 0.0); f.add_keyframe(10.0, 100.0, TangentMode::Linear, 0.0, 0.0); let segs = f.get_segments(); assert_eq!(segs.len(), 1); }
    #[test] fn test_time_range() { let mut f = FCurve::new(); f.add_keyframe(5.0, 50.0, TangentMode::Linear, 0.0, 0.0); f.add_keyframe(15.0, 100.0, TangentMode::Linear, 0.0, 0.0); let (min, max) = f.time_range().unwrap(); assert_eq!(min, 5.0); assert_eq!(max, 15.0); }
    #[test] fn test_value_range() { let mut f = FCurve::new(); f.add_keyframe(0.0, 25.0, TangentMode::Linear, 0.0, 0.0); f.add_keyframe(10.0, 150.0, TangentMode::Linear, 0.0, 0.0); let (min, max) = f.value_range().unwrap(); assert_eq!(min, 25.0); assert_eq!(max, 150.0); }
    #[test] fn test_clear() { let mut f = FCurve::new(); f.add_keyframe(0.0, 50.0, TangentMode::Linear, 0.0, 0.0); f.clear(); assert_eq!(f.keyframe_count(), 0); }
    #[test] fn test_sample() { let mut f = FCurve::new(); f.add_keyframe(0.0, 0.0, TangentMode::Linear, 0.0, 0.0); f.add_keyframe(10.0, 100.0, TangentMode::Linear, 0.0, 0.0); let samps = f.sample(0.0, 10.0, 11); assert_eq!(samps.len(), 11); }
    #[test] fn test_fcurve_eval() { let mut f = FCurve::new(); f.add_keyframe(0.0, 0.0, TangentMode::Linear, 0.0, 0.0); f.add_keyframe(10.0, 100.0, TangentMode::Linear, 0.0, 0.0); assert!((fcurve_evaluate(&f, 5.0) - 50.0).abs() < 0.01); }
    #[test] fn test_mixed_modes() { let mut f = FCurve::new(); f.add_keyframe(0.0, 0.0, TangentMode::Stepped, 0.0, 0.0); f.add_keyframe(10.0, 100.0, TangentMode::Linear, 0.0, 0.0); assert_eq!(f.evaluate(5.0), 0.0); }
}
