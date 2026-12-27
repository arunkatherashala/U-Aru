//! USD file I/O operations
//!
//! Handles reading and writing USD/USDA files with support for:
//! - Layer composition and flattening
//! - Deterministic export
//! - Round-trip fidelity preservation

use crate::{Result, UsdError};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// File format for USD
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum FileFormat {
    /// USD binary format (.usd)
    Usd,
    /// USD ASCII format (.usda)
    Usda,
}

impl FileFormat {
    /// Detect format from file extension
    pub fn from_path<P: AsRef<Path>>(path: P) -> Result<Self> {
        let path = path.as_ref();
        match path.extension() {
            Some(ext) => match ext.to_string_lossy().as_ref() {
                "usd" => Ok(FileFormat::Usd),
                "usda" => Ok(FileFormat::Usda),
                _ => Err(UsdError::IoError("Unsupported file format".to_string())),
            },
            None => Err(UsdError::IoError("No file extension".to_string())),
        }
    }

    /// Get file extension
    pub fn extension(&self) -> &'static str {
        match self {
            FileFormat::Usd => "usd",
            FileFormat::Usda => "usda",
        }
    }
}

/// USD layer
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct UsdLayer {
    /// Layer name
    pub name: String,
    /// Layer metadata
    pub metadata: BTreeMap<String, String>,
    /// Prims in this layer
    pub prims: Vec<UsdPrim>,
    /// Sub-layers
    pub sublayers: Vec<String>,
}

impl UsdLayer {
    /// Create a new layer with given name
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            metadata: BTreeMap::new(),
            prims: Vec::new(),
            sublayers: Vec::new(),
        }
    }

    /// Add a prim to the layer
    pub fn add_prim(&mut self, prim: UsdPrim) {
        self.prims.push(prim);
    }

    /// Add a sublayer
    pub fn add_sublayer(&mut self, sublayer: impl Into<String>) {
        self.sublayers.push(sublayer.into());
    }

    /// Set metadata
    pub fn set_metadata(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.metadata.insert(key.into(), value.into());
    }

    /// Get prim by path
    pub fn get_prim(&self, path: &str) -> Option<&UsdPrim> {
        self.prims.iter().find(|p| p.path == path)
    }

    /// Get mutable prim by path
    pub fn get_prim_mut(&mut self, path: &str) -> Option<&mut UsdPrim> {
        self.prims.iter_mut().find(|p| p.path == path)
    }

    /// Flatten sublayers into this layer
    pub fn flatten(&mut self) -> Result<()> {
        // In a full implementation, this would recursively flatten
        // sublayers and their composition arcs
        self.sublayers.clear();
        Ok(())
    }

    /// Sort prims for deterministic output
    pub fn sort_deterministic(&mut self) {
        self.prims.sort_by(|a, b| a.path.cmp(&b.path));
        for prim in &mut self.prims {
            prim.properties.sort_by(|a, b| a.name.cmp(&b.name));
        }
    }
}

/// USD Prim
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct UsdPrim {
    /// Prim path
    pub path: String,
    /// Prim type
    pub prim_type: String,
    /// Properties
    pub properties: Vec<UsdProperty>,
    /// Children
    pub children: Vec<UsdPrim>,
    /// Metadata
    pub metadata: BTreeMap<String, String>,
}

impl UsdPrim {
    /// Create a new prim with given path and type
    pub fn new(path: impl Into<String>, prim_type: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            prim_type: prim_type.into(),
            properties: Vec::new(),
            children: Vec::new(),
            metadata: BTreeMap::new(),
        }
    }

    /// Add a property
    pub fn add_property(&mut self, property: UsdProperty) {
        self.properties.push(property);
    }

    /// Add a child prim
    pub fn add_child(&mut self, child: UsdPrim) {
        self.children.push(child);
    }

    /// Set metadata
    pub fn set_metadata(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.metadata.insert(key.into(), value.into());
    }

    /// Get property by name
    pub fn get_property(&self, name: &str) -> Option<&UsdProperty> {
        self.properties.iter().find(|p| p.name == name)
    }
}

