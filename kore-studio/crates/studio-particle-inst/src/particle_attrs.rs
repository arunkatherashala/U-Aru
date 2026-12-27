use glam::{Vec3, Vec4};
use parking_lot::RwLock;
use std::sync::Arc;

/// Per-particle attribute types
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AttrType {
    Float,
    Vec2,
    Vec3,
    Vec4,
    Int,
}

/// Stores per-particle attributes for custom simulation data
pub struct ParticleAttrs {
    attrs: Arc<RwLock<Vec<ParticleAttrData>>>,
}

struct ParticleAttrData {
    name: String,
    attr_type: AttrType,
    capacity: usize,
    float_values: Vec<f32>,
    vec4_values: Vec<Vec4>,
    int_values: Vec<i32>,
}

impl ParticleAttrs {
    /// Create a new particle attributes container
    pub fn new() -> Self {
        Self {
            attrs: Arc::new(RwLock::new(Vec::new())),
        }
    }

    /// Register a new float attribute
    pub fn register_float(&self, name: &str, capacity: usize) {
        let mut attrs = self.attrs.write();
        let attr = ParticleAttrData {
            name: name.to_string(),
            attr_type: AttrType::Float,
            capacity,
            float_values: vec![0.0; capacity],
            vec4_values: Vec::new(),
            int_values: Vec::new(),
        };
        attrs.push(attr);
    }

    /// Register a new Vec3 attribute
    pub fn register_vec3(&self, name: &str, capacity: usize) {
        let mut attrs = self.attrs.write();
        let attr = ParticleAttrData {
            name: name.to_string(),
            attr_type: AttrType::Vec3,
            capacity,
            float_values: Vec::new(),
            vec4_values: vec![Vec4::ZERO; capacity],
            int_values: Vec::new(),
        };
        attrs.push(attr);
    }

    /// Register a new Vec4 attribute
    pub fn register_vec4(&self, name: &str, capacity: usize) {
        let mut attrs = self.attrs.write();
        let attr = ParticleAttrData {
            name: name.to_string(),
            attr_type: AttrType::Vec4,
            capacity,
            float_values: Vec::new(),
            vec4_values: vec![Vec4::ZERO; capacity],
            int_values: Vec::new(),
        };
        attrs.push(attr);
    }

    /// Register a new integer attribute
    pub fn register_int(&self, name: &str, capacity: usize) {
        let mut attrs = self.attrs.write();
        let attr = ParticleAttrData {
            name: name.to_string(),
            attr_type: AttrType::Int,
            capacity,
            float_values: Vec::new(),
            vec4_values: Vec::new(),
            int_values: vec![0; capacity],
        };
        attrs.push(attr);
    }

    /// Set float attribute value for a particle
    pub fn set_float(&self, attr_name: &str, particle_idx: usize, value: f32) {
        let mut attrs = self.attrs.write();
        if let Some(attr) = attrs.iter_mut().find(|a| a.name == attr_name) {
            if particle_idx < attr.capacity && attr.attr_type == AttrType::Float {
                attr.float_values[particle_idx] = value;
            }
        }
    }

    /// Set Vec3 attribute value for a particle
    pub fn set_vec3(&self, attr_name: &str, particle_idx: usize, value: Vec3) {
        let mut attrs = self.attrs.write();
        if let Some(attr) = attrs.iter_mut().find(|a| a.name == attr_name) {
            if particle_idx < attr.capacity && attr.attr_type == AttrType::Vec3 {
                let vec4 = Vec4::new(value.x, value.y, value.z, 0.0);
                attr.vec4_values[particle_idx] = vec4;
            }
        }
    }

    /// Set Vec4 attribute value for a particle
    pub fn set_vec4(&self, attr_name: &str, particle_idx: usize, value: Vec4) {
        let mut attrs = self.attrs.write();
        if let Some(attr) = attrs.iter_mut().find(|a| a.name == attr_name) {
            if particle_idx < attr.capacity && attr.attr_type == AttrType::Vec4 {
                attr.vec4_values[particle_idx] = value;
            }
        }
    }

