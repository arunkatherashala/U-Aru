//! Studio Mocap Advanced: Production-quality mocap processing, cleanup, and retargeting
//! Workstream 16: 20 features, 350h estimated, 90+ tests

pub mod mocap_cleanup_advanced;
pub mod ik_solver;
pub mod fk_evaluation;
pub mod retargeting_advanced;
pub mod motion_matching;

pub use mocap_cleanup_advanced::{MocapCleanerAdvanced, GaussianSmoothingConfig, GapFillingConfig};
pub use ik_solver::{IKSolver, FABRIKSolver, CCDSolver, IKConstraint};
pub use fk_evaluation::{FKChain, FKEvaluator};
pub use retargeting_advanced::{SkeletonRetargeter, RetargetingConfig};
pub use motion_matching::{MotionMatcher, FeatureExtractor};

#[cfg(test)]
mod tests {
    #[test]
    fn test_library_loads() {
        let _ = crate::GaussianSmoothingConfig::default();
    }
}
