//! Hair and cloth simulation for KORE Studio.
//!
//! * [`hair_sim`] handles hair strand dynamics with gravity, wind, and collision.
//! * [`hair_styling`] manages guide hair curves, interpolation, and styling controls.
//! * [`cloth_advanced`] provides seam/tear simulation, contact, and wrinkles.
//! * [`cloth_materials`] defines fabric properties and anisotropic behavior.
//! * [`grooming_tools`] offers brush-based sculpting and batch operations.
//!
//! All simulations are deterministic, cacheable, and production-quality.
//! No clock, no random numbers unless seeded; threads work in fixed order.

mod cloth_advanced;
mod cloth_materials;
mod grooming_tools;
mod hair_sim;
mod hair_styling;

pub use cloth_advanced::{ClothCache, ClothConstraint, ClothMesh, ClothSimulator, ClothVertex, TearEvent};
pub use cloth_materials::{AnisotropicFriction, ClothMaterial, FabricType};
pub use grooming_tools::{BrushMode, GroomingBrush, GroomingSystem, StrandBatch};
pub use hair_sim::{HairCollider, HairSimulator, Strand, StrandSegment};
pub use hair_styling::{GuideHair, HairInterpolator, HairStyling};
pub use glam::Vec3;
