//! Studio Animation Tools: Advanced animation tooling for KORE Studio.
//! 
//! Core modules:
//! - graph_editor: Node-based animation state machine
//! - curve_editor: Bezier curve editing  
//! - motion_paths: Spline-based motion paths
//! - procedural_anim: Procedural animation generation

pub mod graph_editor;
pub mod curve_editor;
pub mod motion_paths;
pub mod procedural_anim;

pub use graph_editor::{AnimGraph, ParamValue, ComparisonOp};
pub use curve_editor::BezierCurve;
pub use motion_paths::MotionPath;
pub use procedural_anim::ProcWalkCycle;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_library_imports() {
        let _graph = AnimGraph::new();
        let _curve = BezierCurve::new("test".to_string());
        let _path = MotionPath::new();
    }
    
    #[test]
    fn test_deterministic() {
        let mut g = AnimGraph::new();
        let _s = g.add_state("test".to_string(), 1.0);
        g.update(0.016);
        assert!((g.get_state_time() - 0.016).abs() < 1e-6);
    }
}
