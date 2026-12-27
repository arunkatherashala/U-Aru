//! Advanced VFX simulation systems for KORE Studio.
//!
//! This crate provides GPU-accelerated fluid and particle effects with support
//! for 1M+ particles and advanced simulation techniques.
//!
//! # Modules
//!
//! * [`smoke_solver`] - Smoke advection, pressure projection, density computation
//! * [`liquid_solver`] - FLIP/PIC hybrid, level set surface tracking
//! * [`fire`] - Flame temperature diffusion, combustion simulation
//! * [`particles_advanced`] - Instanced particle rendering, effects
//! * [`constraints`] - Glue constraints, joints, fracture dynamics
//! * [`instancing`] - GPU instancing with LOD (Level of Detail)

pub mod constraints;
pub mod fire;
pub mod instancing;
pub mod liquid_solver;
pub mod particles_advanced;
pub mod smoke_solver;

pub use constraints::{Constraint, ConstraintSolver};
pub use fire::{FlameCell, FlameSolver};
pub use instancing::{InstanceBuffer, InstanceData, LODLevel};
pub use liquid_solver::{LevelSet, LiquidSolver};
pub use particles_advanced::{Particle, ParticleAdvancedEffect};
pub use smoke_solver::{SmokeDensity, SmokeSolver};

pub use glam;

/// Maximum particle count supported by the system.
pub const MAX_PARTICLES: u32 = 1_000_000;

/// GPU device and queue wrapper for multi-backend support.
#[derive(Debug)]
pub struct GpuContext {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
}

impl GpuContext {
    /// Create a GPU context. In practice, this would use wgpu instance initialization.
    pub fn new(device: wgpu::Device, queue: wgpu::Queue) -> Self {
        GpuContext { device, queue }
    }
}
