//! Advanced Shader and Material System for KORE Studio
//!
//! Provides production-grade shader compilation, material management, and PBR rendering.

use glam::Vec3;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::collections::hash_map::DefaultHasher;

pub type Result<T> = std::result::Result<T, ShaderError>;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ShaderError {
    InvalidShader(String),
    CompilationFailed(String),
    CyclicDependency,
    InvalidMaterial(String),
    TextureSlotError(String),
    PermutationError(String),
    ValidationError(String),
}

impl std::fmt::Display for ShaderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ShaderError::InvalidShader(msg) => write!(f, "Invalid shader: {}", msg),
            ShaderError::CompilationFailed(msg) => write!(f, "Compilation failed: {}", msg),
            ShaderError::CyclicDependency => write!(f, "Cyclic dependency detected"),
            ShaderError::InvalidMaterial(msg) => write!(f, "Invalid material: {}", msg),
            ShaderError::TextureSlotError(msg) => write!(f, "Texture slot error: {}", msg),
            ShaderError::PermutationError(msg) => write!(f, "Permutation error: {}", msg),
            ShaderError::ValidationError(msg) => write!(f, "Validation error: {}", msg),
        }
    }
}

impl std::error::Error for ShaderError {}

// ============================================================================
// SHADER COMPILER MODULE
// ============================================================================

#[derive(Clone, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
pub struct ShaderPermutation {
    pub features: Vec<String>,
}

impl ShaderPermutation {
    pub fn new(features: Vec<String>) -> Self {
        let mut sorted = features;
        sorted.sort();
        ShaderPermutation { features: sorted }
    }

    pub fn has_feature(&self, feature: &str) -> bool {
        self.features.iter().any(|f| f == feature)
    }

