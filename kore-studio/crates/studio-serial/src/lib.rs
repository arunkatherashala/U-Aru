//! KORE Studio serialization system.
//!
//! Provides comprehensive serialization and deserialization capabilities:
//! * [`json`] - JSON format with pretty-printing and compression support
//! * [`binary`] - Binary format for efficient storage and transmission
//! * [`formats`] - Format detection, conversion, and metadata
//! * [`versioning`] - Versioning system with compatibility checking

pub mod json;
pub mod binary;
pub mod formats;
pub mod versioning;

pub use json::{JsonSerializer, JsonError};
pub use binary::{BinarySerializer, BinaryError};
pub use formats::{Format, FormatDetector, FormatConverter};
pub use versioning::{Version, VersionManager, VersionError};

use serde::{Deserialize, Serialize};
use std::fmt;

/// General serialization error type
#[derive(Debug, Clone, PartialEq)]
pub enum SerializationError {
    JsonError(String),
    BinaryError(String),
    VersionError(String),
    FormatError(String),
    IoError(String),
    UnknownFormat(String),
}

impl fmt::Display for SerializationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SerializationError::JsonError(msg) => write!(f, "JSON error: {}", msg),
            SerializationError::BinaryError(msg) => write!(f, "Binary error: {}", msg),
            SerializationError::VersionError(msg) => write!(f, "Version error: {}", msg),
            SerializationError::FormatError(msg) => write!(f, "Format error: {}", msg),
            SerializationError::IoError(msg) => write!(f, "IO error: {}", msg),
            SerializationError::UnknownFormat(fmt) => write!(f, "Unknown format: {}", fmt),
        }
    }
}

impl std::error::Error for SerializationError {}

pub type Result<T> = std::result::Result<T, SerializationError>;

/// Generic serializer trait
pub trait Serializer {
    fn serialize<T: Serialize>(&self, data: &T) -> Result<Vec<u8>>;
    fn deserialize<T: for<'de> Deserialize<'de>>(&self, data: &[u8]) -> Result<T>;
    fn serialize_pretty<T: Serialize>(&self, data: &T) -> Result<Vec<u8>>;
}

/// Metadata about a serialized object
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SerializedMetadata {
    pub format: String,
    pub version: (u32, u32, u32),
    pub timestamp: u64,
    pub compressed: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_serialization_error_display() {
        let err = SerializationError::JsonError("test".to_string());
        assert_eq!(err.to_string(), "JSON error: test");
    }

    #[test]
    fn test_serialization_error_binary() {
        let err = SerializationError::BinaryError("failed".to_string());
        assert_eq!(err.to_string(), "Binary error: failed");
    }

    #[test]
    fn test_serialization_error_version() {
        let err = SerializationError::VersionError("mismatch".to_string());
        assert_eq!(err.to_string(), "Version error: mismatch");
    }

    #[test]
    fn test_serialization_error_format() {
        let err = SerializationError::FormatError("invalid".to_string());
        assert_eq!(err.to_string(), "Format error: invalid");
    }

    #[test]
    fn test_serialization_error_io() {
        let err = SerializationError::IoError("read failed".to_string());
        assert_eq!(err.to_string(), "IO error: read failed");
    }

    #[test]
    fn test_serialization_error_unknown_format() {
        let err = SerializationError::UnknownFormat("xyz".to_string());
        assert_eq!(err.to_string(), "Unknown format: xyz");
    }

    #[test]
    fn test_metadata_creation() {
        let meta = SerializedMetadata {
            format: "json".to_string(),
            version: (1, 0, 0),
            timestamp: 123456,
            compressed: false,
        };
        assert_eq!(meta.format, "json");
        assert_eq!(meta.version, (1, 0, 0));
        assert_eq!(meta.timestamp, 123456);
        assert!(!meta.compressed);
    }

    #[test]
    fn test_metadata_compressed() {
        let meta = SerializedMetadata {
            format: "binary".to_string(),
            version: (2, 1, 0),
            timestamp: 999999,
            compressed: true,
        };
        assert!(meta.compressed);
    }

    #[test]
    fn test_metadata_version() {
        let meta = SerializedMetadata {
            format: "json".to_string(),
            version: (1, 2, 3),
            timestamp: 0,
            compressed: false,
        };
        assert_eq!(meta.version.0, 1);
        assert_eq!(meta.version.1, 2);
        assert_eq!(meta.version.2, 3);
    }
}
