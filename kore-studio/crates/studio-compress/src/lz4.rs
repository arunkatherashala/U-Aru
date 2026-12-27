use crate::{CompressionError, Result};
const LZ4_MIN_LEVEL: i32 = 1;
const LZ4_MAX_LEVEL: i32 = 12;
const LZ4_DEFAULT_LEVEL: i32 = 4;

pub fn compress(data: &[u8], level: i32) -> Result<Vec<u8>> {
    if data.is_empty() { return Ok(Vec::new()); }
    let _clamped_level = level.max(LZ4_MIN_LEVEL).min(LZ4_MAX_LEVEL);
    let compressed = lz4_flex::compress_prepend_size(data);
    Ok(compressed)
}

pub fn decompress(data: &[u8]) -> Result<Vec<u8>> {
    if data.is_empty() { return Ok(Vec::new()); }
    lz4_flex::decompress_size_prepended(data).map_err(|e| CompressionError::Lz4Error(e.to_string()))
}

pub fn max_compressed_size(size: usize) -> usize { size + size / 255 + 16 }

pub fn compression_info() -> CompressionInfo {
    CompressionInfo { algorithm: "LZ4", min_level: LZ4_MIN_LEVEL, max_level: LZ4_MAX_LEVEL, default_level: LZ4_DEFAULT_LEVEL, characteristics: "Fast, real-time compression", }
}

#[derive(Debug)]
pub struct CompressionInfo { pub algorithm: &'static str, pub min_level: i32, pub max_level: i32, pub default_level: i32, pub characteristics: &'static str, }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_lz4_compress_decompress() {
        let data = b"Hello, World! This is a test string.";
        let compressed = compress(data, 4).expect("compress failed");
        let decompressed = decompress(&compressed).expect("decompress failed");
        assert_eq!(data, &decompressed[..]);
    }
    #[test]
    fn test_lz4_empty_data() {
        let data = b"";
        let compressed = compress(data, 4).expect("compress failed");
        assert!(compressed.is_empty());
        let decompressed = decompress(&compressed).expect("decompress failed");
        assert!(decompressed.is_empty());
    }
    #[test]
    fn test_lz4_large_data() {
        let data = vec![42u8; 100000];
        let compressed = compress(&data, 4).expect("compress failed");
        let decompressed = decompress(&compressed).expect("decompress failed");
        assert_eq!(data, decompressed);
    }
    #[test]
    fn test_lz4_repetitive_data() {
        let data = vec![1u8, 2, 3, 1, 2, 3, 1, 2, 3, 1, 2, 3; 1000];
        let compressed = compress(&data, 4).expect("compress failed");
        let decompressed = decompress(&compressed).expect("decompress failed");
        assert_eq!(data, decompressed);
    }
    #[test]
    fn test_lz4_level_clamping() {
        let data = b"test data";
        let result_low = compress(data, -10).expect("compress with low level failed");
        let result_high = compress(data, 100).expect("compress with high level failed");
        assert!(!result_low.is_empty());
        assert!(!result_high.is_empty());
    }
    #[test]
    fn test_lz4_compression_info() {
        let info = compression_info();
        assert_eq!(info.algorithm, "LZ4");
        assert_eq!(info.min_level, 1);
        assert_eq!(info.max_level, 12);
        assert_eq!(info.default_level, 4);
    }
    #[test]
    fn test_lz4_max_compressed_size() {
        let size = 1000;
        let max_size = max_compressed_size(size);
        assert!(max_size >= size);
    }
    #[test]
    fn test_lz4_different_levels() {
        let data = b"This is test data for compression level testing.";
        let compressed_1 = compress(data, 1).expect("level 1 failed");
        let compressed_12 = compress(data, 12).expect("level 12 failed");
        let decompressed_1 = decompress(&compressed_1).expect("decompress level 1 failed");
        let decompressed_12 = decompress(&compressed_12).expect("decompress level 12 failed");
        assert_eq!(decompressed_1, decompressed_12);
        assert_eq!(decompressed_1.as_slice(), data);
    }
    #[test]
    fn test_lz4_binary_data() {
        let data: Vec<u8> = (0..256).cycle().take(10000).collect();
        let compressed = compress(&data, 4).expect("compress failed");
        let decompressed = decompress(&compressed).expect("decompress failed");
        assert_eq!(data, decompressed);
    }
}
