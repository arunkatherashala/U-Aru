//! Advanced material systems for KORE Studio.
//!
//! * [`node_system`] provides 50+ node types for procedural material generation,
//!   supporting complex workflows with deterministic evaluation.
//! * [`pbr_materials`] implements physically-based rendering material evaluation
//!   with metallic, roughness, and normal mapping support.
//! * [`material_library`] manages material presets and catalogs with serialization
//!   and quick asset lookup.
//! * [`baking`] handles texture baking operations, including normal map generation
//!   and texture space conversion.

pub mod node_system;
pub mod pbr_materials;
pub mod material_library;
pub mod baking;

pub use node_system::{
    Node, NodeType, NodeGraph, GraphOutput, MaterialNode, ArithmeticNode,
    ColorNode, VectorNode, SamplerNode, UtilityNode,
};
pub use pbr_materials::{PBRMaterial, PBRProperties, MetallicWorkflow, SpecularWorkflow};
pub use material_library::{MaterialLibrary, MaterialPreset, MaterialCatalog};
pub use baking::{TextureBaker, BakeTarget, NormalBakingMode};
