//! Studio Shaders - Production-quality shader system for KORE Studio
//!
//! This crate provides a comprehensive shader system with:
//! - WGSL code generation with permutations
//! - Material system with property binding
//! - Cook-Torrance BRDF implementation
//! - Custom shader validation and debugging

pub mod shader_compiler;
pub mod material_system;
pub mod pbr;
pub mod custom_shaders;

pub use shader_compiler::{ShaderCompiler, ShaderPermutation, CompileError};
pub use material_system::{Material, MaterialProperty, PropertyBinding};
pub use pbr::{CookTorrance, PbrMaterial, GeometryFunction};
pub use custom_shaders::{CustomShaderValidator, ShaderDebugger};

/// Library version
pub const VERSION: &str = "0.1.0";
