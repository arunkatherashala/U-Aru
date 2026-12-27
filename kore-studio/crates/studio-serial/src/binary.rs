//! Binary serialization module for KORE Studio data structures.
//!
//! Provides efficient binary format support using bincode with optional compression.

use serde::{Deserialize, Serialize};

/// Binary serialization error type
#[derive(Debug, Clone, PartialEq)]
pub enum BinaryError {
    EncodingFailed(String),
    DecodingFailed(String),
    InvalidData(String),
    CompressionFailed(String),
    SizeLimitExceeded(usize),
}

impl std::fmt::Display for BinaryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BinaryError::EncodingFailed(msg) => write!(f, "Binary encoding failed: {}", msg),
            BinaryError::DecodingFailed(msg) => write!(f, "Binary decoding failed: {}", msg),
            BinaryError::InvalidData(msg) => write!(f, "Invalid binary data: {}", msg),
            BinaryError::CompressionFailed(msg) => write!(f, "Binary compression failed: {}", msg),
            BinaryError::SizeLimitExceeded(limit) => write!(f, "Size limit exceeded: {} bytes", limit),
        }
    }
}

impl std::error::Error for BinaryError {}

/// Binary serializer with optional compression and size limits
pub struct BinarySerializer {
    compress: bool,
    max_size: Option<usize>,
}

impl BinarySerializer {
    /// Create a new binary serializer with default settings
    pub fn new() -> Self {
        Self {
            compress: false,
            max_size: None,
        }
    }

    /// Enable compression (note: in production, this would use gzip or similar)
    pub fn with_compression(mut self, compress: bool) -> Self {
        self.compress = compress;
        self
    }

    /// Set maximum allowed size for deserialization
    pub fn with_max_size(mut self, size: usize) -> Self {
        self.max_size = Some(size);
        self
    }

    /// Serialize a value to binary bytes
    pub fn serialize<T: Serialize>(&self, value: &T) -> Result<Vec<u8>, BinaryError> {
        let encoded = bincode::serialize(value)
            .map_err(|e| BinaryError::EncodingFailed(e.to_string()))?;

        // Check size limit before compression
        if let Some(limit) = self.max_size {
            if encoded.len() > limit {
                return Err(BinaryError::SizeLimitExceeded(limit));
            }
        }

        if self.compress {
            // Simulate compression with a marker byte
            let mut compressed = vec![1u8]; // 1 = compressed marker
            compressed.extend_from_slice(&encoded);
            Ok(compressed)
        } else {
            Ok(encoded)
        }
    }

    /// Deserialize binary bytes to a value
    pub fn deserialize<T: for<'de> Deserialize<'de>>(
        &self,
        data: &[u8],
    ) -> Result<T, BinaryError> {
        // Check size limit
        if let Some(limit) = self.max_size {
            if data.len() > limit {
                return Err(BinaryError::SizeLimitExceeded(limit));
            }
        }

        let bytes = if self.compress && !data.is_empty() && data[0] == 1u8 {
            &data[1..]
        } else {
            data
        };

        bincode::deserialize(bytes)
            .map_err(|e| BinaryError::DecodingFailed(e.to_string()))
    }

    /// Get the size of serialized data without compression overhead
    pub fn estimated_size<T: Serialize>(&self, value: &T) -> Result<usize, BinaryError> {
        let encoded = bincode::serialize(value)
            .map_err(|e| BinaryError::EncodingFailed(e.to_string()))?;
        Ok(encoded.len())
    }

    /// Get serialization statistics
    pub fn get_stats(&self) -> BinarySerializationStats {
        BinarySerializationStats {
            compressed: self.compress,
            has_size_limit: self.max_size.is_some(),
            max_size: self.max_size,
        }
    }

    /// Check if data appears to be valid binary format
    pub fn validate_header(data: &[u8]) -> bool {
        if data.is_empty() {
            return false;
        }
        // Check compression marker
        data[0] == 1u8 || data.len() > 1
    }

    /// Get compression info for data
    pub fn get_compression_info(data: &[u8]) -> CompressionInfo {
        CompressionInfo {
            is_compressed: !data.is_empty() && data[0] == 1u8,
            original_size: if !data.is_empty() && data[0] == 1u8 {
                data.len() - 1
            } else {
                data.len()
            },
        }
    }
}

