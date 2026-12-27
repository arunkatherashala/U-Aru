//! JSON serialization module for KORE Studio data structures.
//!
//! Provides JSON format support with optional pretty-printing and compression.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// JSON serialization error type
#[derive(Debug, Clone, PartialEq)]
pub enum JsonError {
    SerializationFailed(String),
    DeserializationFailed(String),
    InvalidJson(String),
    CompressionFailed(String),
}

impl std::fmt::Display for JsonError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            JsonError::SerializationFailed(msg) => write!(f, "JSON serialization failed: {}", msg),
            JsonError::DeserializationFailed(msg) => write!(f, "JSON deserialization failed: {}", msg),
            JsonError::InvalidJson(msg) => write!(f, "Invalid JSON: {}", msg),
            JsonError::CompressionFailed(msg) => write!(f, "JSON compression failed: {}", msg),
        }
    }
}

impl std::error::Error for JsonError {}

/// JSON serializer with support for pretty-printing and compression
pub struct JsonSerializer {
    pretty: bool,
    compress: bool,
}

impl JsonSerializer {
    /// Create a new JSON serializer with default settings (compact, no compression)
    pub fn new() -> Self {
        Self {
            pretty: false,
            compress: false,
        }
    }

    /// Enable pretty-printing for human-readable output
    pub fn with_pretty(mut self, pretty: bool) -> Self {
        self.pretty = pretty;
        self
    }

    /// Enable compression (note: in production, this would use gzip or similar)
    pub fn with_compression(mut self, compress: bool) -> Self {
        self.compress = compress;
        self
    }

    /// Serialize a value to JSON bytes
    pub fn serialize<T: Serialize>(&self, value: &T) -> Result<Vec<u8>, JsonError> {
        let json_string = if self.pretty {
            serde_json::to_string_pretty(value)
                .map_err(|e| JsonError::SerializationFailed(e.to_string()))?
        } else {
            serde_json::to_string(value)
                .map_err(|e| JsonError::SerializationFailed(e.to_string()))?
        };

        let bytes = json_string.into_bytes();

        if self.compress {
            // Simulate compression by using a simple flag
            let mut compressed = vec![1u8]; // 1 = compressed marker
            compressed.extend_from_slice(&bytes);
            Ok(compressed)
        } else {
            Ok(bytes)
        }
    }

    /// Deserialize JSON bytes to a value
    pub fn deserialize<T: for<'de> Deserialize<'de>>(
        &self,
        data: &[u8],
    ) -> Result<T, JsonError> {
        let bytes = if self.compress && !data.is_empty() && data[0] == 1u8 {
            &data[1..]
        } else {
            data
        };

        let json_string = String::from_utf8(bytes.to_vec())
            .map_err(|e| JsonError::InvalidJson(e.to_string()))?;

        serde_json::from_str(&json_string)
            .map_err(|e| JsonError::DeserializationFailed(e.to_string()))
    }

    /// Serialize with metadata
    pub fn serialize_with_metadata<T: Serialize>(
        &self,
        value: &T,
        version: (u32, u32, u32),
    ) -> Result<Vec<u8>, JsonError> {
        let json_val = serde_json::to_value(value)
            .map_err(|e| JsonError::SerializationFailed(e.to_string()))?;

        let mut metadata = serde_json::json!({
            "__version__": format!("{}.{}.{}", version.0, version.1, version.2),
            "__compressed__": self.compress,
            "__data__": json_val,
        });

        let result = if self.pretty {
            serde_json::to_string_pretty(&metadata)
                .map_err(|e| JsonError::SerializationFailed(e.to_string()))?
        } else {
            serde_json::to_string(&metadata)
                .map_err(|e| JsonError::SerializationFailed(e.to_string()))?
        };

        Ok(result.into_bytes())
    }

    /// Get serialization statistics
    pub fn get_stats(&self) -> JsonSerializationStats {
        JsonSerializationStats {
            pretty: self.pretty,
            compressed: self.compress,
        }
    }

    /// Validate JSON format
    pub fn validate_json(data: &[u8]) -> Result<(), JsonError> {
        let json_string = String::from_utf8(data.to_vec())
            .map_err(|e| JsonError::InvalidJson(e.to_string()))?;
        serde_json::from_str::<serde_json::Value>(&json_string)
            .map_err(|e| JsonError::InvalidJson(e.to_string()))?;
        Ok(())
    }

