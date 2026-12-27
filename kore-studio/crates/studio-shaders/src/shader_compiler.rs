//! WGSL Shader Compiler with Code Generation and Permutation Support
//!
//! Generates optimized WGSL code with support for shader variants and permutations.

use std::collections::HashMap;
use thiserror::Error;

#[derive(Debug, Clone, Error)]
pub enum CompileError {
    #[error("Invalid shader variant: {0}")]
    InvalidVariant(String),

    #[error("Permutation conflict: {0}")]
    PermutationConflict(String),

    #[error("Code generation failed: {0}")]
    CodeGenFailed(String),

    #[error("Invalid WGSL syntax: {0}")]
    InvalidWgslSyntax(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Copy)]
pub enum ShadingModel {
    Unlit,
    Lambert,
    PbrMetallic,
    PbrSpecular,
    CustomBlinnPhong,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Copy)]
pub enum NormalMapping {
    None,
    Tangent,
    Object,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Copy)]
pub enum ParallaxMapping {
    None,
    Basic,
    Steep,
    RelaxedCone,
}

#[derive(Debug, Clone)]
pub struct ShaderPermutation {
    pub shading_model: ShadingModel,
    pub normal_mapping: NormalMapping,
    pub parallax_mapping: ParallaxMapping,
    pub use_alpha_test: bool,
    pub use_emissive: bool,
    pub use_detail_maps: bool,
    pub use_specular_map: bool,
    pub max_lights: u32,
}

impl ShaderPermutation {
    pub fn new(shading_model: ShadingModel) -> Self {
        Self {
            shading_model,
            normal_mapping: NormalMapping::None,
            parallax_mapping: ParallaxMapping::None,
            use_alpha_test: false,
            use_emissive: false,
            use_detail_maps: false,
            use_specular_map: false,
            max_lights: 4,
        }
    }

    pub fn with_normal_mapping(mut self, mapping: NormalMapping) -> Self {
        self.normal_mapping = mapping;
        self
    }

    pub fn with_parallax(mut self, parallax: ParallaxMapping) -> Self {
        self.parallax_mapping = parallax;
        self
    }

    pub fn with_alpha_test(mut self, enabled: bool) -> Self {
        self.use_alpha_test = enabled;
        self
    }

    pub fn with_emissive(mut self, enabled: bool) -> Self {
        self.use_emissive = enabled;
        self
    }

    pub fn with_detail_maps(mut self, enabled: bool) -> Self {
        self.use_detail_maps = enabled;
        self
    }

    pub fn with_specular_map(mut self, enabled: bool) -> Self {
        self.use_specular_map = enabled;
        self
    }

    pub fn with_max_lights(mut self, max: u32) -> Self {
        self.max_lights = max.min(32).max(1);
        self
    }

    pub fn get_id(&self) -> String {
        format!(
            "perm_{:?}_{:?}_{:?}_{}_{}_{}_{}_{}_{}",
            self.shading_model,
            self.normal_mapping,
            self.parallax_mapping,
            if self.use_alpha_test { 1 } else { 0 },
            if self.use_emissive { 1 } else { 0 },
            if self.use_detail_maps { 1 } else { 0 },
            if self.use_specular_map { 1 } else { 0 },
            self.max_lights,
            1 // version
        )
    }

    pub fn variant_count() -> usize {
        let shading = 5;
        let normal = 3;
        let parallax = 4;
        let bools = 2_u32.pow(4); // 4 boolean flags
        (shading * normal * parallax * bools as usize * 32) // 32 light counts
    }
}

pub struct ShaderCompiler {
    permutation_cache: HashMap<String, String>,
}

impl ShaderCompiler {
    pub fn new() -> Self {
        Self {
            permutation_cache: HashMap::new(),
        }
    }

    pub fn compile(&mut self, perm: &ShaderPermutation) -> Result<String, CompileError> {
        let perm_id = perm.get_id();
        if let Some(cached) = self.permutation_cache.get(&perm_id) {
            return Ok(cached.clone());
        }

        let code = self.generate_wgsl(perm)?;
        self.permutation_cache.insert(perm_id, code.clone());
        Ok(code)
    }

