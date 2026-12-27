//! Motion synthesis for natural procedural animations.
//!
//! Synthesizes natural human motions including walk cycles, run variations,
//! idle poses, and gestures using deterministic procedural generation.

use glam::{vec3, Vec3, Quat};
use std::f32::consts::PI;

/// Configuration for motion synthesis.
#[derive(Clone, Debug)]
pub struct MotionConfig {
    /// Scale factor for all motions (e.g., for different character sizes)
    pub scale: f32,
    /// Seed for deterministic generation
    pub seed: u64,
}

impl Default for MotionConfig {
    fn default() -> Self {
        MotionConfig {
            scale: 1.0,
            seed: 42,
        }
    }
}

/// A keyframe in a procedural animation.
#[derive(Clone, Debug, PartialEq)]
pub struct Keyframe {
    /// Time in normalized range [0, 1]
    pub time: f32,
    /// Position offset
    pub position: Vec3,
    /// Rotation as quaternion
    pub rotation: Quat,
}

/// A complete walk cycle.
#[derive(Clone, Debug)]
pub struct WalkCycle {
    pub keyframes: Vec<Keyframe>,
    pub cycle_duration: f32,
}

impl WalkCycle {
    /// Generate a natural walk cycle from curves.
    pub fn generate(config: &MotionConfig) -> Self {
        let mut keyframes = Vec::new();
        let scale = config.scale;
        let seed = config.seed as f32;

        // Walk cycle typically has 4-8 keyframes for smooth motion
        // Key phases: contact, passing, contact, passing

        // Phase 0: Contact (left foot down) - t=0.0
        keyframes.push(Keyframe {
            time: 0.0,
            position: vec3(0.0, 0.0, 0.0) * scale,
            rotation: Quat::IDENTITY,
        });

        // Phase 1: Recoil - t=0.125
        keyframes.push(Keyframe {
            time: 0.125,
            position: vec3(0.1 * scale, -0.02 * scale, 0.0),
            rotation: Quat::from_rotation_z(0.05),
        });

        // Phase 2: Passing position - t=0.25
        keyframes.push(Keyframe {
            time: 0.25,
            position: vec3(0.2 * scale, 0.0, 0.0),
            rotation: Quat::from_rotation_z(0.1),
        });

        // Phase 3: Right foot at peak height - t=0.375
        keyframes.push(Keyframe {
            time: 0.375,
            position: vec3(0.3 * scale, 0.05 * scale, 0.0),
            rotation: Quat::from_rotation_z(0.08),
        });

        // Phase 4: Contact (right foot down) - t=0.5
        keyframes.push(Keyframe {
            time: 0.5,
            position: vec3(0.4 * scale, 0.0, 0.0),
            rotation: Quat::IDENTITY,
        });

        // Phase 5: Recoil - t=0.625
        keyframes.push(Keyframe {
            time: 0.625,
            position: vec3(0.5 * scale, -0.02 * scale, 0.0),
            rotation: Quat::from_rotation_z(-0.05),
        });

        // Phase 6: Passing position - t=0.75
        keyframes.push(Keyframe {
            time: 0.75,
            position: vec3(0.6 * scale, 0.0, 0.0),
            rotation: Quat::from_rotation_z(-0.1),
        });

        // Phase 7: Left foot at peak height - t=0.875
        keyframes.push(Keyframe {
            time: 0.875,
            position: vec3(0.7 * scale, 0.05 * scale, 0.0),
            rotation: Quat::from_rotation_z(-0.08),
        });

        WalkCycle {
            keyframes,
            cycle_duration: 1.0,
        }
    }

    /// Interpolate position within the walk cycle at time t [0, 1].
    pub fn get_position(&self, t: f32) -> Vec3 {
        let clamped_t = t.clamp(0.0, 1.0);
        self.interpolate_keyframes(clamped_t, |kf| kf.position)
    }

    /// Interpolate rotation within the walk cycle at time t [0, 1].
    pub fn get_rotation(&self, t: f32) -> Quat {
        let clamped_t = t.clamp(0.0, 1.0);
        self.interpolate_keyframes_quat(clamped_t)
    }

    fn interpolate_keyframes<F>(&self, t: f32, getter: F) -> Vec3
    where
        F: Fn(&Keyframe) -> Vec3,
    {
        if self.keyframes.is_empty() {
            return Vec3::ZERO;
        }

        for i in 0..self.keyframes.len() - 1 {
            let kf1 = &self.keyframes[i];
            let kf2 = &self.keyframes[i + 1];

            if t >= kf1.time && t <= kf2.time {
                let alpha = (t - kf1.time) / (kf2.time - kf1.time);
                let v1 = getter(kf1);
                let v2 = getter(kf2);
                return v1.lerp(v2, alpha);
            }
        }

        getter(self.keyframes.last().unwrap())
    }

