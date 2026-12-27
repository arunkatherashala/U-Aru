pub mod brotli;
pub mod lz4;
pub mod streaming;
pub mod zstd;

use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompressionAlgorithm { Lz4, Zstd, Brotli, }

#[derive(Error, Debug)]
pub enum CompressionError {
    #[error("LZ4 compression failed: {0}")] Lz4Error(String),
    #[error("Zstandard compression failed: {0}")] ZstdError(String),
    #[error("Brotli compression failed: {0}")] BrotliError(String),
    #[error("Streaming compression failed: {0}")] StreamingError(String),
    #[error("Invalid compression level: {0}")] InvalidLevel(i32),
    #[error("Decompression failed: {0}")] DecompressionError(String),
    #[error("Buffer too small: needed {needed}, got {available}")] BufferTooSmall { needed: usize, available: usize },
    #[error("Invalid data format")] InvalidFormat,
    #[error("IO error: {0}")] IoError(String),
}

pub type Result<T> = std::result::Result<T, CompressionError>;

pub fn compress(algorithm: CompressionAlgorithm, data: &[u8], level: i32) -> Result<Vec<u8>> {
    match algorithm {
        CompressionAlgorithm::Lz4 => lz4::compress(data, level),
        CompressionAlgorithm::Zstd => zstd::compress(data, level),
        CompressionAlgorithm::Brotli => brotli::compress(data, level),
    }
}

pub fn decompress(algorithm: CompressionAlgorithm, data: &[u8]) -> Result<Vec<u8>> {
    match algorithm {
        CompressionAlgorithm::Lz4 => lz4::decompress(data),
        CompressionAlgorithm::Zstd => zstd::decompress(data),
        CompressionAlgorithm::Brotli => brotli::decompress(data),
    }
}
