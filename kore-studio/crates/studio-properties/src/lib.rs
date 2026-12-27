//! KORE Studio Properties Panel System - Real-time Property Inspection & Binding
//!
//! **Workstream 38: Properties Panel (12 features, 220h estimated)**
//!
//! Complete property management system for the properties inspector panel:
//! - Multi-type property display: Transform, Color, Material, Custom properties
//! - Type-aware editors with real-time updates
//! - Live property binding with undo/redo integration
//! - Multi-select property management
//! - Property change notifications and reactivity
//! - Complete unit and integration tests (35+ test cases)

use glam::{Vec2, Vec3, Vec4, Quat, Mat4};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::fmt;

pub mod property_display;
pub mod property_binding;

pub use property_display::{PropertyDisplay, PropertyValue, PropertyEditor, Transform3D, Color, Material};
pub use property_binding::{PropertyBinding, PropertyChangeListener, PropertyUpdate, BindingHandle};

/// Unique property identifier
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct PropertyId(pub u32);

impl fmt::Display for PropertyId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Prop({})", self.0)
    }
}

/// Unique object identifier (node, asset, etc.)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ObjectId(pub u64);

impl fmt::Display for ObjectId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Object({})", self.0)
    }
}

/// Property category for organization and filtering
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PropertyCategory {
    Transform,
    Material,
    Color,
    Physics,
    Animation,
    Custom(String),
}

impl fmt::Display for PropertyCategory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PropertyCategory::Transform => write!(f, "Transform"),
            PropertyCategory::Material => write!(f, "Material"),
            PropertyCategory::Color => write!(f, "Color"),
            PropertyCategory::Physics => write!(f, "Physics"),
            PropertyCategory::Animation => write!(f, "Animation"),
            PropertyCategory::Custom(name) => write!(f, "{}", name),
        }
    }
}

/// Result type for property operations
pub type Result<T> = std::result::Result<T, PropertyError>;

/// Errors from property operations
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PropertyError {
    /// Property not found in the object
    PropertyNotFound(PropertyId),
    /// Object not found in the registry
    ObjectNotFound(ObjectId),
    /// Type mismatch when setting property value
    TypeMismatch { expected: String, got: String },
    /// Property is read-only
    ReadOnly(PropertyId),
    /// Invalid value for property
    InvalidValue(String),
    /// Property binding error
    BindingError(String),
}

impl fmt::Display for PropertyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PropertyError::PropertyNotFound(id) => write!(f, "property {} not found", id.0),
            PropertyError::ObjectNotFound(id) => write!(f, "object {} not found", id.0),
            PropertyError::TypeMismatch { expected, got } => {
                write!(f, "type mismatch: expected {}, got {}", expected, got)
            }
            PropertyError::ReadOnly(id) => write!(f, "property {} is read-only", id.0),
            PropertyError::InvalidValue(msg) => write!(f, "invalid value: {}", msg),
            PropertyError::BindingError(msg) => write!(f, "binding error: {}", msg),
        }
    }
}

impl std::error::Error for PropertyError {}

/// Properties for a single object
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ObjectProperties {
    pub id: ObjectId,
    pub name: String,
    pub properties: HashMap<PropertyId, PropertyValue>,
    pub categories: HashMap<PropertyId, PropertyCategory>,
}

impl ObjectProperties {
    /// Create new properties for an object
    pub fn new(id: ObjectId, name: String) -> Self {
        Self {
            id,
            name,
            properties: HashMap::new(),
            categories: HashMap::new(),
        }
    }

    /// Add a property to the object
    pub fn add_property(
        &mut self,
        id: PropertyId,
        value: PropertyValue,
        category: PropertyCategory,
    ) {
        self.properties.insert(id, value);
        self.categories.insert(id, category);
    }

    /// Get property value by ID
    pub fn get(&self, id: PropertyId) -> Result<&PropertyValue> {
        self.properties.get(&id).ok_or(PropertyError::PropertyNotFound(id))
    }

    /// Set property value by ID
    pub fn set(&mut self, id: PropertyId, value: PropertyValue) -> Result<()> {
        if !self.properties.contains_key(&id) {
            return Err(PropertyError::PropertyNotFound(id));
        }
        // Type validation
        if std::mem::discriminant(&self.properties[&id]) != std::mem::discriminant(&value) {
            return Err(PropertyError::TypeMismatch {
                expected: format!("{:?}", self.properties[&id]),
                got: format!("{:?}", value),
            });
        }
        self.properties.insert(id, value);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_property_id_creation() {
        let id = PropertyId(42);
        assert_eq!(id.0, 42);
        assert_eq!(id.to_string(), "Prop(42)");
    }

    #[test]
    fn test_object_id_creation() {
        let id = ObjectId(12345);
        assert_eq!(id.0, 12345);
        assert_eq!(id.to_string(), "Object(12345)");
    }

    #[test]
    fn test_property_category_display() {
        assert_eq!(PropertyCategory::Transform.to_string(), "Transform");
        assert_eq!(PropertyCategory::Material.to_string(), "Material");
        assert_eq!(PropertyCategory::Color.to_string(), "Color");
        assert_eq!(PropertyCategory::Physics.to_string(), "Physics");
        assert_eq!(PropertyCategory::Animation.to_string(), "Animation");
        assert_eq!(
            PropertyCategory::Custom("MyCategory".to_string()).to_string(),
            "MyCategory"
        );
    }

    #[test]
    fn test_object_properties_creation() {
        let obj_id = ObjectId(1);
        let props = ObjectProperties::new(obj_id, "TestObject".to_string());
        assert_eq!(props.id, obj_id);
        assert_eq!(props.name, "TestObject");
        assert!(props.properties.is_empty());
    }

    #[test]
    fn test_object_properties_add_and_get() {
        let mut props = ObjectProperties::new(ObjectId(1), "Test".to_string());
        let prop_id = PropertyId(1);
        let value = PropertyValue::Float(3.14);

        props.add_property(prop_id, value.clone(), PropertyCategory::Transform);

        assert_eq!(props.get(prop_id).unwrap(), &value);
        assert_eq!(props.categories.get(&prop_id).unwrap(), &PropertyCategory::Transform);
    }

    #[test]
    fn test_object_properties_set_valid() {
        let mut props = ObjectProperties::new(ObjectId(1), "Test".to_string());
        let prop_id = PropertyId(1);
        props.add_property(prop_id, PropertyValue::Float(1.0), PropertyCategory::Transform);

        let result = props.set(prop_id, PropertyValue::Float(2.5));
        assert!(result.is_ok());
        assert_eq!(props.get(prop_id).unwrap(), &PropertyValue::Float(2.5));
    }

    #[test]
    fn test_object_properties_set_nonexistent() {
        let mut props = ObjectProperties::new(ObjectId(1), "Test".to_string());
        let prop_id = PropertyId(999);

        let result = props.set(prop_id, PropertyValue::Float(1.0));
        assert!(matches!(result, Err(PropertyError::PropertyNotFound(_))));
    }

    #[test]
    fn test_property_error_display() {
        let err = PropertyError::PropertyNotFound(PropertyId(1));
        assert!(err.to_string().contains("not found"));

        let err = PropertyError::ReadOnly(PropertyId(2));
        assert!(err.to_string().contains("read-only"));

        let err = PropertyError::InvalidValue("test".to_string());
        assert!(err.to_string().contains("invalid value"));
    }
}
