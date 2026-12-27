//! VFX and fluid simulation systems for KORE Studio.
//!
//! * [`smoke_solver`] provides smoke and fog simulation with velocity advection,
//!   pressure projection, and density fields using GPU-accelerated MAC grids.
//! * [`liquid_solver`] implements FLIP/PIC liquid simulation with levelset surface
//!   tracking for splashes and thin sheets.
//! * [`fire`] handles flame propagation, fuel consumption, and explosion dynamics
//!   with temperature-based color rendering.
//! * [`particles_advanced`] offers advanced particle effects including instancing,
//!   collision, trails, and emission from arbitrary geometry.
//! * [`constraints`] provides physics constraints for destruction including glue
//!   bonds, joint constraints, and fracture generation.
//! * [`instancing`] implements GPU instancing for rendering millions of particles
//!   with per-instance variation and frustum culling.
//!
//! All solvers are deterministic frame caching friendly and GPU-accelerated where
//! possible. Supports 1M+ particles with high performance.

pub mod constraints;
pub mod fire;
pub mod instancing;
pub mod liquid_solver;
pub mod particles_advanced;
pub mod smoke_solver;

pub use constraints::{ConstraintType, GlueConstraint, JointConstraint, PhysicsConstraint};
pub use fire::{ExplosionForce, FlameCell, FireSolver};
pub use instancing::{InstanceBuffer, InstanceData, InstancingSystem};
pub use liquid_solver::{LiquidSolver, ParticleTransfer, SurfaceTracker};
pub use particles_advanced::{ParticleEmitter, ParticleForce, ParticleTrail, ParticlesAdvanced};
pub use smoke_solver::{DensityField, SmokeSolver, VelocityGrid};
