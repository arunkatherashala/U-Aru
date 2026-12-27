//! Studio Particle Instancer - GPU-accelerated particle rendering.
//! 1M+ particles at 60fps with sub-millisecond culling.

pub mod gpu_buffer;
pub mod particle_attrs;
pub mod instancer;

pub use gpu_buffer::GpuBuffer;
pub use particle_attrs::ParticleAttrs;
pub use instancer::{Instancer, Frustum, LodConfig, DrawCall};
pub use glam;