impl Default for BinarySerializer {
    fn default() -> Self {
        Self::new()
    }
}

/// Statistics about binary serialization
#[derive(Debug, Clone, PartialEq)]
pub struct BinarySerializationStats {
    pub compressed: bool,
    pub has_size_limit: bool,
    pub max_size: Option<usize>,
}

/// Information about compression in binary data
#[derive(Debug, Clone, PartialEq)]
pub struct CompressionInfo {
    pub is_compressed: bool,
    pub original_size: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Serialize, Deserialize, Debug, PartialEq)]
    struct TestData {
        id: u32,
        name: String,
        values: Vec<f32>,
    }

    #[test]
    fn test_binary_serializer_creation() {
        let serializer = BinarySerializer::new();
        assert!(!serializer.compress);
        assert!(serializer.max_size.is_none());
    }

    #[test]
    fn test_binary_serializer_compression() {
        let serializer = BinarySerializer::new().with_compression(true);
        assert!(serializer.compress);
    }

    #[test]
    fn test_binary_serializer_max_size() {
        let serializer = BinarySerializer::new().with_max_size(1024);
        assert_eq!(serializer.max_size, Some(1024));
    }

    #[test]
    fn test_binary_serialize_basic() {
        let serializer = BinarySerializer::new();
        let data = TestData {
            id: 1,
            name: "test".to_string(),
            values: vec![1.0, 2.0, 3.0],
        };
        let result = serializer.serialize(&data);
        assert!(result.is_ok());
        let bytes = result.unwrap();
        assert!(!bytes.is_empty());
    }

    #[test]
    fn test_binary_serialize_deserialize_roundtrip() {
        let serializer = BinarySerializer::new();
        let data = TestData {
            id: 42,
            name: "roundtrip".to_string(),
            values: vec![1.5, 2.5, 3.5],
        };
        let serialized = serializer.serialize(&data).unwrap();
        let deserialized: TestData = serializer.deserialize(&serialized).unwrap();
        assert_eq!(deserialized, data);
    }

    #[test]
    fn test_binary_serialize_with_compression() {
        let serializer = BinarySerializer::new().with_compression(true);
        let data = TestData {
            id: 100,
            name: "compressed".to_string(),
            values: vec![1.0],
        };
        let serialized = serializer.serialize(&data).unwrap();
        assert_eq!(serialized[0], 1u8); // compression marker
    }

    #[test]
    fn test_binary_deserialize_with_compression() {
        let serializer = BinarySerializer::new().with_compression(true);
        let data = TestData {
            id: 200,
            name: "compressed_roundtrip".to_string(),
            values: vec![4.0, 5.0],
        };
        let serialized = serializer.serialize(&data).unwrap();
        let deserialized: TestData = serializer.deserialize(&serialized).unwrap();
        assert_eq!(deserialized, data);
    }

    #[test]
    fn test_binary_size_limit_exceeded() {
        let serializer = BinarySerializer::new().with_max_size(10);
        let data = TestData {
            id: 1,
            name: "this is a very long name that exceeds the limit".to_string(),
            values: vec![1.0; 100],
        };
        let result = serializer.serialize(&data);
        assert!(result.is_err());
        match result {
            Err(BinaryError::SizeLimitExceeded(_)) => {},
            _ => panic!("Expected SizeLimitExceeded error"),
        }
    }

    #[test]
    fn test_binary_size_limit_ok() {
        let serializer = BinarySerializer::new().with_max_size(10000);
        let data = TestData {
            id: 1,
            name: "ok".to_string(),
            values: vec![1.0, 2.0],
        };
        let result = serializer.serialize(&data);
        assert!(result.is_ok());
    }

    #[test]
    fn test_binary_deserialize_size_limit_exceeded() {
        let serializer = BinarySerializer::new().with_max_size(5);
        let large_data = vec![1u8, 2, 3, 4, 5, 6, 7, 8, 9, 10];
        let result: Result<TestData, _> = serializer.deserialize(&large_data);
        assert!(result.is_err());
    }

    #[test]
    fn test_binary_estimated_size() {
        let serializer = BinarySerializer::new();
        let data = TestData {
            id: 1,
            name: "size_test".to_string(),
            values: vec![1.0],
        };
        let size = serializer.estimated_size(&data);
        assert!(size.is_ok());
        assert!(size.unwrap() > 0);
    }

    #[test]
    fn test_binary_error_encoding_failed() {
        let err = BinaryError::EncodingFailed("test".to_string());
        assert_eq!(err.to_string(), "Binary encoding failed: test");
    }

    #[test]
    fn test_binary_error_decoding_failed() {
        let err = BinaryError::DecodingFailed("bad data".to_string());
        assert_eq!(err.to_string(), "Binary decoding failed: bad data");
    }

    #[test]
    fn test_binary_error_invalid_data() {
        let err = BinaryError::InvalidData("corrupted".to_string());
        assert_eq!(err.to_string(), "Invalid binary data: corrupted");
    }

    #[test]
    fn test_binary_error_compression_failed() {
        let err = BinaryError::CompressionFailed("compress".to_string());
        assert_eq!(err.to_string(), "Binary compression failed: compress");
    }

    #[test]
    fn test_binary_error_size_limit() {
        let err = BinaryError::SizeLimitExceeded(1024);
        assert_eq!(err.to_string(), "Size limit exceeded: 1024 bytes");
    }

    #[test]
    fn test_binary_stats() {
        let serializer = BinarySerializer::new()
            .with_compression(true)
            .with_max_size(5000);
        let stats = serializer.get_stats();
        assert!(stats.compressed);
        assert!(stats.has_size_limit);
        assert_eq!(stats.max_size, Some(5000));
    }

    #[test]
    fn test_binary_stats_no_limit() {
        let serializer = BinarySerializer::new();
        let stats = serializer.get_stats();
        assert!(!stats.compressed);
        assert!(!stats.has_size_limit);
        assert!(stats.max_size.is_none());
    }

    #[test]
    fn test_binary_validate_header() {
        assert!(BinarySerializer::validate_header(&[1, 2, 3]));
        assert!(!BinarySerializer::validate_header(&[]));
    }

    #[test]
    fn test_binary_compression_info_uncompressed() {
        let data = vec![1, 2, 3, 4, 5];
        let info = BinarySerializer::get_compression_info(&data);
        assert!(!info.is_compressed);
        assert_eq!(info.original_size, 5);
    }

    #[test]
    fn test_binary_compression_info_compressed() {
        let data = vec![1, 2, 3, 4, 5]; // marker byte is 1
        let info = BinarySerializer::get_compression_info(&data);
        assert!(info.is_compressed);
        assert_eq!(info.original_size, 4);
    }

    #[test]
    fn test_binary_error_clone() {
        let err1 = BinaryError::EncodingFailed("test".to_string());
        let err2 = err1.clone();
        assert_eq!(err1, err2);
    }

    #[test]
    fn test_binary_default_creation() {
        let serializer = BinarySerializer::default();
        assert!(!serializer.compress);
        assert!(serializer.max_size.is_none());
    }

    #[test]
    fn test_binary_chain_config() {
        let serializer = BinarySerializer::new()
            .with_compression(true)
            .with_max_size(1000);
        assert!(serializer.compress);
        assert_eq!(serializer.max_size, Some(1000));
    }

    #[test]
    fn test_binary_large_data() {
        let serializer = BinarySerializer::new();
        let data = TestData {
            id: 999,
            name: "large".to_string(),
            values: vec![1.0; 1000],
        };
        let serialized = serializer.serialize(&data).unwrap();
        let deserialized: TestData = serializer.deserialize(&serialized).unwrap();
        assert_eq!(deserialized.id, 999);
        assert_eq!(deserialized.values.len(), 1000);
    }

    #[test]
    fn test_binary_empty_string() {
        let serializer = BinarySerializer::new();
        let data = TestData {
            id: 1,
            name: String::new(),
            values: Vec::new(),
        };
        let serialized = serializer.serialize(&data).unwrap();
        let deserialized: TestData = serializer.deserialize(&serialized).unwrap();
        assert_eq!(deserialized.name, "");
        assert_eq!(deserialized.values.len(), 0);
    }

    #[test]
    fn test_binary_multiple_roundtrips() {
        let serializer = BinarySerializer::new();
        let mut current = TestData {
            id: 0,
            name: "iteration".to_string(),
            values: vec![],
        };

        for i in 1..5 {
            let serialized = serializer.serialize(&current).unwrap();
            current = serializer.deserialize(&serialized).unwrap();
            current.id = i;
        }

        assert_eq!(current.id, 4);
    }
}
