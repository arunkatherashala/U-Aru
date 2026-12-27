pub mod hair_sim;
pub mod hair_styling;
pub mod cloth_advanced;
pub mod cloth_materials;
pub mod grooming_tools;

pub use hair_sim::{HairStrand, HairSystem, Verlet};
pub use hair_styling::{HairGuide, HairInterpolation, HairStyle};
pub use cloth_advanced::{ClothParticle, ClothMesh, ClothSimulation, TearEvent};
pub use cloth_materials::{FabricType, FabricMaterial, FrictionModel};
pub use grooming_tools::{HairBrush, BrushType, GroomingSystem};