    /// Pretty-print JSON data for debugging
    pub fn pretty_print(data: &[u8]) -> Result<String, JsonError> {
        let json_string = String::from_utf8(data.to_vec())
            .map_err(|e| JsonError::InvalidJson(e.to_string()))?;
        let value: serde_json::Value = serde_json::from_str(&json_string)
            .map_err(|e| JsonError::InvalidJson(e.to_string()))?;
        serde_json::to_string_pretty(&value)
            .map_err(|e| JsonError::SerializationFailed(e.to_string()))
    }
}

impl Default for JsonSerializer {
    fn default() -> Self {
        Self::new()
    }
}

/// Statistics about JSON serialization
#[derive(Debug, Clone, PartialEq)]
pub struct JsonSerializationStats {
    pub pretty: bool,
    pub compressed: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Serialize, Deserialize, Debug, PartialEq)]
    struct TestData {
        name: String,
        value: i32,
        active: bool,
    }

    #[test]
    fn test_json_serializer_creation() {
        let serializer = JsonSerializer::new();
        assert!(!serializer.pretty);
        assert!(!serializer.compress);
    }

    #[test]
    fn test_json_serializer_pretty() {
        let serializer = JsonSerializer::new().with_pretty(true);
        assert!(serializer.pretty);
    }

    #[test]
    fn test_json_serializer_compression() {
        let serializer = JsonSerializer::new().with_compression(true);
        assert!(serializer.compress);
    }

    #[test]
    fn test_json_serialize_basic() {
        let serializer = JsonSerializer::new();
        let data = TestData {
            name: "test".to_string(),
            value: 42,
            active: true,
        };
        let result = serializer.serialize(&data);
        assert!(result.is_ok());
        let bytes = result.unwrap();
        assert!(!bytes.is_empty());
    }

    #[test]
    fn test_json_serialize_deserialize_roundtrip() {
        let serializer = JsonSerializer::new();
        let data = TestData {
            name: "roundtrip".to_string(),
            value: 100,
            active: false,
        };
        let serialized = serializer.serialize(&data).unwrap();
        let deserialized: TestData = serializer.deserialize(&serialized).unwrap();
        assert_eq!(deserialized, data);
    }

    #[test]
    fn test_json_serialize_pretty() {
        let serializer = JsonSerializer::new().with_pretty(true);
        let data = TestData {
            name: "pretty".to_string(),
            value: 42,
            active: true,
        };
        let serialized = serializer.serialize(&data).unwrap();
        let json_string = String::from_utf8(serialized).unwrap();
        assert!(json_string.contains('\n'));
    }

    #[test]
    fn test_json_serialize_compact() {
        let serializer = JsonSerializer::new().with_pretty(false);
        let data = TestData {
            name: "compact".to_string(),
            value: 42,
            active: true,
        };
        let serialized = serializer.serialize(&data).unwrap();
        let json_string = String::from_utf8(serialized).unwrap();
        assert!(!json_string.contains('\n'));
    }

    #[test]
    fn test_json_serialize_with_compression() {
        let serializer = JsonSerializer::new().with_compression(true);
        let data = TestData {
            name: "compressed".to_string(),
            value: 50,
            active: true,
        };
        let serialized = serializer.serialize(&data).unwrap();
        assert_eq!(serialized[0], 1u8); // compression marker
    }

    #[test]
    fn test_json_deserialize_with_compression() {
        let serializer = JsonSerializer::new().with_compression(true);
        let data = TestData {
            name: "compressed_roundtrip".to_string(),
            value: 60,
            active: false,
        };
        let serialized = serializer.serialize(&data).unwrap();
        let deserialized: TestData = serializer.deserialize(&serialized).unwrap();
        assert_eq!(deserialized, data);
    }

    #[test]
    fn test_json_serialize_with_metadata() {
        let serializer = JsonSerializer::new();
        let data = TestData {
            name: "metadata".to_string(),
            value: 42,
            active: true,
        };
        let result = serializer.serialize_with_metadata(&data, (1, 0, 0));
        assert!(result.is_ok());
        let bytes = result.unwrap();
        let json_string = String::from_utf8(bytes).unwrap();
        assert!(json_string.contains("__version__"));
        assert!(json_string.contains("1.0.0"));
    }

    #[test]
    fn test_json_validate_valid() {
        let valid_json = r#"{"name":"test","value":42,"active":true}"#.as_bytes();
        assert!(JsonSerializer::validate_json(valid_json).is_ok());
    }

    #[test]
    fn test_json_validate_invalid() {
        let invalid_json = b"not valid json";
        assert!(JsonSerializer::validate_json(invalid_json).is_err());
    }

    #[test]
    fn test_json_pretty_print() {
        let serializer = JsonSerializer::new();
        let data = TestData {
            name: "pretty_print".to_string(),
            value: 42,
            active: true,
        };
        let serialized = serializer.serialize(&data).unwrap();
        let pretty = JsonSerializer::pretty_print(&serialized);
        assert!(pretty.is_ok());
        let pretty_str = pretty.unwrap();
        assert!(pretty_str.contains('\n'));
    }

    #[test]
    fn test_json_error_serialization_failed() {
        let err = JsonError::SerializationFailed("test".to_string());
        assert_eq!(err.to_string(), "JSON serialization failed: test");
    }

    #[test]
    fn test_json_error_deserialization_failed() {
        let err = JsonError::DeserializationFailed("bad data".to_string());
        assert_eq!(err.to_string(), "JSON deserialization failed: bad data");
    }

    #[test]
    fn test_json_error_invalid_json() {
        let err = JsonError::InvalidJson("malformed".to_string());
        assert_eq!(err.to_string(), "Invalid JSON: malformed");
    }

    #[test]
    fn test_json_error_compression_failed() {
        let err = JsonError::CompressionFailed("compress".to_string());
        assert_eq!(err.to_string(), "JSON compression failed: compress");
    }

    #[test]
    fn test_json_stats() {
        let serializer = JsonSerializer::new().with_pretty(true).with_compression(true);
        let stats = serializer.get_stats();
        assert!(stats.pretty);
        assert!(stats.compressed);
    }

    #[test]
    fn test_json_stats_default() {
        let serializer = JsonSerializer::new();
        let stats = serializer.get_stats();
        assert!(!stats.pretty);
        assert!(!stats.compressed);
    }

    #[test]
    fn test_json_serialize_numbers() {
        let serializer = JsonSerializer::new();
        let data = TestData {
            name: "numbers".to_string(),
            value: i32::MAX,
            active: false,
        };
        let serialized = serializer.serialize(&data).unwrap();
        let deserialized: TestData = serializer.deserialize(&serialized).unwrap();
        assert_eq!(deserialized.value, i32::MAX);
    }

    #[test]
    fn test_json_serialize_strings() {
        let serializer = JsonSerializer::new();
        let data = TestData {
            name: "test with special chars: \"quoted\" and \\backslash".to_string(),
            value: 1,
            active: true,
        };
        let serialized = serializer.serialize(&data).unwrap();
        let deserialized: TestData = serializer.deserialize(&serialized).unwrap();
        assert_eq!(deserialized.name, data.name);
    }

    #[test]
    fn test_json_default_creation() {
        let serializer = JsonSerializer::default();
        assert!(!serializer.pretty);
        assert!(!serializer.compress);
    }

    #[test]
    fn test_json_chain_config() {
        let serializer = JsonSerializer::new()
            .with_pretty(true)
            .with_compression(false);
        assert!(serializer.pretty);
        assert!(!serializer.compress);
    }

    #[test]
    fn test_json_error_clone() {
        let err1 = JsonError::SerializationFailed("test".to_string());
        let err2 = err1.clone();
        assert_eq!(err1, err2);
    }

    #[test]
    fn test_json_serialize_empty_string() {
        let serializer = JsonSerializer::new();
        let data = TestData {
            name: String::new(),
            value: 0,
            active: false,
        };
        let serialized = serializer.serialize(&data).unwrap();
        let deserialized: TestData = serializer.deserialize(&serialized).unwrap();
        assert_eq!(deserialized.name, "");
    }

    #[test]
    fn test_json_multiple_roundtrips() {
        let serializer = JsonSerializer::new();
        let mut current = TestData {
            name: "iteration0".to_string(),
            value: 0,
            active: true,
        };

        for i in 1..5 {
            let serialized = serializer.serialize(&current).unwrap();
            current = serializer.deserialize(&serialized).unwrap();
            current.value = i;
        }

        assert_eq!(current.value, 4);
    }
}
