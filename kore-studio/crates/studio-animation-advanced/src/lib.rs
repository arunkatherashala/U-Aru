/// Animation layering system with blending
pub mod layering;

/// Skeleton retargeting for animation transfer
pub mod retargeting;

/// Motion capture data cleanup and filtering
pub mod mocap_cleanup;

/// Easing functions for smooth interpolation
pub mod easing;

// Public exports
pub use layering::{
    AnimationFrame, AnimationLayer, AnimationStack, BlendMode,
};

pub use retargeting::{
    Retargeter, RetargetMapping, Skeleton, SkeletonBone,
};

pub use mocap_cleanup::{
    FilterType, MocapCleaner, MocapFrame,
};

pub use easing::{
    Easer, EasingType,
};

/// Library version
pub const VERSION: &str = "0.1.0";