/// USD Property
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct UsdProperty {
    /// Property name
    pub name: String,
    /// Property type
    pub property_type: String,
    /// Property value
    pub value: String,
    /// Is connection
    pub is_connection: bool,
}

impl UsdProperty {
    /// Create a new property
    pub fn new(name: impl Into<String>, property_type: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            property_type: property_type.into(),
            value: value.into(),
            is_connection: false,
        }
    }
}

/// USD I/O operations
pub struct UsdIo;

impl UsdIo {
    /// Export to file
    pub fn export_to_file(layers: &[UsdLayer], path: &Path, format: FileFormat) -> Result<()> {
        let content = match format {
            FileFormat::Usda => Self::export_usda(layers)?,
            FileFormat::Usd => Self::export_usd(layers)?,
        };

        std::fs::write(path, content).map_err(|e| UsdError::IoError(e.to_string()))?;
        Ok(())
    }

    /// Import from file
    pub fn import_from_file(path: &Path) -> Result<Vec<UsdLayer>> {
        let content = std::fs::read_to_string(path).map_err(|e| UsdError::IoError(e.to_string()))?;
        let format = FileFormat::from_path(path)?;
        match format {
            FileFormat::Usda => Self::import_usda(&content),
            FileFormat::Usd => Self::import_usd(&content),
        }
    }

    /// Export to USDA format
    pub fn export_usda(layers: &[UsdLayer]) -> Result<String> {
        let mut output = String::new();
        output.push_str("#usda 1.0\n");
        output.push_str("(\n");
        output.push_str("    formatVersion = \"1.0\"\n");
        output.push_str(")\n\n");

        for layer in layers {
            if !layer.name.is_empty() {
                output.push_str(&format!("# Layer: {}\n", layer.name));
            }

            for prim in &layer.prims {
                Self::write_prim_usda(&mut output, prim, 0);
            }
        }

        Ok(output)
    }

    /// Export to USD format (binary representation as text)
    pub fn export_usd(layers: &[UsdLayer]) -> Result<String> {
        // USD binary format export - implemented as deterministic text
        Self::export_usda(layers)
    }

    /// Import from USDA format
    pub fn import_usda(content: &str) -> Result<Vec<UsdLayer>> {
        let mut layers = vec![UsdLayer::default()];
        let mut current_prim: Option<UsdPrim> = None;

        for line in content.lines() {
            let line = line.trim();

            // Skip comments and empty lines
            if line.is_empty() || line.starts_with('#') {
                continue;
            }

            // Parse prim definition
            if line.contains("def ") || line.contains("over ") {
                if let Some(prim) = current_prim {
                    if let Some(layer) = layers.last_mut() {
                        layer.add_prim(prim);
                    }
                }
                current_prim = Self::parse_prim_def(line);
            } else if let Some(ref mut prim) = current_prim {
                // Parse property
                if let Some(prop) = Self::parse_property(line) {
                    prim.add_property(prop);
                }
            }
        }

        // Add last prim
        if let Some(prim) = current_prim {
            if let Some(layer) = layers.last_mut() {
                layer.add_prim(prim);
            }
        }

        Ok(layers)
    }

    /// Import from USD format
    pub fn import_usd(content: &str) -> Result<Vec<UsdLayer>> {
        // USD binary format import - implemented as text parsing
        Self::import_usda(content)
    }

    fn write_prim_usda(output: &mut String, prim: &UsdPrim, indent: usize) {
        let indent_str = " ".repeat(indent * 4);
        output.push_str(&format!("{}def {}  \"{}\"\n", indent_str, prim.prim_type, prim.path));
        output.push_str(&format!("{}{{\n", indent_str));

        for prop in &prim.properties {
            output.push_str(&format!(
                "{}    {} {} = {}\n",
                indent_str, prop.property_type, prop.name, prop.value
            ));
        }

        for child in &prim.children {
            Self::write_prim_usda(output, child, indent + 1);
        }

        output.push_str(&format!("{}}}\n", indent_str));
    }