    fn generate_wgsl(&self, perm: &ShaderPermutation) -> Result<String, CompileError> {
        let mut code = String::new();

        code.push_str("// Auto-generated WGSL shader\n");
        code.push_str("@vertex\n");
        code.push_str("fn main_vs(vertex: VertexInput) -> VertexOutput {\n");
        code.push_str("    var output: VertexOutput;\n");
        code.push_str("    output.position = vec4(vertex.position, 1.0);\n");

        if perm.normal_mapping != NormalMapping::None {
            code.push_str("    output.normal = vertex.normal;\n");
            code.push_str("    output.tangent = vertex.tangent;\n");
        }

        code.push_str("    return output;\n");
        code.push_str("}\n\n");

        code.push_str("@fragment\n");
        code.push_str("fn main_fs(vertex: VertexOutput) -> @location(0) vec4<f32> {\n");

        match perm.shading_model {
            ShadingModel::Unlit => {
                code.push_str("    var color = texture_color.rgb;\n");
            }
            ShadingModel::Lambert => {
                code.push_str("    var n = normalize(vertex.normal);\n");
                code.push_str("    var lambert = max(dot(n, light_dir), 0.0);\n");
                code.push_str("    var color = texture_color.rgb * lambert;\n");
            }
            ShadingModel::PbrMetallic => {
                code.push_str("    var n = normalize(vertex.normal);\n");
                code.push_str("    var color = pbr_metallic(n, texture_color, metallic, roughness);\n");
            }
            ShadingModel::PbrSpecular => {
                code.push_str("    var n = normalize(vertex.normal);\n");
                code.push_str("    var color = pbr_specular(n, texture_color, specular, roughness);\n");
            }
            ShadingModel::CustomBlinnPhong => {
                code.push_str("    var n = normalize(vertex.normal);\n");
                code.push_str("    var color = blinn_phong(n, texture_color, shininess);\n");
            }
        }

        if perm.use_emissive {
            code.push_str("    color += emissive_map.rgb * emissive_intensity;\n");
        }

        if perm.use_alpha_test {
            code.push_str("    if (texture_color.a < alpha_cutoff) { discard; }\n");
        }

        code.push_str("    return vec4(color, texture_color.a);\n");
        code.push_str("}\n");

        self.validate_wgsl(&code)?;
        Ok(code)
    }

    fn validate_wgsl(&self, code: &str) -> Result<(), CompileError> {
        if code.is_empty() {
            return Err(CompileError::InvalidWgslSyntax("Empty shader code".to_string()));
        }

        if !code.contains("@vertex") && !code.contains("@compute") && !code.contains("@fragment") {
            return Err(CompileError::InvalidWgslSyntax(
                "No entry point found".to_string(),
            ));
        }

        // Check for balanced braces
        let open_braces = code.matches('{').count();
        let close_braces = code.matches('}').count();
        if open_braces != close_braces {
            return Err(CompileError::InvalidWgslSyntax(
                format!("Unbalanced braces: {} vs {}", open_braces, close_braces),
            ));
        }

        Ok(())
    }

    pub fn clear_cache(&mut self) {
        self.permutation_cache.clear();
    }

    pub fn cache_size(&self) -> usize {
        self.permutation_cache.len()
    }

    pub fn generate_permutation_tree(&self) -> Vec<ShaderPermutation> {
        let mut perms = Vec::new();

        for shading in [
            ShadingModel::Unlit,
            ShadingModel::Lambert,
            ShadingModel::PbrMetallic,
            ShadingModel::PbrSpecular,
            ShadingModel::CustomBlinnPhong,
        ]
        .iter()
        {
            for normal in [NormalMapping::None, NormalMapping::Tangent, NormalMapping::Object]
                .iter()
            {
                for parallax in [
                    ParallaxMapping::None,
                    ParallaxMapping::Basic,
                    ParallaxMapping::Steep,
                    ParallaxMapping::RelaxedCone,
                ]
                .iter()
                {
                    perms.push(
                        ShaderPermutation::new(*shading)
                            .with_normal_mapping(*normal)
                            .with_parallax(*parallax),
                    );
                }
            }
        }

        perms
    }
}

impl Default for ShaderCompiler {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_permutation_creation() {
        let perm = ShaderPermutation::new(ShadingModel::PbrMetallic);
        assert_eq!(perm.shading_model, ShadingModel::PbrMetallic);
        assert_eq!(perm.normal_mapping, NormalMapping::None);
        assert_eq!(perm.max_lights, 4);
    }

    #[test]
    fn test_permutation_builder_chain() {
        let perm = ShaderPermutation::new(ShadingModel::PbrMetallic)
            .with_normal_mapping(NormalMapping::Tangent)
            .with_parallax(ParallaxMapping::Steep)
            .with_alpha_test(true)
            .with_emissive(true)
            .with_max_lights(8);

        assert_eq!(perm.shading_model, ShadingModel::PbrMetallic);
        assert_eq!(perm.normal_mapping, NormalMapping::Tangent);
        assert_eq!(perm.parallax_mapping, ParallaxMapping::Steep);
        assert!(perm.use_alpha_test);
        assert!(perm.use_emissive);
        assert_eq!(perm.max_lights, 8);
    }

    #[test]
    fn test_permutation_id_uniqueness() {
        let perm1 = ShaderPermutation::new(ShadingModel::PbrMetallic)
            .with_normal_mapping(NormalMapping::Tangent);
        let perm2 = ShaderPermutation::new(ShadingModel::Lambert);

        assert_ne!(perm1.get_id(), perm2.get_id());
    }

    #[test]
    fn test_permutation_id_deterministic() {
        let perm1 = ShaderPermutation::new(ShadingModel::PbrMetallic)
            .with_normal_mapping(NormalMapping::Tangent);
        let perm2 = ShaderPermutation::new(ShadingModel::PbrMetallic)
            .with_normal_mapping(NormalMapping::Tangent);

        assert_eq!(perm1.get_id(), perm2.get_id());
    }

