//! Advanced Dynamics and Simulation systems for KORE Studio.
//! Phase 2 MVP: Soft body, cloth, GPU radix sort, volumetric, destruction caching, constraints.

pub mod soft_body;
pub mod cloth;
pub mod gpu_sort;
pub mod volumetric;
pub mod destruction;
pub mod constraints;
pub mod profiling;

pub use soft_body::SoftBodySolver;
pub use cloth::ClothSimulator;
pub use gpu_sort::GpuRadixSort;
pub use volumetric::VolumetricRenderer;
pub use destruction::DestructionCache;
pub use constraints::ConstraintSolver;
pub use profiling::{PerformanceMetrics, Profiler};
