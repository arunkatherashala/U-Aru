//! Material System with Properties and Binding Support
//!
//! Manages material properties, their values, and GPU binding configuration.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use thiserror::Error;

#[derive(Debug, Clone, Error)]
pub enum MaterialError {
    #[error("Property not found: {0}")]
    PropertyNotFound(String),

    #[error("Invalid property value: {0}")]
    InvalidPropertyValue(String),

    #[error("Binding conflict: {0}")]
    BindingConflict(String),

    #[error("Type mismatch: expected {expected}, got {actual}")]
    TypeMismatch { expected: String, actual: String },

    #[error("Buffer overflow")]
    BufferOverflow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PropertyType {
    Float,
    Float2,
    Float3,
    Float4,
    Int,
    Int2,
    Int3,
    Int4,
    Bool,
    Texture2d,
    TextureCube,
    Sampler,
}

impl PropertyType {
    pub fn size_bytes(&self) -> usize {
        match self {
            PropertyType::Float => 4,
            PropertyType::Float2 => 8,
            PropertyType::Float3 => 12,
            PropertyType::Float4 => 16,
            PropertyType::Int => 4,
            PropertyType::Int2 => 8,
            PropertyType::Int3 => 12,
            PropertyType::Int4 => 16,
            PropertyType::Bool => 4,
            PropertyType::Texture2d => 0,
            PropertyType::TextureCube => 0,
            PropertyType::Sampler => 0,
        }
    }

    pub fn alignment_bytes(&self) -> usize {
        match self {
            PropertyType::Float => 4,
            PropertyType::Float2 => 8,
            PropertyType::Float3 => 16,
            PropertyType::Float4 => 16,
            PropertyType::Int => 4,
            PropertyType::Int2 => 8,
            PropertyType::Int3 => 16,
            PropertyType::Int4 => 16,
            PropertyType::Bool => 4,
            PropertyType::Texture2d => 0,
            PropertyType::TextureCube => 0,
            PropertyType::Sampler => 0,
        }
    }

    pub fn is_texture(&self) -> bool {
        matches!(
            self,
            PropertyType::Texture2d | PropertyType::TextureCube
        )
    }

