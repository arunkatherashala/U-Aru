//! Brotli compression - High compression ratio algorithm

use crate::{CompressionError, Result};
use std::io::{Read, Write};

const BROTLI_MIN_LEVEL: i32 = 0;
const BROTLI_MAX_LEVEL: i32 = 11;
const BROTLI_DEFAULT_LEVEL: i32 = 11;

/// Compress data using Brotli
///
/// # Arguments
/// * `data` - Input data to compress
/// * `level` - Compression level (0-11, clamped to valid range)
///
/// # Errors
/// Returns error if compression fails
pub fn compress(data: &[u8], level: i32) -> Result<Vec<u8>> {
    if data.is_empty() {
        return Ok(Vec::new());
    }

    let clamped_level = (level.max(BROTLI_MIN_LEVEL).min(BROTLI_MAX_LEVEL)) as u32;

    let mut compressed = Vec::new();
    let mut compressor =
        ::brotli::CompressorWriter::new(&mut compressed, 4096, clamped_level, 22);

    compressor
        .write_all(data)
        .map_err(|e| CompressionError::BrotliError(e.to_string()))?;

    compressor
        .flush()
        .map_err(|e| CompressionError::BrotliError(e.to_string()))?;

    Ok(compressed)
}

/// Decompress data using Brotli
///
/// # Arguments
/// * `data` - Compressed data
///
/// # Errors
/// Returns error if decompression fails
pub fn decompress(data: &[u8]) -> Result<Vec<u8>> {
    if data.is_empty() {
        return Ok(Vec::new());
    }

    let mut decompressed = Vec::new();
    let mut decompressor = ::brotli::Decompressor::new(data, 4096);

    decompressor
        .read_to_end(&mut decompressed)
        .map_err(|e| CompressionError::BrotliError(e.to_string()))?;

    Ok(decompressed)
}

/// Get compression information
pub fn compression_info() -> CompressionInfo {
    CompressionInfo {
        algorithm: "Brotli",
        min_level: BROTLI_MIN_LEVEL,
        max_level: BROTLI_MAX_LEVEL,
        default_level: BROTLI_DEFAULT_LEVEL,
        characteristics: "High compression ratio",
    }
}

#[derive(Debug)]
pub struct CompressionInfo {
    pub algorithm: &'static str,
    pub min_level: i32,
    pub max_level: i32,
    pub default_level: i32,
    pub characteristics: &'static str,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_brotli_compress_decompress() {
        let data = b"Hello, World! This is a Brotli test string.";
        let compressed = compress(data, 11).expect("compress failed");
        let decompressed = decompress(&compressed).expect("decompress failed");
        assert_eq!(data, &decompressed[..]);
    }

    #[test]
    fn test_brotli_empty_data() {
        let data = b"";
        let compressed = compress(data, 11).expect("compress failed");
        assert!(compressed.is_empty());
        let decompressed = decompress(&compressed).expect("decompress failed");
        assert!(decompressed.is_empty());
    }

    #[test]
    fn test_brotli_large_data() {
        let data = vec![77u8; 2000000];
        let compressed = compress(&data, 11).expect("compress failed");
        let decompressed = decompress(&compressed).expect("decompress failed");
        assert_eq!(data, decompressed);
    }

    #[test]
    fn test_brotli_level_clamping() {
        let data = b"test data";
        let result_low = compress(data, -10).expect("compress with low level failed");
        let result_high = compress(data, 100).expect("compress with high level failed");
        assert!(!result_low.is_empty());
        assert!(!result_high.is_empty());
    }

    #[test]
    fn test_brotli_compression_info() {
        let info = compression_info();
        assert_eq!(info.algorithm, "Brotli");
        assert_eq!(info.min_level, 0);
        assert_eq!(info.max_level, 11);
        assert_eq!(info.default_level, 11);
    }

    #[test]
    fn test_brotli_different_levels() {
        let data = b"This is test data for Brotli compression level testing.";
        let compressed_0 = compress(data, 0).expect("level 0 failed");
        let compressed_11 = compress(data, 11).expect("level 11 failed");

        let decompressed_0 = decompress(&compressed_0).expect("decompress level 0 failed");
        let decompressed_11 = decompress(&compressed_11).expect("decompress level 11 failed");

        assert_eq!(decompressed_0, decompressed_11);
        assert_eq!(decompressed_0.as_slice(), data);
    }

    #[test]
    fn test_brotli_repetitive_data() {
        let data = vec![88u8; 300000];
        let compressed = compress(&data, 11).expect("compress failed");
        let decompressed = decompress(&compressed).expect("decompress failed");
        assert_eq!(data, decompressed);
    }

    #[test]
    fn test_brotli_text_data() {
        let data = b"The quick brown fox jumps over the lazy dog. \
                     The quick brown fox jumps over the lazy dog. \
                     The quick brown fox jumps over the lazy dog.";
        let compressed = compress(data, 11).expect("compress failed");
        let decompressed = decompress(&compressed).expect("decompress failed");
        assert_eq!(data, &decompressed[..]);
    }

    #[test]
    fn test_brotli_mixed_data() {
        let mut data = vec![1u8, 2, 3, 4, 5, 6, 7, 8, 9, 10; 50000];
        data.extend_from_slice(b"mixed text content here");
        let compressed = compress(&data, 11).expect("compress failed");
        let decompressed = decompress(&compressed).expect("decompress failed");
        assert_eq!(data, decompressed);
    }
}
