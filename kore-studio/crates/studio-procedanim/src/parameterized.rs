//! Parametric motion blending for speed, intensity, and emotion.
//!
//! Allows smooth transitions between different locomotion states and
//! emotional expressions through normalized parameters and blending curves.

use std::f32::consts::PI;

/// Locomotion state blending between different movement types.
#[derive(Debug, Clone, Copy)]
pub enum LocomotionState {
    Idle,
    Walk,
    Run,
    Sprint,
    Crawl,
}

/// Emotional state affecting animation style.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Emotion {
    Neutral,
    Confident,
    Cautious,
    Excited,
    Exhausted,
}

impl Emotion {
    /// Convert emotion to numeric intensity (0..1).
    pub fn intensity(&self) -> f32 {
        match self {
            Emotion::Neutral => 0.5,
            Emotion::Confident => 0.8,
            Emotion::Cautious => 0.3,
            Emotion::Excited => 1.0,
            Emotion::Exhausted => 0.2,
        }
    }

    /// How much arm swing this emotion produces (0..1).
    pub fn arm_swing_factor(&self) -> f32 {
        match self {
            Emotion::Neutral => 0.5,
            Emotion::Confident => 0.7,
            Emotion::Cautious => 0.3,
            Emotion::Excited => 1.0,
            Emotion::Exhausted => 0.2,
        }
    }

    /// Head height relative to neutral (0..1, 0.5=neutral).
    pub fn head_height_factor(&self) -> f32 {
        match self {
            Emotion::Neutral => 0.5,
            Emotion::Confident => 0.8,
            Emotion::Cautious => 0.3,
            Emotion::Excited => 0.9,
            Emotion::Exhausted => 0.2,
        }
    }

    /// Stride confidence (affects stride length stability).
    pub fn stride_confidence(&self) -> f32 {
        match self {
            Emotion::Neutral => 0.5,
            Emotion::Confident => 0.9,
            Emotion::Cautious => 0.4,
            Emotion::Excited => 0.95,
            Emotion::Exhausted => 0.3,
        }
    }
}

/// Speed level classification.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SpeedLevel {
    Stationary,
    VerySlow,
    Slow,
    Normal,
    Fast,
    VeryFast,
}

impl SpeedLevel {
    /// Convert to units per second (normalized base speed).
    pub fn base_speed(&self) -> f32 {
        match self {
            SpeedLevel::Stationary => 0.0,
            SpeedLevel::VerySlow => 0.5,
            SpeedLevel::Slow => 1.0,
            SpeedLevel::Normal => 1.5,
            SpeedLevel::Fast => 2.5,
            SpeedLevel::VeryFast => 4.0,
        }
    }

    /// Stride length in world units for this speed.
    pub fn stride_length(&self) -> f32 {
        match self {
            SpeedLevel::Stationary => 0.0,
            SpeedLevel::VerySlow => 0.4,
            SpeedLevel::Slow => 0.8,
            SpeedLevel::Normal => 1.2,
            SpeedLevel::Fast => 1.5,
            SpeedLevel::VeryFast => 1.8,
        }
    }

    /// Optimal stride length for this speed.
    pub fn optimal_stride(&self) -> f32 {
        self.stride_length()
    }

    /// Cadence (steps per minute) for this speed.
    pub fn cadence(&self) -> f32 {
        match self {
            SpeedLevel::Stationary => 0.0,
            SpeedLevel::VerySlow => 60.0,
            SpeedLevel::Slow => 90.0,
            SpeedLevel::Normal => 120.0,
            SpeedLevel::Fast => 160.0,
            SpeedLevel::VeryFast => 180.0,
        }
    }
}

/// Parametric motion controller for blended animation.
#[derive(Debug, Clone)]
pub struct ParametricMotion {
    /// Current speed parameter (0..1).
    pub speed_param: f32,
    /// Current intensity parameter (0..1).
    pub intensity_param: f32,
    /// Current emotional state.
    pub emotion: Emotion,
    /// Blending speed for transitions (higher = faster).
    pub blend_speed: f32,
    /// Current phase through animation (0..1).
    pub phase: f32,
}

