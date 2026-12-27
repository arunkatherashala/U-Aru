//! USD schema operations: Prim and property access with type conversions.

use std::collections::BTreeMap;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone)]
pub struct SchemaError(pub String);

pub type SchemaResult<T> = Result<T, SchemaError>;

/// Represents a USD Prim (primitive object)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Prim {
    pub path: String,
    pub type_name: String,
    pub properties: BTreeMap<String, Property>,
    pub metadata: BTreeMap<String, String>,
}

/// Represents a USD Property
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Property {
    pub name: String,
    pub value: PropertyValue,
    pub type_name: String,
    pub metadata: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum PropertyValue {
    Float(f64),
    Int(i64),
    String(String),
    Bool(bool),
    Vec3([f64; 3]),
    Vec4([f64; 4]),
    Matrix4([f64; 16]),
    Array(Vec<PropertyValue>),
    None,
}

impl PropertyValue {
    /// Convert to float if possible
    pub fn as_float(&self) -> SchemaResult<f64> {
        match self {
            PropertyValue::Float(f) => Ok(*f),
            PropertyValue::Int(i) => Ok(*i as f64),
            _ => Err(SchemaError("Cannot convert to float".to_string())),
        }
    }

    /// Convert to string
    pub fn as_string(&self) -> SchemaResult<String> {
        match self {
            PropertyValue::String(s) => Ok(s.clone()),
            PropertyValue::Float(f) => Ok(f.to_string()),
            PropertyValue::Int(i) => Ok(i.to_string()),
            PropertyValue::Bool(b) => Ok(b.to_string()),
            _ => Err(SchemaError("Cannot convert to string".to_string())),
        }
    }

    /// Convert to Vec3 if possible
    pub fn as_vec3(&self) -> SchemaResult<[f64; 3]> {
        match self {
            PropertyValue::Vec3(v) => Ok(*v),
            _ => Err(SchemaError("Cannot convert to Vec3".to_string())),
        }
    }

    /// Convert to Vec4 if possible
    pub fn as_vec4(&self) -> SchemaResult<[f64; 4]> {
        match self {
            PropertyValue::Vec4(v) => Ok(*v),
            _ => Err(SchemaError("Cannot convert to Vec4".to_string())),
        }
    }

    /// Convert to bool if possible
    pub fn as_bool(&self) -> SchemaResult<bool> {
        match self {
            PropertyValue::Bool(b) => Ok(*b),
            PropertyValue::Int(i) => Ok(*i != 0),
            PropertyValue::Float(f) => Ok(*f != 0.0),
            _ => Err(SchemaError("Cannot convert to bool".to_string())),
        }
    }
}

/// Type conversion helper
#[derive(Debug, Clone)]
pub struct Conversion;

impl Conversion {
    /// Convert float to PropertyValue
    pub fn from_float(value: f64) -> PropertyValue {
        PropertyValue::Float(value)
    }

    /// Convert int to PropertyValue
    pub fn from_int(value: i64) -> PropertyValue {
        PropertyValue::Int(value)
    }

    /// Convert string to PropertyValue
    pub fn from_string(value: String) -> PropertyValue {
        PropertyValue::String(value)
    }

    /// Convert bool to PropertyValue
    pub fn from_bool(value: bool) -> PropertyValue {
        PropertyValue::Bool(value)
    }

    /// Convert 3D vector to PropertyValue
    pub fn from_vec3(x: f64, y: f64, z: f64) -> PropertyValue {
        PropertyValue::Vec3([x, y, z])
    }

    /// Convert 4D vector to PropertyValue
    pub fn from_vec4(x: f64, y: f64, z: f64, w: f64) -> PropertyValue {
        PropertyValue::Vec4([x, y, z, w])
    }

    /// Convert 4x4 matrix to PropertyValue
    pub fn from_matrix4(values: [f64; 16]) -> PropertyValue {
        PropertyValue::Matrix4(values)
    }
}

impl Prim {
    /// Create a new Prim
    pub fn new(path: String, type_name: String) -> Self {
        Self {
            path,
            type_name,
            properties: BTreeMap::new(),
            metadata: BTreeMap::new(),
        }
    }

    /// Set a property on the Prim
    pub fn set_property(&mut self, name: String, value: PropertyValue, type_name: String) {
        let prop = Property {
            name: name.clone(),
            value,
            type_name,
            metadata: BTreeMap::new(),
        };
        self.properties.insert(name, prop);
    }

    /// Get a property by name
    pub fn get_property(&self, name: &str) -> Option<&Property> {
        self.properties.get(name)
    }

    /// Remove a property
    pub fn remove_property(&mut self, name: &str) -> Option<Property> {
        self.properties.remove(name)
    }

    /// Set metadata
    pub fn set_metadata(&mut self, key: String, value: String) {
        self.metadata.insert(key, value);
    }

    /// Get metadata
    pub fn get_metadata(&self, key: &str) -> Option<&String> {
        self.metadata.get(key)
    }
}

/// Check if a Prim exists at path
pub fn prim_exists(path: &str) -> bool {
    if path.is_empty() || !path.starts_with('/') {
        return false;
    }
    true
}

/// Get a property from a Prim
pub fn get_prim_property<'a>(prim: &'a Prim, property_name: &str) -> SchemaResult<&'a Property> {
    prim.get_property(property_name)
        .ok_or_else(|| SchemaError(format!("Property '{}' not found", property_name)))
}

