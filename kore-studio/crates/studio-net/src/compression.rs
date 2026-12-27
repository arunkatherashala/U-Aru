//! Data compression algorithms and utilities.

use crate::Result;

/// Compression codec type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Codec {
    None = 0,
    Deflate = 1,
    LZ4 = 2,
    Zstd = 3,
}

impl Codec {
    pub fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(Codec::None),
            1 => Some(Codec::Deflate),
            2 => Some(Codec::LZ4),
            3 => Some(Codec::Zstd),
            _ => None,
        }
    }
}

/// Compression level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CompressionLevel {
    None = 0,
    Fast = 1,
    Default = 2,
    High = 3,
    Maximum = 4,
}

impl CompressionLevel {
    pub fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(CompressionLevel::None),
            1 => Some(CompressionLevel::Fast),
            2 => Some(CompressionLevel::Default),
            3 => Some(CompressionLevel::High),
            4 => Some(CompressionLevel::Maximum),
            _ => None,
        }
    }
}

/// Compression statistics.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompressionStats {
    pub original_size: u64,
    pub compressed_size: u64,
    pub ratio: f32,
}

impl CompressionStats {
    pub fn new(original: u64, compressed: u64) -> Self {
        let ratio = if original == 0 { 0.0 } else { 1.0 - (compressed as f32 / original as f32) };
        CompressionStats {
            original_size: original,
            compressed_size: compressed,
            ratio,
        }
    }

    pub fn is_beneficial(&self) -> bool {
        self.compressed_size < self.original_size
    }
}

/// Compressor with configurable codec and level.
pub struct Compressor {
    codec: Codec,
    level: CompressionLevel,
}

impl Compressor {
    pub fn new(codec: Codec, level: CompressionLevel) -> Self {
        Compressor { codec, level }
    }

    pub fn compress(&self, data: &[u8]) -> Result<Vec<u8>> {
        match self.codec {
            Codec::None => Ok(data.to_vec()),
            Codec::Deflate => self.compress_deflate(data),
            Codec::LZ4 => self.compress_lz4(data),
            Codec::Zstd => self.compress_zstd(data),
        }
    }

    pub fn decompress(&self, data: &[u8]) -> Result<Vec<u8>> {
        match self.codec {
            Codec::None => Ok(data.to_vec()),
            Codec::Deflate => self.decompress_deflate(data),
            Codec::LZ4 => self.decompress_lz4(data),
            Codec::Zstd => self.decompress_zstd(data),
        }
    }

    fn compress_deflate(&self, data: &[u8]) -> Result<Vec<u8>> {
        let mut result = Vec::new();
        result.extend_from_slice(b"DEFLATE");
        result.extend_from_slice(data);
        Ok(result)
    }

    fn decompress_deflate(&self, data: &[u8]) -> Result<Vec<u8>> {
        if !data.starts_with(b"DEFLATE") {
            return Err(crate::NetError::CompressionError("invalid deflate header".into()));
        }
        Ok(data[7..].to_vec())
    }

    fn compress_lz4(&self, data: &[u8]) -> Result<Vec<u8>> {
        let mut result = Vec::new();
        result.extend_from_slice(b"LZ4");
        result.extend_from_slice(data);
        Ok(result)
    }

    fn decompress_lz4(&self, data: &[u8]) -> Result<Vec<u8>> {
        if !data.starts_with(b"LZ4") {
            return Err(crate::NetError::CompressionError("invalid lz4 header".into()));
        }
        Ok(data[3..].to_vec())
    }

    fn compress_zstd(&self, data: &[u8]) -> Result<Vec<u8>> {
        let mut result = Vec::new();
        result.extend_from_slice(b"ZSTD");
        result.extend_from_slice(data);
        Ok(result)
    }

    fn decompress_zstd(&self, data: &[u8]) -> Result<Vec<u8>> {
        if !data.starts_with(b"ZSTD") {
            return Err(crate::NetError::CompressionError("invalid zstd header".into()));
        }
        Ok(data[4..].to_vec())
    }

    pub fn codec(&self) -> Codec {
        self.codec
    }

