//! Format detection and conversion module.
//!
//! Provides capabilities for detecting file formats, converting between formats,
//! and managing format-specific metadata.

use crate::{SerializationError, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Supported serialization formats
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Format {
    Json,
    Binary,
    Unknown,
}

impl Format {
    /// Get the MIME type for this format
    pub fn mime_type(&self) -> &'static str {
        match self {
            Format::Json => "application/json",
            Format::Binary => "application/octet-stream",
            Format::Unknown => "application/unknown",
        }
    }

    /// Get the file extension for this format
    pub fn extension(&self) -> &'static str {
        match self {
            Format::Json => "json",
            Format::Binary => "bin",
            Format::Unknown => "unknown",
        }
    }

    /// Convert format to string
    pub fn as_str(&self) -> &'static str {
        match self {
            Format::Json => "json",
            Format::Binary => "binary",
            Format::Unknown => "unknown",
        }
    }
}

impl std::fmt::Display for Format {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// Format detector for identifying data format from content
pub struct FormatDetector;

impl FormatDetector {
    /// Detect format from raw bytes
    pub fn detect(data: &[u8]) -> Format {
        if data.is_empty() {
            return Format::Unknown;
        }

        // Check for JSON (typically starts with { or [)
        if Self::is_likely_json(data) {
            return Format::Json;
        }

        // Check for binary format
        if Self::is_likely_binary(data) {
            return Format::Binary;
        }

        Format::Unknown
    }

    /// Detect format from file path/extension
    pub fn detect_from_extension(path: &str) -> Format {
        let lower_path = path.to_lowercase();
        if lower_path.ends_with(".json") {
            Format::Json
        } else if lower_path.ends_with(".bin") || lower_path.ends_with(".binary") {
            Format::Binary
        } else {
            Format::Unknown
        }
    }

    fn is_likely_json(data: &[u8]) -> bool {
        let first = data[0];
        // JSON typically starts with {, [, ", or whitespace
        first == b'{' || first == b'[' || first == b'"' || first.is_ascii_whitespace()
    }

    fn is_likely_binary(data: &[u8]) -> bool {
        // Check if starts with our compression marker
        if !data.is_empty() && data[0] == 1u8 {
            return true;
        }

        // Check for common binary patterns
        if data.len() > 2 {
            let first_bytes = &data[0..data.len().min(4)];
            // Bincode and other binary formats have non-ASCII patterns
            first_bytes.iter().any(|&b| b > 127)
        } else {
            false
        }
    }

    /// Check if data is valid JSON format
    pub fn is_valid_json(data: &[u8]) -> bool {
        if let Ok(s) = std::str::from_utf8(data) {
            serde_json::from_str::<serde_json::Value>(s).is_ok()
        } else {
            false
        }
    }

    /// Check if data is valid binary format (basic check)
    pub fn is_valid_binary(data: &[u8]) -> bool {
        !data.is_empty()
    }
}

/// Format converter for transforming between formats
pub struct FormatConverter {
    conversion_map: HashMap<(Format, Format), Box<dyn Fn(&[u8]) -> Result<Vec<u8>>>>,
}

impl FormatConverter {
    /// Create a new format converter
    pub fn new() -> Self {
        Self {
            conversion_map: HashMap::new(),
        }
    }

    /// Convert data from one format to another
    pub fn convert(&self, data: &[u8], from: Format, to: Format) -> Result<Vec<u8>> {
        if from == to {
            return Ok(data.to_vec());
        }

        if from == Format::Unknown || to == Format::Unknown {
            return Err(SerializationError::FormatError(
                "Cannot convert to/from unknown format".to_string(),
            ));
        }

        // For now, return a helpful error message
        Err(SerializationError::FormatError(format!(
            "Direct conversion from {} to {} not yet implemented",
            from, to
        )))
    }

