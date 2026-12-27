//! Studio Procedural Animation
//!
//! Procedural animation system for KORE Studio with deterministic walk/run cycles,
//! locomotion terrain adaptation, and parametric motion blending.
//!
//! Features:
//! - **Motion Synthesis**: Walk and run cycles with natural gaits, bounces, and gestures
//! - **Locomotion**: Terrain adaptation, stride adjustment, and balance control
//! - **Parameterized Motion**: Speed, intensity, and emotion blending with smooth transitions
//!
//! All motion is deterministic: identical parameters produce identical results.
//!
//! # Examples
//!
//! ```ignore
//! use studio_procedanim::motion_synthesis::WalkCycle;
//! use studio_procedanim::parameterized::ParametricMotion;
//!
//! let mut walk = WalkCycle::new(1.5, 1.2);  // stride_length, speed
//! walk.update(0.016);  // Update with 16ms frame time
//!
//! let vertical = walk.vertical_offset();
//! let forward = walk.forward_position();
//!
//! // Parametric motion with emotion blending
//! let mut motion = ParametricMotion::new();
//! motion.set_speed_target(0.7, 0.016);  // Target 70% speed
//! let bounce = motion.bounce_amplitude();
//! ```

pub mod motion_synthesis;
pub mod locomotion;
pub mod parameterized;

pub use motion_synthesis::{
    Phase, Keyframe, WalkCycle, RunCycle, Gesture,
};

pub use locomotion::{
    TerrainSlope, TerrainSurface, FootPlacement, StrideAdaptation,
    BalanceControl, ObstacleAdaptation,
};

pub use parameterized::{
    LocomotionState, Emotion, SpeedLevel, ParametricMotion,
    EasingCurve, MotionBlend,
};