    fn interpolate_keyframes_quat(&self, t: f32) -> Quat {
        if self.keyframes.is_empty() {
            return Quat::IDENTITY;
        }

        for i in 0..self.keyframes.len() - 1 {
            let kf1 = &self.keyframes[i];
            let kf2 = &self.keyframes[i + 1];

            if t >= kf1.time && t <= kf2.time {
                let alpha = (t - kf1.time) / (kf2.time - kf1.time);
                return kf1.rotation.slerp(kf2.rotation, alpha);
            }
        }

        self.keyframes.last().unwrap().rotation
    }
}

/// Run cycle (faster than walk).
#[derive(Clone, Debug)]
pub struct RunCycle {
    pub keyframes: Vec<Keyframe>,
    pub cycle_duration: f32,
}

impl RunCycle {
    /// Generate a run cycle with higher stride and faster footfalls.
    pub fn generate(config: &MotionConfig) -> Self {
        let scale = config.scale * 1.5; // Larger stride for running

        let keyframes = vec![
            Keyframe {
                time: 0.0,
                position: vec3(0.0, 0.0, 0.0) * scale,
                rotation: Quat::IDENTITY,
            },
            Keyframe {
                time: 0.1,
                position: vec3(0.15 * scale, -0.03 * scale, 0.0),
                rotation: Quat::from_rotation_z(0.08),
            },
            Keyframe {
                time: 0.2,
                position: vec3(0.3 * scale, 0.0, 0.0),
                rotation: Quat::from_rotation_z(0.15),
            },
            Keyframe {
                time: 0.3,
                position: vec3(0.45 * scale, 0.08 * scale, 0.0),
                rotation: Quat::from_rotation_z(0.12),
            },
            Keyframe {
                time: 0.5,
                position: vec3(0.6 * scale, 0.0, 0.0),
                rotation: Quat::IDENTITY,
            },
            Keyframe {
                time: 0.6,
                position: vec3(0.75 * scale, -0.03 * scale, 0.0),
                rotation: Quat::from_rotation_z(-0.08),
            },
            Keyframe {
                time: 0.7,
                position: vec3(0.9 * scale, 0.0, 0.0),
                rotation: Quat::from_rotation_z(-0.15),
            },
            Keyframe {
                time: 0.8,
                position: vec3(1.05 * scale, 0.08 * scale, 0.0),
                rotation: Quat::from_rotation_z(-0.12),
            },
        ];

        RunCycle {
            keyframes,
            cycle_duration: 0.6, // Shorter cycle = faster motion
        }
    }
}

/// Idle pose variations for natural character standing.
#[derive(Clone, Debug)]
pub struct IdlePose {
    pub position: Vec3,
    pub rotation: Quat,
    pub weight_shift: f32,
    pub breathing_intensity: f32,
}

impl IdlePose {
    /// Generate a natural idle pose.
    pub fn generate(pose_index: usize, config: &MotionConfig) -> Self {
        let scale = config.scale;
        let seed = (config.seed as usize + pose_index) % 7;

        // Different idle poses based on seed
        match seed {
            0 => {
                // Neutral stance
                IdlePose {
                    position: vec3(0.0, 0.0, 0.0),
                    rotation: Quat::IDENTITY,
                    weight_shift: 0.0,
                    breathing_intensity: 0.1,
                }
            }
            1 => {
                // Weight on left leg
                IdlePose {
                    position: vec3(0.05 * scale, -0.01 * scale, 0.0),
                    rotation: Quat::from_rotation_z(0.03),
                    weight_shift: 0.7,
                    breathing_intensity: 0.1,
                }
            }
            2 => {
                // Weight on right leg
                IdlePose {
                    position: vec3(-0.05 * scale, -0.01 * scale, 0.0),
                    rotation: Quat::from_rotation_z(-0.03),
                    weight_shift: -0.7,
                    breathing_intensity: 0.1,
                }
            }
            3 => {
                // Relaxed with slight hip pop
                IdlePose {
                    position: vec3(0.03 * scale, -0.02 * scale, 0.0),
                    rotation: Quat::from_rotation_z(0.05),
                    weight_shift: 0.5,
                    breathing_intensity: 0.15,
                }
            }
            4 => {
                // Formal upright
                IdlePose {
                    position: vec3(0.0, 0.0, 0.0),
                    rotation: Quat::IDENTITY,
                    weight_shift: 0.0,
                    breathing_intensity: 0.05,
                }
            }
            5 => {
                // Casual slouch
                IdlePose {
                    position: vec3(-0.02 * scale, 0.01 * scale, 0.0),
                    rotation: Quat::from_rotation_z(-0.08),
                    weight_shift: -0.3,
                    breathing_intensity: 0.2,
                }
            }
            _ => {
                // Confident stance
                IdlePose {
                    position: vec3(0.01 * scale, -0.015 * scale, 0.0),
                    rotation: Quat::from_rotation_z(0.02),
                    weight_shift: 0.2,
                    breathing_intensity: 0.08,
                }
            }
        }
    }
}

