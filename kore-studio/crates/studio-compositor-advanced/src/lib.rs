//! Advanced compositing engine for KORE Studio.
//!
//! Provides a complete compositing pipeline with:
//! * DAG-based node graph (50+ node types)
//! * Professional color grading (curves, HSV, color wheels)
//! * Advanced keying (chroma, luma, edge-based)
//! * Distortion and lens effects
//! * Bezier-based rotoscope masking
//! * VFX nodes (glow, motion blur, DOF)
//! * AOV rendering and denoising

pub mod comp_editor;
pub mod color_grading;
pub mod keying;
pub mod distortion;
pub mod rotoscope;
pub mod vfx_nodes;
pub mod rendering;

pub use comp_editor::{CompositorGraph, Node, NodeId, NodeType, Edge, EdgeId};
pub use color_grading::{ColorGrader, CurvePoint, HueSaturation, ColorWheel};
pub use keying::{KeyingNode, KeyType, ChromaKey, LumaKey, EdgeKey};
pub use distortion::{DistortionNode, LensDistortion, Displacement};
pub use rotoscope::{Rotoscope, BezierMask, KeyframeData};
pub use vfx_nodes::{VFXNode, VFXType, GlowEffect, MotionBlur, DepthOfField};
pub use rendering::{AOVRenderer, Denoiser, RenderPass};

/// Error type for compositor operations
#[derive(Debug, Clone, PartialEq)]
pub enum CompositorError {
    InvalidNode(NodeId),
    InvalidEdge(EdgeId),
    CyclicDependency,
    IncompatibleTypes,
    RenderFailed(String),
    DecodingFailed(String),
}

impl std::fmt::Display for CompositorError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CompositorError::InvalidNode(n) => write!(f, "invalid node: {:?}", n),
            CompositorError::InvalidEdge(e) => write!(f, "invalid edge: {:?}", e),
            CompositorError::CyclicDependency => write!(f, "cyclic dependency detected"),
            CompositorError::IncompatibleTypes => write!(f, "incompatible node types"),
            CompositorError::RenderFailed(s) => write!(f, "render failed: {}", s),
            CompositorError::DecodingFailed(s) => write!(f, "decoding failed: {}", s),
        }
    }
}

impl std::error::Error for CompositorError {}

pub type Result<T> = std::result::Result<T, CompositorError>;
