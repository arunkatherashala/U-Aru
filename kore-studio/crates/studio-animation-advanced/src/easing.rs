use std::f32::consts::PI;

/// Easing function types for smooth interpolation
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EasingType {
    Linear,
    EaseInQuad,
    EaseOutQuad,
    EaseInOutQuad,
    EaseInCubic,
    EaseOutCubic,
    EaseInOutCubic,
    EaseInSine,
    EaseOutSine,
    EaseInOutSine,
    EaseInExpo,
    EaseOutExpo,
    EaseInOutExpo,
    EaseInCirc,
    EaseOutCirc,
    EaseInOutCirc,
    EaseInElastic,
    EaseOutElastic,
    EaseInOutElastic,
    EaseInBack,
    EaseOutBack,
    EaseInOutBack,
    EaseInBounce,
    EaseOutBounce,
    EaseInOutBounce,
}

/// Easing engine for smooth interpolation
pub struct Easer {
    easing_type: EasingType,
}

impl Easer {
    pub fn new(easing_type: EasingType) -> Self {
        Self { easing_type }
    }

    /// Non-destructive: applies easing function to a normalized value (0.0 - 1.0)
    pub fn ease(&self, t: f32) -> f32 {
        let t = t.max(0.0).min(1.0);

        match self.easing_type {
            EasingType::Linear => t,
            EasingType::EaseInQuad => ease_in_quad(t),
            EasingType::EaseOutQuad => ease_out_quad(t),
            EasingType::EaseInOutQuad => ease_in_out_quad(t),
            EasingType::EaseInCubic => ease_in_cubic(t),
            EasingType::EaseOutCubic => ease_out_cubic(t),
            EasingType::EaseInOutCubic => ease_in_out_cubic(t),
            EasingType::EaseInSine => ease_in_sine(t),
            EasingType::EaseOutSine => ease_out_sine(t),
            EasingType::EaseInOutSine => ease_in_out_sine(t),
            EasingType::EaseInExpo => ease_in_expo(t),
            EasingType::EaseOutExpo => ease_out_expo(t),
            EasingType::EaseInOutExpo => ease_in_out_expo(t),
            EasingType::EaseInCirc => ease_in_circ(t),
            EasingType::EaseOutCirc => ease_out_circ(t),
            EasingType::EaseInOutCirc => ease_in_out_circ(t),
            EasingType::EaseInElastic => ease_in_elastic(t),
            EasingType::EaseOutElastic => ease_out_elastic(t),
            EasingType::EaseInOutElastic => ease_in_out_elastic(t),
            EasingType::EaseInBack => ease_in_back(t),
            EasingType::EaseOutBack => ease_out_back(t),
            EasingType::EaseInOutBack => ease_in_out_back(t),
            EasingType::EaseInBounce => ease_in_bounce(t),
            EasingType::EaseOutBounce => ease_out_bounce(t),
            EasingType::EaseInOutBounce => ease_in_out_bounce(t),
        }
    }

    /// Non-destructive: interpolates between two values with easing
    pub fn interpolate(&self, from: f32, to: f32, t: f32) -> f32 {
        from + (to - from) * self.ease(t)
    }

    /// Non-destructive: interpolates through a series of keyframes
    pub fn interpolate_keyframes(&self, keyframes: &[f32], t: f32) -> f32 {
        if keyframes.is_empty() {
            return 0.0;
        }

        if keyframes.len() == 1 {
            return keyframes[0];
        }

        let normalized_t = t * (keyframes.len() - 1) as f32;
        let index = normalized_t.floor() as usize;
        let frac = normalized_t.fract();

        if index >= keyframes.len() - 1 {
            return keyframes[keyframes.len() - 1];
        }

        let from = keyframes[index];
        let to = keyframes[index + 1];

        self.interpolate(from, to, frac)
    }

    /// Non-destructive: creates a delayed easing with optional ease-out duration
    pub fn create_delay_easing(&self, delay: f32, duration: f32) -> impl Fn(f32) -> f32 + Copy {
        let easing_type = self.easing_type;

        move |t: f32| {
            if t < delay {
                0.0
            } else if t < delay + duration {
                let normalized = (t - delay) / duration;
                Easer::new(easing_type).ease(normalized)
            } else {
                1.0
            }
        }
    }

    /// Non-destructive: combines two easing functions
    pub fn blend_easing(&self, other: EasingType, blend_factor: f32, t: f32) -> f32 {
        let this_eased = self.ease(t);
        let other_eased = Easer::new(other).ease(t);

        this_eased * (1.0 - blend_factor) + other_eased * blend_factor
    }

    /// Non-destructive: reverses the easing curve
    pub fn reverse(&self, t: f32) -> f32 {
        self.ease(1.0 - t)
    }
}