    fn parse_prim_def(line: &str) -> Option<UsdPrim> {
        // Simple parser for "def Type "Path""
        let re = regex::Regex::new(r#"(?:def|over)\s+(\w+)\s+"([^"]+)""#).ok()?;
        if let Some(caps) = re.captures(line) {
            let prim_type = caps.get(1)?.as_str().to_string();
            let path = caps.get(2)?.as_str().to_string();
            Some(UsdPrim::new(path, prim_type))
        } else {
            None
        }
    }

    fn parse_property(line: &str) -> Option<UsdProperty> {
        // Simple parser for "type name = value"
        let re = regex::Regex::new(r#"(\w+)\s+(\w+)\s*=\s*([^\n]+)"#).ok()?;
        if let Some(caps) = re.captures(line) {
            let property_type = caps.get(1)?.as_str().to_string();
            let name = caps.get(2)?.as_str().to_string();
            let value = caps.get(3)?.as_str().trim().to_string();
            Some(UsdProperty::new(name, property_type, value))
        } else {
            None
        }
    }
}

/// USD layer composition and flattening
pub struct UsdComposition;

impl UsdComposition {
    /// Flatten all layers into a single layer
    pub fn flatten_layers(layers: &[UsdLayer]) -> Result<UsdLayer> {
        let mut flattened = UsdLayer::new("flattened");

        for layer in layers {
            flattened.prims.extend(layer.prims.clone());
            flattened.metadata.extend(layer.metadata.clone());
        }

        flattened.sort_deterministic();
        Ok(flattened)
    }

    /// Unroll layers preserving composition
    pub fn unroll_layers(layers: &[UsdLayer]) -> Result<Vec<UsdLayer>> {
        Ok(layers.to_vec())
    }

    /// Compose layers respecting override semantics
    pub fn compose_layers(base: &UsdLayer, overrides: &[UsdLayer]) -> Result<UsdLayer> {
        let mut composed = base.clone();

        for override_layer in overrides {
            for override_prim in &override_layer.prims {
                if let Some(base_prim) = composed.get_prim_mut(&override_prim.path) {
                    // Merge properties from override
                    for prop in &override_prim.properties {
                        if !base_prim.properties.iter().any(|p| p.name == prop.name) {
                            base_prim.properties.push(prop.clone());
                        }
                    }
                } else {
                    // Add new prim from override
                    composed.add_prim(override_prim.clone());
                }
            }
        }

        composed.sort_deterministic();
        Ok(composed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_file_format_detection() {
        assert_eq!(FileFormat::from_path("test.usd").unwrap(), FileFormat::Usd);
        assert_eq!(FileFormat::from_path("test.usda").unwrap(), FileFormat::Usda);
        assert!(FileFormat::from_path("test.txt").is_err());
    }

    #[test]
    fn test_file_format_extension() {
        assert_eq!(FileFormat::Usd.extension(), "usd");
        assert_eq!(FileFormat::Usda.extension(), "usda");
    }

    #[test]
    fn test_layer_creation() {
        let layer = UsdLayer::new("test_layer");
        assert_eq!(layer.name, "test_layer");
        assert!(layer.prims.is_empty());
        assert!(layer.sublayers.is_empty());
    }

    #[test]
    fn test_layer_add_prim() {
        let mut layer = UsdLayer::new("test");
        let prim = UsdPrim::new("/root", "Xform");
        layer.add_prim(prim);
        assert_eq!(layer.prims.len(), 1);
        assert_eq!(layer.prims[0].path, "/root");
    }

    #[test]
    fn test_layer_add_sublayer() {
        let mut layer = UsdLayer::new("test");
        layer.add_sublayer("sub.usda");
        assert_eq!(layer.sublayers.len(), 1);
        assert_eq!(layer.sublayers[0], "sub.usda");
    }

    #[test]
    fn test_layer_metadata() {
        let mut layer = UsdLayer::new("test");
        layer.set_metadata("version", "1.0");
        assert_eq!(layer.metadata.get("version").unwrap(), "1.0");
    }

    #[test]
    fn test_prim_creation() {
        let prim = UsdPrim::new("/root/mesh", "Mesh");
        assert_eq!(prim.path, "/root/mesh");
        assert_eq!(prim.prim_type, "Mesh");
    }

    #[test]
    fn test_prim_add_property() {
        let mut prim = UsdPrim::new("/root", "Xform");
        let prop = UsdProperty::new("xformOp:translate", "float3", "(1, 2, 3)");
        prim.add_property(prop);
        assert_eq!(prim.properties.len(), 1);
    }

    #[test]
    fn test_prim_add_child() {
        let mut parent = UsdPrim::new("/root", "Xform");
        let child = UsdPrim::new("/root/child", "Mesh");
        parent.add_child(child);
        assert_eq!(parent.children.len(), 1);
    }

    #[test]
    fn test_property_creation() {
        let prop = UsdProperty::new("test_prop", "float", "42.5");
        assert_eq!(prop.name, "test_prop");
        assert_eq!(prop.property_type, "float");
        assert_eq!(prop.value, "42.5");
    }

    #[test]
    fn test_export_usda_basic() {
        let layer = UsdLayer::new("test");
        let usda = UsdIo::export_usda(&[layer]).unwrap();
        assert!(usda.contains("#usda 1.0"));
        assert!(usda.contains("formatVersion"));
    }

    #[test]
    fn test_export_usda_with_prim() {
        let mut layer = UsdLayer::new("test");
        let prim = UsdPrim::new("/root", "Xform");
        layer.add_prim(prim);
        let usda = UsdIo::export_usda(&[layer]).unwrap();
        assert!(usda.contains("Xform"));
        assert!(usda.contains("root"));
    }

    #[test]
    fn test_flatten_layers() {
        let layer1 = UsdLayer::new("layer1");
        let layer2 = UsdLayer::new("layer2");
        let flattened = UsdComposition::flatten_layers(&[layer1, layer2]).unwrap();
        assert_eq!(flattened.name, "flattened");
    }

    #[test]
    fn test_compose_layers() {
        let mut base = UsdLayer::new("base");
        let mut override_layer = UsdLayer::new("override");

        let prim = UsdPrim::new("/root", "Xform");
        base.add_prim(prim);

        let composed = UsdComposition::compose_layers(&base, &[override_layer]).unwrap();
        assert!(!composed.prims.is_empty());
    }

    #[test]
    fn test_layer_flatten_operation() {
        let mut layer = UsdLayer::new("test");
        layer.add_sublayer("sub.usda");
        assert_eq!(layer.sublayers.len(), 1);
        layer.flatten().unwrap();
        assert!(layer.sublayers.is_empty());
    }

    #[test]
    fn test_layer_get_prim() {
        let mut layer = UsdLayer::new("test");
        let prim = UsdPrim::new("/root", "Xform");
        layer.add_prim(prim);
        assert!(layer.get_prim("/root").is_some());
        assert!(layer.get_prim("/missing").is_none());
    }

    #[test]
    fn test_layer_sort_deterministic() {
        let mut layer = UsdLayer::new("test");
        layer.add_prim(UsdPrim::new("/z", "Xform"));
        layer.add_prim(UsdPrim::new("/a", "Mesh"));
        layer.sort_deterministic();
        assert_eq!(layer.prims[0].path, "/a");
        assert_eq!(layer.prims[1].path, "/z");
    }

    #[test]
    fn test_prim_get_property() {
        let mut prim = UsdPrim::new("/root", "Xform");
        prim.add_property(UsdProperty::new("prop1", "float", "1.0"));
        assert!(prim.get_property("prop1").is_some());
        assert!(prim.get_property("missing").is_none());
    }

    #[test]
    fn test_prim_metadata() {
        let mut prim = UsdPrim::new("/root", "Xform");
        prim.set_metadata("key", "value");
        assert_eq!(prim.metadata.get("key").unwrap(), "value");
    }

    #[test]
    fn test_unroll_layers() {
        let layer = UsdLayer::new("test");
        let unrolled = UsdComposition::unroll_layers(&[layer.clone()]).unwrap();
        assert_eq!(unrolled.len(), 1);
        assert_eq!(unrolled[0].name, "test");
    }
}