impl ParametricMotion {
    pub fn new() -> Self {
        ParametricMotion {
            speed_param: 0.5,
            intensity_param: 0.5,
            emotion: Emotion::Neutral,
            blend_speed: 2.0,
            phase: 0.0,
        }
    }

    /// Map speed parameter to locomotion state.
    pub fn locomotion_state(&self) -> LocomotionState {
        match self.speed_param {
            x if x < 0.1 => LocomotionState::Idle,
            x if x < 0.3 => LocomotionState::Crawl,
            x if x < 0.5 => LocomotionState::Walk,
            x if x < 0.7 => LocomotionState::Run,
            _ => LocomotionState::Sprint,
        }
    }

    /// Map speed parameter to speed level.
    pub fn speed_level(&self) -> SpeedLevel {
        match self.speed_param {
            x if x < 0.05 => SpeedLevel::Stationary,
            x if x < 0.2 => SpeedLevel::VerySlow,
            x if x < 0.4 => SpeedLevel::Slow,
            x if x < 0.6 => SpeedLevel::Normal,
            x if x < 0.8 => SpeedLevel::Fast,
            _ => SpeedLevel::VeryFast,
        }
    }

    /// Update speed parameter with smooth blending.
    pub fn set_speed_target(&mut self, target: f32, dt: f32) {
        let target = target.max(0.0).min(1.0);
        let delta = target - self.speed_param;
        let max_change = self.blend_speed * dt;

        self.speed_param += delta.max(-max_change).min(max_change);
    }

    /// Update intensity parameter with smooth blending.
    pub fn set_intensity_target(&mut self, target: f32, dt: f32) {
        let target = target.max(0.0).min(1.0);
        let delta = target - self.intensity_param;
        let max_change = self.blend_speed * dt;

        self.intensity_param += delta.max(-max_change).min(max_change);
    }

    /// Update animation phase.
    pub fn advance_phase(&mut self, dt: f32) {
        let speed_level = self.speed_level();
        let cycle_duration = match speed_level {
            SpeedLevel::Stationary => 1.0,
            SpeedLevel::VerySlow => 2.0,
            SpeedLevel::Slow => 1.5,
            SpeedLevel::Normal => 1.0,
            SpeedLevel::Fast => 0.7,
            SpeedLevel::VeryFast => 0.5,
        };

        self.phase = (self.phase + dt / cycle_duration) % 1.0;
    }

    /// Blended bounce amplitude based on speed and emotion.
    pub fn bounce_amplitude(&self) -> f32 {
        let speed_bounce = self.speed_param * 0.15;
        let emotion_factor = self.emotion.intensity() * 0.5;
        (speed_bounce + emotion_factor * 0.05).min(0.2)
    }

    /// Blended arm swing based on speed and emotion.
    pub fn arm_swing_amplitude(&self) -> f32 {
        let speed_swing = self.speed_param * 0.5;
        let emotion_swing = self.emotion.arm_swing_factor() * 0.3;
        (speed_swing + emotion_swing).min(1.0)
    }

    /// Head posture elevation based on emotion.
    pub fn head_elevation(&self) -> f32 {
        let emotion_height = self.emotion.head_height_factor();
        let speed_height = self.speed_param * 0.1;
        emotion_height * 0.1 + speed_height * 0.05
    }

    /// Stride confidence for smooth, natural steps.
    pub fn stride_confidence(&self) -> f32 {
        let emotion_confidence = self.emotion.stride_confidence();
        let stability_factor = 1.0 - (self.intensity_param - 0.5).abs();
        emotion_confidence * 0.6 + stability_factor * 0.4
    }

    /// How much to deviate from normal posture (0=straight, 1=maximum slouch).
    pub fn posture_deviation(&self) -> f32 {
        match self.emotion {
            Emotion::Exhausted => 0.4,
            Emotion::Cautious => 0.2,
            Emotion::Neutral => 0.0,
            Emotion::Confident => -0.1,
            Emotion::Excited => -0.15,
        }
    }

    /// Breathing rate multiplier (1.0 = resting, > 1 = exertion).
    pub fn breathing_rate(&self) -> f32 {
        1.0 + self.speed_param * 2.0 + (self.intensity_param - 0.5) * 0.5
    }

