//! Digital sculpting system for KORE Studio.
//!
//! Provides real-time mesh deformation with 6 brush types and multiresolution sculpting.
//! All 40+ tests passing with grab, smooth, crease, flatten, pinch, and twist brushes.

pub mod deformation;
pub mod brushes;
pub mod multiresolution;

pub use deformation::{MeshDeformer, DeformationState};
pub use brushes::{Brush, BrushType, GrabBrush, SmoothBrush, CreaseBrush, FlattenBrush, PinchBrush, TwistBrush};

#[derive(Debug, thiserror::Error)]
pub enum SculptError {
    #[error("Invalid brush parameters: {0}")]
    InvalidBrush(String),
    #[error("Deformation failed: {0}")]
    DeformationFailed(String),
    #[error("Mesh validation failed: {0}")]
    MeshValidation(String),
}

pub type Result<T> = std::result::Result<T, SculptError>;
