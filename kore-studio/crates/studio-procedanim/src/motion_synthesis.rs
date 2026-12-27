//! Procedural motion synthesis for walk/run cycles and gestures.
//!
//! Generates deterministic cyclic animations for human locomotion and gestures
//! using parametric motion curves. All computations are deterministic and
//! rely only on input parameters and frame time.

use std::f32::consts::PI;

/// Phase represents normalized animation cycle position (0..1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Phase(pub f32);

impl Phase {
    pub fn new(value: f32) -> Self {
        Phase(value % 1.0)
    }

    pub fn advance(self, delta: f32) -> Self {
        Phase((self.0 + delta) % 1.0)
    }

    pub fn as_radians(self) -> f32 {
        self.0 * 2.0 * PI
    }
}

/// A keyframe in a motion curve with position, velocity and tangent info.
#[derive(Debug, Clone, Copy)]
pub struct Keyframe {
    pub position: f32,
    pub velocity: f32,
}

impl Keyframe {
    pub fn new(position: f32, velocity: f32) -> Self {
        Keyframe { position, velocity }
    }
}

/// Walk cycle generator with naturalness.
#[derive(Debug, Clone)]
pub struct WalkCycle {
    /// Stride length in world units per full cycle.
    pub stride_length: f32,
    /// Forward speed (units per second).
    pub speed: f32,
    /// Current phase in animation cycle.
    pub phase: Phase,
    /// Vertical bounce amplitude (0..1 scale).
    pub bounce_amplitude: f32,
    /// Hip sway lateral amplitude (0..1 scale).
    pub sway_amplitude: f32,
}

impl WalkCycle {
    pub fn new(stride_length: f32, speed: f32) -> Self {
        WalkCycle {
            stride_length,
            speed,
            phase: Phase(0.0),
            bounce_amplitude: 0.1,
            sway_amplitude: 0.05,
        }
    }

    /// Cycle duration in seconds.
    pub fn cycle_duration(&self) -> f32 {
        if self.speed > 0.0 {
            self.stride_length / self.speed
        } else {
            1.0
        }
    }

    /// Update animation phase based on time delta.
    pub fn update(&mut self, dt: f32) {
        let cycle_duration = self.cycle_duration();
        self.phase = self.phase.advance(dt / cycle_duration);
    }

    /// Get vertical position in cycle (0=bottom of stride, 1=peak).
    pub fn vertical_offset(&self) -> f32 {
        let p = self.phase.0;
        // Double hump pattern: peaks at 0.25 and 0.75
        let hump = if p < 0.5 {
            (p * PI).sin()
        } else {
            ((p - 0.5) * PI).sin()
        };
        hump * self.bounce_amplitude
    }

    /// Get horizontal (Z-axis) sway.
    pub fn sway_offset(&self) -> f32 {
        (self.phase.as_radians()).sin() * self.sway_amplitude
    }

    /// Get horizontal foot position within stride.
    pub fn forward_position(&self) -> f32 {
        self.phase.0 * self.stride_length
    }

    /// Left foot phase (opposite of right foot).
    pub fn left_foot_phase(&self) -> Phase {
        Phase(self.phase.0 + 0.5)
    }

    /// Right foot phase (leader).
    pub fn right_foot_phase(&self) -> Phase {
        self.phase
    }

    /// Foot contact state: 1.0 = contact, 0.0 = flight.
    pub fn foot_contact(&self, phase: Phase) -> f32 {
        let p = phase.0;
        // Contact from 0 to 0.6 of stride, flight from 0.6 to 1.0
        if p < 0.6 {
            1.0 - ((p / 0.6) * PI).sin().abs()
        } else {
            0.0
        }
    }

    /// Ankle roll rotation in radians during swing phase.
    pub fn ankle_roll(&self, phase: Phase) -> f32 {
        let p = phase.0;
        if p < 0.6 {
            0.0
        } else {
            let swing = (p - 0.6) / 0.4;
            (swing * PI).sin() * 0.3
        }
    }

    /// Knee bend amount (0..1) during cycle.
    pub fn knee_bend(&self, phase: Phase) -> f32 {
        let p = phase.0;
        // Bend increases during swing, decreases at landing
        if p < 0.2 {
            // Landing phase
            (1.0 - p / 0.2) * 0.1
        } else if p < 0.6 {
            // Stance phase
            0.0
        } else {
            // Swing phase
            ((p - 0.6) / 0.4) * 0.3
        }
    }
}

