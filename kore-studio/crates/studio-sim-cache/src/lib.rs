//! Studio Simulation Cache and Playback
//!
//! High-performance, deterministic simulation caching with sub-millisecond frame access.
//! Supports frame-accurate seeking, interpolation, and multi-threaded cache baking.

pub mod baking;
pub mod cache_manager;
pub mod disk_io;
pub mod playback_cache;

pub use baking::{BakeProgress, BakeTask, BakingSystem};
pub use cache_manager::{CacheConfig, CacheEntry, CacheManager};
pub use disk_io::{DiskIo, IoConfig};
pub use playback_cache::{InterpolationMode, PlaybackCache};

use thiserror::Error;

#[derive(Error, Debug, Clone)]
pub enum CacheError {
    #[error("Cache not found: {0}")]
    NotFound(String),

    #[error("Invalid frame: {0}")]
    InvalidFrame(u32),

    #[error("IO error: {0}")]
    Io(String),

    #[error("Serialization error: {0}")]
    Serialization(String),

    #[error("Version mismatch: expected {expected}, found {found}")]
    VersionMismatch { expected: u32, found: u32 },

    #[error("Corrupted cache data")]
    CorruptedData,

    #[error("Bake operation failed: {0}")]
    BakeFailed(String),
}

pub type Result<T> = std::result::Result<T, CacheError>;
