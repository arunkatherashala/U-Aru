//! Property Display System - Type-aware editors and transformations
//!
//! Displays and edits properties with type-aware UI controls:
//! - Transform properties (position, rotation, scale)
//! - Color properties (RGB, HSL, Hex)
//! - Material properties (roughness, metallic, etc.)
//! - Custom type editors

use glam::{Vec2, Vec3, Vec4, Quat};
use serde::{Deserialize, Serialize};
use std::fmt;
use crate::{PropertyId, ObjectId, PropertyCategory, PropertyError, Result};

/// A property value that can be displayed and edited
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum PropertyValue {
    Float(f32),
    Int(i32),
    Bool(bool),
    String(String),
    Vec2(Vec2),
    Vec3(Vec3),
    Vec4(Vec4),
    Quat(Quat),
    Color(Color),
    Transform(Transform3D),
    Material(Material),
    Array(Vec<PropertyValue>),
}

impl fmt::Display for PropertyValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PropertyValue::Float(v) => write!(f, "{}", v),
            PropertyValue::Int(v) => write!(f, "{}", v),
            PropertyValue::Bool(v) => write!(f, "{}", v),
            PropertyValue::String(v) => write!(f, "{}", v),
            PropertyValue::Vec2(v) => write!(f, "({}, {})", v.x, v.y),
            PropertyValue::Vec3(v) => write!(f, "({}, {}, {})", v.x, v.y, v.z),
            PropertyValue::Vec4(v) => write!(f, "({}, {}, {}, {})", v.x, v.y, v.z, v.w),
            PropertyValue::Quat(v) => write!(f, "({}, {}, {}, {})", v.x, v.y, v.z, v.w),
            PropertyValue::Color(c) => write!(f, "Color(r:{} g:{} b:{} a:{})", c.r, c.g, c.b, c.a),
            PropertyValue::Transform(t) => write!(f, "Transform(pos:{:?} rot:{:?} scale:{:?})", t.position, t.rotation, t.scale),
            PropertyValue::Material(m) => write!(f, "Material(roughness:{} metallic:{})", m.roughness, m.metallic),
            PropertyValue::Array(a) => write!(f, "Array[{}]", a.len()),
        }
    }
}

/// 3D Transform with position, rotation, and scale
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Transform3D {
    pub position: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
}

impl Transform3D {
    pub fn identity() -> Self {
        Self {
            position: Vec3::ZERO,
            rotation: Quat::IDENTITY,
            scale: Vec3::ONE,
        }
    }

    pub fn from_position(position: Vec3) -> Self {
        Self {
            position,
            rotation: Quat::IDENTITY,
            scale: Vec3::ONE,
        }
    }

    pub fn from_rotation(rotation: Quat) -> Self {
        Self {
            position: Vec3::ZERO,
            rotation,
            scale: Vec3::ONE,
        }
    }

    pub fn get_euler_degrees(&self) -> Vec3 {
        let (pitch, yaw, roll) = self.rotation.to_euler(glam::EulerRot::XYZ);
        Vec3::new(
            pitch.to_degrees(),
            yaw.to_degrees(),
            roll.to_degrees(),
        )
    }

    pub fn set_euler_degrees(&mut self, euler: Vec3) {
        self.rotation = Quat::from_euler(
            glam::EulerRot::XYZ,
            euler.x.to_radians(),
            euler.y.to_radians(),
            euler.z.to_radians(),
        );
    }
}

impl Default for Transform3D {
    fn default() -> Self {
        Self::identity()
    }
}

/// Color representation in RGBA
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub fn rgba(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r: r.clamp(0.0, 1.0), g: g.clamp(0.0, 1.0), b: b.clamp(0.0, 1.0), a: a.clamp(0.0, 1.0) }
    }

    pub fn rgb(r: f32, g: f32, b: f32) -> Self {
        Self::rgba(r, g, b, 1.0)
    }

    pub fn from_hex(hex: &str) -> Result<Self> {
        let hex = hex.trim_start_matches('#');
        if hex.len() != 6 {
            return Err(PropertyError::InvalidValue("hex color must be 6 characters".to_string()));
        }

        let r = u8::from_str_radix(&hex[0..2], 16)
            .map_err(|_| PropertyError::InvalidValue("invalid hex color".to_string()))?
            as f32 / 255.0;
        let g = u8::from_str_radix(&hex[2..4], 16)
            .map_err(|_| PropertyError::InvalidValue("invalid hex color".to_string()))?
            as f32 / 255.0;
        let b = u8::from_str_radix(&hex[4..6], 16)
            .map_err(|_| PropertyError::InvalidValue("invalid hex color".to_string()))?
            as f32 / 255.0;

        Ok(Self::rgb(r, g, b))
    }

    pub fn to_hex(&self) -> String {
        format!(
            "#{:02X}{:02X}{:02X}",
            (self.r * 255.0) as u8,
            (self.g * 255.0) as u8,
            (self.b * 255.0) as u8,
        )
    }

    pub fn to_hsl(&self) -> (f32, f32, f32) {
        let max = self.r.max(self.g).max(self.b);
        let min = self.r.min(self.g).min(self.b);
        let l = (max + min) / 2.0;

        if (max - min).abs() < 0.0001 {
            return (0.0, 0.0, l);
        }

        let d = max - min;
        let s = if l > 0.5 { d / (2.0 - max - min) } else { d / (max + min) };

        let h = if (self.r - max).abs() < 0.0001 {
            (self.g - self.b) / d + if self.g < self.b { 6.0 } else { 0.0 }
        } else if (self.g - max).abs() < 0.0001 {
            (self.b - self.r) / d + 2.0
        } else {
            (self.r - self.g) / d + 4.0
        };

        (h / 6.0, s, l)
    }

    pub fn from_hsl(h: f32, s: f32, l: f32) -> Self {
        if s < 0.0001 {
            return Self::rgb(l, l, l);
        }

        let q = if l < 0.5 { l * (1.0 + s) } else { l + s - l * s };
        let p = 2.0 * l - q;

        let hue_to_rgb = |p: f32, q: f32, mut t: f32| {
            if t < 0.0 { t += 1.0; }
            if t > 1.0 { t -= 1.0; }
            if t < 1.0 / 6.0 { return p + (q - p) * 6.0 * t; }
            if t < 1.0 / 2.0 { return q; }
            if t < 2.0 / 3.0 { return p + (q - p) * (2.0 / 3.0 - t) * 6.0; }
            p
        };

        Self::rgb(
            hue_to_rgb(p, q, h + 1.0 / 3.0),
            hue_to_rgb(p, q, h),
            hue_to_rgb(p, q, h - 1.0 / 3.0),
        )
    }

    pub fn white() -> Self {
        Self::rgb(1.0, 1.0, 1.0)
    }

    pub fn black() -> Self {
        Self::rgb(0.0, 0.0, 0.0)
    }

    pub fn red() -> Self {
        Self::rgb(1.0, 0.0, 0.0)
    }

    pub fn green() -> Self {
        Self::rgb(0.0, 1.0, 0.0)
    }

    pub fn blue() -> Self {
        Self::rgb(0.0, 0.0, 1.0)
    }
}