    /// Set integer attribute value for a particle
    pub fn set_int(&self, attr_name: &str, particle_idx: usize, value: i32) {
        let mut attrs = self.attrs.write();
        if let Some(attr) = attrs.iter_mut().find(|a| a.name == attr_name) {
            if particle_idx < attr.capacity && attr.attr_type == AttrType::Int {
                attr.int_values[particle_idx] = value;
            }
        }
    }

    /// Get float attribute value
    pub fn get_float(&self, attr_name: &str, particle_idx: usize) -> Option<f32> {
        let attrs = self.attrs.read();
        attrs
            .iter()
            .find(|a| a.name == attr_name)
            .and_then(|attr| {
                if particle_idx < attr.capacity && attr.attr_type == AttrType::Float {
                    Some(attr.float_values[particle_idx])
                } else {
                    None
                }
            })
    }

    /// Get Vec3 attribute value
    pub fn get_vec3(&self, attr_name: &str, particle_idx: usize) -> Option<Vec3> {
        let attrs = self.attrs.read();
        attrs
            .iter()
            .find(|a| a.name == attr_name)
            .and_then(|attr| {
                if particle_idx < attr.capacity && attr.attr_type == AttrType::Vec3 {
                    let v = attr.vec4_values[particle_idx];
                    Some(Vec3::new(v.x, v.y, v.z))
                } else {
                    None
                }
            })
    }

    /// Get Vec4 attribute value
    pub fn get_vec4(&self, attr_name: &str, particle_idx: usize) -> Option<Vec4> {
        let attrs = self.attrs.read();
        attrs
            .iter()
            .find(|a| a.name == attr_name)
            .and_then(|attr| {
                if particle_idx < attr.capacity && attr.attr_type == AttrType::Vec4 {
                    Some(attr.vec4_values[particle_idx])
                } else {
                    None
                }
            })
    }

    /// Get integer attribute value
    pub fn get_int(&self, attr_name: &str, particle_idx: usize) -> Option<i32> {
        let attrs = self.attrs.read();
        attrs
            .iter()
            .find(|a| a.name == attr_name)
            .and_then(|attr| {
                if particle_idx < attr.capacity && attr.attr_type == AttrType::Int {
                    Some(attr.int_values[particle_idx])
                } else {
                    None
                }
            })
    }

    /// Get all float values for an attribute
    pub fn get_floats(&self, attr_name: &str) -> Option<Vec<f32>> {
        let attrs = self.attrs.read();
        attrs
            .iter()
            .find(|a| a.name == attr_name)
            .and_then(|attr| {
                if attr.attr_type == AttrType::Float {
                    Some(attr.float_values.clone())
                } else {
                    None
                }
            })
    }

    /// Get all Vec3 values for an attribute
    pub fn get_vec3s(&self, attr_name: &str) -> Option<Vec<Vec3>> {
        let attrs = self.attrs.read();
        attrs
            .iter()
            .find(|a| a.name == attr_name)
            .and_then(|attr| {
                if attr.attr_type == AttrType::Vec3 {
                    Some(
                        attr.vec4_values
                            .iter()
                            .map(|v| Vec3::new(v.x, v.y, v.z))
                            .collect(),
                    )
                } else {
                    None
                }
            })
    }

    /// Get all Vec4 values for an attribute
    pub fn get_vec4s(&self, attr_name: &str) -> Option<Vec<Vec4>> {
        let attrs = self.attrs.read();
        attrs
            .iter()
            .find(|a| a.name == attr_name)
            .and_then(|attr| {
                if attr.attr_type == AttrType::Vec4 {
                    Some(attr.vec4_values.clone())
                } else {
                    None
                }
            })
    }