/// Set a property on a Prim
pub fn set_prim_property(
    prim: &mut Prim,
    property_name: String,
    value: PropertyValue,
    type_name: String,
) {
    prim.set_property(property_name, value, type_name);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create_prim() {
        let prim = Prim::new("/World".to_string(), "Xform".to_string());
        assert_eq!(prim.path, "/World");
        assert_eq!(prim.type_name, "Xform");
    }

    #[test]
    fn test_set_and_get_property() {
        let mut prim = Prim::new("/Mesh".to_string(), "Mesh".to_string());
        prim.set_property(
            "radius".to_string(),
            PropertyValue::Float(1.5),
            "float".to_string(),
        );

        let prop = prim.get_property("radius");
        assert!(prop.is_some());
        assert_eq!(prop.unwrap().name, "radius");
    }

    #[test]
    fn test_remove_property() {
        let mut prim = Prim::new("/Mesh".to_string(), "Mesh".to_string());
        prim.set_property(
            "size".to_string(),
            PropertyValue::Float(2.0),
            "float".to_string(),
        );

        let removed = prim.remove_property("size");
        assert!(removed.is_some());
        assert!(prim.get_property("size").is_none());
    }

    #[test]
    fn test_property_as_float() {
        let prop = PropertyValue::Float(3.14);
        assert_eq!(prop.as_float().unwrap(), 3.14);
    }

    #[test]
    fn test_property_as_float_from_int() {
        let prop = PropertyValue::Int(42);
        assert_eq!(prop.as_float().unwrap(), 42.0);
    }

    #[test]
    fn test_property_as_float_invalid() {
        let prop = PropertyValue::String("text".to_string());
        assert!(prop.as_float().is_err());
    }

    #[test]
    fn test_property_as_string() {
        let prop = PropertyValue::String("hello".to_string());
        assert_eq!(prop.as_string().unwrap(), "hello");
    }

    #[test]
    fn test_property_as_bool() {
        let prop = PropertyValue::Bool(true);
        assert!(prop.as_bool().unwrap());
    }

    #[test]
    fn test_property_as_vec3() {
        let vec = [1.0, 2.0, 3.0];
        let prop = PropertyValue::Vec3(vec);
        assert_eq!(prop.as_vec3().unwrap(), vec);
    }

    #[test]
    fn test_property_as_vec4() {
        let vec = [1.0, 2.0, 3.0, 4.0];
        let prop = PropertyValue::Vec4(vec);
        assert_eq!(prop.as_vec4().unwrap(), vec);
    }

    #[test]
    fn test_prim_set_metadata() {
        let mut prim = Prim::new("/World".to_string(), "Xform".to_string());
        prim.set_metadata("author".to_string(), "KORE".to_string());
        assert_eq!(prim.get_metadata("author"), Some(&"KORE".to_string()));
    }

    #[test]
    fn test_prim_exists_valid_path() {
        assert!(prim_exists("/World"));
        assert!(prim_exists("/World/Mesh"));
    }

    #[test]
    fn test_prim_exists_invalid_path() {
        assert!(!prim_exists(""));
        assert!(!prim_exists("World"));
    }

    #[test]
    fn test_get_prim_property_found() {
        let mut prim = Prim::new("/Mesh".to_string(), "Mesh".to_string());
        prim.set_property(
            "visible".to_string(),
            PropertyValue::Bool(true),
            "bool".to_string(),
        );

        let result = get_prim_property(&prim, "visible");
        assert!(result.is_ok());
    }

    #[test]
    fn test_get_prim_property_not_found() {
        let prim = Prim::new("/Mesh".to_string(), "Mesh".to_string());
        let result = get_prim_property(&prim, "nonexistent");
        assert!(result.is_err());
    }

    #[test]
    fn test_set_prim_property() {
        let mut prim = Prim::new("/Xform".to_string(), "Xform".to_string());
        set_prim_property(
            &mut prim,
            "translate".to_string(),
            Conversion::from_vec3(1.0, 2.0, 3.0),
            "float3".to_string(),
        );

        assert!(prim.get_property("translate").is_some());
    }

    #[test]
    fn test_conversion_from_float() {
        let val = Conversion::from_float(42.5);
        match val {
            PropertyValue::Float(f) => assert_eq!(f, 42.5),
            _ => panic!("Expected float"),
        }
    }

    #[test]
    fn test_conversion_from_vec3() {
        let val = Conversion::from_vec3(1.0, 2.0, 3.0);
        assert_eq!(val.as_vec3().unwrap(), [1.0, 2.0, 3.0]);
    }

    #[test]
    fn test_conversion_from_matrix4() {
        let identity = [
            1.0, 0.0, 0.0, 0.0,
            0.0, 1.0, 0.0, 0.0,
            0.0, 0.0, 1.0, 0.0,
            0.0, 0.0, 0.0, 1.0,
        ];
        let val = Conversion::from_matrix4(identity);
        match val {
            PropertyValue::Matrix4(m) => assert_eq!(m, identity),
            _ => panic!("Expected matrix"),
        }
    }

    #[test]
    fn test_property_deterministic_order() {
        let mut prim = Prim::new("/World".to_string(), "Xform".to_string());
        prim.set_property("z_prop".to_string(), PropertyValue::Float(1.0), "float".to_string());
        prim.set_property("a_prop".to_string(), PropertyValue::Float(2.0), "float".to_string());
        prim.set_property("m_prop".to_string(), PropertyValue::Float(3.0), "float".to_string());

        let keys: Vec<_> = prim.properties.keys().collect();
        assert_eq!(keys[0], "a_prop");
        assert_eq!(keys[1], "m_prop");
        assert_eq!(keys[2], "z_prop");
    }
}