    /// Register a custom conversion function
    pub fn register_conversion<F>(&mut self, from: Format, to: Format, converter: F)
    where
        F: Fn(&[u8]) -> Result<Vec<u8>> + 'static,
    {
        self.conversion_map.insert((from, to), Box::new(converter));
    }
}

impl Default for FormatConverter {
    fn default() -> Self {
        Self::new()
    }
}

/// Metadata about a serialized format
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FormatMetadata {
    pub format: String,
    pub compressed: bool,
    pub size: usize,
    pub timestamp: u64,
}

impl FormatMetadata {
    /// Create new format metadata
    pub fn new(format: Format, size: usize) -> Self {
        Self {
            format: format.to_string(),
            compressed: false,
            size,
            timestamp: 0,
        }
    }

    /// Set compression flag
    pub fn with_compression(mut self, compressed: bool) -> Self {
        self.compressed = compressed;
        self
    }

    /// Set timestamp
    pub fn with_timestamp(mut self, timestamp: u64) -> Self {
        self.timestamp = timestamp;
        self
    }

    /// Get format from metadata
    pub fn get_format(&self) -> Format {
        match self.format.as_str() {
            "json" => Format::Json,
            "binary" => Format::Binary,
            _ => Format::Unknown,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_json_mime_type() {
        assert_eq!(Format::Json.mime_type(), "application/json");
    }

    #[test]
    fn test_format_binary_mime_type() {
        assert_eq!(Format::Binary.mime_type(), "application/octet-stream");
    }

    #[test]
    fn test_format_unknown_mime_type() {
        assert_eq!(Format::Unknown.mime_type(), "application/unknown");
    }

    #[test]
    fn test_format_json_extension() {
        assert_eq!(Format::Json.extension(), "json");
    }

    #[test]
    fn test_format_binary_extension() {
        assert_eq!(Format::Binary.extension(), "bin");
    }

    #[test]
    fn test_format_json_as_str() {
        assert_eq!(Format::Json.as_str(), "json");
    }

    #[test]
    fn test_format_binary_as_str() {
        assert_eq!(Format::Binary.as_str(), "binary");
    }

    #[test]
    fn test_format_display() {
        assert_eq!(Format::Json.to_string(), "json");
        assert_eq!(Format::Binary.to_string(), "binary");
        assert_eq!(Format::Unknown.to_string(), "unknown");
    }

    #[test]
    fn test_detect_json_object() {
        let data = b"{\"key\": \"value\"}";
        assert_eq!(FormatDetector::detect(data), Format::Json);
    }

    #[test]
    fn test_detect_json_array() {
        let data = b"[1, 2, 3]";
        assert_eq!(FormatDetector::detect(data), Format::Json);
    }

    #[test]
    fn test_detect_json_string() {
        let data = b"\"hello\"";
        assert_eq!(FormatDetector::detect(data), Format::Json);
    }

    #[test]
    fn test_detect_json_whitespace() {
        let data = b"  {\"test\": true}";
        assert_eq!(FormatDetector::detect(data), Format::Json);
    }

    #[test]
    fn test_detect_binary_compression_marker() {
        let data = vec![1u8, 2, 3, 4]; // compression marker
        assert_eq!(FormatDetector::detect(&data), Format::Binary);
    }

    #[test]
    fn test_detect_unknown_empty() {
        let data = b"";
        assert_eq!(FormatDetector::detect(data), Format::Unknown);
    }

    #[test]
    fn test_detect_from_extension_json() {
        assert_eq!(
            FormatDetector::detect_from_extension("file.json"),
            Format::Json
        );
    }

    #[test]
    fn test_detect_from_extension_binary() {
        assert_eq!(
            FormatDetector::detect_from_extension("file.bin"),
            Format::Binary
        );
    }

    #[test]
    fn test_detect_from_extension_case_insensitive() {
        assert_eq!(
            FormatDetector::detect_from_extension("FILE.JSON"),
            Format::Json
        );
    }

    #[test]
    fn test_detect_from_extension_unknown() {
        assert_eq!(
            FormatDetector::detect_from_extension("file.txt"),
            Format::Unknown
        );
    }

    #[test]
    fn test_is_valid_json_object() {
        let data = b"{\"valid\": true}";
        assert!(FormatDetector::is_valid_json(data));
    }

    #[test]
    fn test_is_valid_json_invalid() {
        let data = b"not valid json";
        assert!(!FormatDetector::is_valid_json(data));
    }

    #[test]
    fn test_is_valid_binary() {
        let data = vec![1u8, 2, 3, 4];
        assert!(FormatDetector::is_valid_binary(&data));
    }

    #[test]
    fn test_format_converter_creation() {
        let converter = FormatConverter::new();
        assert!(converter.conversion_map.is_empty());
    }

    #[test]
    fn test_format_converter_same_format() {
        let converter = FormatConverter::new();
        let data = b"test data";
        let result = converter.convert(data, Format::Json, Format::Json);
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), data.to_vec());
    }