    /// Get all integer values for an attribute
    pub fn get_ints(&self, attr_name: &str) -> Option<Vec<i32>> {
        let attrs = self.attrs.read();
        attrs
            .iter()
            .find(|a| a.name == attr_name)
            .and_then(|attr| {
                if attr.attr_type == AttrType::Int {
                    Some(attr.int_values.clone())
                } else {
                    None
                }
            })
    }

    /// Check if attribute exists
    pub fn has_attr(&self, attr_name: &str) -> bool {
        let attrs = self.attrs.read();
        attrs.iter().any(|a| a.name == attr_name)
    }

    /// Get attribute type
    pub fn get_attr_type(&self, attr_name: &str) -> Option<AttrType> {
        let attrs = self.attrs.read();
        attrs
            .iter()
            .find(|a| a.name == attr_name)
            .map(|a| a.attr_type)
    }

    /// Get number of registered attributes
    pub fn count_attrs(&self) -> usize {
        self.attrs.read().len()
    }

    /// List all attribute names
    pub fn list_attrs(&self) -> Vec<String> {
        let attrs = self.attrs.read();
        attrs.iter().map(|a| a.name.clone()).collect()
    }

    /// Set batch of float values
    pub fn set_floats(&self, attr_name: &str, values: &[f32]) {
        let mut attrs = self.attrs.write();
        if let Some(attr) = attrs.iter_mut().find(|a| a.name == attr_name) {
            if attr.attr_type == AttrType::Float {
                let len = values.len().min(attr.capacity);
                attr.float_values[..len].copy_from_slice(&values[..len]);
            }
        }
    }

    /// Set batch of Vec3 values
    pub fn set_vec3s(&self, attr_name: &str, values: &[Vec3]) {
        let mut attrs = self.attrs.write();
        if let Some(attr) = attrs.iter_mut().find(|a| a.name == attr_name) {
            if attr.attr_type == AttrType::Vec3 {
                let len = values.len().min(attr.capacity);
                for i in 0..len {
                    attr.vec4_values[i] = Vec4::new(values[i].x, values[i].y, values[i].z, 0.0);
                }
            }
        }
    }

    /// Set batch of Vec4 values
    pub fn set_vec4s(&self, attr_name: &str, values: &[Vec4]) {
        let mut attrs = self.attrs.write();
        if let Some(attr) = attrs.iter_mut().find(|a| a.name == attr_name) {
            if attr.attr_type == AttrType::Vec4 {
                let len = values.len().min(attr.capacity);
                attr.vec4_values[..len].copy_from_slice(&values[..len]);
            }
        }
    }

    /// Set batch of integer values
    pub fn set_ints(&self, attr_name: &str, values: &[i32]) {
        let mut attrs = self.attrs.write();
        if let Some(attr) = attrs.iter_mut().find(|a| a.name == attr_name) {
            if attr.attr_type == AttrType::Int {
                let len = values.len().min(attr.capacity);
                attr.int_values[..len].copy_from_slice(&values[..len]);
            }
        }
    }
}

impl Clone for ParticleAttrs {
    fn clone(&self) -> Self {
        Self {
            attrs: Arc::clone(&self.attrs),
        }
    }
}

impl Default for ParticleAttrs {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_register_float() {
        let attrs = ParticleAttrs::new();
        attrs.register_float("velocity_scale", 1000);
        assert!(attrs.has_attr("velocity_scale"));
        assert_eq!(attrs.get_attr_type("velocity_scale"), Some(AttrType::Float));
    }

    #[test]
    fn test_register_vec3() {
        let attrs = ParticleAttrs::new();
        attrs.register_vec3("acceleration", 500);
        assert!(attrs.has_attr("acceleration"));
        assert_eq!(attrs.get_attr_type("acceleration"), Some(AttrType::Vec3));
    }

    #[test]
    fn test_register_vec4() {
        let attrs = ParticleAttrs::new();
        attrs.register_vec4("custom_data", 750);
        assert!(attrs.has_attr("custom_data"));
        assert_eq!(attrs.get_attr_type("custom_data"), Some(AttrType::Vec4));
    }