impl Default for Easer {
    fn default() -> Self {
        Self::new(EasingType::Linear)
    }
}

// Easing function implementations
fn ease_in_quad(t: f32) -> f32 {
    t * t
}

fn ease_out_quad(t: f32) -> f32 {
    1.0 - (1.0 - t) * (1.0 - t)
}

fn ease_in_out_quad(t: f32) -> f32 {
    if t < 0.5 {
        2.0 * t * t
    } else {
        1.0 - 2.0 * (1.0 - t) * (1.0 - t)
    }
}

fn ease_in_cubic(t: f32) -> f32 {
    t * t * t
}

fn ease_out_cubic(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}

fn ease_in_out_cubic(t: f32) -> f32 {
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - 4.0 * (1.0 - t).powi(3)
    }
}

fn ease_in_sine(t: f32) -> f32 {
    1.0 - ((t * PI).cos())
}

fn ease_out_sine(t: f32) -> f32 {
    (t * PI / 2.0).sin()
}

fn ease_in_out_sine(t: f32) -> f32 {
    -((PI * t).cos() - 1.0) / 2.0
}

fn ease_in_expo(t: f32) -> f32 {
    if t == 0.0 {
        0.0
    } else {
        2.0_f32.powf(10.0 * t - 10.0)
    }
}

fn ease_out_expo(t: f32) -> f32 {
    if t == 1.0 {
        1.0
    } else {
        1.0 - 2.0_f32.powf(-10.0 * t)
    }
}

fn ease_in_out_expo(t: f32) -> f32 {
    if t == 0.0 {
        0.0
    } else if t == 1.0 {
        1.0
    } else if t < 0.5 {
        2.0_f32.powf(20.0 * t - 10.0) / 2.0
    } else {
        (2.0 - 2.0_f32.powf(-20.0 * t + 10.0)) / 2.0
    }
}

fn ease_in_circ(t: f32) -> f32 {
    1.0 - (1.0 - t * t).sqrt()
}

fn ease_out_circ(t: f32) -> f32 {
    (1.0 - (t - 1.0) * (t - 1.0)).sqrt()
}

fn ease_in_out_circ(t: f32) -> f32 {
    if t < 0.5 {
        (1.0 - (1.0 - (2.0 * t).powi(2)).sqrt()) / 2.0
    } else {
        ((1.0 - (-2.0 * t + 2.0).powi(2)).sqrt() + 1.0) / 2.0
    }
}

fn ease_in_elastic(t: f32) -> f32 {
    if t == 0.0 {
        0.0
    } else if t == 1.0 {
        1.0
    } else {
        -2.0_f32.powf(10.0 * t - 10.0) * ((t * 10.0 - 10.75) * (2.0 * PI / 3.0)).sin()
    }
}

fn ease_out_elastic(t: f32) -> f32 {
    if t == 0.0 {
        0.0
    } else if t == 1.0 {
        1.0
    } else {
        2.0_f32.powf(-10.0 * t) * ((t * 10.0 - 0.75) * (2.0 * PI / 3.0)).sin() + 1.0
    }
}

fn ease_in_out_elastic(t: f32) -> f32 {
    if t == 0.0 {
        0.0
    } else if t == 1.0 {
        1.0
    } else if t < 0.5 {
        -(2.0_f32.powf(20.0 * t - 10.0) * ((20.0 * t - 11.125) * (2.0 * PI / 4.5)).sin()) / 2.0
    } else {
        (2.0_f32.powf(-20.0 * t + 10.0) * ((20.0 * t - 11.125) * (2.0 * PI / 4.5)).sin()) / 2.0 + 1.0
    }
}

fn ease_in_back(t: f32) -> f32 {
    let c1 = 1.70158;
    let c3 = c1 + 1.0;
    c3 * t * t * t - c1 * t * t
}

fn ease_out_back(t: f32) -> f32 {
    let c1 = 1.70158;
    let c3 = c1 + 1.0;
    1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
}

fn ease_in_out_back(t: f32) -> f32 {
    let c1 = 1.70158;
    let c2 = c1 * 1.525;
    if t < 0.5 {
        ((2.0 * t).powi(2) * ((c2 + 1.0) * 2.0 * t - c2)) / 2.0
    } else {
        ((2.0 * t - 2.0).powi(2) * ((c2 + 1.0) * (t * 2.0 - 2.0) + c2) + 2.0) / 2.0
    }
}