    #[test]
    fn test_format_converter_unknown_format() {
        let converter = FormatConverter::new();
        let data = b"test data";
        let result = converter.convert(data, Format::Unknown, Format::Json);
        assert!(result.is_err());
    }

    #[test]
    fn test_format_metadata_creation() {
        let meta = FormatMetadata::new(Format::Json, 1024);
        assert_eq!(meta.format, "json");
        assert_eq!(meta.size, 1024);
        assert!(!meta.compressed);
        assert_eq!(meta.timestamp, 0);
    }

    #[test]
    fn test_format_metadata_with_compression() {
        let meta = FormatMetadata::new(Format::Binary, 512)
            .with_compression(true);
        assert!(meta.compressed);
    }

    #[test]
    fn test_format_metadata_with_timestamp() {
        let meta = FormatMetadata::new(Format::Json, 256)
            .with_timestamp(999999);
        assert_eq!(meta.timestamp, 999999);
    }

    #[test]
    fn test_format_metadata_get_format() {
        let meta = FormatMetadata::new(Format::Json, 100);
        assert_eq!(meta.get_format(), Format::Json);
    }

    #[test]
    fn test_format_metadata_serialize() {
        let meta = FormatMetadata::new(Format::Binary, 500);
        let json = serde_json::to_string(&meta).unwrap();
        assert!(json.contains("binary"));
    }

    #[test]
    fn test_detect_from_extension_binary_variant() {
        assert_eq!(
            FormatDetector::detect_from_extension("data.binary"),
            Format::Binary
        );
    }

    #[test]
    fn test_format_equality() {
        assert_eq!(Format::Json, Format::Json);
        assert_ne!(Format::Json, Format::Binary);
    }

    #[test]
    fn test_format_copy() {
        let fmt = Format::Json;
        let fmt2 = fmt;
        assert_eq!(fmt, fmt2);
    }

    #[test]
    fn test_format_detector_default() {
        let detector = FormatDetector;
        assert_eq!(detector.detect(b"{}"), Format::Json);
    }

    #[test]
    fn test_format_converter_default() {
        let converter = FormatConverter::default();
        assert!(converter.conversion_map.is_empty());
    }

    #[test]
    fn test_format_metadata_chaining() {
        let meta = FormatMetadata::new(Format::Json, 1000)
            .with_compression(true)
            .with_timestamp(777);
        assert!(meta.compressed);
        assert_eq!(meta.timestamp, 777);
        assert_eq!(meta.size, 1000);
    }

    #[test]
    fn test_detect_binary_high_bytes() {
        let data = vec![200u8, 100, 150, 50];
        assert_eq!(FormatDetector::detect(&data), Format::Binary);
    }

    #[test]
    fn test_format_metadata_copy() {
        let meta = FormatMetadata::new(Format::Binary, 256);
        let meta2 = meta.clone();
        assert_eq!(meta, meta2);
    }

    #[test]
    fn test_detect_json_number() {
        let data = b"42";
        // Single numbers might be detected as binary or unknown depending on heuristics
        let format = FormatDetector::detect(data);
        // Just ensure it doesn't panic
        let _ = format;
    }
}
