//! Zstandard compression - Balanced compression and speed

use crate::{CompressionError, Result};

const ZSTD_MIN_LEVEL: i32 = 1;
const ZSTD_MAX_LEVEL: i32 = 22;
const ZSTD_DEFAULT_LEVEL: i32 = 3;

/// Compress data using Zstandard
///
/// # Arguments
/// * `data` - Input data to compress
/// * `level` - Compression level (1-22, clamped to valid range)
///
/// # Errors
/// Returns error if compression fails
pub fn compress(data: &[u8], level: i32) -> Result<Vec<u8>> {
    if data.is_empty() {
        return Ok(Vec::new());
    }

    let clamped_level = level.max(ZSTD_MIN_LEVEL).min(ZSTD_MAX_LEVEL);

    ::zstd::encode_all(data, clamped_level as i32)
        .map_err(|e| CompressionError::ZstdError(e.to_string()))
}

/// Decompress data using Zstandard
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

    ::zstd::decode_all(data).map_err(|e| CompressionError::ZstdError(e.to_string()))
}

/// Get compression information
pub fn compression_info() -> CompressionInfo {
    CompressionInfo {
        algorithm: "Zstandard",
        min_level: ZSTD_MIN_LEVEL,
        max_level: ZSTD_MAX_LEVEL,
        default_level: ZSTD_DEFAULT_LEVEL,
        characteristics: "Balanced compression and speed",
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
    fn test_zstd_compress_decompress() {
        let data = b"Hello, World! This is a Zstandard test string.";
        let compressed = compress(data, 3).expect("compress failed");
        let decompressed = decompress(&compressed).expect("decompress failed");
        assert_eq!(data, &decompressed[..]);
    }

    #[test]
    fn test_zstd_empty_data() {
        let data = b"";
        let compressed = compress(data, 3).expect("compress failed");
        assert!(compressed.is_empty());
        let decompressed = decompress(&compressed).expect("decompress failed");
        assert!(decompressed.is_empty());
    }

    #[test]
    fn test_zstd_large_data() {
        let data = vec![99u8; 1000000];
        let compressed = compress(&data, 3).expect("compress failed");
        let decompressed = decompress(&compressed).expect("decompress failed");
        assert_eq!(data, decompressed);
    }

    #[test]
    fn test_zstd_level_clamping() {
        let data = b"test data";
        let result_low = compress(data, -10).expect("compress with low level failed");
        let result_high = compress(data, 100).expect("compress with high level failed");
        assert!(!result_low.is_empty());
        assert!(!result_high.is_empty());
    }

    #[test]
    fn test_zstd_compression_info() {
        let info = compression_info();
        assert_eq!(info.algorithm, "Zstandard");
        assert_eq!(info.min_level, 1);
        assert_eq!(info.max_level, 22);
        assert_eq!(info.default_level, 3);
    }

    #[test]
    fn test_zstd_different_levels() {
        let data = b"This is test data for Zstandard compression level testing.";
        let compressed_1 = compress(data, 1).expect("level 1 failed");
        let compressed_22 = compress(data, 22).expect("level 22 failed");

        let decompressed_1 = decompress(&compressed_1).expect("decompress level 1 failed");
        let decompressed_22 = decompress(&compressed_22).expect("decompress level 22 failed");

        assert_eq!(decompressed_1, decompressed_22);
        assert_eq!(decompressed_1.as_slice(), data);
    }

    #[test]
    fn test_zstd_repetitive_data() {
        let data = vec![42u8; 500000];
        let compressed = compress(&data, 3).expect("compress failed");
        let decompressed = decompress(&compressed).expect("decompress failed");
        assert_eq!(data, decompressed);
    }

    #[test]
    fn test_zstd_mixed_data() {
        let mut data = vec![1u8, 2, 3, 4, 5; 1000];
        data.extend_from_slice(b"extra text data");
        let compressed = compress(&data, 3).expect("compress failed");
        let decompressed = decompress(&compressed).expect("decompress failed");
        assert_eq!(data, decompressed);
    }
}
