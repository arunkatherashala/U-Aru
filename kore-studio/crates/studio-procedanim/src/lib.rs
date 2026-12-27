//! Procedural Animation System for KORE Studio
//!
//! Generates natural, deterministic procedural animations including:
//! - **Motion Synthesis**: Walk cycles, run variations, idle poses, gestures
//! - **Locomotion**: Terrain adaptation, slope handling, footstep placement
//! - **Parameterized Motion**: Speed, intensity, emotion-based animation blending
//!
//! All animations are deterministic and can be driven by real-time parameters
//! for responsive, natural-looking character animation.

pub mod motion_synthesis;
pub mod locomotion;
pub mod parameterized;

pub use motion_synthesis::{
    MotionConfig, Keyframe, WalkCycle, RunCycle, IdlePose, Gesture, GestureType, MotionConfig as MotionSynthConfig,
};
pub use locomotion::{
    TerrainSample, TerrainQuery, FlatTerrain, HillyTerrain, AdaptedStep, LocomotionSystem,
};
pub use parameterized::{
    Emotion, EmotionState, MotionParameters, ParameterizedMotion, SpeedBlender, AnimationState,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_motion_synthesis_integration() {
        let config = MotionConfig::default();
        let walk = WalkCycle::generate(&config);
        let run = RunCycle::generate(&config);
        
        // Both cycles should be valid
        assert!(!walk.keyframes.is_empty());
        assert!(!run.keyframes.is_empty());
    }

    #[test]
    fn test_locomotion_integration() {
        let loco = LocomotionSystem::default();
        let terrain = FlatTerrain;
        
        let steps = loco.generate_footsteps(
            glam::vec3(0.0, 0.0, 0.0),
            glam::vec3(1.0, 0.0, 0.0),
            5,
            &terrain,
        );
        
        assert_eq!(steps.len(), 5);
    }

    #[test]
    fn test_parameterized_integration() {
        let params = MotionParameters::new(
            0.5,
            0.5,
            EmotionState::new(Emotion::Happy),
        );
        
        let motion = ParameterizedMotion::from_parameters(&params, 0.5);
        assert!(motion.position.is_finite());
    }

    #[test]
    fn test_complete_animation_pipeline() {
        // Create motion synthesis
        let config = MotionConfig::default();
        let walk = WalkCycle::generate(&config);
        
        // Create terrain
        let terrain = FlatTerrain;
        
        // Create locomotion
        let loco = LocomotionSystem::default();
        
        // Generate footsteps
        let steps = loco.generate_footsteps(
            glam::vec3(0.0, 0.0, 0.0),
            glam::vec3(1.0, 0.0, 0.0),
            3,
            &terrain,
        );
        
        // Create parameterized motion
        let params = MotionParameters::new(0.5, 0.5, EmotionState::new(Emotion::Neutral));
        let motion = ParameterizedMotion::from_parameters(&params, 0.5);
        
        // All components should work together
        assert!(!walk.keyframes.is_empty());
        assert_eq!(steps.len(), 3);
        assert!(motion.position.is_finite());
    }
}
