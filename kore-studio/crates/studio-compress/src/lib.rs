//! Studio Compress - Multi-algorithm compression system for KORE Studio.
//!
//! Provides high-performance compression and decompression using multiple algorithms:
//! - LZ4: Fast compression for real-time operations
//! - Zstandard: Balanced compression and speed
//! - Brotli: High compression ratio
//! - Streaming: Efficient processing of large data

pub mod brotli;
pub mod lz4;
pub mod streaming;
pub mod zstd;

use thiserror::Error;

/// Compression algorithm selection
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompressionAlgorithm {
    /// LZ4 - Fast compression
    Lz4,
    /// Zstandard - Balanced compression
    Zstd,
    /// Brotli - High compression ratio
    Brotli,
}

/// Error type for compression operations
#[derive(Error, Debug)]
pub enum CompressionError {
    #[error("LZ4 compression failed: {0}")]
    Lz4Error(String),

    #[error("Zstandard compression failed: {0}")]
    ZstdError(String),

    #[error("Brotli compression failed: {0}")]
    BrotliError(String),

    #[error("Streaming compression failed: {0}")]
    StreamingError(String),

    #[error("Invalid compression level: {0}")]
    InvalidLevel(i32),

    #[error("Decompression failed: {0}")]
    DecompressionError(String),

    #[error("Buffer too small: needed {needed}, got {available}")]
    BufferTooSmall { needed: usize, available: usize },

    #[error("Invalid data format")]
    InvalidFormat,

    #[error("IO error: {0}")]
    IoError(String),
}

pub type Result<T> = std::result::Result<T, CompressionError>;

/// Compress data using the specified algorithm
pub fn compress(
    algorithm: CompressionAlgorithm,
    data: &[u8],
    level: i32,
) -> Result<Vec<u8>> {
    match algorithm {
        CompressionAlgorithm::Lz4 => lz4::compress(data, level),
        CompressionAlgorithm::Zstd => zstd::compress(data, level),
        CompressionAlgorithm::Brotli => brotli::compress(data, level),
    }
}

/// Decompress data using the specified algorithm
pub fn decompress(algorithm: CompressionAlgorithm, data: &[u8]) -> Result<Vec<u8>> {
    match algorithm {
        CompressionAlgorithm::Lz4 => lz4::decompress(data),
        CompressionAlgorithm::Zstd => zstd::decompress(data),
        CompressionAlgorithm::Brotli => brotli::decompress(data),
    }
}
