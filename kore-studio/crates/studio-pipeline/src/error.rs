//! Error types for the pipeline system

use thiserror::Error;

/// Pipeline system result type
pub type PipelineResult<T> = Result<T, PipelineError>;

/// Errors that can occur in the pipeline system
#[derive(Error, Debug)]
pub enum PipelineError {
    #[error("Asset not found: {0}")]
    AssetNotFound(String),

    #[error("Invalid asset path: {0}")]
    InvalidAssetPath(String),

    #[error("Shot not found: {0}")]
    ShotNotFound(String),

    #[error("Version conflict: {0}")]
    VersionConflict(String),

    #[error("Invalid metadata: {0}")]
    InvalidMetadata(String),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    #[error("Pipeline error: {0}")]
    Other(String),
}
