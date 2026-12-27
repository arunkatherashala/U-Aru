//! Studio Mocap Advanced: Production-quality mocap processing, cleanup, and retargeting.
//!
//! This crate provides advanced motion capture processing capabilities:
//! - **mocap_cleanup_advanced**: Gaussian smoothing, gap filling, foot locking
//! - **ik_solver**: FABRIK and CCD inverse kinematics solvers
//! - **fk_evaluation**: Forward kinematics chain evaluation
//! - **retargeting_advanced**: Skeleton mapping and motion retargeting
//! - **motion_matching**: Similar pose detection and locomotion analysis
//!
//! All implementations prioritize sub-millisecond solver performance,
//! deterministic behavior, and production-grade quality.

pub mod mocap_cleanup_advanced;
pub mod ik_solver;
pub mod fk_evaluation;
pub mod retargeting_advanced;
pub mod motion_matching;

pub use mocap_cleanup_advanced::{
    MocapCleanerAdvanced, GaussianSmoothingConfig, GapFillingConfig,
};
pub use ik_solver::{IKSolver, FABRIKSolver, CCDSolver, IKConstraint};
pub use fk_evaluation::{FKChain, FKEvaluator};
pub use retargeting_advanced::{SkeletonRetargeter, RetargetingConfig};
pub use motion_matching::{MotionMatcher, FeatureExtractor};

#[cfg(test)]
mod tests {
    #[test]
    fn test_library_loads() {
        // Smoke test to verify library loads
        let _ = crate::GaussianSmoothingConfig::default();
    }
}
