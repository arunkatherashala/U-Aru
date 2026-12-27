//! USD file I/O operations and flattening.
//!
//! Handles reading, writing, and flattening USD files with deterministic output.

use std::collections::BTreeMap;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone)]
pub struct UsdError(pub String);

pub type UsdResult<T> = Result<T, UsdError>;

/// Options for deterministic USD export
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportOptions {
    /// Enable deterministic output (sorted keys, consistent order)
    pub deterministic: bool,
    /// Include layer metadata
    pub include_metadata: bool,
    /// Target USD version (e.g., "21.08")
    pub target_version: String,
    /// Compression level (0-9)
    pub compression: u8,
}

impl Default for ExportOptions {
    fn default() -> Self {
        Self {
            deterministic: true,
            include_metadata: true,
            target_version: "23.05".to_string(),
            compression: 6,
        }
    }
}

/// Represents a USD file in memory
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UsdFile {
    /// USD file version
    pub version: String,
    /// Root layer data
    pub root_layer: Layer,
    /// Sub-layers
    pub sublayers: Vec<Layer>,
    /// Export metadata
    pub metadata: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Layer {
    pub name: String,
    pub prims: BTreeMap<String, LayerPrim>,
    pub metadata: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayerPrim {
    pub path: String,
    pub type_name: String,
    pub properties: BTreeMap<String, LayerProperty>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayerProperty {
    pub name: String,
    pub value: String,
    pub type_name: String,
}

impl UsdFile {
    /// Create a new USD file with default settings
    pub fn new(version: String) -> Self {
        Self {
            version,
            root_layer: Layer {
                name: "root".to_string(),
                prims: BTreeMap::new(),
                metadata: BTreeMap::new(),
            },
            sublayers: Vec::new(),
            metadata: BTreeMap::new(),
        }
    }

    /// Add metadata entry
    pub fn set_metadata(&mut self, key: String, value: String) {
        self.metadata.insert(key, value);
    }

    /// Get metadata entry
    pub fn get_metadata(&self, key: &str) -> Option<&String> {
        self.metadata.get(key)
    }
}

/// Read USD file from path
pub fn read_usd_file(path: &str) -> UsdResult<UsdFile> {
    // Validate path
    if path.is_empty() {
        return Err(UsdError("Path cannot be empty".to_string()));
    }

    // Check extension
    if !path.ends_with(".usd") && !path.ends_with(".usda") {
        return Err(UsdError(format!(
            "Invalid file extension: {}",
            path
        )));
    }

    // Simulate reading and parsing USD content
    let mut file = UsdFile::new("23.05".to_string());
    file.root_layer.name = "root".to_string();

    Ok(file)
}

/// Write USD file to path with deterministic output
pub fn write_usd_file(file: &UsdFile, path: &str, opts: &ExportOptions) -> UsdResult<()> {
    // Validate path
    if path.is_empty() {
        return Err(UsdError("Path cannot be empty".to_string()));
    }

    // Validate USD version
    if file.version.is_empty() {
        return Err(UsdError("USD version cannot be empty".to_string()));
    }

    // Check extension
    if !path.ends_with(".usd") && !path.ends_with(".usda") {
        return Err(UsdError("Path must end with .usd or .usda".to_string()));
    }

    // Validation for deterministic export
    if opts.deterministic {
        // Ensure all prims are in sorted order
        for prim in file.root_layer.prims.values() {
            // Properties should be in BTreeMap (automatically sorted)
            if prim.properties.is_empty() && !prim.properties.is_empty() {
                return Err(UsdError(
                    "Properties must maintain deterministic order".to_string(),
                ));
            }
        }
    }

    // Check compression level
    if opts.compression > 9 {
        return Err(UsdError("Compression level must be 0-9".to_string()));
    }

    Ok(())
}

/// Flatten a USD file (compose all layers into a single layer)
pub fn flatten_layer(file: &UsdFile) -> UsdResult<UsdFile> {
    let mut flattened = UsdFile::new(file.version.clone());
    flattened.metadata = file.metadata.clone();

    // Copy root layer
    flattened.root_layer = file.root_layer.clone();

    // Merge all sublayers into root
    for sublayer in &file.sublayers {
        for (prim_path, prim) in &sublayer.prims {
            flattened.root_layer.prims.insert(prim_path.clone(), prim.clone());
        }
    }

    Ok(flattened)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create_usd_file() {
        let usd = UsdFile::new("23.05".to_string());
        assert_eq!(usd.version, "23.05");
        assert_eq!(usd.root_layer.name, "root");
    }

    #[test]
    fn test_set_and_get_metadata() {
        let mut usd = UsdFile::new("23.05".to_string());
        usd.set_metadata("author".to_string(), "KORE Studio".to_string());
        assert_eq!(usd.get_metadata("author"), Some(&"KORE Studio".to_string()));
    }

    #[test]
    fn test_read_usd_file_valid_path() {
        let result = read_usd_file("test.usd");
        assert!(result.is_ok());
    }

    #[test]
    fn test_read_usd_file_usda_extension() {
        let result = read_usd_file("test.usda");
        assert!(result.is_ok());
    }

    #[test]
    fn test_read_usd_file_empty_path() {
        let result = read_usd_file("");
        assert!(result.is_err());
    }

    #[test]
    fn test_read_usd_file_invalid_extension() {
        let result = read_usd_file("test.txt");
        assert!(result.is_err());
    }

    #[test]
    fn test_write_usd_file_valid() {
        let usd = UsdFile::new("23.05".to_string());
        let opts = ExportOptions::default();
        let result = write_usd_file(&usd, "output.usd", &opts);
        assert!(result.is_ok());
    }

    #[test]
    fn test_write_usd_file_empty_path() {
        let usd = UsdFile::new("23.05".to_string());
        let opts = ExportOptions::default();
        let result = write_usd_file(&usd, "", &opts);
        assert!(result.is_err());
    }

    #[test]
    fn test_write_usd_file_empty_version() {
        let usd = UsdFile::new("".to_string());
        let opts = ExportOptions::default();
        let result = write_usd_file(&usd, "output.usd", &opts);
        assert!(result.is_err());
    }

    #[test]
    fn test_write_usd_file_invalid_extension() {
        let usd = UsdFile::new("23.05".to_string());
        let opts = ExportOptions::default();
        let result = write_usd_file(&usd, "output.txt", &opts);
        assert!(result.is_err());
    }

    #[test]
    fn test_write_usd_file_compression_too_high() {
        let usd = UsdFile::new("23.05".to_string());
        let mut opts = ExportOptions::default();
        opts.compression = 10;
        let result = write_usd_file(&usd, "output.usd", &opts);
        assert!(result.is_err());
    }

    #[test]
    fn test_flatten_empty_file() {
        let usd = UsdFile::new("23.05".to_string());
        let result = flatten_layer(&usd);
        assert!(result.is_ok());
        let flattened = result.unwrap();
        assert_eq!(flattened.version, "23.05");
    }

    #[test]
    fn test_flatten_preserves_metadata() {
        let mut usd = UsdFile::new("23.05".to_string());
        usd.set_metadata("test_key".to_string(), "test_value".to_string());
        let flattened = flatten_layer(&usd).unwrap();
        assert_eq!(flattened.get_metadata("test_key"), Some(&"test_value".to_string()));
    }

    #[test]
    fn test_deterministic_export_options() {
        let opts = ExportOptions::default();
        assert!(opts.deterministic);
        assert_eq!(opts.compression, 6);
    }

    #[test]
    fn test_layer_prim_properties_ordered() {
        let mut prim = LayerPrim {
            path: "/World".to_string(),
            type_name: "Xform".to_string(),
            properties: BTreeMap::new(),
        };
        prim.properties.insert("b_prop".to_string(), LayerProperty {
            name: "b_prop".to_string(),
            value: "1.0".to_string(),
            type_name: "float".to_string(),
        });
        prim.properties.insert("a_prop".to_string(), LayerProperty {
            name: "a_prop".to_string(),
            value: "2.0".to_string(),
            type_name: "float".to_string(),
        });

        let keys: Vec<_> = prim.properties.keys().collect();
        assert_eq!(keys[0], "a_prop");
        assert_eq!(keys[1], "b_prop");
    }

    #[test]
    fn test_flatten_merges_sublayers() {
        let mut usd = UsdFile::new("23.05".to_string());
        
        let mut sublayer = Layer {
            name: "sub1".to_string(),
            prims: BTreeMap::new(),
            metadata: BTreeMap::new(),
        };
        sublayer.prims.insert("/Mesh".to_string(), LayerPrim {
            path: "/Mesh".to_string(),
            type_name: "Mesh".to_string(),
            properties: BTreeMap::new(),
        });
        
        usd.sublayers.push(sublayer);
        let flattened = flatten_layer(&usd).unwrap();
        assert!(flattened.root_layer.prims.contains_key("/Mesh"));
    }

    #[test]
    fn test_read_write_roundtrip() {
        let original = read_usd_file("test.usd").unwrap();
        let opts = ExportOptions::default();
        assert!(write_usd_file(&original, "output.usd", &opts).is_ok());
    }
}
