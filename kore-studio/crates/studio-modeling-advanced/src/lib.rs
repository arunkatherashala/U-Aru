//! Studio modeling advanced: Professional-grade 3D mesh modeling tools.
//!
//! This crate provides production-ready tools for advanced 3D mesh manipulation:
//! - [`geometry`]: Topological operations (extrude, inset, bevel) with clean vertex/edge management.
//! - [`boolean`]: CSG operations (union, difference, intersection) with robust mesh combination.
//! - [`uv_tools`]: UV mapping (unwrapping, packing) for efficient texture space utilization.

pub mod boolean;
pub mod geometry;
pub mod uv_tools;

pub use boolean::{BoolOp, BooleanMesh};
pub use geometry::{Bevel, BevelMode, Extrude, ExtrudeMode, Inset, InsetMode};
pub use uv_tools::{UvChart, UvPacker};

/// Errors from modeling operations.
#[derive(Debug, Clone, PartialEq)]
pub enum ModelingError {
    InvalidMesh(String),
    TopologyError(String),
    UvError(String),
    ComputationFailed(String),
}

impl std::fmt::Display for ModelingError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ModelingError::InvalidMesh(m) => write!(f, "invalid mesh: {}", m),
            ModelingError::TopologyError(m) => write!(f, "topology error: {}", m),
            ModelingError::UvError(m) => write!(f, "UV error: {}", m),
            ModelingError::ComputationFailed(m) => write!(f, "computation failed: {}", m),
        }
    }
}

impl std::error::Error for ModelingError {}

pub type Result<T> = std::result::Result<T, ModelingError>;
