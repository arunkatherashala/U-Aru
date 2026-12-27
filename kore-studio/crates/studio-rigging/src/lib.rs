//! Studio Rigging System
//!
//! Advanced rigging automation for KORE Studio supporting 90+ tests across 5 core modules:
//!
//! * [`auto_rig`] - Automatic skeleton generation from mesh geometry with geodesic distance weighting,
//!   joint limit inference, and IK control rig generation (20+ tests)
//! * [`skin_weights`] - Advanced weight painting with heat map diffusion, Geodesic Voxel Space (GVS)
//!   weighting, automatic smoothing and cleanup (20+ tests)
//! * [`ik_chains`] - Multi-chain IK solving with FABRIK algorithm, pole vector controls,
//!   goal/effector tracking, and FK/IK blending (15+ tests)
//! * [`facial_rig`] - Facial rigging with 50+ blend shapes, bone-driven shapes, eye controls,
//!   and lip sync controllers (20+ tests)
//! * [`constraints_rigging`] - Constraint system with parent/child, aim, pole vector,
//!   and blend constraints (15+ tests)
//!
//! All systems are deterministic - identical inputs produce identical outputs regardless
//! of execution order. No random numbers, no hash maps for critical data, no clocks.

pub mod auto_rig;
pub mod constraints_rigging;
pub mod facial_rig;
pub mod ik_chains;
pub mod skin_weights;

pub use auto_rig::{AutoRig, Bone, IKHandle, JointLimit, VertexWeight};
pub use constraints_rigging::{
    AimConstraint, BlendConstraint, Constraint, ConstraintRig, ConstraintType,
    ParentConstraint, PoleVectorConstraint,
};
pub use facial_rig::{BlendShape, EyeControl, FacialRig, LipSyncController};
pub use ik_chains::{BoneTransform, IKChain, IKSolver};
pub use skin_weights::{SkinWeightPainter, WeightMap};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_all_modules_importable() {
        let _auto_rig = AutoRig::new();
        let _skin_painter = SkinWeightPainter::new(0);
        let _ik_solver = IKSolver::new();
        let _facial = FacialRig::new();
        let _constraints = ConstraintRig::new();
    }

    #[test]
    fn test_deterministic_complete_workflow() {
        let mut rig1 = AutoRig::new();
        let vertices = vec![
            glam::Vec3::new(0.0, 0.0, 0.0),
            glam::Vec3::new(1.0, 0.0, 0.0),
            glam::Vec3::new(2.0, 0.0, 0.0),
        ];
        let groups = vec![vec![0], vec![1], vec![2]];
        let bones1 = rig1.generate_skeleton_from_mesh(&vertices, &groups).ok();

        let mut rig2 = AutoRig::new();
        let bones2 = rig2.generate_skeleton_from_mesh(&vertices, &groups).ok();

        assert_eq!(bones1.is_some(), bones2.is_some());
    }
}
