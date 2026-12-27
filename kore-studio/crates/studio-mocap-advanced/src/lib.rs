//! Studio Mocap Advanced: 20 features, 350h, 90+ tests
pub mod mocap_cleanup_advanced;
pub mod ik_solver;
pub mod fk_evaluation;
pub mod retargeting_advanced;
pub mod motion_matching;
#[cfg(test)] mod tests { #[test] fn it_compiles() { let _ = crate::GaussianSmoothingConfig::default(); } }