/// Gesture types for expressive animation.
#[derive(Clone, Debug, Copy, PartialEq)]
pub enum GestureType {
    Wave,
    Point,
    Shrug,
    Nod,
    Shake,
}

/// A procedurally generated gesture.
#[derive(Clone, Debug)]
pub struct Gesture {
    pub gesture_type: GestureType,
    pub keyframes: Vec<Keyframe>,
    pub duration: f32,
}

impl Gesture {
    /// Generate a gesture of given type.
    pub fn generate(gesture_type: GestureType) -> Self {
        match gesture_type {
            GestureType::Wave => Self::generate_wave(),
            GestureType::Point => Self::generate_point(),
            GestureType::Shrug => Self::generate_shrug(),
            GestureType::Nod => Self::generate_nod(),
            GestureType::Shake => Self::generate_shake(),
        }
    }

    fn generate_wave() -> Self {
        let keyframes = vec![
            Keyframe {
                time: 0.0,
                position: vec3(0.0, 0.0, 0.0),
                rotation: Quat::IDENTITY,
            },
            Keyframe {
                time: 0.2,
                position: vec3(0.2, 0.3, 0.0),
                rotation: Quat::from_rotation_x(0.5),
            },
            Keyframe {
                time: 0.4,
                position: vec3(0.3, 0.4, -0.1),
                rotation: Quat::from_rotation_x(1.0),
            },
            Keyframe {
                time: 0.6,
                position: vec3(0.2, 0.3, 0.1),
                rotation: Quat::from_rotation_x(0.8),
            },
            Keyframe {
                time: 0.8,
                position: vec3(0.1, 0.1, -0.05),
                rotation: Quat::from_rotation_x(0.3),
            },
            Keyframe {
                time: 1.0,
                position: vec3(0.0, 0.0, 0.0),
                rotation: Quat::IDENTITY,
            },
        ];
        Gesture {
            gesture_type: GestureType::Wave,
            keyframes,
            duration: 0.8,
        }
    }

    fn generate_point() -> Self {
        let keyframes = vec![
            Keyframe {
                time: 0.0,
                position: vec3(0.0, 0.0, 0.0),
                rotation: Quat::IDENTITY,
            },
            Keyframe {
                time: 0.3,
                position: vec3(0.4, 0.3, 0.1),
                rotation: Quat::from_rotation_x(-0.3).mul_quat(Quat::from_rotation_z(0.2)),
            },
            Keyframe {
                time: 0.5,
                position: vec3(0.5, 0.2, 0.2),
                rotation: Quat::from_rotation_x(-0.5).mul_quat(Quat::from_rotation_z(0.3)),
            },
            Keyframe {
                time: 1.0,
                position: vec3(0.0, 0.0, 0.0),
                rotation: Quat::IDENTITY,
            },
        ];
        Gesture {
            gesture_type: GestureType::Point,
            keyframes,
            duration: 0.6,
        }
    }

    fn generate_shrug() -> Self {
        let keyframes = vec![
            Keyframe {
                time: 0.0,
                position: vec3(0.0, 0.0, 0.0),
                rotation: Quat::IDENTITY,
            },
            Keyframe {
                time: 0.25,
                position: vec3(0.0, 0.1, 0.0),
                rotation: Quat::from_rotation_x(-0.3),
            },
            Keyframe {
                time: 0.5,
                position: vec3(0.0, 0.15, 0.0),
                rotation: Quat::from_rotation_x(-0.4),
            },
            Keyframe {
                time: 0.75,
                position: vec3(0.0, 0.1, 0.0),
                rotation: Quat::from_rotation_x(-0.3),
            },
            Keyframe {
                time: 1.0,
                position: vec3(0.0, 0.0, 0.0),
                rotation: Quat::IDENTITY,
            },
        ];
        Gesture {
            gesture_type: GestureType::Shrug,
            keyframes,
            duration: 0.5,
        }
    }