fn ease_out_bounce(t: f32) -> f32 {
    let n1 = 7.5625;
    let d1 = 2.75;

    if t < 1.0 / d1 {
        n1 * t * t
    } else if t < 2.0 / d1 {
        n1 * (t - 1.5 / d1) * (t - 1.5 / d1) + 0.75
    } else if t < 2.5 / d1 {
        n1 * (t - 2.25 / d1) * (t - 2.25 / d1) + 0.9375
    } else {
        n1 * (t - 2.625 / d1) * (t - 2.625 / d1) + 0.984375
    }
}

fn ease_in_bounce(t: f32) -> f32 {
    1.0 - ease_out_bounce(1.0 - t)
}

fn ease_in_out_bounce(t: f32) -> f32 {
    if t < 0.5 {
        (1.0 - ease_out_bounce(1.0 - 2.0 * t)) / 2.0
    } else {
        (1.0 + ease_out_bounce(2.0 * t - 1.0)) / 2.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_easer_linear() {
        let easer = Easer::new(EasingType::Linear);
        assert_eq!(easer.ease(0.0), 0.0);
        assert_eq!(easer.ease(0.5), 0.5);
        assert_eq!(easer.ease(1.0), 1.0);
    }

    #[test]
    fn test_easer_ease_in_quad() {
        let easer = Easer::new(EasingType::EaseInQuad);
        assert_eq!(easer.ease(0.0), 0.0);
        assert!(easer.ease(0.5) > 0.0);
        assert_eq!(easer.ease(1.0), 1.0);
    }

    #[test]
    fn test_easer_ease_out_quad() {
        let easer = Easer::new(EasingType::EaseOutQuad);
        assert_eq!(easer.ease(0.0), 0.0);
        assert!(easer.ease(0.5) > 0.0);
        assert_eq!(easer.ease(1.0), 1.0);
    }

    #[test]
    fn test_easer_ease_in_out_quad() {
        let easer = Easer::new(EasingType::EaseInOutQuad);
        assert_eq!(easer.ease(0.0), 0.0);
        assert_eq!(easer.ease(1.0), 1.0);
    }

    #[test]
    fn test_easer_ease_in_cubic() {
        let easer = Easer::new(EasingType::EaseInCubic);
        assert_eq!(easer.ease(0.0), 0.0);
        assert_eq!(easer.ease(1.0), 1.0);
    }

    #[test]
    fn test_easer_ease_out_cubic() {
        let easer = Easer::new(EasingType::EaseOutCubic);
        assert_eq!(easer.ease(0.0), 0.0);
        assert_eq!(easer.ease(1.0), 1.0);
    }

    #[test]
    fn test_easer_ease_in_out_cubic() {
        let easer = Easer::new(EasingType::EaseInOutCubic);
        assert_eq!(easer.ease(0.0), 0.0);
        assert_eq!(easer.ease(1.0), 1.0);
    }

    #[test]
    fn test_easer_ease_in_sine() {
        let easer = Easer::new(EasingType::EaseInSine);
        assert_eq!(easer.ease(0.0), 0.0);
        assert!(easer.ease(0.5) > 0.0);
        assert!((easer.ease(1.0) - 1.0).abs() < 0.01);
    }

    #[test]
    fn test_easer_ease_out_sine() {
        let easer = Easer::new(EasingType::EaseOutSine);
        assert_eq!(easer.ease(0.0), 0.0);
        assert!((easer.ease(1.0) - 1.0).abs() < 0.01);
    }

    #[test]
    fn test_easer_ease_in_out_sine() {
        let easer = Easer::new(EasingType::EaseInOutSine);
        assert_eq!(easer.ease(0.0), 0.0);
        assert!((easer.ease(1.0) - 1.0).abs() < 0.01);
    }

    #[test]
    fn test_easer_ease_in_expo() {
        let easer = Easer::new(EasingType::EaseInExpo);
        assert!(easer.ease(0.0) >= 0.0);
        assert_eq!(easer.ease(1.0), 1.0);
    }

    #[test]
    fn test_easer_ease_out_expo() {
        let easer = Easer::new(EasingType::EaseOutExpo);
        assert_eq!(easer.ease(0.0), 0.0);
        assert_eq!(easer.ease(1.0), 1.0);
    }

    #[test]
    fn test_easer_ease_in_out_expo() {
        let easer = Easer::new(EasingType::EaseInOutExpo);
        assert!(easer.ease(0.0) >= 0.0);
        assert_eq!(easer.ease(1.0), 1.0);
    }

    #[test]
    fn test_easer_ease_in_circ() {
        let easer = Easer::new(EasingType::EaseInCirc);
        assert_eq!(easer.ease(0.0), 0.0);
        assert_eq!(easer.ease(1.0), 1.0);
    }

    #[test]
    fn test_easer_ease_out_circ() {
        let easer = Easer::new(EasingType::EaseOutCirc);
        assert_eq!(easer.ease(0.0), 0.0);
        assert_eq!(easer.ease(1.0), 1.0);
    }

    #[test]
    fn test_easer_ease_in_out_circ() {
        let easer = Easer::new(EasingType::EaseInOutCirc);
        assert_eq!(easer.ease(0.0), 0.0);
        assert_eq!(easer.ease(1.0), 1.0);
    }

    #[test]
    fn test_easer_interpolate() {
        let easer = Easer::new(EasingType::Linear);
        assert_eq!(easer.interpolate(0.0, 100.0, 0.5), 50.0);
    }

    #[test]
    fn test_easer_interpolate_keyframes() {
        let easer = Easer::new(EasingType::Linear);
        let keyframes = vec![0.0, 50.0, 100.0];
        let result = easer.interpolate_keyframes(&keyframes, 0.5);
        assert!(result > 0.0);
    }

    #[test]
    fn test_easer_interpolate_keyframes_empty() {
        let easer = Easer::new(EasingType::Linear);
        let keyframes: Vec<f32> = vec![];
        assert_eq!(easer.interpolate_keyframes(&keyframes, 0.5), 0.0);
    }

    #[test]
    fn test_easer_interpolate_keyframes_single() {
        let easer = Easer::new(EasingType::Linear);
        let keyframes = vec![42.0];
        assert_eq!(easer.interpolate_keyframes(&keyframes, 0.5), 42.0);
    }

    #[test]
    fn test_easer_reverse() {
        let easer = Easer::new(EasingType::Linear);
        let forward = easer.ease(0.3);
        let reverse = easer.reverse(0.7);
        assert!((forward - reverse).abs() < 0.01);
    }

    #[test]
    fn test_easer_blend_easing() {
        let easer = Easer::new(EasingType::Linear);
        let blended = easer.blend_easing(EasingType::EaseInQuad, 0.5, 0.5);
        assert!(blended >= 0.0 && blended <= 1.0);
    }

    #[test]
    fn test_easer_clamps_input() {
        let easer = Easer::new(EasingType::Linear);
        assert_eq!(easer.ease(-0.5), 0.0);
        assert_eq!(easer.ease(1.5), 1.0);
    }

    #[test]
    fn test_easer_ease_in_bounce() {
        let easer = Easer::new(EasingType::EaseInBounce);
        assert!(easer.ease(0.5) >= 0.0);
        assert!(easer.ease(0.5) <= 1.0);
    }

    #[test]
    fn test_easer_ease_out_bounce() {
        let easer = Easer::new(EasingType::EaseOutBounce);
        assert_eq!(easer.ease(0.0), 0.0);
        assert_eq!(easer.ease(1.0), 1.0);
    }

    #[test]
    fn test_easer_ease_in_out_bounce() {
        let easer = Easer::new(EasingType::EaseInOutBounce);
        assert_eq!(easer.ease(0.0), 0.0);
        assert_eq!(easer.ease(1.0), 1.0);
    }

    #[test]
    fn test_easer_ease_in_elastic() {
        let easer = Easer::new(EasingType::EaseInElastic);
        assert_eq!(easer.ease(0.0), 0.0);
        assert_eq!(easer.ease(1.0), 1.0);
    }

    #[test]
    fn test_easer_ease_out_elastic() {
        let easer = Easer::new(EasingType::EaseOutElastic);
        assert_eq!(easer.ease(0.0), 0.0);
        assert_eq!(easer.ease(1.0), 1.0);
    }

    #[test]
    fn test_easer_ease_in_out_elastic() {
        let easer = Easer::new(EasingType::EaseInOutElastic);
        assert_eq!(easer.ease(0.0), 0.0);
        assert_eq!(easer.ease(1.0), 1.0);
    }

    #[test]
    fn test_easer_ease_in_back() {
        let easer = Easer::new(EasingType::EaseInBack);
        assert_eq!(easer.ease(0.0), 0.0);
        assert_eq!(easer.ease(1.0), 1.0);
    }

    #[test]
    fn test_easer_ease_out_back() {
        let easer = Easer::new(EasingType::EaseOutBack);
        assert_eq!(easer.ease(0.0), 0.0);
        assert_eq!(easer.ease(1.0), 1.0);
    }

    #[test]
    fn test_easer_ease_in_out_back() {
        let easer = Easer::new(EasingType::EaseInOutBack);
        assert_eq!(easer.ease(0.0), 0.0);
        assert_eq!(easer.ease(1.0), 1.0);
    }

    #[test]
    fn test_easer_default() {
        let easer = Easer::default();
        assert_eq!(easer.ease(0.5), 0.5); // Linear by default
    }
}