    pub fn is_sampler(&self) -> bool {
        *self == PropertyType::Sampler
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum PropertyValue {
    Float(f32),
    Float2(f32, f32),
    Float3(f32, f32, f32),
    Float4(f32, f32, f32, f32),
    Int(i32),
    Int2(i32, i32),
    Int3(i32, i32, i32),
    Int4(i32, i32, i32, i32),
    Bool(bool),
    Texture2dHandle(u32),
    TextureCubeHandle(u32),
    SamplerHandle(u32),
}

impl PropertyValue {
    pub fn get_type(&self) -> PropertyType {
        match self {
            PropertyValue::Float(_) => PropertyType::Float,
            PropertyValue::Float2(_, _) => PropertyType::Float2,
            PropertyValue::Float3(_, _, _) => PropertyType::Float3,
            PropertyValue::Float4(_, _, _, _) => PropertyType::Float4,
            PropertyValue::Int(_) => PropertyType::Int,
            PropertyValue::Int2(_, _) => PropertyType::Int2,
            PropertyValue::Int3(_, _, _) => PropertyType::Int3,
            PropertyValue::Int4(_, _, _, _) => PropertyType::Int4,
            PropertyValue::Bool(_) => PropertyType::Bool,
            PropertyValue::Texture2dHandle(_) => PropertyType::Texture2d,
            PropertyValue::TextureCubeHandle(_) => PropertyType::TextureCube,
            PropertyValue::SamplerHandle(_) => PropertyType::Sampler,
        }
    }

    pub fn as_bytes(&self) -> Result<Vec<u8>, MaterialError> {
        match self {
            PropertyValue::Float(v) => Ok(v.to_le_bytes().to_vec()),
            PropertyValue::Float2(x, y) => {
                let mut bytes = Vec::with_capacity(8);
                bytes.extend_from_slice(&x.to_le_bytes());
                bytes.extend_from_slice(&y.to_le_bytes());
                Ok(bytes)
            }
            PropertyValue::Float3(x, y, z) => {
                let mut bytes = Vec::with_capacity(12);
                bytes.extend_from_slice(&x.to_le_bytes());
                bytes.extend_from_slice(&y.to_le_bytes());
                bytes.extend_from_slice(&z.to_le_bytes());
                Ok(bytes)
            }
            PropertyValue::Float4(x, y, z, w) => {
                let mut bytes = Vec::with_capacity(16);
                bytes.extend_from_slice(&x.to_le_bytes());
                bytes.extend_from_slice(&y.to_le_bytes());
                bytes.extend_from_slice(&z.to_le_bytes());
                bytes.extend_from_slice(&w.to_le_bytes());
                Ok(bytes)
            }
            PropertyValue::Int(v) => Ok(v.to_le_bytes().to_vec()),
            PropertyValue::Int2(x, y) => {
                let mut bytes = Vec::with_capacity(8);
                bytes.extend_from_slice(&x.to_le_bytes());
                bytes.extend_from_slice(&y.to_le_bytes());
                Ok(bytes)
            }
            PropertyValue::Int3(x, y, z) => {
                let mut bytes = Vec::with_capacity(12);
                bytes.extend_from_slice(&x.to_le_bytes());
                bytes.extend_from_slice(&y.to_le_bytes());
                bytes.extend_from_slice(&z.to_le_bytes());
                Ok(bytes)
            }
            PropertyValue::Int4(x, y, z, w) => {
                let mut bytes = Vec::with_capacity(16);
                bytes.extend_from_slice(&x.to_le_bytes());
                bytes.extend_from_slice(&y.to_le_bytes());
                bytes.extend_from_slice(&z.to_le_bytes());
                bytes.extend_from_slice(&w.to_le_bytes());
                Ok(bytes)
            }
            PropertyValue::Bool(v) => {
                let val = if *v { 1u32 } else { 0u32 };
                Ok(val.to_le_bytes().to_vec())
            }
            PropertyValue::Texture2dHandle(h) | PropertyValue::TextureCubeHandle(h) | PropertyValue::SamplerHandle(h) => {
                Ok(h.to_le_bytes().to_vec())
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BindingType {
    Buffer,
    Texture,
    Sampler,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PropertyBinding {
    pub name: String,
    pub binding: u32,
    pub group: u32,
    pub binding_type: BindingType,
    pub read_only: bool,
}

impl PropertyBinding {
    pub fn new(name: &str, binding: u32, group: u32) -> Self {
        Self {
            name: name.to_string(),
            binding,
            group,
            binding_type: BindingType::Buffer,
            read_only: true,
        }
    }

    pub fn with_type(mut self, binding_type: BindingType) -> Self {
        self.binding_type = binding_type;
        self
    }

    pub fn with_read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MaterialProperty {
    pub name: String,
    pub property_type: PropertyType,
    pub value: PropertyValue,
    pub binding: Option<PropertyBinding>,
    pub editable: bool,
    pub description: String,
}

impl MaterialProperty {
    pub fn new(name: &str, value: PropertyValue) -> Result<Self, MaterialError> {
        let property_type = value.get_type();
        Ok(Self {
            name: name.to_string(),
            property_type,
            value,
            binding: None,
            editable: true,
            description: String::new(),
        })
    }

    pub fn with_binding(mut self, binding: PropertyBinding) -> Self {
        self.binding = Some(binding);
        self
    }

    pub fn with_description(mut self, desc: &str) -> Self {
        self.description = desc.to_string();
        self
    }

    pub fn with_editable(mut self, editable: bool) -> Self {
        self.editable = editable;
        self
    }

    pub fn set_value(&mut self, new_value: PropertyValue) -> Result<(), MaterialError> {
        if new_value.get_type() != self.property_type {
            return Err(MaterialError::TypeMismatch {
                expected: format!("{:?}", self.property_type),
                actual: format!("{:?}", new_value.get_type()),
            });
        }
        self.value = new_value;
        Ok(())
    }
}

pub struct Material {
    pub name: String,
    properties: HashMap<String, MaterialProperty>,
    buffer_size: usize,
    dirty: bool,
}

impl Material {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            properties: HashMap::new(),
            buffer_size: 0,
            dirty: false,
        }
    }

    pub fn add_property(&mut self, property: MaterialProperty) -> Result<(), MaterialError> {
        if self.properties.contains_key(&property.name) {
            return Err(MaterialError::PropertyNotFound(format!(
                "Property {} already exists",
                property.name
            )));
        }

        // Calculate new buffer size with alignment
        let size = property.property_type.size_bytes();
        let alignment = property.property_type.alignment_bytes();

        if size > 0 {
            let aligned_offset = ((self.buffer_size + alignment - 1) / alignment) * alignment;
            self.buffer_size = aligned_offset + size;
        }

        self.properties.insert(property.name.clone(), property);
        self.dirty = true;
        Ok(())
    }

    pub fn get_property(&self, name: &str) -> Result<&MaterialProperty, MaterialError> {
        self.properties
            .get(name)
            .ok_or_else(|| MaterialError::PropertyNotFound(name.to_string()))
    }

    pub fn get_property_mut(&mut self, name: &str) -> Result<&mut MaterialProperty, MaterialError> {
        self.properties
            .get_mut(name)
            .ok_or_else(|| MaterialError::PropertyNotFound(name.to_string()))
    }

    pub fn set_property_value(
        &mut self,
        name: &str,
        value: PropertyValue,
    ) -> Result<(), MaterialError> {
        let prop = self.get_property_mut(name)?;
        prop.set_value(value)?;
        self.dirty = true;
        Ok(())
    }

    pub fn property_count(&self) -> usize {
        self.properties.len()
    }

    pub fn buffer_size(&self) -> usize {
        self.buffer_size
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    pub fn mark_clean(&mut self) {
        self.dirty = false;
    }

    pub fn get_all_properties(&self) -> Vec<&MaterialProperty> {
        self.properties.values().collect()
    }

    pub fn serialize_to_bytes(&self) -> Result<Vec<u8>, MaterialError> {
        let mut buffer = vec![0u8; self.buffer_size];
        let mut offset = 0;

        for (_, prop) in self.properties.iter() {
            let size = prop.property_type.size_bytes();
            if size > 0 {
                let alignment = prop.property_type.alignment_bytes();
                let aligned_offset = ((offset + alignment - 1) / alignment) * alignment;

                let bytes = prop.value.as_bytes()?;
                buffer[aligned_offset..aligned_offset + bytes.len()].copy_from_slice(&bytes);
                offset = aligned_offset + bytes.len();
            }
        }

        Ok(buffer)
    }

    pub fn clone_with_name(&self, new_name: &str) -> Self {
        let mut new_material = Material::new(new_name);
        new_material.properties = self.properties.clone();
        new_material.buffer_size = self.buffer_size;
        new_material
    }
}

impl Clone for MaterialProperty {
    fn clone(&self) -> Self {
        Self {
            name: self.name.clone(),
            property_type: self.property_type,
            value: self.value.clone(),
            binding: self.binding.clone(),
            editable: self.editable,
            description: self.description.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_property_type_sizes() {
        assert_eq!(PropertyType::Float.size_bytes(), 4);
        assert_eq!(PropertyType::Float2.size_bytes(), 8);
        assert_eq!(PropertyType::Float3.size_bytes(), 12);
        assert_eq!(PropertyType::Float4.size_bytes(), 16);
        assert_eq!(PropertyType::Int.size_bytes(), 4);
        assert_eq!(PropertyType::Bool.size_bytes(), 4);
    }

    #[test]
    fn test_property_type_alignments() {
        assert_eq!(PropertyType::Float.alignment_bytes(), 4);
        assert_eq!(PropertyType::Float3.alignment_bytes(), 16);
        assert_eq!(PropertyType::Float4.alignment_bytes(), 16);
    }

    #[test]
    fn test_property_type_is_texture() {
        assert!(PropertyType::Texture2d.is_texture());
        assert!(PropertyType::TextureCube.is_texture());
        assert!(!PropertyType::Float.is_texture());
    }

    #[test]
    fn test_property_type_is_sampler() {
        assert!(PropertyType::Sampler.is_sampler());
        assert!(!PropertyType::Float.is_sampler());
    }

    #[test]
    fn test_property_value_get_type() {
        let v = PropertyValue::Float(1.0);
        assert_eq!(v.get_type(), PropertyType::Float);

        let v = PropertyValue::Float3(1.0, 2.0, 3.0);
        assert_eq!(v.get_type(), PropertyType::Float3);

        let v = PropertyValue::Texture2dHandle(1);
        assert_eq!(v.get_type(), PropertyType::Texture2d);
    }

    #[test]
    fn test_property_value_as_bytes() {
        let v = PropertyValue::Float(1.5);
        let bytes = v.as_bytes().unwrap();
        assert_eq!(bytes.len(), 4);

        let v = PropertyValue::Float4(1.0, 2.0, 3.0, 4.0);
        let bytes = v.as_bytes().unwrap();
        assert_eq!(bytes.len(), 16);
    }

    #[test]
    fn test_property_binding_creation() {
        let binding = PropertyBinding::new("color", 0, 0);
        assert_eq!(binding.name, "color");
        assert_eq!(binding.binding, 0);
        assert_eq!(binding.group, 0);
        assert!(binding.read_only);
    }

    #[test]
    fn test_property_binding_builder() {
        let binding = PropertyBinding::new("color", 1, 2)
            .with_type(BindingType::Texture)
            .with_read_only(false);

        assert_eq!(binding.binding, 1);
        assert_eq!(binding.group, 2);
        assert_eq!(binding.binding_type, BindingType::Texture);
        assert!(!binding.read_only);
    }

    #[test]
    fn test_material_property_creation() {
        let prop = MaterialProperty::new("roughness", PropertyValue::Float(0.5)).unwrap();
        assert_eq!(prop.name, "roughness");
        assert_eq!(prop.property_type, PropertyType::Float);
        assert!(prop.editable);
    }

    #[test]
    fn test_material_property_builder() {
        let binding = PropertyBinding::new("color", 0, 0);
        let prop = MaterialProperty::new("albedo", PropertyValue::Float3(1.0, 1.0, 1.0))
            .unwrap()
            .with_binding(binding)
            .with_description("Albedo color")
            .with_editable(false);

        assert_eq!(prop.name, "albedo");
        assert!(!prop.editable);
        assert_eq!(prop.description, "Albedo color");
        assert!(prop.binding.is_some());
    }

    #[test]
    fn test_material_property_set_value_success() {
        let mut prop = MaterialProperty::new("roughness", PropertyValue::Float(0.5)).unwrap();
        let result = prop.set_value(PropertyValue::Float(0.7));
        assert!(result.is_ok());
        assert_eq!(prop.value.get_type(), PropertyType::Float);
    }

    #[test]
    fn test_material_property_set_value_type_mismatch() {
        let mut prop = MaterialProperty::new("roughness", PropertyValue::Float(0.5)).unwrap();
        let result = prop.set_value(PropertyValue::Float2(0.5, 0.5));
        assert!(result.is_err());
    }

    #[test]
    fn test_material_creation() {
        let mat = Material::new("plastic");
        assert_eq!(mat.name, "plastic");
        assert_eq!(mat.property_count(), 0);
        assert_eq!(mat.buffer_size(), 0);
    }

    #[test]
    fn test_material_add_property() {
        let mut mat = Material::new("plastic");
        let prop = MaterialProperty::new("roughness", PropertyValue::Float(0.5)).unwrap();
        let result = mat.add_property(prop);
        assert!(result.is_ok());
        assert_eq!(mat.property_count(), 1);
        assert!(mat.is_dirty());
    }

    #[test]
    fn test_material_add_duplicate_property() {
        let mut mat = Material::new("plastic");
        let prop1 = MaterialProperty::new("roughness", PropertyValue::Float(0.5)).unwrap();
        let prop2 = MaterialProperty::new("roughness", PropertyValue::Float(0.7)).unwrap();

        mat.add_property(prop1).unwrap();
        let result = mat.add_property(prop2);
        assert!(result.is_err());
    }

    #[test]
    fn test_material_get_property() {
        let mut mat = Material::new("plastic");
        let prop = MaterialProperty::new("roughness", PropertyValue::Float(0.5)).unwrap();
        mat.add_property(prop).unwrap();

        let retrieved = mat.get_property("roughness");
        assert!(retrieved.is_ok());
        assert_eq!(retrieved.unwrap().name, "roughness");
    }

    #[test]
    fn test_material_get_nonexistent_property() {
        let mat = Material::new("plastic");
        let result = mat.get_property("nonexistent");
        assert!(result.is_err());
    }

    #[test]
    fn test_material_set_property_value() {
        let mut mat = Material::new("plastic");
        let prop = MaterialProperty::new("roughness", PropertyValue::Float(0.5)).unwrap();
        mat.add_property(prop).unwrap();

        mat.mark_clean();
        assert!(!mat.is_dirty());

        let result = mat.set_property_value("roughness", PropertyValue::Float(0.7));
        assert!(result.is_ok());
        assert!(mat.is_dirty());
    }

    #[test]
    fn test_material_multiple_properties() {
        let mut mat = Material::new("pbr_material");
        mat.add_property(MaterialProperty::new("roughness", PropertyValue::Float(0.5)).unwrap()).unwrap();
        mat.add_property(MaterialProperty::new("metallic", PropertyValue::Float(0.0)).unwrap()).unwrap();
        mat.add_property(MaterialProperty::new("albedo", PropertyValue::Float3(1.0, 1.0, 1.0)).unwrap()).unwrap();

        assert_eq!(mat.property_count(), 3);
        assert!(mat.buffer_size() > 0);
    }

    #[test]
    fn test_material_serialize_to_bytes() {
        let mut mat = Material::new("test");
        mat.add_property(MaterialProperty::new("roughness", PropertyValue::Float(0.5)).unwrap()).unwrap();

        let result = mat.serialize_to_bytes();
        assert!(result.is_ok());
        let bytes = result.unwrap();
        assert!(!bytes.is_empty());
    }

    #[test]
    fn test_material_clone_with_name() {
        let mut mat1 = Material::new("original");
        mat1.add_property(MaterialProperty::new("roughness", PropertyValue::Float(0.5)).unwrap()).unwrap();

        let mat2 = mat1.clone_with_name("cloned");
        assert_eq!(mat2.name, "cloned");
        assert_eq!(mat2.property_count(), mat1.property_count());
    }

    #[test]
    fn test_material_mark_clean() {
        let mut mat = Material::new("test");
        mat.add_property(MaterialProperty::new("roughness", PropertyValue::Float(0.5)).unwrap()).unwrap();
        assert!(mat.is_dirty());

        mat.mark_clean();
        assert!(!mat.is_dirty());
    }

    #[test]
    fn test_material_get_all_properties() {
        let mut mat = Material::new("test");
        mat.add_property(MaterialProperty::new("roughness", PropertyValue::Float(0.5)).unwrap()).unwrap();
        mat.add_property(MaterialProperty::new("metallic", PropertyValue::Float(0.0)).unwrap()).unwrap();

        let all_props = mat.get_all_properties();
        assert_eq!(all_props.len(), 2);
    }

    #[test]
    fn test_property_binding_smoke_test() {
        let binding = PropertyBinding::new("test_binding", 5, 1)
            .with_type(BindingType::Sampler)
            .with_read_only(true);

        assert_eq!(binding.binding, 5);
        assert_eq!(binding.group, 1);
    }
}
