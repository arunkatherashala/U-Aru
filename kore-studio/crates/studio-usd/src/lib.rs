//! USD/OpenUSD Interchange Support for KORE Studio

pub mod usd_io;
pub mod usd_schema;
pub mod usd_materials;
pub mod usd_animation;

pub use usd_io::{UsdIo, UsdLayer, UsdComposition, FileFormat};
pub use usd_schema::{UsdSchema, PrimType, PropertyAccess, AttributeValue};
pub use usd_materials::{MaterialInterchange, TextureReference, ShaderBinding};
pub use usd_animation::{AnimationExport, KeyframeData, LayerAnimation};

use thiserror::Error;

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

pub type Result<T> = std::result::Result<T, UsdError>;

#[derive(Clone, Debug)]
pub struct UsdDocument {
    layers: Vec<UsdLayer>,
    metadata: DocumentMetadata,
}

#[derive(Clone, Debug, Default)]
pub struct DocumentMetadata {
    pub version: String,
    pub created: Option<String>,
    pub modified: Option<String>,
    pub author: Option<String>,
}

impl UsdDocument {
    pub fn new() -> Self {
        Self {
            layers: vec![UsdLayer::default()],
            metadata: DocumentMetadata::default(),
        }
    }

    pub fn add_layer(&mut self, layer: UsdLayer) {
        self.layers.push(layer);
    }

    pub fn layers(&self) -> &[UsdLayer] {
        &self.layers
    }

    pub fn layers_mut(&mut self) -> &mut Vec<UsdLayer> {
        &mut self.layers
    }

    pub fn set_metadata(&mut self, metadata: DocumentMetadata) {
        self.metadata = metadata;
    }

    pub fn metadata(&self) -> &DocumentMetadata {
        &self.metadata
    }
}

impl Default for UsdDocument {
    fn default() -> Self {
        Self::new()
    }
}