    #[test]
    fn test_register_int() {
        let attrs = ParticleAttrs::new();
        attrs.register_int("particle_id", 1000);
        assert!(attrs.has_attr("particle_id"));
        assert_eq!(attrs.get_attr_type("particle_id"), Some(AttrType::Int));
    }

    #[test]
    fn test_set_get_float() {
        let attrs = ParticleAttrs::new();
        attrs.register_float("scale", 100);
        attrs.set_float("scale", 42, 2.5);
        assert_eq!(attrs.get_float("scale", 42), Some(2.5));
    }

    #[test]
    fn test_set_get_vec3() {
        let attrs = ParticleAttrs::new();
        attrs.register_vec3("position_offset", 100);
        attrs.set_vec3("position_offset", 10, Vec3::new(1.0, 2.0, 3.0));
        assert_eq!(
            attrs.get_vec3("position_offset", 10),
            Some(Vec3::new(1.0, 2.0, 3.0))
        );
    }

    #[test]
    fn test_set_get_vec4() {
        let attrs = ParticleAttrs::new();
        attrs.register_vec4("color_variation", 100);
        attrs.set_vec4("color_variation", 5, Vec4::new(1.0, 0.5, 0.25, 0.1));
        assert_eq!(
            attrs.get_vec4("color_variation", 5),
            Some(Vec4::new(1.0, 0.5, 0.25, 0.1))
        );
    }

    #[test]
    fn test_set_get_int() {
        let attrs = ParticleAttrs::new();
        attrs.register_int("spawn_frame", 100);
        attrs.set_int("spawn_frame", 7, 42);
        assert_eq!(attrs.get_int("spawn_frame", 7), Some(42));
    }

    #[test]
    fn test_set_floats_batch() {
        let attrs = ParticleAttrs::new();
        attrs.register_float("mass", 50);
        let values: Vec<f32> = (0..25).map(|i| (i as f32) * 0.1).collect();
        attrs.set_floats("mass", &values);
        assert_eq!(attrs.get_float("mass", 0), Some(0.0));
        assert_eq!(attrs.get_float("mass", 20), Some(2.0));
    }

    #[test]
    fn test_set_vec3s_batch() {
        let attrs = ParticleAttrs::new();
        attrs.register_vec3("forces", 100);
        let values: Vec<Vec3> = (0..50)
            .map(|i| Vec3::new(i as f32 * 0.5, i as f32 * 1.0, i as f32 * 1.5))
            .collect();
        attrs.set_vec3s("forces", &values);
        assert_eq!(attrs.get_vec3("forces", 25), Some(Vec3::new(12.5, 25.0, 37.5)));
    }

    #[test]
    fn test_set_vec4s_batch() {
        let attrs = ParticleAttrs::new();
        attrs.register_vec4("custom", 100);
        let values: Vec<Vec4> = (0..50)
            .map(|i| Vec4::splat(i as f32))
            .collect();
        attrs.set_vec4s("custom", &values);
        let result = attrs.get_vec4("custom", 20);
        assert!(result.is_some());
    }

    #[test]
    fn test_set_ints_batch() {
        let attrs = ParticleAttrs::new();
        attrs.register_int("type_id", 100);
        let values: Vec<i32> = (0..50).collect();
        attrs.set_ints("type_id", &values);
        assert_eq!(attrs.get_int("type_id", 25), Some(25));
    }

    #[test]
    fn test_get_floats_all() {
        let attrs = ParticleAttrs::new();
        attrs.register_float("damping", 10);
        attrs.set_floats("damping", &[0.1, 0.2, 0.3, 0.4, 0.5]);
        let all = attrs.get_floats("damping");
        assert!(all.is_some());
        assert_eq!(all.unwrap()[0], 0.1);
    }

    #[test]
    fn test_get_vec3s_all() {
        let attrs = ParticleAttrs::new();
        attrs.register_vec3("wind", 20);
        let wind_values: Vec<Vec3> = vec![
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(0.5, 0.5, 0.0),
        ];
        attrs.set_vec3s("wind", &wind_values);
        let all = attrs.get_vec3s("wind");
        assert!(all.is_some());
    }

