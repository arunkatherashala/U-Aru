//! USD/OpenUSD Interchange Support for KORE Studio
//!
//! This crate provides comprehensive USD (Universal Scene Description) support,
//! enabling interchange with Pixar's OpenUSD ecosystem.
//!
//! # Modules
//!
//! * [`usd_io`] - USD file I/O operations
//! * [`usd_schema`] - USD schema mapping and type conversion
//! * [`usd_materials`] - Material interchange and MaterialX export/import
//! * [`usd_animation`] - Animation export and layer-based animation

pub mod usd_io;
pub mod usd_schema;
pub mod usd_materials;
pub mod usd_animation;

pub use usd_io::{UsdIo, UsdLayer, UsdComposition, FileFormat};
pub use usd_schema::{UsdSchema, PrimType, PropertyAccess, AttributeValue};
pub use usd_materials::{MaterialInterchange, TextureReference, ShaderBinding};
pub use usd_animation::{AnimationExport, KeyframeData, LayerAnimation};

use thiserror::Error;

/// USD Interchange errors
#[derive(Error, Debug)]
pub enum UsdError {
    #[error("I/O error: {0}")]
    IoError(String),

    #[error("Schema error: {0}")]
    SchemaError(String),

    #[error("Material error: {0}")]
    MaterialError(String),

    #[error("Animation error: {0}")]
    AnimationError(String),

    #[error("Serialization error: {0}")]
    SerializationError(String),

    #[error("Round-trip fidelity error: {0}")]
    FidelityError(String),

    #[error("Composition error: {0}")]
    CompositionError(String),

    #[error("Validation error: {0}")]
    ValidationError(String),
}

/// Result type for USD operations
pub type Result<T> = std::result::Result<T, UsdError>;

/// USD document with deterministic export
#[derive(Clone, Debug)]
pub struct UsdDocument {
    layers: Vec<UsdLayer>,
    metadata: DocumentMetadata,
}

/// Document metadata for USD
#[derive(Clone, Debug, Default)]
pub struct DocumentMetadata {
    pub version: String,
    pub created: Option<String>,
    pub modified: Option<String>,
    pub author: Option<String>,
}

impl UsdDocument {
    /// Create a new USD document
    pub fn new() -> Self {
        Self {
            layers: vec![UsdLayer::default()],
            metadata: DocumentMetadata::default(),
        }
    }

    /// Add a layer to the document
    pub fn add_layer(&mut self, layer: UsdLayer) {
        self.layers.push(layer);
    }

    /// Get all layers
    pub fn layers(&self) -> &[UsdLayer] {
        &self.layers
    }

    /// Get mutable access to layers
    pub fn layers_mut(&mut self) -> &mut Vec<UsdLayer> {
        &mut self.layers
    }

    /// Set document metadata
    pub fn set_metadata(&mut self, metadata: DocumentMetadata) {
        self.metadata = metadata;
    }

    /// Get document metadata
    pub fn metadata(&self) -> &DocumentMetadata {
        &self.metadata
    }
}

impl Default for UsdDocument {
    fn default() -> Self {
        Self::new()
    }
}
