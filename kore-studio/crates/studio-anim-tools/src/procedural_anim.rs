//! Procedural animation: Walk cycles and gestures.
use std::f32::consts::PI;

// Re-use Vec3 from motion_paths module to maintain consistency
use crate::motion_paths::Vec3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quat {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub w: f32,
}

impl Quat {
    pub const IDENTITY: Self = Quat {
        x: 0.0,
        y: 0.0,
        z: 0.0,
        w: 1.0,
    };

    pub fn from_axis_angle(axis: Vec3, angle: f32) -> Self {
        let half_angle = angle / 2.0;
        let sin_half = half_angle.sin();
        let axis = axis.normalize_or_zero();

        Quat {
            x: axis.x * sin_half,
            y: axis.y * sin_half,
            z: axis.z * sin_half,
            w: half_angle.cos(),
        }
    }

    pub fn slerp(&self, other: Quat, t: f32) -> Quat {
        let mut dot = self.x * other.x + self.y * other.y + self.z * other.z + self.w * other.w;
        let mut other = other;

        if dot < 0.0 {
            other = Quat {
                x: -other.x,
                y: -other.y,
                z: -other.z,
                w: -other.w,
            };
            dot = -dot;
        }

        dot = dot.clamp(-1.0, 1.0);
        let theta = dot.acos();
        let sin_theta = theta.sin();

        if sin_theta.abs() < 1e-6 {
            // Linear interpolation for very small angles
            return Quat {
                x: self.x + (other.x - self.x) * t,
                y: self.y + (other.y - self.y) * t,
                z: self.z + (other.z - self.z) * t,
                w: self.w + (other.w - self.w) * t,
            };
        }

        let w1 = ((1.0 - t) * theta).sin() / sin_theta;
        let w2 = (t * theta).sin() / sin_theta;

        Quat {
            x: w1 * self.x + w2 * other.x,
            y: w1 * self.y + w2 * other.y,
            z: w1 * self.z + w2 * other.z,
            w: w1 * self.w + w2 * other.w,
        }
    }
}

#[derive(Clone, Debug)]
pub struct WalkCycleParams {
    pub stride_length: f32,
    pub speed: f32,
    pub stride_height: f32,
}

impl Default for WalkCycleParams {
    fn default() -> Self {
        WalkCycleParams {
            stride_length: 1.0,
            speed: 1.0,
            stride_height: 0.1,
        }
    }
}

#[derive(Clone, Debug)]
pub struct ProcKeyframe {
    pub position: Vec3,
    pub rotation: Quat,
    pub time: f32,
}

impl ProcKeyframe {
    pub fn new(position: Vec3, rotation: Quat, time: f32) -> Self {
        ProcKeyframe { position, rotation, time }
    }
}

pub struct ProcWalkCycle {
    cycle_length: f32,
    left_foot_keys: Vec<ProcKeyframe>,
    right_foot_keys: Vec<ProcKeyframe>,
}

impl ProcWalkCycle {
    pub fn new(params: WalkCycleParams) -> Self {
        let cycle_length = params.stride_length / (params.speed + 1e-6);
        
        let left_foot_keys = vec![
            ProcKeyframe::new(Vec3::new(-params.stride_length / 2.0, 0.0, 0.0), Quat::IDENTITY, 0.0),
            ProcKeyframe::new(Vec3::new(0.0, params.stride_height, 0.0), Quat::IDENTITY, cycle_length * 0.25),
            ProcKeyframe::new(Vec3::new(params.stride_length / 2.0, 0.0, 0.0), Quat::IDENTITY, cycle_length * 0.5),
        ];

        let right_foot_keys = vec![
            ProcKeyframe::new(Vec3::new(params.stride_length / 2.0, 0.0, 0.0), Quat::IDENTITY, 0.0),
            ProcKeyframe::new(Vec3::new(0.0, params.stride_height, 0.0), Quat::IDENTITY, cycle_length * 0.25),
            ProcKeyframe::new(Vec3::new(-params.stride_length / 2.0, 0.0, 0.0), Quat::IDENTITY, cycle_length * 0.5),
        ];

        ProcWalkCycle {
            cycle_length,
            left_foot_keys,
            right_foot_keys,
        }
    }

    pub fn get_cycle_length(&self) -> f32 {
        self.cycle_length
    }

    pub fn evaluate_left_foot(&self, time: f32) -> ProcKeyframe {
        self.interpolate(&self.left_foot_keys, time)
    }

    pub fn evaluate_right_foot(&self, time: f32) -> ProcKeyframe {
        self.interpolate(&self.right_foot_keys, time)
    }

