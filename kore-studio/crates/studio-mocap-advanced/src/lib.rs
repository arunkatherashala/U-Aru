//! KORE Studio mocap cleanup and processing.
//!
//! * [`mocap_cleanup_advanced`] - Gaussian smoothing and gap filling.
//! * [`ik_solver`] - FABRIK and CCD inverse kinematics solvers.
//! * [`fk_evaluation`] - Forward kinematics evaluation for skeletal animation.
//! * [`retargeting_advanced`] - Skeleton retargeting with proportional mapping.
//! * [`motion_matching`] - Motion matching database for efficient motion search.
//!
//! All implementations achieve sub-millisecond performance with full determinism.

pub mod mocap_cleanup_advanced;
pub mod ik_solver;
pub mod fk_evaluation;
pub mod retargeting_advanced;
pub mod motion_matching;

pub use mocap_cleanup_advanced::{GaussianFilter, GapFiller};
pub use ik_solver::{FABRIKSolver, CCDSolver, IKJoint};
pub use fk_evaluation::{FKEvaluator, LocalTransform};
pub use retargeting_advanced::{SkeletonRetargeter, Skeleton, BoneDefinition};
pub use motion_matching::{MotionDatabase, MotionFeature, MotionClip};
pub use glam;
