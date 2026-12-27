use crate::{CompressionAlgorithm, CompressionError, Result};
const DEFAULT_CHUNK_SIZE: usize = 65536;

pub struct StreamingCompressor { algorithm: CompressionAlgorithm, level: i32, chunk_size: usize, }
impl StreamingCompressor {
    pub fn new(algorithm: CompressionAlgorithm, level: i32) -> Self {
        Self { algorithm, level, chunk_size: DEFAULT_CHUNK_SIZE, }
    }
    pub fn with_chunk_size(mut self, chunk_size: usize) -> Self {
        self.chunk_size = chunk_size.max(1024);
        self
    }
    pub fn compress(&mut self, input: &[u8]) -> Result<Vec<u8>> {
        let mut output = Vec::new();
        for chunk in input.chunks(self.chunk_size) {
            let compressed = crate::compress(self.algorithm, chunk, self.level)?;
            output.extend_from_slice(&compressed);
        }
        Ok(output)
    }
    pub fn compress_chunked<F>(&mut self, input: &[u8], mut callback: F) -> Result<()>
    where F: FnMut(&[u8]) -> Result<()> {
        for chunk in input.chunks(self.chunk_size) {
            let compressed = crate::compress(self.algorithm, chunk, self.level)?;
            callback(&compressed)?;
        }
        Ok(())
    }
}

pub struct StreamingDecompressor { algorithm: CompressionAlgorithm, chunk_size: usize, }
impl StreamingDecompressor {
    pub fn new(algorithm: CompressionAlgorithm) -> Self {
        Self { algorithm, chunk_size: DEFAULT_CHUNK_SIZE, }
    }
    pub fn with_chunk_size(mut self, chunk_size: usize) -> Self {
        self.chunk_size = chunk_size.max(1024);
        self
    }
    pub fn decompress(&mut self, input: &[u8]) -> Result<Vec<u8>> {
        crate::decompress(self.algorithm, input)
    }
}

pub fn compression_ratio(original_size: usize, compressed_size: usize) -> f64 {
    if original_size == 0 { return 0.0; }
    (compressed_size as f64 / original_size as f64) * 100.0
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn test_streaming_compressor_basic() {
        let mut compressor = StreamingCompressor::new(CompressionAlgorithm::Lz4, 4);
        let data = b"test data for streaming compression";
        let compressed = compressor.compress(data).expect("compress failed");
        assert!(!compressed.is_empty());
    }
    #[test] fn test_streaming_compressor_lz4() {
        let mut compressor = StreamingCompressor::new(CompressionAlgorithm::Lz4, 4);
        let data = vec![42u8; 500000];
        let compressed = compressor.compress(&data).expect("compress failed");
        assert!(!compressed.is_empty());
    }
    #[test] fn test_streaming_compressor_zstd() {
        let mut compressor = StreamingCompressor::new(CompressionAlgorithm::Zstd, 3);
        let data = vec![99u8; 500000];
        let compressed = compressor.compress(&data).expect("compress failed");
        assert!(!compressed.is_empty());
    }
    #[test] fn test_streaming_compressor_brotli() {
        let mut compressor = StreamingCompressor::new(CompressionAlgorithm::Brotli, 11);
        let data = vec![77u8; 300000];
        let compressed = compressor.compress(&data).expect("compress failed");
        assert!(!compressed.is_empty());
    }
    #[test] fn test_streaming_decompressor_lz4() {
        let data = b"test data for decompression";
        let compressed = crate::lz4::compress(data, 4).expect("compress failed");
        let mut decompressor = StreamingDecompressor::new(CompressionAlgorithm::Lz4);
        let decompressed = decompressor.decompress(&compressed).expect("decompress failed");
        assert_eq!(data, &decompressed[..]);
    }
    #[test] fn test_streaming_decompressor_zstd() {
        let data = b"test data for zstd decompression";
        let compressed = crate::zstd::compress(data, 3).expect("compress failed");
        let mut decompressor = StreamingDecompressor::new(CompressionAlgorithm::Zstd);
        let decompressed = decompressor.decompress(&compressed).expect("decompress failed");
        assert_eq!(data, &decompressed[..]);
    }
    #[test] fn test_streaming_decompressor_brotli() {
        let data = b"test data for brotli decompression";
        let compressed = crate::brotli::compress(data, 11).expect("compress failed");
        let mut decompressor = StreamingDecompressor::new(CompressionAlgorithm::Brotli);
        let decompressed = decompressor.decompress(&compressed).expect("decompress failed");
        assert_eq!(data, &decompressed[..]);
    }
    #[test] fn test_streaming_compressor_chunked_callback() {
        let mut compressor = StreamingCompressor::new(CompressionAlgorithm::Lz4, 4);
        let data = vec![1u8; 200000];
        let mut collected = Vec::new();
        compressor.compress_chunked(&data, |chunk| {
            collected.extend_from_slice(chunk);
            Ok(())
        }).expect("chunked compress failed");
        assert!(!collected.is_empty());
    }
    #[test] fn test_streaming_compressor_custom_chunk_size() {
        let mut compressor = StreamingCompressor::new(CompressionAlgorithm::Zstd, 3).with_chunk_size(32768);
        let data = vec![42u8; 100000];
        let compressed = compressor.compress(&data).expect("compress failed");
        assert!(!compressed.is_empty());
    }
    #[test] fn test_streaming_decompressor_custom_chunk_size() {
        let data = vec![77u8; 50000];
        let compressed = crate::brotli::compress(&data, 11).expect("compress failed");
        let mut decompressor = StreamingDecompressor::new(CompressionAlgorithm::Brotli).with_chunk_size(16384);
        let decompressed = decompressor.decompress(&compressed).expect("decompress failed");
        assert_eq!(data, decompressed);
    }
    #[test] fn test_compression_ratio() {
        let original_size = 1000;
        let compressed_size = 500;
        let ratio = compression_ratio(original_size, compressed_size);
        assert!(ratio > 40.0 && ratio < 60.0);
    }
    #[test] fn test_compression_ratio_zero() {
        let ratio = compression_ratio(0, 100);
        assert_eq!(ratio, 0.0);
    }
    #[test] fn test_compression_ratio_no_compression() {
        let original_size = 1000;
        let compressed_size = 1000;
        let ratio = compression_ratio(original_size, compressed_size);
        assert_eq!(ratio, 100.0);
    }
    #[test] fn test_streaming_compressor_min_chunk_size() {
        let compressor = StreamingCompressor::new(CompressionAlgorithm::Lz4, 4).with_chunk_size(100);
        assert_eq!(compressor.chunk_size, 1024);
    }
    #[test] fn test_streaming_decompressor_min_chunk_size() {
        let decompressor = StreamingDecompressor::new(CompressionAlgorithm::Lz4).with_chunk_size(100);
        assert_eq!(decompressor.chunk_size, 1024);
    }
    #[test] fn test_streaming_empty_data() {
        let mut compressor = StreamingCompressor::new(CompressionAlgorithm::Lz4, 4);
        let data = b"";
        let compressed = compressor.compress(data).expect("compress failed");
        assert!(compressed.is_empty());
    }
}