    #[test]
    fn test_max_lights_clamped() {
        let perm = ShaderPermutation::new(ShadingModel::Unlit).with_max_lights(100);
        assert_eq!(perm.max_lights, 32);

        let perm2 = ShaderPermutation::new(ShadingModel::Unlit).with_max_lights(0);
        assert_eq!(perm2.max_lights, 1);
    }

    #[test]
    fn test_compiler_creation() {
        let compiler = ShaderCompiler::new();
        assert_eq!(compiler.cache_size(), 0);
    }

    #[test]
    fn test_compile_unlit_shader() {
        let mut compiler = ShaderCompiler::new();
        let perm = ShaderPermutation::new(ShadingModel::Unlit);
        let result = compiler.compile(&perm);
        assert!(result.is_ok());
        let code = result.unwrap();
        assert!(code.contains("@vertex"));
        assert!(code.contains("@fragment"));
    }

    #[test]
    fn test_compile_pbr_shader() {
        let mut compiler = ShaderCompiler::new();
        let perm = ShaderPermutation::new(ShadingModel::PbrMetallic);
        let result = compiler.compile(&perm);
        assert!(result.is_ok());
        let code = result.unwrap();
        assert!(code.contains("pbr_metallic"));
    }

    #[test]
    fn test_compile_with_normal_mapping() {
        let mut compiler = ShaderCompiler::new();
        let perm = ShaderPermutation::new(ShadingModel::PbrMetallic)
            .with_normal_mapping(NormalMapping::Tangent);
        let result = compiler.compile(&perm);
        assert!(result.is_ok());
        let code = result.unwrap();
        assert!(code.contains("output.normal"));
        assert!(code.contains("output.tangent"));
    }

    #[test]
    fn test_compile_with_emissive() {
        let mut compiler = ShaderCompiler::new();
        let perm = ShaderPermutation::new(ShadingModel::Unlit).with_emissive(true);
        let result = compiler.compile(&perm);
        assert!(result.is_ok());
        let code = result.unwrap();
        assert!(code.contains("emissive_map"));
    }

    #[test]
    fn test_compile_with_alpha_test() {
        let mut compiler = ShaderCompiler::new();
        let perm = ShaderPermutation::new(ShadingModel::Unlit).with_alpha_test(true);
        let result = compiler.compile(&perm);
        assert!(result.is_ok());
        let code = result.unwrap();
        assert!(code.contains("alpha_cutoff"));
    }

    #[test]
    fn test_cache_hit() {
        let mut compiler = ShaderCompiler::new();
        let perm = ShaderPermutation::new(ShadingModel::PbrMetallic);

        let _code1 = compiler.compile(&perm).unwrap();
        assert_eq!(compiler.cache_size(), 1);

        let _code2 = compiler.compile(&perm).unwrap();
        assert_eq!(compiler.cache_size(), 1);
    }

    #[test]
    fn test_multiple_cache_entries() {
        let mut compiler = ShaderCompiler::new();
        let perm1 = ShaderPermutation::new(ShadingModel::Unlit);
        let perm2 = ShaderPermutation::new(ShadingModel::Lambert);
        let perm3 = ShaderPermutation::new(ShadingModel::PbrMetallic);

        compiler.compile(&perm1).unwrap();
        compiler.compile(&perm2).unwrap();
        compiler.compile(&perm3).unwrap();

        assert_eq!(compiler.cache_size(), 3);
    }

    #[test]
    fn test_cache_clear() {
        let mut compiler = ShaderCompiler::new();
        let perm = ShaderPermutation::new(ShadingModel::Unlit);
        compiler.compile(&perm).unwrap();
        assert_eq!(compiler.cache_size(), 1);

        compiler.clear_cache();
        assert_eq!(compiler.cache_size(), 0);
    }

    #[test]
    fn test_permutation_tree_generation() {
        let compiler = ShaderCompiler::new();
        let tree = compiler.generate_permutation_tree();
        assert!(!tree.is_empty());
        assert!(tree.len() >= 60); // 5 shading * 3 normal * 4 parallax = 60
    }

    #[test]
    fn test_validate_empty_wgsl() {
        let compiler = ShaderCompiler::new();
        let result = compiler.validate_wgsl("");
        assert!(result.is_err());
    }

    #[test]
    fn test_validate_unbalanced_braces() {
        let compiler = ShaderCompiler::new();
        let result = compiler.validate_wgsl("fn main() { var x = 1;");
        assert!(result.is_err());
    }

    #[test]
    fn test_shading_model_variants() {
        let models = vec![
            ShadingModel::Unlit,
            ShadingModel::Lambert,
            ShadingModel::PbrMetallic,
            ShadingModel::PbrSpecular,
            ShadingModel::CustomBlinnPhong,
        ];
        assert_eq!(models.len(), 5);
    }
}
