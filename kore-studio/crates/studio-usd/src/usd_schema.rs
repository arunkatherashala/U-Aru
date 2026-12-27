//! USD schema mapping
use crate::{Result, UsdError};
use glam::{Vec2, Vec3, Vec4, Mat4, Quat};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum PrimType { Xform, Mesh, Material, Shader, Light, Camera, Scope, Custom }

impl PrimType {
    pub fn from_usd_type(s: &str) -> Self {
        match s { "Xform" => Self::Xform, "Mesh" => Self::Mesh, "Material" => Self::Material, _ => Self::Custom }
    }
    pub fn to_usd_type(&self) -> &'static str {
        match self { Self::Xform => "Xform", Self::Mesh => "Mesh", Self::Material => "Material", Self::Shader => "Shader", Self::Light => "Light", Self::Camera => "Camera", Self::Scope => "Scope", Self::Custom => "Custom" }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum AttributeValue {
    Float(f32), Double(f64), Int(i32), String(String), Bool(bool),
    Float2(Vec2), Float3(Vec3), Float4(Vec4), Double3([f64; 3]),
    Matrix4d(Mat4), Quaternion(Quat), Array(Vec<AttributeValue>),
    Dictionary(BTreeMap<String, AttributeValue>),
}

impl AttributeValue {
    pub fn as_float(&self) -> Result<f32> {
        match self {
            Self::Float(f) => Ok(*f), Self::Double(d) => Ok(*d as f32), Self::Int(i) => Ok(*i as f32),
            _ => Err(UsdError::SchemaError("Cannot convert to float".into())),
        }
    }
    pub fn as_string(&self) -> Result<String> {
        match self {
            Self::String(s) => Ok(s.clone()), Self::Float(f) => Ok(f.to_string()),
            _ => Err(UsdError::SchemaError("Cannot convert to string".into())),
        }
    }
    pub fn as_vec3(&self) -> Result<Vec3> {
        match self { Self::Float3(v) => Ok(*v), _ => Err(UsdError::SchemaError("Cannot convert".into())) }
    }
}

impl From<f32> for AttributeValue { fn from(v: f32) -> Self { Self::Float(v) } }
impl From<String> for AttributeValue { fn from(v: String) -> Self { Self::String(v) } }
impl From<Vec3> for AttributeValue { fn from(v: Vec3) -> Self { Self::Float3(v) } }

#[derive(Clone, Debug, Default)]
pub struct PropertyAccess { properties: BTreeMap<String, AttributeValue> }

impl PropertyAccess {
    pub fn new() -> Self { Self::default() }
    pub fn set(&mut self, n: impl Into<String>, v: AttributeValue) { self.properties.insert(n.into(), v); }
    pub fn get(&self, n: &str) -> Option<&AttributeValue> { self.properties.get(n) }
    pub fn has(&self, n: &str) -> bool { self.properties.contains_key(n) }
    pub fn len(&self) -> usize { self.properties.len() }
    pub fn is_empty(&self) -> bool { self.properties.is_empty() }
    pub fn clear(&mut self) { self.properties.clear(); }
}

pub struct UsdSchema;
impl UsdSchema {
    pub fn vec3_to_usd(v: Vec3) -> AttributeValue { AttributeValue::Float3(v) }
    pub fn vec3_from_usd(v: &AttributeValue) -> Result<Vec3> { v.as_vec3() }
    pub fn create_xform_properties() -> PropertyAccess {
        let mut p = PropertyAccess::new();
        p.set("xformOp:translate", AttributeValue::Float3(Vec3::ZERO));
        p.set("xformOp:rotate", AttributeValue::Quaternion(Quat::IDENTITY));
        p.set("xformOp:scale", AttributeValue::Float3(Vec3::ONE));
        p
    }
    pub fn validate_attribute(n: &str, _v: &AttributeValue) -> Result<()> {
        if n.is_empty() { Err(UsdError::SchemaError("Empty name".into())) } else { Ok(()) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_prim_type() { assert_eq!(PrimType::from_usd_type("Xform"), PrimType::Xform); }
    #[test]
    fn test_attr_float() { let v = AttributeValue::Float(42.5); assert_eq!(v.as_float().unwrap(), 42.5); }
    #[test]
    fn test_props() { let mut p = PropertyAccess::new(); p.set("test", AttributeValue::Float(42.0)); assert!(p.has("test")); }
    #[test]
    fn test_xform() { let p = UsdSchema::create_xform_properties(); assert!(p.has("xformOp:translate")); assert_eq!(p.len(), 3); }
    #[test]
    fn test_validate() { assert!(UsdSchema::validate_attribute("", &AttributeValue::Float(1.0)).is_err()); }
    #[test]
    fn test_len() { let mut p = PropertyAccess::new(); p.set("p1", AttributeValue::Float(1.0)); p.set("p2", AttributeValue::Float(2.0)); assert_eq!(p.len(), 2); }
    #[test]
    fn test_clear() { let mut p = PropertyAccess::new(); p.set("p1", AttributeValue::Float(1.0)); p.clear(); assert!(p.is_empty()); }
    #[test]
    fn test_vec3() { let v = Vec3::new(1.0, 2.0, 3.0); let a = UsdSchema::vec3_to_usd(v); assert_eq!(UsdSchema::vec3_from_usd(&a).unwrap(), v); }
    #[test]
    fn test_to_usd() { assert_eq!(PrimType::Xform.to_usd_type(), "Xform"); }
    #[test]
    fn test_attr_string() { let v = AttributeValue::String("test".to_string()); assert_eq!(v.as_string().unwrap(), "test"); }
    #[test]
    fn test_attr_from() { assert_eq!(AttributeValue::from(42.5_f32), AttributeValue::Float(42.5)); }
    #[test]
    fn test_new() { let p = PropertyAccess::new(); assert!(p.is_empty()); }
    #[test]
    fn test_validate_ok() { assert!(UsdSchema::validate_attribute("test", &AttributeValue::Float(1.0)).is_ok()); }
    #[test]
    fn test_property_new() { let p = PropertyAccess::new(); assert!(p.is_empty()); }
    #[test]
    fn test_int_convert() { let v = AttributeValue::Int(42); assert_eq!(v.as_float().unwrap(), 42.0); }
}