    fn interpolate(&self, keyframes: &[ProcKeyframe], time: f32) -> ProcKeyframe {
        if keyframes.is_empty() {
            return ProcKeyframe::new(Vec3::ZERO, Quat::IDENTITY, time);
        }

        let cycle_time = time % (self.cycle_length + 1e-6);

        for i in 0..keyframes.len() - 1 {
            if cycle_time >= keyframes[i].time && cycle_time <= keyframes[i + 1].time {
                let k0 = &keyframes[i];
                let k1 = &keyframes[i + 1];

                let t = if (k1.time - k0.time).abs() > 1e-6 {
                    (cycle_time - k0.time) / (k1.time - k0.time)
                } else {
                    0.0
                };

                let pos = k0.position.lerp(k1.position, t);
                let rot = k0.rotation.slerp(k1.rotation, t);

                return ProcKeyframe::new(pos, rot, time);
            }
        }

        keyframes[keyframes.len() - 1].clone()
    }
}

pub struct GestureSynthesizer {
    base_duration: f32,
    intensity: f32,
}

impl GestureSynthesizer {
    pub fn new(base_duration: f32) -> Self {
        GestureSynthesizer {
            base_duration,
            intensity: 1.0,
        }
    }

    pub fn set_intensity(&mut self, intensity: f32) {
        self.intensity = intensity.clamp(0.0, 1.0);
    }

    pub fn generate_wave(&self, time: f32) -> (Vec3, Quat) {
        let t = time / self.base_duration;
        let cycle = (t * PI * 2.0).sin();
        let position = Vec3::new(0.0, 0.3 * cycle * self.intensity, 0.0);
        let angle = (t * PI * 4.0).sin() * 0.3 * self.intensity;
        let rotation = Quat::from_axis_angle(Vec3::X, angle);
        (position, rotation)
    }