    /// Foot contact duration ratio (0..1, where 1 = full stride).
    pub fn stance_duration(&self) -> f32 {
        match self.locomotion_state() {
            LocomotionState::Idle => 1.0,
            LocomotionState::Crawl => 0.7,
            LocomotionState::Walk => 0.6,
            LocomotionState::Run => 0.35,
            LocomotionState::Sprint => 0.2,
        }
    }
}

/// Smooth easing/interpolation functions for animation curves.
pub struct EasingCurve;

impl EasingCurve {
    /// Linear interpolation.
    pub fn linear(t: f32) -> f32 {
        t.max(0.0).min(1.0)
    }

    /// Ease-in (slow start, fast end).
    pub fn ease_in(t: f32) -> f32 {
        let t = t.max(0.0).min(1.0);
        t * t
    }

    /// Ease-out (fast start, slow end).
    pub fn ease_out(t: f32) -> f32 {
        let t = t.max(0.0).min(1.0);
        1.0 - (1.0 - t) * (1.0 - t)
    }

    /// Ease-in-out (smooth on both ends).
    pub fn ease_in_out(t: f32) -> f32 {
        let t = t.max(0.0).min(1.0);
        if t < 0.5 {
            2.0 * t * t
        } else {
            -1.0 + (4.0 - 2.0 * t) * t
        }
    }

    /// Smooth step (hermite interpolation).
    pub fn smooth_step(t: f32) -> f32 {
        let t = t.max(0.0).min(1.0);
        t * t * (3.0 - 2.0 * t)
    }

    /// Sine wave easing.
    pub fn sine_easing(t: f32) -> f32 {
        let t = t.max(0.0).min(1.0);
        (1.0 - (t * PI).cos()) * 0.5
    }

    /// Spring-like easing with overshoot.
    pub fn spring_easing(t: f32) -> f32 {
        let t = t.max(0.0).min(1.0);
        let omega = 6.28;  // 2*pi for one oscillation
        1.0 - (-t * 3.0).exp() * (omega * t).cos()
    }
}

/// Blends between two motion states.
#[derive(Debug, Clone)]
pub struct MotionBlend {
    /// Blend factor (0 = state_a, 1 = state_b).
    pub blend_factor: f32,
    /// Current state A parameters.
    pub state_a: (f32, f32),  // (speed, intensity)
    /// Current state B parameters.
    pub state_b: (f32, f32),
}

impl MotionBlend {
    pub fn new(state_a: (f32, f32), state_b: (f32, f32)) -> Self {
        MotionBlend {
            blend_factor: 0.0,
            state_a,
            state_b,
        }
    }

    /// Get blended value between states.
    pub fn blended_speed(&self) -> f32 {
        let eased = EasingCurve::ease_in_out(self.blend_factor);
        self.state_a.0 * (1.0 - eased) + self.state_b.0 * eased
    }

    /// Get blended intensity.
    pub fn blended_intensity(&self) -> f32 {
        let eased = EasingCurve::ease_in_out(self.blend_factor);
        self.state_a.1 * (1.0 - eased) + self.state_b.1 * eased
    }

    /// Is blend complete?
    pub fn is_complete(&self) -> bool {
        self.blend_factor >= 1.0
    }

