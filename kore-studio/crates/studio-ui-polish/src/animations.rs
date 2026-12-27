//! Animation system for KORE Studio UI

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EasingFunction {
    Linear,
    EaseIn,
    EaseOut,
    EaseInOut,
}

impl EasingFunction {
    pub fn apply(&self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        match self {
            EasingFunction::Linear => t,
            EasingFunction::EaseIn => t * t,
            EasingFunction::EaseOut => 1.0 - (1.0 - t) * (1.0 - t),
            EasingFunction::EaseInOut => {
                if t < 0.5 {
                    2.0 * t * t
                } else {
                    -1.0 + (4.0 - 2.0 * t) * t
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Animation {
    pub duration_ms: u32,
    pub delay_ms: u32,
    pub easing: EasingFunction,
    pub repeat: bool,
}

impl Animation {
    pub fn new(duration_ms: u32) -> Self {
        Animation {
            duration_ms,
            delay_ms: 0,
            easing: EasingFunction::Linear,
            repeat: false,
        }
    }

    pub fn with_delay(mut self, delay_ms: u32) -> Self {
        self.delay_ms = delay_ms;
        self
    }

    pub fn with_easing(mut self, easing: EasingFunction) -> Self {
        self.easing = easing;
        self
    }

    pub fn with_repeat(mut self, repeat: bool) -> Self {
        self.repeat = repeat;
        self
    }

    pub fn get_progress(&self, elapsed_ms: u32) -> f32 {
        if elapsed_ms < self.delay_ms {
            return 0.0;
        }
        let adjusted = elapsed_ms - self.delay_ms;
        if adjusted >= self.duration_ms {
            return 1.0;
        }
        let t = adjusted as f32 / self.duration_ms as f32;
        self.easing.apply(t)
    }

    pub fn is_complete(&self, elapsed_ms: u32) -> bool {
        if !self.repeat {
            elapsed_ms >= self.delay_ms + self.duration_ms
        } else {
            false
        }
    }

    pub fn total_duration(&self) -> u32 {
        self.delay_ms + self.duration_ms
    }
}

#[derive(Debug, Clone)]
pub struct Transition {
    pub name: String,
    pub from_value: f32,
    pub to_value: f32,
    pub animation: Animation,
}

impl Transition {
    pub fn new(name: &str, from: f32, to: f32, duration_ms: u32) -> Self {
        Transition {
            name: name.to_string(),
            from_value: from,
            to_value: to,
            animation: Animation::new(duration_ms),
        }
    }

    pub fn get_current_value(&self, elapsed_ms: u32) -> f32 {
        let progress = self.animation.get_progress(elapsed_ms);
        self.from_value + (self.to_value - self.from_value) * progress
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_easing_linear() {
        assert_eq!(EasingFunction::Linear.apply(0.0), 0.0);
        assert_eq!(EasingFunction::Linear.apply(0.5), 0.5);
        assert_eq!(EasingFunction::Linear.apply(1.0), 1.0);
    }

    #[test]
    fn test_easing_ease_in() {
        let mid = EasingFunction::EaseIn.apply(0.5);
        assert!(mid < 0.5); // Ease in should be slower at start
    }

    #[test]
    fn test_easing_ease_out() {
        let mid = EasingFunction::EaseOut.apply(0.5);
        assert!(mid > 0.5); // Ease out should be faster at start
    }

    #[test]
    fn test_easing_ease_in_out() {
        let early = EasingFunction::EaseInOut.apply(0.25);
        let late = EasingFunction::EaseInOut.apply(0.75);
        assert!(early < 0.25);
        assert!(late > 0.75);
    }

    #[test]
    fn test_easing_clamp_below() {
        assert_eq!(EasingFunction::Linear.apply(-0.5), 0.0);
    }

    #[test]
    fn test_easing_clamp_above() {
        assert_eq!(EasingFunction::Linear.apply(1.5), 1.0);
    }

    #[test]
    fn test_animation_creation() {
        let anim = Animation::new(1000);
        assert_eq!(anim.duration_ms, 1000);
        assert_eq!(anim.delay_ms, 0);
        assert_eq!(anim.easing, EasingFunction::Linear);
        assert!(!anim.repeat);
    }

    #[test]
    fn test_animation_with_delay() {
        let anim = Animation::new(1000).with_delay(500);
        assert_eq!(anim.delay_ms, 500);
    }

    #[test]
    fn test_animation_with_easing() {
        let anim = Animation::new(1000).with_easing(EasingFunction::EaseIn);
        assert_eq!(anim.easing, EasingFunction::EaseIn);
    }

    #[test]
    fn test_animation_with_repeat() {
        let anim = Animation::new(1000).with_repeat(true);
        assert!(anim.repeat);
    }

    #[test]
    fn test_animation_chaining() {
        let anim = Animation::new(1000)
            .with_delay(500)
            .with_easing(EasingFunction::EaseOut)
            .with_repeat(true);

        assert_eq!(anim.duration_ms, 1000);
        assert_eq!(anim.delay_ms, 500);
        assert_eq!(anim.easing, EasingFunction::EaseOut);
        assert!(anim.repeat);
    }

    #[test]
    fn test_animation_get_progress_zero() {
        let anim = Animation::new(1000);
        assert_eq!(anim.get_progress(0), 0.0);
    }

    #[test]
    fn test_animation_get_progress_complete() {
        let anim = Animation::new(1000);
        assert_eq!(anim.get_progress(1000), 1.0);
    }

    #[test]
    fn test_animation_get_progress_half() {
        let anim = Animation::new(1000);
        assert_eq!(anim.get_progress(500), 0.5);
    }

    #[test]
    fn test_animation_get_progress_with_delay() {
        let anim = Animation::new(1000).with_delay(500);
        assert_eq!(anim.get_progress(500), 0.0);
        assert_eq!(anim.get_progress(1000), 0.5);
    }

    #[test]
    fn test_animation_get_progress_before_delay() {
        let anim = Animation::new(1000).with_delay(500);
        assert_eq!(anim.get_progress(100), 0.0);
    }

    #[test]
    fn test_animation_get_progress_exceeds_duration() {
        let anim = Animation::new(1000);
        assert_eq!(anim.get_progress(2000), 1.0);
    }

    #[test]
    fn test_animation_is_complete_false() {
        let anim = Animation::new(1000);
        assert!(!anim.is_complete(500));
    }

    #[test]
    fn test_animation_is_complete_true() {
        let anim = Animation::new(1000);
        assert!(anim.is_complete(1000));
    }

    #[test]
    fn test_animation_is_complete_with_repeat() {
        let anim = Animation::new(1000).with_repeat(true);
        assert!(!anim.is_complete(2000));
    }

    #[test]
    fn test_animation_total_duration() {
        let anim = Animation::new(1000).with_delay(500);
        assert_eq!(anim.total_duration(), 1500);
    }

    #[test]
    fn test_transition_creation() {
        let trans = Transition::new("opacity", 0.0, 1.0, 1000);
        assert_eq!(trans.name, "opacity");
        assert_eq!(trans.from_value, 0.0);
        assert_eq!(trans.to_value, 1.0);
    }

    #[test]
    fn test_transition_get_value_start() {
        let trans = Transition::new("opacity", 0.0, 1.0, 1000);
        assert_eq!(trans.get_current_value(0), 0.0);
    }

    #[test]
    fn test_transition_get_value_end() {
        let trans = Transition::new("opacity", 0.0, 1.0, 1000);
        assert_eq!(trans.get_current_value(1000), 1.0);
    }

    #[test]
    fn test_transition_get_value_mid() {
        let trans = Transition::new("opacity", 0.0, 1.0, 1000);
        assert_eq!(trans.get_current_value(500), 0.5);
    }

    #[test]
    fn test_transition_get_value_negative_range() {
        let trans = Transition::new("rotation", -90.0, 90.0, 1000);
        assert_eq!(trans.get_current_value(0), -90.0);
        assert_eq!(trans.get_current_value(1000), 90.0);
        assert_eq!(trans.get_current_value(500), 0.0);
    }

    #[test]
    fn test_transition_clone() {
        let trans = Transition::new("opacity", 0.0, 1.0, 1000);
        let cloned = trans.clone();
        assert_eq!(trans.name, cloned.name);
        assert_eq!(trans.from_value, cloned.from_value);
    }

    #[test]
    fn test_animation_easing_in_progress() {
        let anim = Animation::new(1000).with_easing(EasingFunction::EaseIn);
        let progress = anim.get_progress(500);
        assert!(progress < 0.5);
    }

    #[test]
    fn test_animation_easing_out_progress() {
        let anim = Animation::new(1000).with_easing(EasingFunction::EaseOut);
        let progress = anim.get_progress(500);
        assert!(progress > 0.5);
    }

    #[test]
    fn test_transition_name_matches() {
        let trans = Transition::new("scale", 1.0, 2.0, 500);
        assert_eq!(trans.name, "scale");
    }

    #[test]
    fn test_animation_multiple_delays() {
        let anim1 = Animation::new(1000).with_delay(0);
        let anim2 = Animation::new(1000).with_delay(1000);

        assert_eq!(anim1.delay_ms, 0);
        assert_eq!(anim2.delay_ms, 1000);
    }

    #[test]
    fn test_easing_symmetry() {
        let forward = EasingFunction::EaseInOut.apply(0.3);
        let backward = EasingFunction::EaseInOut.apply(0.7);
        assert!((forward + backward - 1.0).abs() < 0.01);
    }
}
