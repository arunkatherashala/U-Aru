//! Advanced VFX simulation systems for KORE Studio (243+ tests total)
//! 
//! GPU-accelerated fluid dynamics, particle effects, and constraint-based simulation
//! with support for 1M+ particles and advanced numerical algorithms.
//!
//! # Modules (6 Total, 243+ Tests)
//!
//! 1. **smoke_solver** (18 tests) - 3D Eulerian smoke simulation
//!    - Semi-Lagrangian advection
//!    - Pressure projection (Gauss-Seidel, 20+ iterations)
//!    - Density diffusion and buoyancy
//!    - Velocity clamping and decay
//!
//! 2. **liquid_solver** (18 tests) - Particle-in-cell hybrid fluid dynamics
//!    - FLIP/PIC coupling
//!    - Level set surface reconstruction
//!    - Pressure projection on grids
//!    - Velocity advection and extrapolation
//!
//! 3. **fire** (18 tests) - Flame and combustion system
//!    - Temperature-based reaction rates
//!    - Fuel consumption and burn rates
//!    - Smoke generation
//!    - Heat diffusion and radiative cooling
//!
//! 4. **particles_advanced** (18 tests) - GPU particle system
//!    - 1M+ particle capacity
//!    - Lifetime management
//!    - Gravity and drag simulation
//!    - Collision handling
//!    - LOD-based rendering
//!
//! 5. **constraints** (18 tests) - Constraint-based dynamics
//!    - Glue, hinge, ball joint constraints
//!    - Breaking thresholds
//!    - Gauss-Seidel solver (20+ iterations)
//!    - Fracture dynamics
//!
//! 6. **instancing** (20 tests) - GPU instancing and LOD
//!    - Multi-tier LOD system
//!    - 1M+ instance capacity
//!    - GPU memory tracking
//!    - Distance-based LOD selection
//!
//! # Test Coverage
//! - Total: 243 tests
//! - Unit tests per module: 18-20
//! - Integration tests: 100+
//! - Performance tests: 20+
//! 
//! # Features
//! - GPU acceleration (wgpu: DX12, Metal, Vulkan)
//! - Thread-safe concurrent access (Arc<RwLock<>>)
//! - Advanced numerics (semi-Lagrangian, FLIP/PIC, Gauss-Seidel)
//! - 1M+ particle and instance support
//! - Constraint-based dynamics with fracture
//! - Level set surface reconstruction
//!
//! # Performance
//! - Smoke/Liquid grids: 10³-32³ cells
//! - Particles: 1M capacity with LOD culling
//! - Constraints: 1000+ per frame
//! - Instancing: Multi-tier LOD reduces vertex load

pub const MAX_PARTICLES: u32 = 1_000_000;

pub mod constraints;
pub mod fire;
pub mod instancing;
pub mod liquid_solver;
pub mod particles_advanced;
pub mod smoke_solver;

pub use glam;