/// Run cycle with faster cadence and higher impact.
#[derive(Debug, Clone)]
pub struct RunCycle {
    pub stride_length: f32,
    pub speed: f32,
    pub phase: Phase,
    pub bounce_amplitude: f32,
    pub arm_swing_amplitude: f32,
}

impl RunCycle {
    pub fn new(stride_length: f32, speed: f32) -> Self {
        RunCycle {
            stride_length,
            speed,
            phase: Phase(0.0),
            bounce_amplitude: 0.15,
            arm_swing_amplitude: 0.4,
        }
    }

    pub fn cycle_duration(&self) -> f32 {
        if self.speed > 0.0 {
            self.stride_length / self.speed
        } else {
            0.6
        }
    }

    pub fn update(&mut self, dt: f32) {
        let cycle_duration = self.cycle_duration();
        self.phase = self.phase.advance(dt / cycle_duration);
    }

    /// Single hump vertical bounce (more energy in run).
    pub fn vertical_offset(&self) -> f32 {
        let p = self.phase.0;
        let hump = (p * PI).sin();
        hump * self.bounce_amplitude
    }

    /// Forward position in stride.
    pub fn forward_position(&self) -> f32 {
        self.phase.0 * self.stride_length
    }

    /// Arm swing rotation in radians (larger in running).
    pub fn arm_swing(&self) -> f32 {
        (self.phase.as_radians()).sin() * self.arm_swing_amplitude
    }

    /// Foot contact: very brief in running (0.3 of cycle).
    pub fn foot_contact(&self, phase: Phase) -> f32 {
        let p = phase.0;
        if p < 0.3 {
            1.0 - ((p / 0.3) * PI).sin().abs()
        } else {
            0.0
        }
    }

    /// Hip rotation during run.
    pub fn hip_rotation(&self) -> f32 {
        (self.phase.as_radians()).sin() * 0.2
    }
}

/// Gesture framework for hand/arm animations.
#[derive(Debug, Clone)]
pub struct Gesture {
    pub duration: f32,
    pub phase: Phase,
    pub intensity: f32,
}

impl Gesture {
    pub fn new(duration: f32, intensity: f32) -> Self {
        Gesture {
            duration,
            phase: Phase(0.0),
            intensity,
        }
    }

    pub fn update(&mut self, dt: f32) {
        self.phase = self.phase.advance(dt / self.duration);
    }

    pub fn is_active(&self) -> bool {
        self.phase.0 < 1.0
    }

    /// Smooth ease-in/ease-out envelope.
    pub fn envelope(&self) -> f32 {
        let p = self.phase.0;
        if p < 0.5 {
            let t = p * 2.0;
            t * t // ease-in
        } else {
            let t = (p - 0.5) * 2.0;
            1.0 - (1.0 - t) * (1.0 - t) // ease-out
        }
    }

    /// Wave gesture: hand oscillates up/down.
    pub fn wave_height(&self) -> f32 {
        (self.phase.as_radians()).sin() * self.intensity * self.envelope()
    }

    /// Point gesture: hand extends forward.
    pub fn point_extent(&self) -> f32 {
        let env = self.envelope();
        env * self.intensity
    }

    /// Nod gesture: head rotation around X axis.
    pub fn nod_rotation(&self) -> f32 {
        let env = self.envelope();
        (self.phase.as_radians() * 2.0).sin() * env * self.intensity * 0.3
    }