    #[test]
    fn test_get_vec4s_all() {
        let attrs = ParticleAttrs::new();
        attrs.register_vec4("extended", 30);
        attrs.set_vec4("extended", 5, Vec4::new(1.0, 2.0, 3.0, 4.0));
        let all = attrs.get_vec4s("extended");
        assert!(all.is_some());
    }

    #[test]
    fn test_get_ints_all() {
        let attrs = ParticleAttrs::new();
        attrs.register_int("index", 20);
        let indices: Vec<i32> = (0..10).collect();
        attrs.set_ints("index", &indices);
        let all = attrs.get_ints("index");
        assert!(all.is_some());
        assert_eq!(all.unwrap().len(), 20);
    }

    #[test]
    fn test_count_attrs() {
        let attrs = ParticleAttrs::new();
        assert_eq!(attrs.count_attrs(), 0);
        attrs.register_float("a", 10);
        assert_eq!(attrs.count_attrs(), 1);
        attrs.register_vec3("b", 10);
        assert_eq!(attrs.count_attrs(), 2);
        attrs.register_int("c", 10);
        assert_eq!(attrs.count_attrs(), 3);
    }

    #[test]
    fn test_list_attrs() {
        let attrs = ParticleAttrs::new();
        attrs.register_float("scale", 10);
        attrs.register_vec3("position", 10);
        attrs.register_int("id", 10);
        let list = attrs.list_attrs();
        assert_eq!(list.len(), 3);
        assert!(list.contains(&"scale".to_string()));
        assert!(list.contains(&"position".to_string()));
        assert!(list.contains(&"id".to_string()));
    }

    #[test]
    fn test_clone() {
        let attrs1 = ParticleAttrs::new();
        attrs1.register_float("value", 50);
        attrs1.set_float("value", 10, 3.14);

        let attrs2 = attrs1.clone();
        assert_eq!(attrs2.get_float("value", 10), Some(3.14));
    }

    #[test]
    fn test_multiple_attributes() {
        let attrs = ParticleAttrs::new();
        attrs.register_float("scale", 100);
        attrs.register_vec3("velocity", 100);
        attrs.register_vec4("color", 100);
        attrs.register_int("type", 100);

        attrs.set_float("scale", 0, 1.5);
        attrs.set_vec3("velocity", 0, Vec3::ONE);
        attrs.set_vec4("color", 0, Vec4::new(1.0, 0.0, 0.0, 1.0));
        attrs.set_int("type", 0, 42);

        assert_eq!(attrs.get_float("scale", 0), Some(1.5));
        assert_eq!(attrs.get_vec3("velocity", 0), Some(Vec3::ONE));
        assert_eq!(attrs.get_vec4("color", 0), Some(Vec4::new(1.0, 0.0, 0.0, 1.0)));
        assert_eq!(attrs.get_int("type", 0), Some(42));
    }

    #[test]
    fn test_nonexistent_attr() {
        let attrs = ParticleAttrs::new();
        attrs.register_float("existing", 10);
        assert_eq!(attrs.get_float("nonexistent", 0), None);
        assert!(!attrs.has_attr("missing"));
    }

    #[test]
    fn test_out_of_bounds() {
        let attrs = ParticleAttrs::new();
        attrs.register_float("value", 10);
        assert_eq!(attrs.get_float("value", 100), None);
    }

    #[test]
    fn test_large_capacity() {
        let attrs = ParticleAttrs::new();
        attrs.register_float("large", 1_000_000);
        attrs.set_float("large", 999_999, 42.0);
        assert_eq!(attrs.get_float("large", 999_999), Some(42.0));
    }

    #[test]
    fn test_default() {
        let attrs = ParticleAttrs::default();
        assert_eq!(attrs.count_attrs(), 0);
    }
}