    pub fn generate_nod(&self, time: f32) -> (Vec3, Quat) {
        let t = (time / self.base_duration).min(1.0);
        let nod = (t * PI).sin();
        let angle = nod * 0.3 * self.intensity;
        let rotation = Quat::from_axis_angle(Vec3::X, angle);
        (Vec3::ZERO, rotation)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_walk_params_default() {
        let p = WalkCycleParams::default();
        assert_eq!(p.stride_length, 1.0);
        assert_eq!(p.speed, 1.0);
    }

    #[test]
    fn test_create_keyframe() {
        let kf = ProcKeyframe::new(Vec3::X, Quat::IDENTITY, 0.5);
        assert_eq!(kf.position, Vec3::X);
    }

    #[test]
    fn test_walk_cycle() {
        let p = WalkCycleParams::default();
        let w = ProcWalkCycle::new(p);
        assert!(w.get_cycle_length() > 0.0);
    }

    #[test]
    fn test_left_foot_eval() {
        let p = WalkCycleParams::default();
        let w = ProcWalkCycle::new(p);
        let kf = w.evaluate_left_foot(0.0);
        assert_eq!(kf.time, 0.0);
    }

    #[test]
    fn test_right_foot_eval() {
        let p = WalkCycleParams::default();
        let w = ProcWalkCycle::new(p);
        let kf = w.evaluate_right_foot(0.0);
        assert_eq!(kf.time, 0.0);
    }

    #[test]
    fn test_walk_timing() {
        let mut p = WalkCycleParams::default();
        p.speed = 2.0;
        let w = ProcWalkCycle::new(p);
        assert!(w.get_cycle_length() < 1.0);
    }

    #[test]
    fn test_gesture_synth() {
        let g = GestureSynthesizer::new(1.0);
        let (pos, _rot) = g.generate_wave(0.0);
        assert!(pos.length() >= 0.0);
    }

    #[test]
    fn test_wave_oscillates() {
        let g = GestureSynthesizer::new(1.0);
        let (p1, _) = g.generate_wave(0.0);
        let (p2, _) = g.generate_wave(0.5);
        assert_ne!(p1.y, p2.y);
    }

    #[test]
    fn test_nod_gesture() {
        let g = GestureSynthesizer::new(1.0);
        let (pos, rot) = g.generate_nod(0.0);
        assert_eq!(pos, Vec3::ZERO);
        assert_eq!(rot, Quat::IDENTITY);
    }

    #[test]
    fn test_deterministic_walk() {
        let p = WalkCycleParams::default();
        let w = ProcWalkCycle::new(p);
        let f1 = w.evaluate_left_foot(0.5);
        let f2 = w.evaluate_left_foot(0.5);
        assert_eq!(f1.position, f2.position);
    }

    #[test]
    fn test_intensity_effect() {
        let mut g = GestureSynthesizer::new(1.0);
        let (p_full, _) = g.generate_wave(0.5);
        g.set_intensity(0.5);
        let (p_half, _) = g.generate_wave(0.5);
        assert!(p_half.length() < p_full.length());
    }

    #[test]
    fn test_walk_repeats() {
        let p = WalkCycleParams::default();
        let w = ProcWalkCycle::new(p);
        let len = w.get_cycle_length();
        let f1 = w.evaluate_left_foot(0.5);
        let f2 = w.evaluate_left_foot(0.5 + len);
        assert!((f1.position - f2.position).length() < 0.01);
    }

    #[test]
    fn test_gesture_duration() {
        let g = GestureSynthesizer::new(2.0);
        let (p1, _) = g.generate_wave(0.0);
        let (p2, _) = g.generate_wave(2.0);
        // Should be approximately the same after full cycle
        assert!((p1.y - p2.y).abs() < 0.01);
    }

    #[test]
    fn test_quat_identity() {
        let q = Quat::IDENTITY;
        assert_eq!(q.x, 0.0);
        assert_eq!(q.y, 0.0);
        assert_eq!(q.z, 0.0);
        assert_eq!(q.w, 1.0);
    }

    #[test]
    fn test_quat_from_axis_angle() {
        let q = Quat::from_axis_angle(Vec3::X, 0.0);
        assert!((q.x - 0.0).abs() < 1e-6);
        assert_eq!(q.w, 1.0);
    }

    #[test]
    fn test_quat_slerp_identity() {
        let q1 = Quat::IDENTITY;
        let q2 = Quat::IDENTITY;
        let q = q1.slerp(q2, 0.5);
        assert_eq!(q, Quat::IDENTITY);
    }

    #[test]
    fn test_walk_params_custom() {
        let p = WalkCycleParams {
            stride_length: 2.0,
            speed: 0.5,
            stride_height: 0.2,
        };
        assert_eq!(p.stride_length, 2.0);
        assert_eq!(p.speed, 0.5);
        assert_eq!(p.stride_height, 0.2);
    }

    #[test]
    fn test_gesture_intensity_clamp() {
        let mut g = GestureSynthesizer::new(1.0);
        g.set_intensity(2.0);
        // Should be clamped to 1.0
        assert_eq!(g.intensity, 1.0);

        g.set_intensity(-1.0);
        // Should be clamped to 0.0
        assert_eq!(g.intensity, 0.0);
    }

    #[test]
    fn test_walk_stride_varies_with_speed() {
        let mut p1 = WalkCycleParams::default();
        p1.speed = 1.0;
        let w1 = ProcWalkCycle::new(p1);

        let mut p2 = WalkCycleParams::default();
        p2.speed = 2.0;
        let w2 = ProcWalkCycle::new(p2);

        assert!(w1.get_cycle_length() > w2.get_cycle_length());
    }

    #[test]
    fn test_walk_foot_positions() {
        let p = WalkCycleParams::default();
        let w = ProcWalkCycle::new(p);
        let len = w.get_cycle_length();

        // Left foot at t=0 should be behind
        let left_0 = w.evaluate_left_foot(0.0);
        assert!(left_0.position.x < 0.0);

        // Right foot at t=0 should be ahead
        let right_0 = w.evaluate_right_foot(0.0);
        assert!(right_0.position.x > 0.0);
    }

    #[test]
    fn test_wave_amplitude_with_intensity() {
        let mut g = GestureSynthesizer::new(1.0);
        g.set_intensity(1.0);
        let (p1, _) = g.generate_wave(0.25);

        g.set_intensity(0.0);
        let (p2, _) = g.generate_wave(0.25);

        assert!(p1.length() > p2.length());
    }

    #[test]
    fn test_zero_duration_gesture() {
        let g = GestureSynthesizer::new(0.1);
        let (p1, _) = g.generate_wave(0.0);
        let (p2, _) = g.generate_wave(0.1);
        // Different times should give different positions
        assert_ne!(p1.y, p2.y);
    }

    #[test]
    fn test_deterministic_gesture() {
        let g = GestureSynthesizer::new(1.0);
        let (p1, r1) = g.generate_wave(0.5);
        let (p2, r2) = g.generate_wave(0.5);

        assert_eq!(p1, p2);
        assert_eq!(r1, r2);
    }

    #[test]
    fn test_walk_foot_height() {
        let mut p = WalkCycleParams::default();
        p.stride_height = 0.5;
        let w = ProcWalkCycle::new(p);
        let len = w.get_cycle_length();

        // At peak of stride, left foot should be elevated
        let foot_quarter = w.evaluate_left_foot(len * 0.25);
        assert!(foot_quarter.position.y > 0.0);
    }

    #[test]
    fn test_quat_slerp_interpolation() {
        let q1 = Quat::IDENTITY;
        let q2 = Quat::from_axis_angle(Vec3::X, PI / 2.0);

        let q_mid = q1.slerp(q2, 0.5);
        let q_quarter = q1.slerp(q2, 0.25);

        // Mid point should be closer to q2
        assert!(q_mid.w < q_quarter.w);
    }
}