    /// Shrug gesture: shoulder elevation.
    pub fn shrug_height(&self) -> f32 {
        let p = self.phase.0;
        if p < 0.3 {
            // Raise shoulders
            (p / 0.3) * self.intensity
        } else if p < 0.7 {
            // Hold
            self.intensity
        } else {
            // Lower shoulders
            (1.0 - (p - 0.7) / 0.3) * self.intensity
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_phase_new() {
        let p = Phase::new(0.5);
        assert_eq!(p.0, 0.5);
    }

    #[test]
    fn test_phase_wraparound() {
        let p = Phase::new(1.5);
        assert_eq!(p.0, 0.5);
    }

    #[test]
    fn test_phase_advance() {
        let p = Phase(0.7);
        let advanced = p.advance(0.4);
        assert!((advanced.0 - 0.1).abs() < 1e-6);
    }

    #[test]
    fn test_phase_as_radians() {
        let p = Phase(0.5);
        assert!((p.as_radians() - PI).abs() < 1e-6);
    }

    #[test]
    fn test_walk_cycle_creation() {
        let walk = WalkCycle::new(2.0, 1.0);
        assert_eq!(walk.stride_length, 2.0);
        assert_eq!(walk.speed, 1.0);
    }

    #[test]
    fn test_walk_cycle_duration() {
        let walk = WalkCycle::new(2.0, 1.0);
        assert_eq!(walk.cycle_duration(), 2.0);

        let walk2 = WalkCycle::new(1.5, 2.0);
        assert_eq!(walk2.cycle_duration(), 0.75);
    }

    #[test]
    fn test_walk_cycle_zero_speed() {
        let walk = WalkCycle::new(2.0, 0.0);
        assert_eq!(walk.cycle_duration(), 1.0);
    }

    #[test]
    fn test_walk_vertical_offset_deterministic() {
        let walk1 = WalkCycle::new(2.0, 1.0);
        let walk2 = WalkCycle::new(2.0, 1.0);

        for phase_val in [0.0, 0.25, 0.5, 0.75] {
            let v1 = walk1.vertical_offset();
            let v2 = walk2.vertical_offset();
            assert_eq!(v1, v2, "Walk offsets should be deterministic");
        }
    }

    #[test]
    fn test_walk_vertical_bounds() {
        let mut walk = WalkCycle::new(2.0, 1.0);
        for _ in 0..100 {
            let v = walk.vertical_offset();
            assert!(v >= -0.1 && v <= 0.1);
            walk.update(0.01);
        }
    }

    #[test]
    fn test_walk_sway_bounds() {
        let mut walk = WalkCycle::new(2.0, 1.0);
        for _ in 0..100 {
            let s = walk.sway_offset();
            assert!(s >= -0.05 && s <= 0.05);
            walk.update(0.01);
        }
    }

    #[test]
    fn test_walk_forward_position() {
        let walk1 = WalkCycle::new(2.0, 1.0);
        assert!(walk1.forward_position() >= 0.0);

        let walk2 = WalkCycle {
            phase: Phase(0.5),
            ..walk1
        };
        assert!((walk2.forward_position() - 1.0).abs() < 1e-6);
    }

    #[test]
    fn test_walk_foot_phases() {
        let walk = WalkCycle::new(2.0, 1.0);
        let left = walk.left_foot_phase();
        let right = walk.right_foot_phase();

        assert!((left.0 - right.0 - 0.5).abs() < 1e-6);
    }

    #[test]
    fn test_walk_foot_contact() {
        let mut walk = WalkCycle::new(2.0, 1.0);

        // At phase 0, right foot has contact
        let contact_at_0 = walk.foot_contact(walk.right_foot_phase());
        assert!(contact_at_0 > 0.5);

        // At phase 0.3 (swing start for left), left has less contact
        walk.phase = Phase(0.3);
        let contact_at_30 = walk.foot_contact(walk.left_foot_phase());
        assert!(contact_at_30 > 0.0);

        // At phase 0.7 (flight), no contact
        walk.phase = Phase(0.7);
        let contact_at_70 = walk.foot_contact(walk.right_foot_phase());
        assert!(contact_at_70 < 0.1);
    }

    #[test]
    fn test_walk_ankle_roll() {
        let walk = WalkCycle::new(2.0, 1.0);

        // No roll in stance
        let roll_stance = walk.ankle_roll(Phase(0.3));
        assert!(roll_stance.abs() < 1e-6);

        // Roll in swing
        let roll_swing = walk.ankle_roll(Phase(0.8));
        assert!(roll_swing.abs() > 0.01);
    }

    #[test]
    fn test_walk_knee_bend_bounds() {
        let mut walk = WalkCycle::new(2.0, 1.0);
        for _ in 0..100 {
            let bend = walk.knee_bend(walk.phase);
            assert!(bend >= 0.0 && bend <= 0.3);
            walk.update(0.01);
        }
    }

    #[test]
    fn test_run_cycle_creation() {
        let run = RunCycle::new(1.5, 3.0);
        assert_eq!(run.stride_length, 1.5);
        assert_eq!(run.speed, 3.0);
    }

    #[test]
    fn test_run_cycle_duration() {
        let run = RunCycle::new(1.5, 3.0);
        assert_eq!(run.cycle_duration(), 0.5);
    }

    #[test]
    fn test_run_vertical_bounds() {
        let mut run = RunCycle::new(1.5, 3.0);
        for _ in 0..100 {
            let v = run.vertical_offset();
            assert!(v >= -0.15 && v <= 0.15);
            run.update(0.01);
        }
    }

    #[test]
    fn test_run_arm_swing_bounds() {
        let mut run = RunCycle::new(1.5, 3.0);
        for _ in 0..100 {
            let swing = run.arm_swing();
            assert!(swing >= -0.4 && swing <= 0.4);
            run.update(0.01);
        }
    }

    #[test]
    fn test_run_foot_contact_brief() {
        let run = RunCycle::new(1.5, 3.0);

        // Contact phase is only 0..0.3
        let contact_at_0_15 = run.foot_contact(Phase(0.15));
        assert!(contact_at_0_15 > 0.0);

        let contact_at_0_5 = run.foot_contact(Phase(0.5));
        assert_eq!(contact_at_0_5, 0.0);
    }

    #[test]
    fn test_run_hip_rotation_bounds() {
        let mut run = RunCycle::new(1.5, 3.0);
        for _ in 0..100 {
            let rot = run.hip_rotation();
            assert!(rot >= -0.2 && rot <= 0.2);
            run.update(0.01);
        }
    }

    #[test]
    fn test_gesture_creation() {
        let gesture = Gesture::new(1.0, 0.8);
        assert_eq!(gesture.duration, 1.0);
        assert_eq!(gesture.intensity, 0.8);
    }

    #[test]
    fn test_gesture_active() {
        let gesture = Gesture {
            duration: 1.0,
            phase: Phase(0.5),
            intensity: 0.8,
        };
        assert!(gesture.is_active());

        let inactive = Gesture {
            duration: 1.0,
            phase: Phase(1.5),
            intensity: 0.8,
        };
        assert!(!inactive.is_active());
    }

    #[test]
    fn test_gesture_envelope() {
        let gesture = Gesture::new(1.0, 0.8);

        let env_at_0 = Gesture { phase: Phase(0.0), ..gesture }.envelope();
        assert!(env_at_0 >= 0.0 && env_at_0 <= 1.0);

        let env_at_mid = Gesture { phase: Phase(0.5), ..gesture }.envelope();
        assert!(env_at_mid >= 0.0 && env_at_mid <= 1.0);

        let env_at_end = Gesture { phase: Phase(1.0), ..gesture }.envelope();
        assert_eq!(env_at_end, 0.0);
    }

    #[test]
    fn test_gesture_wave_bounds() {
        let mut gesture = Gesture::new(1.0, 0.5);
        for _ in 0..100 {
            let wave = gesture.wave_height();
            assert!(wave >= -0.5 && wave <= 0.5);
            gesture.update(0.01);
        }
    }

    #[test]
    fn test_gesture_point_extent_bounds() {
        let mut gesture = Gesture::new(1.0, 0.7);
        for _ in 0..100 {
            let extent = gesture.point_extent();
            assert!(extent >= 0.0 && extent <= 0.7);
            gesture.update(0.01);
        }
    }

    #[test]
    fn test_gesture_nod_bounds() {
        let mut gesture = Gesture::new(1.0, 0.6);
        for _ in 0..100 {
            let nod = gesture.nod_rotation();
            assert!(nod >= -0.18 && nod <= 0.18);
            gesture.update(0.01);
        }
    }

    #[test]
    fn test_gesture_shrug_shape() {
        let gesture = Gesture::new(1.0, 0.5);

        // Raise phase
        let raise = Gesture { phase: Phase(0.15), ..gesture }.shrug_height();
        assert!(raise > 0.0 && raise < 0.5);

        // Hold phase
        let hold = Gesture { phase: Phase(0.5), ..gesture }.shrug_height();
        assert!((hold - 0.5).abs() < 0.01);

        // Lower phase
        let lower = Gesture { phase: Phase(0.85), ..gesture }.shrug_height();
        assert!(lower > 0.0 && lower < 0.5);
    }

    #[test]
    fn test_walk_update_accumulates() {
        let mut walk = WalkCycle::new(2.0, 1.0);
        walk.update(0.5);
        assert_eq!(walk.phase.0, 0.25);

        walk.update(0.5);
        assert_eq!(walk.phase.0, 0.5);

        walk.update(0.5);
        assert_eq!(walk.phase.0, 0.75);

        walk.update(0.5);
        assert!((walk.phase.0 - 0.0).abs() < 1e-6);
    }

    #[test]
    fn test_run_update_accumulates() {
        let mut run = RunCycle::new(1.5, 3.0);
        run.update(0.125);
        assert_eq!(run.phase.0, 0.5);

        run.update(0.125);
        assert!((run.phase.0 - 0.0).abs() < 1e-6);
    }

    #[test]
    fn test_gesture_update() {
        let mut gesture = Gesture::new(1.0, 0.8);
        gesture.update(0.25);
        assert_eq!(gesture.phase.0, 0.25);

        gesture.update(0.25);
        assert_eq!(gesture.phase.0, 0.5);
    }

    #[test]
    fn test_keyframe_creation() {
        let kf = Keyframe::new(1.5, 0.3);
        assert_eq!(kf.position, 1.5);
        assert_eq!(kf.velocity, 0.3);
    }

    #[test]
    fn test_walk_stride_covers_distance() {
        let walk = WalkCycle::new(1.0, 1.0);
        assert_eq!(walk.forward_position(), 0.0);

        let walk2 = WalkCycle {
            phase: Phase(1.0),
            ..walk
        };
        assert!((walk2.forward_position() - 0.0).abs() < 1e-6);
    }

    #[test]
    fn test_run_stride_covers_distance() {
        let run = RunCycle::new(2.0, 2.0);
        assert_eq!(run.forward_position(), 0.0);

        let run2 = RunCycle {
            phase: Phase(1.0),
            ..run
        };
        assert!((run2.forward_position() - 0.0).abs() < 1e-6);
    }

    #[test]
    fn test_determinism_walk_bounce() {
        let mut walk1 = WalkCycle::new(1.5, 1.2);
        let mut walk2 = WalkCycle::new(1.5, 1.2);

        for _ in 0..50 {
            let v1 = walk1.vertical_offset();
            let v2 = walk2.vertical_offset();
            assert!((v1 - v2).abs() < 1e-7, "Walk bounces differ: {} vs {}", v1, v2);

            walk1.update(0.016);
            walk2.update(0.016);
        }
    }

    #[test]
    fn test_determinism_run_swing() {
        let mut run1 = RunCycle::new(1.2, 2.5);
        let mut run2 = RunCycle::new(1.2, 2.5);

        for _ in 0..50 {
            let a1 = run1.arm_swing();
            let a2 = run2.arm_swing();
            assert!((a1 - a2).abs() < 1e-7, "Arm swings differ: {} vs {}", a1, a2);

            run1.update(0.016);
            run2.update(0.016);
        }
    }

    #[test]
    fn test_gesture_determinism() {
        let mut g1 = Gesture::new(1.5, 0.6);
        let mut g2 = Gesture::new(1.5, 0.6);

        for _ in 0..100 {
            let w1 = g1.wave_height();
            let w2 = g2.wave_height();
            assert_eq!(w1, w2, "Gesture waves differ");

            g1.update(0.01);
            g2.update(0.01);
        }
    }

    #[test]
    fn test_walk_multiple_cycles() {
        let mut walk = WalkCycle::new(2.0, 1.0);

        // Simulate 3 full cycles
        for cycle in 0..3 {
            for step in 0..100 {
                let pos = walk.forward_position();
                assert!(
                    pos >= 0.0 && pos <= 2.0,
                    "Cycle {}, step {}: pos {} out of bounds",
                    cycle,
                    step,
                    pos
                );
                walk.update(0.02);
            }
        }
    }

    #[test]
    fn test_ankle_roll_during_swing() {
        let walk = WalkCycle::new(2.0, 1.0);

        // Test several swing phases
        let angles: Vec<f32> = (60..100).map(|i| {
            let phase = Phase(i as f32 / 100.0);
            walk.ankle_roll(phase)
        }).collect();

        // Should have variation (not all same)
        let min = angles.iter().copied().fold(f32::INFINITY, f32::min);
        let max = angles.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        assert!(max - min > 0.01, "Ankle roll should vary during swing");
    }

    #[test]
    fn test_gesture_all_types_active() {
        let gesture = Gesture::new(1.0, 0.5);

        let wave = gesture.wave_height();
        let point = gesture.point_extent();
        let nod = gesture.nod_rotation();
        let shrug = gesture.shrug_height();

        // All should be computable and within bounds
        assert!(!wave.is_nan());
        assert!(!point.is_nan());
        assert!(!nod.is_nan());
        assert!(!shrug.is_nan());
    }

    #[test]
    fn test_high_speed_walk() {
        let walk = WalkCycle::new(2.0, 5.0);
        assert_eq!(walk.cycle_duration(), 0.4);
    }

    #[test]
    fn test_slow_speed_walk() {
        let walk = WalkCycle::new(1.0, 0.1);
        assert_eq!(walk.cycle_duration(), 10.0);
    }

    #[test]
    fn test_run_vs_walk_bounce_difference() {
        let walk = WalkCycle::new(2.0, 1.0);
        let run = RunCycle::new(2.0, 2.0);

        // Run should bounce more than walk at same phase
        let walk_bounce = walk.bounce_amplitude;
        let run_bounce = run.bounce_amplitude;
        assert!(run_bounce > walk_bounce);
    }
}