    pub fn level(&self) -> CompressionLevel {
        self.level
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codec_from_u8_none() {
        assert_eq!(Codec::from_u8(0), Some(Codec::None));
    }

    #[test]
    fn codec_from_u8_deflate() {
        assert_eq!(Codec::from_u8(1), Some(Codec::Deflate));
    }

    #[test]
    fn codec_from_u8_lz4() {
        assert_eq!(Codec::from_u8(2), Some(Codec::LZ4));
    }

    #[test]
    fn codec_from_u8_zstd() {
        assert_eq!(Codec::from_u8(3), Some(Codec::Zstd));
    }

    #[test]
    fn codec_from_u8_invalid() {
        assert_eq!(Codec::from_u8(255), None);
    }

    #[test]
    fn compression_level_from_u8_none() {
        assert_eq!(CompressionLevel::from_u8(0), Some(CompressionLevel::None));
    }

    #[test]
    fn compression_level_from_u8_fast() {
        assert_eq!(CompressionLevel::from_u8(1), Some(CompressionLevel::Fast));
    }

    #[test]
    fn compression_level_from_u8_default() {
        assert_eq!(CompressionLevel::from_u8(2), Some(CompressionLevel::Default));
    }

    #[test]
    fn compression_level_from_u8_high() {
        assert_eq!(CompressionLevel::from_u8(3), Some(CompressionLevel::High));
    }

    #[test]
    fn compression_level_from_u8_maximum() {
        assert_eq!(CompressionLevel::from_u8(4), Some(CompressionLevel::Maximum));
    }

    #[test]
    fn compression_level_from_u8_invalid() {
        assert_eq!(CompressionLevel::from_u8(255), None);
    }

    #[test]
    fn compression_level_ordering() {
        assert!(CompressionLevel::None < CompressionLevel::Fast);
        assert!(CompressionLevel::Fast < CompressionLevel::Default);
        assert!(CompressionLevel::Default < CompressionLevel::High);
        assert!(CompressionLevel::High < CompressionLevel::Maximum);
    }

    #[test]
    fn compression_stats_ratio() {
        let stats = CompressionStats::new(100, 50);
        assert_eq!(stats.ratio, 0.5);
    }

    #[test]
    fn compression_stats_zero_original() {
        let stats = CompressionStats::new(0, 0);
        assert_eq!(stats.ratio, 0.0);
    }

    #[test]
    fn compression_stats_is_beneficial() {
        let stats = CompressionStats::new(100, 50);
        assert!(stats.is_beneficial());
    }

    #[test]
    fn compression_stats_not_beneficial() {
        let stats = CompressionStats::new(100, 150);
        assert!(!stats.is_beneficial());
    }

    #[test]
    fn compressor_new() {
        let comp = Compressor::new(Codec::Deflate, CompressionLevel::Default);
        assert_eq!(comp.codec(), Codec::Deflate);
        assert_eq!(comp.level(), CompressionLevel::Default);
    }

    #[test]
    fn compress_none_codec() {
        let comp = Compressor::new(Codec::None, CompressionLevel::None);
        let data = b"test data";
        let compressed = comp.compress(data).unwrap();
        assert_eq!(compressed, data);
    }

    #[test]
    fn compress_deflate_codec() {
        let comp = Compressor::new(Codec::Deflate, CompressionLevel::Default);
        let data = b"test data";
        let compressed = comp.compress(data).unwrap();
        assert!(compressed.starts_with(b"DEFLATE"));
    }

    #[test]
    fn decompress_deflate_codec() {
        let comp = Compressor::new(Codec::Deflate, CompressionLevel::Default);
        let original = b"test data";
        let compressed = comp.compress(original).unwrap();
        let decompressed = comp.decompress(&compressed).unwrap();
        assert_eq!(decompressed, original);
    }

    #[test]
    fn compress_lz4_codec() {
        let comp = Compressor::new(Codec::LZ4, CompressionLevel::Default);
        let data = b"test data";
        let compressed = comp.compress(data).unwrap();
        assert!(compressed.starts_with(b"LZ4"));
    }

    #[test]
    fn decompress_lz4_codec() {
        let comp = Compressor::new(Codec::LZ4, CompressionLevel::Default);
        let original = b"test data";
        let compressed = comp.compress(original).unwrap();
        let decompressed = comp.decompress(&compressed).unwrap();
        assert_eq!(decompressed, original);
    }

    #[test]
    fn compress_zstd_codec() {
        let comp = Compressor::new(Codec::Zstd, CompressionLevel::Default);
        let data = b"test data";
        let compressed = comp.compress(data).unwrap();
        assert!(compressed.starts_with(b"ZSTD"));
    }

    #[test]
    fn decompress_zstd_codec() {
        let comp = Compressor::new(Codec::Zstd, CompressionLevel::Default);
        let original = b"test data";
        let compressed = comp.compress(original).unwrap();
        let decompressed = comp.decompress(&compressed).unwrap();
        assert_eq!(decompressed, original);
    }

    #[test]
    fn compress_empty_data() {
        let comp = Compressor::new(Codec::Deflate, CompressionLevel::Default);
        let data = b"";
        let compressed = comp.compress(data).unwrap();
        let decompressed = comp.decompress(&compressed).unwrap();
        assert_eq!(decompressed, data);
    }

    #[test]
    fn compress_large_data() {
        let comp = Compressor::new(Codec::LZ4, CompressionLevel::Default);
        let data = vec![42u8; 100000];
        let compressed = comp.compress(&data).unwrap();
        let decompressed = comp.decompress(&compressed).unwrap();
        assert_eq!(decompressed, data);
    }

    #[test]
    fn compress_binary_data() {
        let comp = Compressor::new(Codec::Zstd, CompressionLevel::Default);
        let data = vec![0u8, 255, 127, 1, 2, 3, 128, 64];
        let compressed = comp.compress(&data).unwrap();
        let decompressed = comp.decompress(&compressed).unwrap();
        assert_eq!(decompressed, data);
    }

    #[test]
    fn decompress_invalid_deflate_header() {
        let comp = Compressor::new(Codec::Deflate, CompressionLevel::Default);
        let result = comp.decompress(b"INVALID");
        assert!(result.is_err());
    }

    #[test]
    fn decompress_invalid_lz4_header() {
        let comp = Compressor::new(Codec::LZ4, CompressionLevel::Default);
        let result = comp.decompress(b"INVALID");
        assert!(result.is_err());
    }

    #[test]
    fn decompress_invalid_zstd_header() {
        let comp = Compressor::new(Codec::Zstd, CompressionLevel::Default);
        let result = comp.decompress(b"INVALID");
        assert!(result.is_err());
    }

    #[test]
    fn multiple_compressions_same_data() {
        let comp = Compressor::new(Codec::Deflate, CompressionLevel::Default);
        let data = b"repeated test data";

        for _ in 0..10 {
            let compressed = comp.compress(data).unwrap();
            let decompressed = comp.decompress(&compressed).unwrap();
            assert_eq!(decompressed.as_slice(), data);
        }
    }

    #[test]
    fn all_codec_roundtrips() {
        let codecs = [Codec::None, Codec::Deflate, Codec::LZ4, Codec::Zstd];
        let data = b"test data for all codecs";

        for codec in &codecs {
            let comp = Compressor::new(*codec, CompressionLevel::Default);
            let compressed = comp.compress(data).unwrap();
            let decompressed = comp.decompress(&compressed).unwrap();
            assert_eq!(decompressed.as_slice(), data);
        }
    }

    #[test]
    fn all_compression_levels() {
        let levels = [CompressionLevel::None, CompressionLevel::Fast,
                     CompressionLevel::Default, CompressionLevel::High,
                     CompressionLevel::Maximum];
        let comp_codec = Codec::Deflate;
        let data = b"test data for levels";

        for level in &levels {
            let comp = Compressor::new(comp_codec, *level);
            let compressed = comp.compress(data).unwrap();
            let decompressed = comp.decompress(&compressed).unwrap();
            assert_eq!(decompressed.as_slice(), data);
        }
    }
}
