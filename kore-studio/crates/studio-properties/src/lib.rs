//! KORE Studio Properties Panel System - Real-time Property Inspection & Binding
//! Workstream 38: Properties Panel (12 features, 220h estimated)

use glam::{Vec2, Vec3, Vec4, Quat};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt;

pub mod property_display;
pub mod property_binding;

pub use property_display::{PropertyDisplay, PropertyValue, PropertyEditor, Transform3D, Color, Material};
pub use property_binding::{PropertyBinding, PropertyChangeListener, PropertyUpdate, BindingHandle};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PropertyId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ObjectId(pub u64);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PropertyCategory {
    Transform, Material, Color, Physics, Animation,
    Custom(String),
}

pub type Result<T> = std::result::Result<T, PropertyError>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PropertyError {
    PropertyNotFound(PropertyId),
    ObjectNotFound(ObjectId),
    TypeMismatch { expected: String, got: String },
    ReadOnly(PropertyId),
    InvalidValue(String),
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ObjectProperties {
    pub id: ObjectId,
    pub name: String,
    pub properties: HashMap<PropertyId, PropertyValue>,
    pub categories: HashMap<PropertyId, PropertyCategory>,
}

impl ObjectProperties {
    pub fn new(id: ObjectId, name: String) -> Self {
        Self { id, name, properties: HashMap::new(), categories: HashMap::new() }
    }

    pub fn add_property(&mut self, id: PropertyId, value: PropertyValue, category: PropertyCategory) {
        self.properties.insert(id, value);
        self.categories.insert(id, category);
    }

    pub fn get(&self, id: PropertyId) -> Result<&PropertyValue> {
        self.properties.get(&id).ok_or(PropertyError::PropertyNotFound(id))
    }

    pub fn set(&mut self, id: PropertyId, value: PropertyValue) -> Result<()> {
        if !self.properties.contains_key(&id) {
            return Err(PropertyError::PropertyNotFound(id));
        }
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
    fn test_property_id() { 
        let id = PropertyId(42);
        assert_eq!(id.0, 42);
    }

    #[test]
    fn test_object_id() {
        let id = ObjectId(12345);
        assert_eq!(id.0, 12345);
    }

    #[test]
    fn test_object_properties_new() {
        let obj_id = ObjectId(1);
        let props = ObjectProperties::new(obj_id, "Test".to_string());
        assert_eq!(props.id, obj_id);
        assert!(props.properties.is_empty());
    }

    #[test]
    fn test_property_error_display() {
        let err = PropertyError::PropertyNotFound(PropertyId(1));
        assert!(err.to_string().contains("not found"));
    }
}