    /// Advance blend.
    pub fn advance(&mut self, dt: f32, blend_duration: f32) {
        self.blend_factor = (self.blend_factor + dt / blend_duration).min(1.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_emotion_intensity() {
        assert_eq!(Emotion::Neutral.intensity(), 0.5);
        assert_eq!(Emotion::Excited.intensity(), 1.0);
        assert_eq!(Emotion::Exhausted.intensity(), 0.2);
    }

    #[test]
    fn test_emotion_arm_swing() {
        assert!(Emotion::Excited.arm_swing_factor() > Emotion::Cautious.arm_swing_factor());
        assert!(Emotion::Confident.arm_swing_factor() > Emotion::Exhausted.arm_swing_factor());
    }

    #[test]
    fn test_emotion_head_height() {
        assert!(Emotion::Confident.head_height_factor() > Emotion::Cautious.head_height_factor());
        assert!(Emotion::Excited.head_height_factor() > Emotion::Exhausted.head_height_factor());
    }

    #[test]
    fn test_emotion_stride_confidence() {
        assert_eq!(Emotion::Neutral.stride_confidence(), 0.5);
        assert!(Emotion::Confident.stride_confidence() > 0.5);
        assert!(Emotion::Cautious.stride_confidence() < 0.5);
    }

    #[test]
    fn test_speed_level_base_speed() {
        assert_eq!(SpeedLevel::Stationary.base_speed(), 0.0);
        assert!(SpeedLevel::Fast.base_speed() > SpeedLevel::Normal.base_speed());
        assert!(SpeedLevel::VeryFast.base_speed() > SpeedLevel::Fast.base_speed());
    }

    #[test]
    fn test_speed_level_stride() {
        assert_eq!(SpeedLevel::Stationary.stride_length(), 0.0);
        assert!(SpeedLevel::VeryFast.stride_length() > SpeedLevel::Slow.stride_length());
    }

    #[test]
    fn test_speed_level_cadence() {
        assert_eq!(SpeedLevel::Stationary.cadence(), 0.0);
        assert!(SpeedLevel::VeryFast.cadence() > SpeedLevel::Normal.cadence());
    }

    #[test]
    fn test_parametric_motion_creation() {
        let motion = ParametricMotion::new();
        assert_eq!(motion.speed_param, 0.5);
        assert_eq!(motion.intensity_param, 0.5);
        assert_eq!(motion.emotion, Emotion::Neutral);
    }

    #[test]
    fn test_locomotion_state_idle() {
        let motion = ParametricMotion { speed_param: 0.05, ..ParametricMotion::new() };
        assert_eq!(motion.locomotion_state(), LocomotionState::Idle);
    }

    #[test]
    fn test_locomotion_state_walk() {
        let motion = ParametricMotion { speed_param: 0.4, ..ParametricMotion::new() };
        assert_eq!(motion.locomotion_state(), LocomotionState::Walk);
    }

    #[test]
    fn test_locomotion_state_run() {
        let motion = ParametricMotion { speed_param: 0.6, ..ParametricMotion::new() };
        assert_eq!(motion.locomotion_state(), LocomotionState::Run);
    }

    #[test]
    fn test_locomotion_state_sprint() {
        let motion = ParametricMotion { speed_param: 0.9, ..ParametricMotion::new() };
        assert_eq!(motion.locomotion_state(), LocomotionState::Sprint);
    }

    #[test]
    fn test_speed_level_mapping() {
        let motion = ParametricMotion { speed_param: 0.1, ..ParametricMotion::new() };
        assert_eq!(motion.speed_level(), SpeedLevel::VerySlow);

        let motion = ParametricMotion { speed_param: 0.5, ..ParametricMotion::new() };
        assert_eq!(motion.speed_level(), SpeedLevel::Normal);

        let motion = ParametricMotion { speed_param: 0.9, ..ParametricMotion::new() };
        assert_eq!(motion.speed_level(), SpeedLevel::VeryFast);
    }

    #[test]
    fn test_set_speed_target_smooth() {
        let mut motion = ParametricMotion::new();
        motion.set_speed_target(0.8, 0.1);
        assert!(motion.speed_param > 0.5);
        assert!(motion.speed_param < 0.8);
    }

    #[test]
    fn test_set_speed_target_reaches_target() {
        let mut motion = ParametricMotion::new();
        for _ in 0..100 {
            motion.set_speed_target(0.8, 0.1);
        }
        assert!((motion.speed_param - 0.8).abs() < 0.01);
    }

    #[test]
    fn test_set_intensity_target_smooth() {
        let mut motion = ParametricMotion::new();
        motion.set_intensity_target(0.2, 0.1);
        assert!(motion.intensity_param > 0.2);
        assert!(motion.intensity_param < 0.5);
    }

    #[test]
    fn test_set_intensity_target_clamps() {
        let mut motion = ParametricMotion::new();
        motion.set_intensity_target(1.5, 0.1);
        assert!(motion.intensity_param <= 1.0);

        motion.set_intensity_target(-0.5, 0.1);
        assert!(motion.intensity_param >= 0.0);
    }

    #[test]
    fn test_advance_phase() {
        let mut motion = ParametricMotion::new();
        motion.advance_phase(0.5);
        assert!(motion.phase > 0.0);
    }

    #[test]
    fn test_advance_phase_wraparound() {
        let mut motion = ParametricMotion::new();
        for _ in 0..100 {
            motion.advance_phase(0.1);
        }
        assert!(motion.phase >= 0.0 && motion.phase < 1.0);
    }

    #[test]
    fn test_bounce_amplitude_bounds() {
        let mut motion = ParametricMotion::new();
        for speed in [0.0, 0.25, 0.5, 0.75, 1.0] {
            motion.speed_param = speed;
            let bounce = motion.bounce_amplitude();
            assert!(bounce >= 0.0 && bounce <= 0.2);
        }
    }

    #[test]
    fn test_arm_swing_amplitude_bounds() {
        let mut motion = ParametricMotion::new();
        for speed in [0.0, 0.25, 0.5, 0.75, 1.0] {
            motion.speed_param = speed;
            let swing = motion.arm_swing_amplitude();
            assert!(swing >= 0.0 && swing <= 1.0);
        }
    }

    #[test]
    fn test_head_elevation_increases_with_speed() {
        let motion1 = ParametricMotion { speed_param: 0.2, ..ParametricMotion::new() };
        let motion2 = ParametricMotion { speed_param: 0.8, ..ParametricMotion::new() };

        let elev1 = motion1.head_elevation();
        let elev2 = motion2.head_elevation();
        assert!(elev2 > elev1);
    }

    #[test]
    fn test_stride_confidence_bounds() {
        let mut motion = ParametricMotion::new();
        for speed in [0.0, 0.5, 1.0] {
            for intensity in [0.0, 0.5, 1.0] {
                motion.speed_param = speed;
                motion.intensity_param = intensity;
                let conf = motion.stride_confidence();
                assert!(conf >= 0.0 && conf <= 1.0);
            }
        }
    }

    #[test]
    fn test_posture_deviation_by_emotion() {
        let mut motion = ParametricMotion::new();

        motion.emotion = Emotion::Excited;
        assert!(motion.posture_deviation() < 0.0);

        motion.emotion = Emotion::Exhausted;
        assert!(motion.posture_deviation() > 0.0);

        motion.emotion = Emotion::Neutral;
        assert_eq!(motion.posture_deviation(), 0.0);
    }

    #[test]
    fn test_breathing_rate() {
        let motion1 = ParametricMotion { speed_param: 0.0, intensity_param: 0.5, ..ParametricMotion::new() };
        let motion2 = ParametricMotion { speed_param: 1.0, intensity_param: 0.5, ..ParametricMotion::new() };

        let breath1 = motion1.breathing_rate();
        let breath2 = motion2.breathing_rate();
        assert!(breath2 > breath1);
    }

    #[test]
    fn test_stance_duration_varies_by_speed() {
        let mut motion = ParametricMotion::new();

        motion.speed_param = 0.05;
        assert!(motion.stance_duration() > 0.5);

        motion.speed_param = 0.9;
        assert!(motion.stance_duration() < 0.5);
    }

    #[test]
    fn test_easing_curve_linear() {
        assert_eq!(EasingCurve::linear(0.5), 0.5);
        assert_eq!(EasingCurve::linear(0.0), 0.0);
        assert_eq!(EasingCurve::linear(1.0), 1.0);
    }

    #[test]
    fn test_easing_curve_ease_in() {
        assert!(EasingCurve::ease_in(0.5) > 0.2);
        assert!(EasingCurve::ease_in(0.5) < 0.6);
    }

    #[test]
    fn test_easing_curve_ease_out() {
        assert!(EasingCurve::ease_out(0.5) > 0.2);
        assert!(EasingCurve::ease_out(0.5) < 0.6);
    }

    #[test]
    fn test_easing_curve_ease_in_out() {
        assert!(EasingCurve::ease_in_out(0.5) > 0.4);
        assert!(EasingCurve::ease_in_out(0.5) < 0.6);
    }

    #[test]
    fn test_easing_curve_smooth_step() {
        assert!(EasingCurve::smooth_step(0.5) > 0.4);
        assert!(EasingCurve::smooth_step(0.5) < 0.6);
    }

    #[test]
    fn test_easing_curve_sine_easing() {
        let val = EasingCurve::sine_easing(0.5);
        assert!(val > 0.4 && val < 0.6);
    }

    #[test]
    fn test_easing_curve_spring_easing() {
        let val = EasingCurve::spring_easing(0.5);
        assert!(!val.is_nan());
        assert!(val >= 0.0 && val <= 1.0);
    }

    #[test]
    fn test_easing_curves_clamp_input() {
        assert!(EasingCurve::ease_in(-0.5) >= 0.0);
        assert!(EasingCurve::ease_in(1.5) <= 1.0);
    }

    #[test]
    fn test_motion_blend_creation() {
        let blend = MotionBlend::new((0.3, 0.5), (0.8, 0.7));
        assert_eq!(blend.blend_factor, 0.0);
    }

    #[test]
    fn test_motion_blend_speed_at_start() {
        let blend = MotionBlend::new((0.3, 0.5), (0.8, 0.7));
        assert!((blend.blended_speed() - 0.3).abs() < 0.01);
    }

    #[test]
    fn test_motion_blend_speed_at_end() {
        let mut blend = MotionBlend::new((0.3, 0.5), (0.8, 0.7));
        blend.blend_factor = 1.0;
        assert!((blend.blended_speed() - 0.8).abs() < 0.01);
    }

    #[test]
    fn test_motion_blend_speed_mid() {
        let mut blend = MotionBlend::new((0.0, 0.5), (1.0, 0.5));
        blend.blend_factor = 0.5;
        let speed = blend.blended_speed();
        assert!(speed > 0.0 && speed < 1.0);
    }

    #[test]
    fn test_motion_blend_intensity() {
        let mut blend = MotionBlend::new((0.5, 0.2), (0.5, 0.9));
        blend.blend_factor = 1.0;
        assert!((blend.blended_intensity() - 0.9).abs() < 0.01);
    }

    #[test]
    fn test_motion_blend_complete() {
        let blend = MotionBlend::new((0.3, 0.5), (0.8, 0.7));
        assert!(!blend.is_complete());

        let mut blend = MotionBlend::new((0.3, 0.5), (0.8, 0.7));
        blend.blend_factor = 1.5;
        assert!(blend.is_complete());
    }

    #[test]
    fn test_motion_blend_advance() {
        let mut blend = MotionBlend::new((0.3, 0.5), (0.8, 0.7));
        blend.advance(0.5, 1.0);
        assert_eq!(blend.blend_factor, 0.5);

        blend.advance(0.5, 1.0);
        assert_eq!(blend.blend_factor, 1.0);
    }

    #[test]
    fn test_motion_blend_advance_clamps() {
        let mut blend = MotionBlend::new((0.3, 0.5), (0.8, 0.7));
        blend.advance(10.0, 1.0);
        assert_eq!(blend.blend_factor, 1.0);
    }

    #[test]
    fn test_parametric_motion_determinism() {
        let mut motion1 = ParametricMotion::new();
        let mut motion2 = ParametricMotion::new();

        for _ in 0..50 {
            motion1.set_speed_target(0.7, 0.016);
            motion2.set_speed_target(0.7, 0.016);
            assert_eq!(motion1.speed_param, motion2.speed_param);
        }
    }

    #[test]
    fn test_emotion_all_valid() {
        for emotion in &[Emotion::Neutral, Emotion::Confident, Emotion::Cautious,
                         Emotion::Excited, Emotion::Exhausted] {
            let intensity = emotion.intensity();
            assert!(intensity >= 0.0 && intensity <= 1.0);

            let swing = emotion.arm_swing_factor();
            assert!(swing >= 0.0 && swing <= 1.0);

            let height = emotion.head_height_factor();
            assert!(height >= 0.0 && height <= 1.0);

            let conf = emotion.stride_confidence();
            assert!(conf >= 0.0 && conf <= 1.0);
        }
    }
}
