//! Studio Animation Tools: Advanced animation tooling for KORE Studio.
//!
//! **Workstream 20: Animation Tools (20 features, 350h estimated)**
//!
//! Core modules:
//! 1. **graph_editor.rs** - Animation graph editor
//!    - Node-based animation state machine
//!    - Transition rules and conditions
//!    - Blend trees for locomotion
//!    - Animation parameter system
//!    - 20+ tests
//!
//! 2. **curve_editor.rs** - Animation curve manipulation
//!    - Bezier curve editing
//!    - Tangent control (smooth, corner)
//!    - Curve presets (ease-in, ease-out, etc.)
//!    - Multi-curve editing
//!    - 20+ tests
//!
//! 3. **motion_paths.rs** - Motion path animation
//!    - Spline-based path creation
//!    - Path-based character movement
//!    - Rotation along path
//!    - 15+ tests
//!
//! 4. **procedural_anim.rs** - Procedural animation
//!    - Procedural walk cycles
//!    - Idle variation generation
//!    - Gesture synthesis from curves
//!    - 15+ tests
//!
//! Requirements:
//! - Deterministic animation
//! - Smooth curve interpolation
//! - 70+ tests total

pub mod graph_editor;
pub mod curve_editor;
pub mod motion_paths;
pub mod procedural_anim;

// Re-exports for convenience
pub use graph_editor::{AnimGraph, AnimState, StateTransition, TransitionCondition, ComparisonOp, ParamValue, BlendTreeNode};
pub use curve_editor::{BezierCurve, Keyframe, TangentType, CurvePreset, MultiCurveEditor};
pub use motion_paths::{MotionPath, PathControlPoint, CharacterMotion, PathAnimator};
pub use procedural_anim::{ProcWalkCycle, WalkCycleParams, ProcKeyframe, IdleVariation, GestureSynthesizer};

/// Animation tools configuration
#[derive(Clone, Debug)]
pub struct AnimToolsConfig {
    pub enable_deterministic_mode: bool,
    pub curve_interpolation_quality: u32,
    pub max_animation_duration: f32,
}

impl Default for AnimToolsConfig {
    fn default() -> Self {
        AnimToolsConfig {
            enable_deterministic_mode: true,
            curve_interpolation_quality: 10,
            max_animation_duration: 300.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_config_default() {
        let config = AnimToolsConfig::default();
        assert!(config.enable_deterministic_mode);
        assert_eq!(config.curve_interpolation_quality, 10);
        assert_eq!(config.max_animation_duration, 300.0);
    }

    #[test]
    fn test_config_deterministic_mode() {
        let config = AnimToolsConfig {
            enable_deterministic_mode: true,
            ..Default::default()
        };
        assert!(config.enable_deterministic_mode);
    }

    #[test]
    fn test_library_re_exports() {
        // Verify key types are accessible from lib root
        let _graph = AnimGraph::new();
        let _curve = BezierCurve::new("test".to_string());
        let _path = MotionPath::new();
    }

    #[test]
    fn test_animation_graph_integration() {
        let mut graph = AnimGraph::new();
        let idle = graph.add_state("idle".to_string(), 1.5);
        let walk = graph.add_state("walk".to_string(), 0.8);
        
        graph.add_transition(idle, walk, vec![
            TransitionCondition {
                param_name: "speed".to_string(),
                op: ComparisonOp::Greater,
                value: ParamValue::Float(0.5),
            }
        ], 0.2);
        
        graph.set_parameter("speed".to_string(), ParamValue::Float(0.5));
        graph.update(0.016);
        
        assert_eq!(graph.get_current_state(), walk);
    }

    #[test]
    fn test_deterministic_all_modules() {
        // Animation Graph
        let mut graph = AnimGraph::new();
        let _state = graph.add_state("test".to_string(), 1.0);
        graph.update(0.016);
        let time1 = graph.get_state_time();
        
        // Curve Editing
        let mut curve = BezierCurve::new("test".to_string());
        curve.add_keyframe(Keyframe::new(0.0, 0.0));
        curve.add_keyframe(Keyframe::new(1.0, 1.0));
        let val1 = curve.evaluate(0.5);
        let val2 = curve.evaluate(0.5);
        
        // Motion Paths
        let mut path = MotionPath::new();
        path.add_position(glam::Vec3::ZERO);
        path.add_position(glam::Vec3::X);
        let pos1 = path.evaluate_position(0.5);
        let pos2 = path.evaluate_position(0.5);
        
        // All should be deterministic
        assert_eq!(time1, 0.016);
        assert_eq!(val1, val2);
        assert_eq!(pos1, pos2);
    }
}
