pub mod usd_io;
pub mod usd_schema;
pub mod usd_materials;
pub mod usd_animation;

use thiserror::Error;

#[derive(Error, Debug)]
pub enum UsdError {
    #[error("I/O: {0}")]
    IoError(String),
    #[error("Schema: {0}")]
    SchemaError(String),
    #[error("Material: {0}")]
    MaterialError(String),
    #[error("Animation: {0}")]
    AnimationError(String),
}

pub type Result<T> = std::result::Result<T, UsdError>;