    fn generate_nod() -> Self {
        let keyframes = vec![
            Keyframe {
                time: 0.0,
                position: vec3(0.0, 0.0, 0.0),
                rotation: Quat::IDENTITY,
            },
            Keyframe {
                time: 0.2,
                position: vec3(0.0, -0.05, 0.0),
                rotation: Quat::from_rotation_x(0.3),
            },
            Keyframe {
                time: 0.4,
                position: vec3(0.0, 0.0, 0.0),
                rotation: Quat::IDENTITY,
            },
            Keyframe {
                time: 0.6,
                position: vec3(0.0, -0.05, 0.0),
                rotation: Quat::from_rotation_x(0.3),
            },
            Keyframe {
                time: 1.0,
                position: vec3(0.0, 0.0, 0.0),
                rotation: Quat::IDENTITY,
            },
        ];
        Gesture {
            gesture_type: GestureType::Nod,
            keyframes,
            duration: 0.6,
        }
    }

    fn generate_shake() -> Self {
        let keyframes = vec![
            Keyframe {
                time: 0.0,
                position: vec3(0.0, 0.0, 0.0),
                rotation: Quat::IDENTITY,
            },
            Keyframe {
                time: 0.15,
                position: vec3(0.0, 0.0, 0.0),
                rotation: Quat::from_rotation_z(0.2),
            },
            Keyframe {
                time: 0.3,
                position: vec3(0.0, 0.0, 0.0),
                rotation: Quat::from_rotation_z(-0.2),
            },
            Keyframe {
                time: 0.45,
                position: vec3(0.0, 0.0, 0.0),
                rotation: Quat::from_rotation_z(0.2),
            },
            Keyframe {
                time: 0.6,
                position: vec3(0.0, 0.0, 0.0),
                rotation: Quat::from_rotation_z(-0.1),
            },
            Keyframe {
                time: 1.0,
                position: vec3(0.0, 0.0, 0.0),
                rotation: Quat::IDENTITY,
            },
        ];
        Gesture {
            gesture_type: GestureType::Shake,
            keyframes,
            duration: 0.5,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_motion_config_default() {
        let config = MotionConfig::default();
        assert_eq!(config.scale, 1.0);
        assert_eq!(config.seed, 42);
    }

    #[test]
    fn test_walk_cycle_generation() {
        let config = MotionConfig::default();
        let walk = WalkCycle::generate(&config);
        assert!(!walk.keyframes.is_empty());
        assert_eq!(walk.cycle_duration, 1.0);
    }

    #[test]
    fn test_walk_cycle_keyframe_count() {
        let config = MotionConfig::default();
        let walk = WalkCycle::generate(&config);
        assert_eq!(walk.keyframes.len(), 8);
    }

    #[test]
    fn test_walk_cycle_times_monotonic() {
        let config = MotionConfig::default();
        let walk = WalkCycle::generate(&config);
        for i in 1..walk.keyframes.len() {
            assert!(walk.keyframes[i].time > walk.keyframes[i - 1].time);
        }
    }

    #[test]
    fn test_walk_cycle_position_interpolation() {
        let config = MotionConfig::default();
        let walk = WalkCycle::generate(&config);
        let pos_start = walk.get_position(0.0);
        let pos_mid = walk.get_position(0.5);
        let pos_end = walk.get_position(1.0);
        assert_eq!(pos_start, pos_mid); // Both at contact phase
        assert!(pos_mid.x > 0.0);
    }

    #[test]
    fn test_walk_cycle_position_clamping() {
        let config = MotionConfig::default();
        let walk = WalkCycle::generate(&config);
        let pos_before = walk.get_position(-0.5);
        let pos_start = walk.get_position(0.0);
        assert_eq!(pos_before, pos_start);

        let pos_after = walk.get_position(1.5);
        let pos_end = walk.get_position(1.0);
        assert_eq!(pos_after, pos_end);
    }

    #[test]
    fn test_walk_cycle_rotation_interpolation() {
        let config = MotionConfig::default();
        let walk = WalkCycle::generate(&config);
        let rot_start = walk.get_rotation(0.0);
        let rot_mid = walk.get_rotation(0.5);
        let rot_end = walk.get_rotation(1.0);
        assert_ne!(rot_start, rot_mid);
    }

    #[test]
    fn test_run_cycle_generation() {
        let config = MotionConfig::default();
        let run = RunCycle::generate(&config);
        assert!(!run.keyframes.is_empty());
        assert!(run.cycle_duration < 1.0);
    }

    #[test]
    fn test_run_cycle_stride_larger_than_walk() {
        let config = MotionConfig::default();
        let walk = WalkCycle::generate(&config);
        let run = RunCycle::generate(&config);

        let walk_distance = walk.keyframes.last().unwrap().position.x;
        let run_distance = run.keyframes.last().unwrap().position.x;

        assert!(run_distance > walk_distance * 1.2);
    }

    #[test]
    fn test_idle_pose_generation() {
        let config = MotionConfig::default();
        let pose = IdlePose::generate(0, &config);
        assert!(pose.weight_shift >= -1.0 && pose.weight_shift <= 1.0);
        assert!(pose.breathing_intensity >= 0.0 && pose.breathing_intensity <= 1.0);
    }

    #[test]
    fn test_idle_poses_vary() {
        let config = MotionConfig::default();
        let pose0 = IdlePose::generate(0, &config);
        let pose1 = IdlePose::generate(1, &config);
        let pose2 = IdlePose::generate(2, &config);

        // At least some poses should differ
        assert!(pose0.position != pose1.position || pose0.rotation != pose1.rotation);
        assert!(pose1.position != pose2.position || pose1.rotation != pose2.rotation);
    }

    #[test]
    fn test_gesture_wave_generation() {
        let gesture = Gesture::generate(GestureType::Wave);
        assert_eq!(gesture.gesture_type, GestureType::Wave);
        assert!(!gesture.keyframes.is_empty());
        assert!(gesture.duration > 0.0);
    }

    #[test]
    fn test_gesture_point_generation() {
        let gesture = Gesture::generate(GestureType::Point);
        assert_eq!(gesture.gesture_type, GestureType::Point);
        assert!(!gesture.keyframes.is_empty());
    }

    #[test]
    fn test_gesture_shrug_generation() {
        let gesture = Gesture::generate(GestureType::Shrug);
        assert_eq!(gesture.gesture_type, GestureType::Shrug);
        assert!(!gesture.keyframes.is_empty());
    }

    #[test]
    fn test_gesture_nod_generation() {
        let gesture = Gesture::generate(GestureType::Nod);
        assert_eq!(gesture.gesture_type, GestureType::Nod);
        assert!(!gesture.keyframes.is_empty());
    }

    #[test]
    fn test_gesture_shake_generation() {
        let gesture = Gesture::generate(GestureType::Shake);
        assert_eq!(gesture.gesture_type, GestureType::Shake);
        assert!(!gesture.keyframes.is_empty());
    }

    #[test]
    fn test_gesture_wave_keyframes_monotonic() {
        let gesture = Gesture::generate(GestureType::Wave);
        for i in 1..gesture.keyframes.len() {
            assert!(gesture.keyframes[i].time >= gesture.keyframes[i - 1].time);
        }
    }

    #[test]
    fn test_gesture_starts_and_ends_neutral() {
        let gesture = Gesture::generate(GestureType::Wave);
        let first = &gesture.keyframes[0];
        let last = &gesture.keyframes[gesture.keyframes.len() - 1];
        assert_eq!(first.position, Vec3::ZERO);
        assert_eq!(first.rotation, Quat::IDENTITY);
        assert_eq!(last.position, Vec3::ZERO);
        assert_eq!(last.rotation, Quat::IDENTITY);
    }

    #[test]
    fn test_walk_cycle_deterministic() {
        let config = MotionConfig::default();
        let walk1 = WalkCycle::generate(&config);
        let walk2 = WalkCycle::generate(&config);

        assert_eq!(walk1.keyframes.len(), walk2.keyframes.len());
        for i in 0..walk1.keyframes.len() {
            assert_eq!(walk1.keyframes[i].time, walk2.keyframes[i].time);
            assert_eq!(walk1.keyframes[i].position, walk2.keyframes[i].position);
        }
    }

    #[test]
    fn test_scale_affects_walk_distance() {
        let config_small = MotionConfig {
            scale: 0.5,
            seed: 42,
        };
        let config_large = MotionConfig {
            scale: 2.0,
            seed: 42,
        };

        let walk_small = WalkCycle::generate(&config_small);
        let walk_large = WalkCycle::generate(&config_large);

        let dist_small = walk_small.keyframes.last().unwrap().position.x;
        let dist_large = walk_large.keyframes.last().unwrap().position.x;

        assert!(dist_large > dist_small * 3.0);
    }

    #[test]
    fn test_gesture_all_types_valid() {
        let types = vec![
            GestureType::Wave,
            GestureType::Point,
            GestureType::Shrug,
            GestureType::Nod,
            GestureType::Shake,
        ];

        for gesture_type in types {
            let gesture = Gesture::generate(gesture_type);
            assert_eq!(gesture.gesture_type, gesture_type);
            assert!(gesture.keyframes.len() > 2);
            assert!(gesture.duration > 0.0);
        }
    }
}