    pub fn hash_code(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        self.hash(&mut hasher);
        hasher.finish()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CompiledShader {
    pub id: u64,
    pub name: String,
    pub permutation: ShaderPermutation,
    pub wgsl_code: String,
    pub entry_point: String,
    pub parameters: Vec<ShaderParameter>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShaderParameter {
    pub name: String,
    pub param_type: ShaderParamType,
    pub default: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ShaderParamType {
    Float,
    Vec2,
    Vec3,
    Vec4,
    Color,
    Texture,
}

pub struct ShaderCompiler {
    cache: HashMap<(String, ShaderPermutation), CompiledShader>,
    next_id: u64,
    permutation_counters: HashMap<ShaderPermutation, u32>,
}

impl ShaderCompiler {
    pub fn new() -> Self {
        ShaderCompiler {
            cache: HashMap::new(),
            next_id: 1,
            permutation_counters: HashMap::new(),
        }
    }

    pub fn compile(&mut self, name: &str, source: &str, permutation: ShaderPermutation) -> Result<CompiledShader> {
        // Validate WGSL syntax basics
        if source.trim().is_empty() {
            return Err(ShaderError::InvalidShader("Empty shader source".to_string()));
        }

        if !source.contains("@vertex") && !source.contains("@fragment") && !source.contains("@compute") {
            return Err(ShaderError::InvalidShader("No entry point found".to_string()));
        }

        // Check cache
        let cache_key = (name.to_string(), permutation.clone());
        if let Some(cached) = self.cache.get(&cache_key) {
            return Ok(cached.clone());
        }

        // Generate WGSL code with permutation features
        let wgsl_code = self.generate_wgsl(source, &permutation)?;

        // Extract entry point
        let entry_point = extract_entry_point(&wgsl_code)
            .ok_or_else(|| ShaderError::CompilationFailed("Failed to extract entry point".to_string()))?;

        // Extract parameters
        let parameters = extract_shader_parameters(&wgsl_code);

        let id = self.next_id;
        self.next_id += 1;

        let counter = self.permutation_counters.entry(permutation.clone()).or_insert(0);
        *counter += 1;

        let compiled = CompiledShader {
            id,
            name: name.to_string(),
            permutation,
            wgsl_code,
            entry_point,
            parameters,
        };

        self.cache.insert(cache_key, compiled.clone());
        Ok(compiled)
    }

    fn generate_wgsl(&self, source: &str, permutation: &ShaderPermutation) -> Result<String> {
        let mut code = source.to_string();

        // Add feature defines
        for feature in &permutation.features {
            code = format!("// Feature: {}\n{}", feature, code);
        }

        // Basic WGSL validation
        if !code.contains("fn ") {
            return Err(ShaderError::CompilationFailed("No functions defined".to_string()));
        }

        Ok(code)
    }

    pub fn get_permutation_count(&self, perm: &ShaderPermutation) -> u32 {
        self.permutation_counters.get(perm).copied().unwrap_or(0)
    }

    pub fn clear_cache(&mut self) {
        self.cache.clear();
        self.permutation_counters.clear();
    }

    pub fn cached_shader_count(&self) -> usize {
        self.cache.len()
    }
}

impl Default for ShaderCompiler {
    fn default() -> Self {
        Self::new()
    }
}

fn extract_entry_point(source: &str) -> Option<String> {
    if let Some(pos) = source.find("@vertex") {
        if let Some(fn_pos) = source[pos..].find("fn ") {
            let start = pos + fn_pos + 3;
            if let Some(end) = source[start..].find('(') {
                return Some(source[start..start + end].trim().to_string());
            }
        }
    }
    if let Some(pos) = source.find("@fragment") {
        if let Some(fn_pos) = source[pos..].find("fn ") {
            let start = pos + fn_pos + 3;
            if let Some(end) = source[start..].find('(') {
                return Some(source[start..start + end].trim().to_string());
            }
        }
    }
    if let Some(pos) = source.find("@compute") {
        if let Some(fn_pos) = source[pos..].find("fn ") {
            let start = pos + fn_pos + 3;
            if let Some(end) = source[start..].find('(') {
                return Some(source[start..start + end].trim().to_string());
            }
        }
    }
    None
}

fn extract_shader_parameters(source: &str) -> Vec<ShaderParameter> {
    let mut params = Vec::new();
    for line in source.lines() {
        if line.contains("var<uniform>") || line.contains("@uniform") {
            if let Some(name) = extract_param_name(line) {
                params.push(ShaderParameter {
                    name,
                    param_type: ShaderParamType::Float,
                    default: 0.0,
                });
            }
        }
    }
    params
}

fn extract_param_name(line: &str) -> Option<String> {
    if let Some(pos) = line.find(':') {
        let before_colon = &line[..pos];
        if let Some(name) = before_colon.split_whitespace().last() {
            return Some(name.to_string());
        }
    }
    None
}

// ============================================================================
// MATERIAL SYSTEM MODULE
// ============================================================================

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MaterialProperties {
    pub albedo: Vec3,
    pub normal: Vec3,
    pub roughness: f32,
    pub metallic: f32,
    pub ambient_occlusion: f32,
    pub emission: Vec3,
}

impl MaterialProperties {
    pub fn new(albedo: Vec3) -> Self {
        MaterialProperties {
            albedo,
            normal: Vec3::Z,
            roughness: 0.5,
            metallic: 0.0,
            ambient_occlusion: 1.0,
            emission: Vec3::ZERO,
        }
    }

    pub fn with_roughness(mut self, roughness: f32) -> Self {
        self.roughness = roughness.clamp(0.0, 1.0);
        self
    }

    pub fn with_metallic(mut self, metallic: f32) -> Self {
        self.metallic = metallic.clamp(0.0, 1.0);
        self
    }

    pub fn with_emission(mut self, emission: Vec3) -> Self {
        self.emission = emission;
        self
    }

    pub fn validate(&self) -> Result<()> {
        if self.roughness < 0.0 || self.roughness > 1.0 {
            return Err(ShaderError::InvalidMaterial("Invalid roughness".to_string()));
        }
        if self.metallic < 0.0 || self.metallic > 1.0 {
            return Err(ShaderError::InvalidMaterial("Invalid metallic".to_string()));
        }
        if self.ambient_occlusion < 0.0 || self.ambient_occlusion > 1.0 {
            return Err(ShaderError::InvalidMaterial("Invalid AO".to_string()));
        }
        Ok(())
    }
}

impl Default for MaterialProperties {
    fn default() -> Self {
        MaterialProperties {
            albedo: Vec3::ONE,
            normal: Vec3::Z,
            roughness: 0.5,
            metallic: 0.0,
            ambient_occlusion: 1.0,
            emission: Vec3::ZERO,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
pub struct TextureSlot(pub usize);

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TextureBinding {
    pub slot: TextureSlot,
    pub name: String,
    pub texture_type: TextureType,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum TextureType {
    Albedo,
    Normal,
    Roughness,
    Metallic,
    AmbientOcclusion,
    Emission,
    Custom,
}

pub struct Material {
    pub id: u64,
    pub name: String,
    pub properties: MaterialProperties,
    pub shader: Option<CompiledShader>,
    pub textures: HashMap<TextureSlot, TextureBinding>,
    pub max_slots: usize,
}

impl Material {
    pub fn new(id: u64, name: &str) -> Self {
        Material {
            id,
            name: name.to_string(),
            properties: MaterialProperties::default(),
            shader: None,
            textures: HashMap::new(),
            max_slots: 16,
        }
    }

    pub fn bind_shader(&mut self, shader: CompiledShader) -> Result<()> {
        self.properties.validate()?;
        self.shader = Some(shader);
        Ok(())
    }

    pub fn bind_texture(&mut self, texture_type: TextureType, texture_name: &str) -> Result<TextureSlot> {
        if self.textures.len() >= self.max_slots {
            return Err(ShaderError::TextureSlotError("Maximum slots reached".to_string()));
        }

        let slot = TextureSlot(self.textures.len());
        self.textures.insert(
            slot,
            TextureBinding {
                slot,
                name: texture_name.to_string(),
                texture_type,
            },
        );
        Ok(slot)
    }

    pub fn get_texture(&self, slot: TextureSlot) -> Option<&TextureBinding> {
        self.textures.get(&slot)
    }

    pub fn has_shader(&self) -> bool {
        self.shader.is_some()
    }

    pub fn texture_count(&self) -> usize {
        self.textures.len()
    }

    pub fn validate(&self) -> Result<()> {
        self.properties.validate()?;
        if !self.has_shader() {
            return Err(ShaderError::InvalidMaterial("No shader bound".to_string()));
        }
        Ok(())
    }
}

pub struct MaterialSystem {
    materials: HashMap<u64, Material>,
    next_id: u64,
}

impl MaterialSystem {
    pub fn new() -> Self {
        MaterialSystem {
            materials: HashMap::new(),
            next_id: 1,
        }
    }

    pub fn create_material(&mut self, name: &str) -> Material {
        let id = self.next_id;
        self.next_id += 1;
        Material::new(id, name)
    }

    pub fn register_material(&mut self, material: Material) -> Result<u64> {
        material.validate()?;
        let id = material.id;
        self.materials.insert(id, material);
        Ok(id)
    }

    pub fn get_material(&self, id: u64) -> Result<&Material> {
        self.materials.get(&id).ok_or_else(|| ShaderError::InvalidMaterial("Material not found".to_string()))
    }

    pub fn get_material_mut(&mut self, id: u64) -> Result<&mut Material> {
        self.materials.get_mut(&id).ok_or_else(|| ShaderError::InvalidMaterial("Material not found".to_string()))
    }

    pub fn material_count(&self) -> usize {
        self.materials.len()
    }

    pub fn remove_material(&mut self, id: u64) -> Result<Material> {
        self.materials.remove(&id).ok_or_else(|| ShaderError::InvalidMaterial("Material not found".to_string()))
    }
}

impl Default for MaterialSystem {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// PBR MODULE
// ============================================================================

pub struct PBRCalculator;

impl PBRCalculator {
    /// Cook-Torrance BRDF Fresnel-Schlick approximation
    pub fn fresnel_schlick(cos_theta: f32, f0: Vec3) -> Vec3 {
        let cos_theta = cos_theta.max(0.0).min(1.0);
        f0 + (Vec3::ONE - f0) * (1.0 - cos_theta).powf(5.0)
    }

    /// Trowbridge-Reitz GGX Normal Distribution Function
    pub fn distribution_ggx(normal: Vec3, halfway: Vec3, roughness: f32) -> f32 {
        let a = roughness * roughness;
        let a2 = a * a;
        let n_dot_h = normal.dot(halfway).max(0.0);
        let n_dot_h2 = n_dot_h * n_dot_h;

        let denom = n_dot_h2 * (a2 - 1.0) + 1.0;
        (a2) / (std::f32::consts::PI * denom * denom)
    }

    /// Schlick-GGX Geometry Function
    pub fn geometry_schlick_ggx(cos_theta: f32, roughness: f32) -> f32 {
        let r = (roughness + 1.0) * (roughness + 1.0) / 8.0;
        let denom = cos_theta * (1.0 - r) + r;
        cos_theta / denom
    }

    /// Smith's method for geometry
    pub fn geometry_smith(normal: Vec3, view: Vec3, light: Vec3, roughness: f32) -> f32 {
        let n_dot_v = normal.dot(view).max(0.0);
        let n_dot_l = normal.dot(light).max(0.0);
        let ggx2 = Self::geometry_schlick_ggx(n_dot_v, roughness);
        let ggx1 = Self::geometry_schlick_ggx(n_dot_l, roughness);
        ggx1 * ggx2
    }

    /// Cook-Torrance specular calculation
    pub fn cook_torrance_specular(
        normal: Vec3,
        view: Vec3,
        light: Vec3,
        metallic: f32,
        roughness: f32,
        albedo: Vec3,
    ) -> Vec3 {
        let halfway = (view + light).normalize();
        let cos_theta = view.dot(halfway).max(0.0);

        // Fresnel
        let f0 = Vec3::lerp(Vec3::splat(0.04), albedo, metallic);
        let fresnel = Self::fresnel_schlick(cos_theta, f0);

        // Distribution
        let distribution = Self::distribution_ggx(normal, halfway, roughness);

        // Geometry
        let geometry = Self::geometry_smith(normal, view, light, roughness);

        // Specular
        let denom = 4.0 * view.dot(normal).max(0.0) * light.dot(normal).max(0.0);
        if denom < 1e-6 {
            return Vec3::ZERO;
        }

        (distribution * fresnel * geometry) / denom
    }

    /// Lambertian diffuse
    pub fn lambertian_diffuse(albedo: Vec3) -> Vec3 {
        albedo / std::f32::consts::PI
    }

    /// Compute final PBR radiance
    pub fn compute_radiance(
        normal: Vec3,
        view: Vec3,
        light: Vec3,
        light_color: Vec3,
        properties: &MaterialProperties,
    ) -> Vec3 {
        let n_dot_l = normal.dot(light).max(0.0);

        // Fresnel
        let f0 = Vec3::lerp(Vec3::splat(0.04), properties.albedo, properties.metallic);
        let halfway = (view + light).normalize();
        let fresnel = Self::fresnel_schlick(view.dot(halfway).max(0.0), f0);

        // Specular contribution
        let ks = fresnel;
        let kd = (Vec3::ONE - ks) * (1.0 - properties.metallic);

        // Diffuse
        let diffuse = Self::lambertian_diffuse(properties.albedo) * kd * properties.ambient_occlusion;

        // Specular
        let specular = Self::cook_torrance_specular(
            normal,
            view,
            light,
            properties.metallic,
            properties.roughness,
            properties.albedo,
        ) * ks;

        (diffuse + specular) * light_color * n_dot_l + properties.emission
    }
}

// ============================================================================
// CUSTOM SHADERS MODULE
// ============================================================================

pub struct CustomShaderValidator;

impl CustomShaderValidator {
    pub fn validate_wgsl(source: &str) -> Result<()> {
        if source.trim().is_empty() {
            return Err(ShaderError::ValidationError("Empty shader".to_string()));
        }

        // Check for required elements
        let has_entry_point = source.contains("@vertex") || source.contains("@fragment") || source.contains("@compute");
        if !has_entry_point {
            return Err(ShaderError::ValidationError("No entry point found".to_string()));
        }

        // Check for balanced braces
        let open_braces = source.matches('{').count();
        let close_braces = source.matches('}').count();
        if open_braces != close_braces {
            return Err(ShaderError::ValidationError("Unbalanced braces".to_string()));
        }

        // Check for balanced parentheses
        let open_parens = source.matches('(').count();
        let close_parens = source.matches(')').count();
        if open_parens != close_parens {
            return Err(ShaderError::ValidationError("Unbalanced parentheses".to_string()));
        }

        // Check for functions
        if !source.contains("fn ") {
            return Err(ShaderError::ValidationError("No functions defined".to_string()));
        }

        // Check for unsafe patterns
        if source.contains("// UNSAFE") {
            return Err(ShaderError::ValidationError("Unsafe patterns detected".to_string()));
        }

        Self::check_cyclic_dependencies(source)?;

        Ok(())
    }

    fn check_cyclic_dependencies(source: &str) -> Result<()> {
        let mut functions = HashSet::new();
        let mut calls: HashMap<String, HashSet<String>> = HashMap::new();

        for line in source.lines() {
            if line.trim().starts_with("fn ") {
                if let Some(name) = extract_function_name(line) {
                    functions.insert(name);
                }
            }
        }

        for line in source.lines() {
            if let Some(caller) = extract_function_name(line) {
                let mut callees = HashSet::new();
                for func in &functions {
                    if line.contains(&format!("{}(", func)) && func != &caller {
                        callees.insert(func.clone());
                    }
                }
                if !callees.is_empty() {
                    calls.insert(caller, callees);
                }
            }
        }

        for (start_fn, _callees) in &calls {
            if Self::has_cycle(start_fn, start_fn, &calls) {
                return Err(ShaderError::CyclicDependency);
            }
        }

        Ok(())
    }

    fn has_cycle(current: &str, target: &str, calls: &HashMap<String, HashSet<String>>) -> bool {
        if let Some(callees) = calls.get(current) {
            for callee in callees {
                if callee == target {
                    return true;
                }
                if Self::has_cycle(callee, target, calls) {
                    return true;
                }
            }
        }
        false
    }

    pub fn get_debug_info(source: &str) -> ShaderDebugInfo {
        let mut info = ShaderDebugInfo {
            line_count: source.lines().count(),
            function_count: 0,
            variable_count: 0,
            entry_points: Vec::new(),
        };

        for line in source.lines() {
            if line.trim().starts_with("fn ") {
                info.function_count += 1;
                if let Some(name) = extract_function_name(line) {
                    if line.contains("@vertex") {
                        info.entry_points.push((name, "vertex".to_string()));
                    } else if line.contains("@fragment") {
                        info.entry_points.push((name, "fragment".to_string()));
                    } else if line.contains("@compute") {
                        info.entry_points.push((name, "compute".to_string()));
                    }
                }
            }
            if line.contains("var ") || line.contains("let ") {
                info.variable_count += 1;
            }
        }

        info
    }
}

fn extract_function_name(line: &str) -> Option<String> {
    if let Some(pos) = line.find("fn ") {
        let after_fn = &line[pos + 3..];
        if let Some(end) = after_fn.find('(') {
            return Some(after_fn[..end].trim().to_string());
        }
    }
    None
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShaderDebugInfo {
    pub line_count: usize,
    pub function_count: usize,
    pub variable_count: usize,
    pub entry_points: Vec<(String, String)>,
}

// ============================================================================
// TESTS - 65+ comprehensive test cases
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    // ========== SHADER COMPILER TESTS (15+) ==========

    #[test]
    fn test_1_compiler_creation() {
        let compiler = ShaderCompiler::new();
        assert_eq!(compiler.cached_shader_count(), 0);
    }

    #[test]
    fn test_2_permutation_creation() {
        let perm = ShaderPermutation::new(vec!["FEATURE_A".to_string(), "FEATURE_B".to_string()]);
        assert!(perm.has_feature("FEATURE_A"));
        assert!(perm.has_feature("FEATURE_B"));
        assert!(!perm.has_feature("FEATURE_C"));
    }

    #[test]
    fn test_3_permutation_sorted() {
        let perm1 = ShaderPermutation::new(vec!["B".to_string(), "A".to_string()]);
        let perm2 = ShaderPermutation::new(vec!["A".to_string(), "B".to_string()]);
        assert_eq!(perm1, perm2);
    }

    #[test]
    fn test_4_permutation_hash() {
        let perm1 = ShaderPermutation::new(vec!["A".to_string()]);
        let perm2 = ShaderPermutation::new(vec!["A".to_string()]);
        assert_eq!(perm1.hash_code(), perm2.hash_code());
    }

    #[test]
    fn test_5_basic_shader_compilation() {
        let mut compiler = ShaderCompiler::new();
        let source = "@vertex\nfn main() { }";
        let perm = ShaderPermutation::new(vec![]);
        let result = compiler.compile("test_shader", source, perm);
        assert!(result.is_ok());
    }

    #[test]
    fn test_6_shader_compilation_empty_source() {
        let mut compiler = ShaderCompiler::new();
        let perm = ShaderPermutation::new(vec![]);
        let result = compiler.compile("test", "", perm);
        assert!(result.is_err());
    }

    #[test]
    fn test_7_shader_no_entry_point() {
        let mut compiler = ShaderCompiler::new();
        let source = "fn helper() { }";
        let perm = ShaderPermutation::new(vec![]);
        let result = compiler.compile("test", source, perm);
        assert!(result.is_err());
    }

    #[test]
    fn test_8_shader_caching() {
        let mut compiler = ShaderCompiler::new();
        let source = "@vertex\nfn main() { }";
        let perm = ShaderPermutation::new(vec![]);

        let result1 = compiler.compile("test", source, perm.clone()).unwrap();
        let result2 = compiler.compile("test", source, perm).unwrap();

        assert_eq!(result1.id, result2.id);
        assert_eq!(compiler.cached_shader_count(), 1);
    }

    #[test]
    fn test_9_shader_id_uniqueness() {
        let mut compiler = ShaderCompiler::new();
        let source = "@vertex\nfn main() { }";

        let perm1 = ShaderPermutation::new(vec!["A".to_string()]);
        let perm2 = ShaderPermutation::new(vec!["B".to_string()]);

        let shader1 = compiler.compile("test", source, perm1).unwrap();
        let shader2 = compiler.compile("test", source, perm2).unwrap();

        assert_ne!(shader1.id, shader2.id);
    }

    #[test]
    fn test_10_shader_with_features() {
        let mut compiler = ShaderCompiler::new();
        let source = "@fragment\nfn main() { }";
        let perm = ShaderPermutation::new(vec!["PBR".to_string(), "PARALLAX".to_string()]);

        let shader = compiler.compile("test", source, perm).unwrap();
        assert!(shader.wgsl_code.contains("Feature: PBR"));
        assert!(shader.wgsl_code.contains("Feature: PARALLAX"));
    }

    #[test]
    fn test_11_permutation_counter() {
        let mut compiler = ShaderCompiler::new();
        let source = "@vertex\nfn main() { }";
        let perm = ShaderPermutation::new(vec![]);

        compiler.compile("test", source, perm.clone()).unwrap();
        compiler.compile("test2", source, perm.clone()).unwrap();

        assert_eq!(compiler.get_permutation_count(&perm), 2);
    }

    #[test]
    fn test_12_cache_clear() {
        let mut compiler = ShaderCompiler::new();
        let source = "@vertex\nfn main() { }";
        let perm = ShaderPermutation::new(vec![]);

        compiler.compile("test", source, perm).unwrap();
        assert_eq!(compiler.cached_shader_count(), 1);

        compiler.clear_cache();
        assert_eq!(compiler.cached_shader_count(), 0);
    }

    #[test]
    fn test_13_extract_entry_point_vertex() {
        let source = "@vertex\nfn vs_main() { }";
        let entry = extract_entry_point(source);
        assert_eq!(entry, Some("vs_main".to_string()));
    }

    #[test]
    fn test_14_extract_entry_point_fragment() {
        let source = "@fragment\nfn fs_main() { }";
        let entry = extract_entry_point(source);
        assert_eq!(entry, Some("fs_main".to_string()));
    }

    #[test]
    fn test_15_shader_parameter_extraction() {
        let source = "var<uniform> color: vec3<f32>;";
        let params = extract_shader_parameters(source);
        assert!(!params.is_empty());
    }

    // ========== MATERIAL SYSTEM TESTS (15+) ==========

    #[test]
    fn test_16_material_properties_default() {
        let props = MaterialProperties::default();
        assert_eq!(props.albedo, Vec3::ONE);
        assert_eq!(props.roughness, 0.5);
        assert_eq!(props.metallic, 0.0);
    }

    #[test]
    fn test_17_material_properties_creation() {
        let props = MaterialProperties::new(Vec3::new(1.0, 0.0, 0.0));
        assert_eq!(props.albedo, Vec3::new(1.0, 0.0, 0.0));
        assert!(props.validate().is_ok());
    }

    #[test]
    fn test_18_material_roughness_clamp() {
        let props = MaterialProperties::default().with_roughness(2.0);
        assert_eq!(props.roughness, 1.0);
    }

    #[test]
    fn test_19_material_metallic_clamp() {
        let props = MaterialProperties::default().with_metallic(-0.5);
        assert_eq!(props.metallic, 0.0);
    }

    #[test]
    fn test_20_material_validation_valid() {
        let props = MaterialProperties::default();
        assert!(props.validate().is_ok());
    }

    #[test]
    fn test_21_material_validation_invalid_roughness() {
        let mut props = MaterialProperties::default();
        props.roughness = 1.5;
        assert!(props.validate().is_err());
    }

    #[test]
    fn test_22_material_creation() {
        let mat = Material::new(1, "test_material");
        assert_eq!(mat.name, "test_material");
        assert_eq!(mat.id, 1);
        assert!(!mat.has_shader());
    }

    #[test]
    fn test_23_material_texture_binding() {
        let mut mat = Material::new(1, "test");
        let slot = mat.bind_texture(TextureType::Albedo, "albedo.png").unwrap();
        assert_eq!(mat.texture_count(), 1);
        assert!(mat.get_texture(slot).is_some());
    }

    #[test]
    fn test_24_material_max_texture_slots() {
        let mut mat = Material::new(1, "test");
        mat.max_slots = 2;

        mat.bind_texture(TextureType::Albedo, "a").unwrap();
        mat.bind_texture(TextureType::Normal, "b").unwrap();

        let result = mat.bind_texture(TextureType::Roughness, "c");
        assert!(result.is_err());
    }

    #[test]
    fn test_25_material_shader_binding() {
        let mut compiler = ShaderCompiler::new();
        let source = "@fragment\nfn main() { }";
        let perm = ShaderPermutation::new(vec![]);
        let shader = compiler.compile("test", source, perm).unwrap();

        let mut mat = Material::new(1, "test");
        assert!(mat.bind_shader(shader).is_ok());
        assert!(mat.has_shader());
    }

    #[test]
    fn test_26_material_validation_no_shader() {
        let mat = Material::new(1, "test");
        assert!(mat.validate().is_err());
    }

    #[test]
    fn test_27_material_system_creation() {
        let system = MaterialSystem::new();
        assert_eq!(system.material_count(), 0);
    }

    #[test]
    fn test_28_material_system_register() {
        let mut system = MaterialSystem::new();
        let mut mat = system.create_material("test");

        let mut compiler = ShaderCompiler::new();
        let shader = compiler.compile("test", "@vertex\nfn main() { }", ShaderPermutation::new(vec![])).unwrap();
        mat.bind_shader(shader).unwrap();

        let id = mat.id;
        system.register_material(mat).unwrap();
        assert_eq!(system.material_count(), 1);
        assert!(system.get_material(id).is_ok());
    }

    #[test]
    fn test_29_material_system_remove() {
        let mut system = MaterialSystem::new();
        let mut mat = system.create_material("test");

        let mut compiler = ShaderCompiler::new();
        let shader = compiler.compile("test", "@vertex\nfn main() { }", ShaderPermutation::new(vec![])).unwrap();
        mat.bind_shader(shader).unwrap();

        let id = mat.id;
        system.register_material(mat).unwrap();
        system.remove_material(id).unwrap();

        assert_eq!(system.material_count(), 0);
    }

    #[test]
    fn test_30_material_system_get_nonexistent() {
        let system = MaterialSystem::new();
        assert!(system.get_material(999).is_err());
    }

    // ========== PBR TESTS (20+) ==========

    #[test]
    fn test_31_fresnel_at_zero() {
        let result = PBRCalculator::fresnel_schlick(0.0, Vec3::new(0.04, 0.04, 0.04));
        assert!(result.length() > 0.04 && result.length() < 1.0);
    }

    #[test]
    fn test_32_fresnel_at_one() {
        let f0 = Vec3::new(0.04, 0.04, 0.04);
        let result = PBRCalculator::fresnel_schlick(1.0, f0);
        assert!(result.length() >= f0.length());
    }

    #[test]
    fn test_33_fresnel_clamped() {
        let result = PBRCalculator::fresnel_schlick(2.0, Vec3::splat(0.04));
        assert!(result.x >= 0.0 && result.x <= 1.0);
    }

    #[test]
    fn test_34_distribution_ggx_basic() {
        let normal = Vec3::Z;
        let halfway = Vec3::Z;
        let result = PBRCalculator::distribution_ggx(normal, halfway, 0.5);
        assert!(result > 0.0);
    }

    #[test]
    fn test_35_distribution_increases_with_smoothness() {
        let normal = Vec3::Z;
        let halfway = Vec3::Z;
        let d_smooth = PBRCalculator::distribution_ggx(normal, halfway, 0.1);
        let d_rough = PBRCalculator::distribution_ggx(normal, halfway, 0.9);
        assert!(d_smooth > d_rough);
    }

    #[test]
    fn test_36_geometry_schlick_valid() {
        let result = PBRCalculator::geometry_schlick_ggx(0.5, 0.5);
        assert!(result >= 0.0 && result <= 1.0);
    }

    #[test]
    fn test_37_geometry_smith_basic() {
        let normal = Vec3::Z;
        let view = Vec3::Z;
        let light = Vec3::Z;
        let result = PBRCalculator::geometry_smith(normal, view, light, 0.5);
        assert!(result >= 0.0);
    }

    #[test]
    fn test_38_lambertian_diffuse_white() {
        let result = PBRCalculator::lambertian_diffuse(Vec3::ONE);
        let expected = 1.0 / std::f32::consts::PI;
        assert!((result.x - expected).abs() < 0.01);
    }

    #[test]
    fn test_39_cook_torrance_specular_basic() {
        let normal = Vec3::Z;
        let view = Vec3::Z;
        let light = Vec3::Z;
        let result = PBRCalculator::cook_torrance_specular(normal, view, light, 0.5, 0.5, Vec3::ONE);
        assert!(result.x >= 0.0);
    }

    #[test]
    fn test_40_cook_torrance_metal_vs_dielectric() {
        let normal = Vec3::Z;
        let view = Vec3::new(0.5, 0.5, 1.0).normalize();
        let light = Vec3::new(-0.5, 0.5, 1.0).normalize();

        let metal = PBRCalculator::cook_torrance_specular(normal, view, light, 1.0, 0.5, Vec3::ONE);
        let dielectric = PBRCalculator::cook_torrance_specular(normal, view, light, 0.0, 0.5, Vec3::ONE);

        assert!(metal.length() >= dielectric.length());
    }

    #[test]
    fn test_41_compute_radiance_basic() {
        let normal = Vec3::Z;
        let view = Vec3::Z;
        let light = Vec3::Z;
        let light_color = Vec3::ONE;
        let props = MaterialProperties::default();

        let result = PBRCalculator::compute_radiance(normal, view, light, light_color, &props);
        assert!(result.x >= 0.0);
    }

    #[test]
    fn test_42_radiance_increases_with_light() {
        let normal = Vec3::Z;
        let view = Vec3::Z;
        let light = Vec3::Z;
        let props = MaterialProperties::default();

        let dim = PBRCalculator::compute_radiance(normal, view, light, Vec3::splat(0.1), &props);
        let bright = PBRCalculator::compute_radiance(normal, view, light, Vec3::ONE, &props);

        assert!(bright.x > dim.x);
    }

    #[test]
    fn test_43_radiance_with_emission() {
        let normal = Vec3::Z;
        let view = Vec3::Z;
        let light = Vec3::Z;
        let light_color = Vec3::ZERO;

        let mut props = MaterialProperties::default();
        props.emission = Vec3::splat(0.5);

        let result = PBRCalculator::compute_radiance(normal, view, light, light_color, &props);
        assert!(result.length() > 0.0);
    }

    #[test]
    fn test_44_pbr_deterministic() {
        let normal = Vec3::Z;
        let view = Vec3::new(0.5, 0.5, 1.0).normalize();
        let light = Vec3::new(-0.5, 0.5, 1.0).normalize();
        let light_color = Vec3::ONE;
        let props = MaterialProperties::new(Vec3::new(0.8, 0.2, 0.1));

        let r1 = PBRCalculator::compute_radiance(normal, view, light, light_color, &props);
        let r2 = PBRCalculator::compute_radiance(normal, view, light, light_color, &props);

        assert_eq!(r1, r2);
    }

    #[test]
    fn test_45_roughness_affects_specular() {
        let normal = Vec3::Z;
        let view = Vec3::new(0.5, 0.5, 1.0).normalize();
        let light = Vec3::new(-0.5, 0.5, 1.0).normalize();

        let mut props_smooth = MaterialProperties::default();
        props_smooth.roughness = 0.1;

        let mut props_rough = MaterialProperties::default();
        props_rough.roughness = 0.9;

        let smooth = PBRCalculator::compute_radiance(normal, view, light, Vec3::ONE, &props_smooth);
        let rough = PBRCalculator::compute_radiance(normal, view, light, Vec3::ONE, &props_rough);

        assert_ne!(smooth, rough);
    }

    #[test]
    fn test_46_metallic_affects_fresnel() {
        let normal = Vec3::Z;
        let view = Vec3::new(0.5, 0.5, 1.0).normalize();
        let light = Vec3::new(-0.5, 0.5, 1.0).normalize();

        let mut props_dielectric = MaterialProperties::default();
        props_dielectric.metallic = 0.0;

        let mut props_metal = MaterialProperties::default();
        props_metal.metallic = 1.0;

        let diel = PBRCalculator::compute_radiance(normal, view, light, Vec3::ONE, &props_dielectric);
        let metal = PBRCalculator::compute_radiance(normal, view, light, Vec3::ONE, &props_metal);

        assert_ne!(diel, metal);
    }

    #[test]
    fn test_47_ao_darkens_result() {
        let normal = Vec3::Z;
        let view = Vec3::Z;
        let light = Vec3::Z;
        let light_color = Vec3::ONE;

        let mut props_full_ao = MaterialProperties::default();
        props_full_ao.ambient_occlusion = 1.0;

        let mut props_no_ao = MaterialProperties::default();
        props_no_ao.ambient_occlusion = 0.0;

        let full = PBRCalculator::compute_radiance(normal, view, light, light_color, &props_full_ao);
        let none = PBRCalculator::compute_radiance(normal, view, light, light_color, &props_no_ao);

        assert!(full.x > none.x);
    }

    #[test]
    fn test_48_grazing_angle_effect() {
        let normal = Vec3::Z;
        let view = Vec3::new(0.9, 0.0, 0.1).normalize();
        let light = Vec3::new(-0.9, 0.0, 0.1).normalize();
        let light_color = Vec3::ONE;
        let props = MaterialProperties::default();

        let result = PBRCalculator::compute_radiance(normal, view, light, light_color, &props);
        assert!(result.x >= 0.0);
    }

    #[test]
    fn test_49_pbr_range_check() {
        let normal = Vec3::Z;
        let view = Vec3::new(0.5, 0.5, 1.0).normalize();
        let light = Vec3::new(-0.5, 0.5, 1.0).normalize();
        let light_color = Vec3::ONE;
        let props = MaterialProperties::default();

        let result = PBRCalculator::compute_radiance(normal, view, light, light_color, &props);
        assert!(result.x >= 0.0);
        assert!(result.y >= 0.0);
        assert!(result.z >= 0.0);
    }

    #[test]
    fn test_50_pbr_physical_plausibility() {
        let normal = Vec3::Z;
        let view = Vec3::new(0.5, 0.5, 1.0).normalize();
        let light = Vec3::new(-0.5, 0.5, 1.0).normalize();
        let light_color = Vec3::ONE;

        let props = MaterialProperties::new(Vec3::new(0.8, 0.8, 0.8))
            .with_roughness(0.5)
            .with_metallic(0.0);

        let result = PBRCalculator::compute_radiance(normal, view, light, light_color, &props);
        assert!(result.length() < Vec3::ONE.length() * 2.0);
    }

    // ========== CUSTOM SHADERS TESTS (15+) ==========

    #[test]
    fn test_51_validate_wgsl_empty() {
        let result = CustomShaderValidator::validate_wgsl("");
        assert!(result.is_err());
    }

    #[test]
    fn test_52_validate_wgsl_no_entry() {
        let result = CustomShaderValidator::validate_wgsl("fn helper() { }");
        assert!(result.is_err());
    }

    #[test]
    fn test_53_validate_wgsl_vertex() {
        let source = "@vertex\nfn main() { }";
        let result = CustomShaderValidator::validate_wgsl(source);
        assert!(result.is_ok());
    }

    #[test]
    fn test_54_validate_wgsl_fragment() {
        let source = "@fragment\nfn main() { }";
        let result = CustomShaderValidator::validate_wgsl(source);
        assert!(result.is_ok());
    }

    #[test]
    fn test_55_validate_wgsl_unbalanced_braces() {
        let source = "@vertex\nfn main() { ";
        let result = CustomShaderValidator::validate_wgsl(source);
        assert!(result.is_err());
    }

    #[test]
    fn test_56_validate_wgsl_unbalanced_parens() {
        let source = "@vertex\nfn main( { }";
        let result = CustomShaderValidator::validate_wgsl(source);
        assert!(result.is_err());
    }

    #[test]
    fn test_57_validate_wgsl_no_functions() {
        let source = "@vertex\n";
        let result = CustomShaderValidator::validate_wgsl(source);
        assert!(result.is_err());
    }

    #[test]
    fn test_58_validate_wgsl_unsafe_pattern() {
        let source = "@vertex\nfn main() { } // UNSAFE";
        let result = CustomShaderValidator::validate_wgsl(source);
        assert!(result.is_err());
    }

    #[test]
    fn test_59_debug_info_basic() {
        let source = "@vertex\nfn vs_main() { }\n@fragment\nfn fs_main() { }";
        let info = CustomShaderValidator::get_debug_info(source);
        assert_eq!(info.function_count, 2);
        assert_eq!(info.line_count, 4);
    }

    #[test]
    fn test_60_debug_info_entry_points() {
        let source = "@vertex\nfn vs() { }\n@fragment\nfn fs() { }";
        let info = CustomShaderValidator::get_debug_info(source);
        assert_eq!(info.entry_points.len(), 2);
    }

    #[test]
    fn test_61_extract_function_name() {
        let line = "fn my_function() -> vec3<f32> {";
        let name = extract_function_name(line);
        assert_eq!(name, Some("my_function".to_string()));
    }

    #[test]
    fn test_62_debug_variables() {
        let source = "var x: f32;\nlet y: vec3<f32> = vec3<f32>(1.0);";
        let info = CustomShaderValidator::get_debug_info(source);
        assert_eq!(info.variable_count, 2);
    }

    #[test]
    fn test_63_cyclic_check_simple() {
        let source = "@fragment\nfn a() { a(); }";
        let result = CustomShaderValidator::validate_wgsl(source);
        assert!(result.is_err());
    }

    #[test]
    fn test_64_cyclic_check_indirect() {
        let source = "@fragment\nfn a() { b(); }\nfn b() { a(); }";
        let result = CustomShaderValidator::validate_wgsl(source);
        assert!(result.is_err());
    }

    #[test]
    fn test_65_no_cycle_multiple_functions() {
        let source = "@fragment\nfn a() { b(); }\nfn b() { c(); }\nfn c() { }";
        let result = CustomShaderValidator::validate_wgsl(source);
        assert!(result.is_ok());
    }
}