/// Material properties
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Material {
    pub roughness: f32,
    pub metallic: f32,
    pub specular: f32,
    pub emission: f32,
}

impl Material {
    pub fn new() -> Self {
        Self {
            roughness: 0.5,
            metallic: 0.0,
            specular: 0.5,
            emission: 0.0,
        }
    }

    pub fn matte() -> Self {
        Self {
            roughness: 0.8,
            metallic: 0.0,
            specular: 0.3,
            emission: 0.0,
        }
    }

    pub fn metal() -> Self {
        Self {
            roughness: 0.3,
            metallic: 1.0,
            specular: 1.0,
            emission: 0.0,
        }
    }

    pub fn glass() -> Self {
        Self {
            roughness: 0.0,
            metallic: 0.0,
            specular: 1.0,
            emission: 0.0,
        }
    }
}

impl Default for Material {
    fn default() -> Self {
        Self::new()
    }
}

/// Editor for a specific property type
pub trait PropertyEditor: Send + Sync {
    fn property_type(&self) -> &str;
    fn can_edit(&self, value: &PropertyValue) -> bool;
    fn validate(&self, value: &PropertyValue) -> Result<()>;
    fn clamp(&self, value: PropertyValue) -> PropertyValue;
}

/// Float property editor
#[derive(Debug, Clone)]
pub struct FloatEditor {
    pub min: Option<f32>,
    pub max: Option<f32>,
    pub step: f32,
}

impl FloatEditor {
    pub fn new() -> Self {
        Self { min: None, max: None, step: 0.01 }
    }

    pub fn with_range(min: f32, max: f32) -> Self {
        Self {
            min: Some(min),
            max: Some(max),
            step: (max - min) / 100.0,
        }
    }
}

impl Default for FloatEditor {
    fn default() -> Self { Self::new() }
}

impl PropertyEditor for FloatEditor {
    fn property_type(&self) -> &str { "float" }

    fn can_edit(&self, value: &PropertyValue) -> bool {
        matches!(value, PropertyValue::Float(_))
    }

    fn validate(&self, value: &PropertyValue) -> Result<()> {
        match value {
            PropertyValue::Float(f) => {
                if let Some(min) = self.min {
                    if *f < min {
                        return Err(PropertyError::InvalidValue(format!("value must be >= {}", min)));
                    }
                }
                if let Some(max) = self.max {
                    if *f > max {
                        return Err(PropertyError::InvalidValue(format!("value must be <= {}", max)));
                    }
                }
                Ok(())
            }
            _ => Err(PropertyError::TypeMismatch {
                expected: "float".to_string(),
                got: "other".to_string(),
            }),
        }
    }

    fn clamp(&self, value: PropertyValue) -> PropertyValue {
        match value {
            PropertyValue::Float(f) => {
                let f = if let Some(min) = self.min { f.max(min) } else { f };
                let f = if let Some(max) = self.max { f.min(max) } else { f };
                PropertyValue::Float(f)
            }
            _ => value,
        }
    }
}

/// Display system for properties
#[derive(Debug, Clone)]
pub struct PropertyDisplay {
    pub id: PropertyId,
    pub name: String,
    pub value: PropertyValue,
    pub category: PropertyCategory,
    pub read_only: bool,
}

impl PropertyDisplay {
    pub fn new(
        id: PropertyId,
        name: String,
        value: PropertyValue,
        category: PropertyCategory,
    ) -> Self {
        Self { id, name, value, category, read_only: false }
    }

    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    pub fn update_value(&mut self, new_value: PropertyValue) -> Result<()> {
        if self.read_only {
            return Err(PropertyError::ReadOnly(self.id));
        }

        if std::mem::discriminant(&self.value) != std::mem::discriminant(&new_value) {
            return Err(PropertyError::TypeMismatch {
                expected: format!("{:?}", self.value),
                got: format!("{:?}", new_value),
            });
        }

        self.value = new_value;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_color_rgb() {
        let c = Color::rgb(1.0, 0.5, 0.25);
        assert_eq!(c.r, 1.0);
        assert_eq!(c.g, 0.5);
