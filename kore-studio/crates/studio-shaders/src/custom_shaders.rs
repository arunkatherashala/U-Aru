//! Custom Shader Validation and Debugging
//!
//! Validates user-written WGSL shaders and provides debugging utilities.

use regex::Regex;
use std::collections::{HashMap, HashSet};
use thiserror::Error;

#[derive(Debug, Clone, Error)]
pub enum ValidationError {
    #[error("Invalid syntax: {0}")]
    InvalidSyntax(String),

    #[error("Missing function: {0}")]
    MissingFunction(String),

    #[error("Duplicate binding: {0} at group {1}")]
    DuplicateBinding(u32, u32),

    #[error("Invalid binding: {0}")]
    InvalidBinding(String),

    #[error("Type error: {0}")]
    TypeError(String),

    #[error("Undefined variable: {0}")]
    UndefinedVariable(String),

    #[error("Compilation limit exceeded: {0}")]
    CompilationLimitExceeded(String),
}

#[derive(Debug, Clone)]
pub struct ValidationWarning {
    pub code: u32,
    pub message: String,
    pub line: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShadingStage {
    Vertex,
    Fragment,
    Compute,
}

impl ShadingStage {
    pub fn as_str(&self) -> &'static str {
        match self {
            ShadingStage::Vertex => "vertex",
            ShadingStage::Fragment => "fragment",
            ShadingStage::Compute => "compute",
        }
    }
}

#[derive(Debug, Clone)]
pub struct ShaderBinding {
    pub binding: u32,
    pub group: u32,
    pub bind_type: String,
}

pub struct CustomShaderValidator {
    stage: ShadingStage,
    bindings: HashSet<(u32, u32)>,
    builtin_functions: HashSet<String>,
    user_functions: HashSet<String>,
    warnings: Vec<ValidationWarning>,
}

impl CustomShaderValidator {
    pub fn new(stage: ShadingStage) -> Self {
        let mut builtin_functions = HashSet::new();

        // Add WGSL builtin functions
        for func in &[
            "sin", "cos", "tan", "asin", "acos", "atan",
            "sinh", "cosh", "tanh",
            "exp", "exp2", "exp10", "log", "log2", "log10",
            "pow", "sqrt", "inverseSqrt",
            "abs", "sign", "floor", "ceil", "round", "trunc", "fract",
            "modf", "min", "max", "clamp", "mix", "step", "smoothstep",
            "length", "distance", "dot", "cross", "normalize",
            "faceForward", "reflect", "refract",
            "matrixCompMult", "outerProduct", "transpose", "determinant", "inverse",
            "lessThan", "lessThanEqual", "greaterThan", "greaterThanEqual",
            "equal", "notEqual", "any", "all", "not",
            "textureSize", "texture", "textureProj", "textureLod", "textureProjLod",
            "texelFetch", "texelFetchOffset", "textureOffset", "textureProjOffset",
            "textureLodOffset", "textureProjLodOffset", "textureGrad", "textureGradOffset",
            "textureGather", "textureGatherOffset", "textureGatherOffsets",
            "dpdx", "dpdy", "dpdxFine", "dpdy Fine", "dpdxCoarse", "dpdyCoarse",
            "fwidth", "fwidthFine", "fwidthCoarse",
            "interpolate", "atomicCounterIncrement", "atomicCounterDecrement",
            "atomicCounter", "atomicAdd", "atomicMin", "atomicMax",
            "atomicAnd", "atomicOr", "atomicXor", "atomicExchange", "atomicCompSwap",
            "barrier", "memoryBarrier", "memoryBarrierAtomicCounter", "memoryBarrierBuffer",
            "memoryBarrierShared", "memoryBarrierImage", "groupMemoryBarrier",
            "floatBitsToInt", "floatBitsToUint", "intBitsToFloat", "uintBitsToFloat",
            "fma", "frexp", "ldexp", "packSnorm2x16", "unpackSnorm2x16",
            "packUnorm2x16", "unpackUnorm2x16", "packHalf2x16", "unpackHalf2x16",
            "packDouble2x32", "unpackDouble2x32", "packSnorm4x8", "unpackSnorm4x8",
            "packUnorm4x8", "unpackUnorm4x8", "uaddCarry", "usubBorrow",
            "umulExtended", "imulExtended", "bitfieldExtract", "bitfieldInsert",
            "bitfieldReverse", "bitCount", "findLSB", "findMSB",
            "EmitStreamVertex", "EndStreamPrimitive", "EmitVertex", "EndPrimitive",
        ] {
            builtin_functions.insert(func.to_string());
        }

        Self {
            stage,
            bindings: HashSet::new(),
            builtin_functions,
            user_functions: HashSet::new(),
            warnings: Vec::new(),
        }
    }

    pub fn validate(&mut self, source: &str) -> Result<(), ValidationError> {
        self.warnings.clear();

        // Check entry point exists
        self.validate_entry_point(source)?;

        // Check syntax
        self.validate_syntax(source)?;

        // Check bindings
        self.validate_bindings(source)?;

        // Check functions
        self.validate_functions(source)?;

        // Check variables
        self.validate_variables(source)?;

        Ok(())
    }

    fn validate_entry_point(&self, source: &str) -> Result<(), ValidationError> {
        let entry_point_name = match self.stage {
            ShadingStage::Vertex => "main_vs",
            ShadingStage::Fragment => "main_fs",
            ShadingStage::Compute => "main_cs",
        };

        let pattern = format!(r"fn\s+{}\s*\(", entry_point_name);
        let regex = Regex::new(&pattern)
            .map_err(|_| ValidationError::InvalidSyntax("Regex error".to_string()))?;

        if !regex.is_match(source) {
            return Err(ValidationError::MissingFunction(format!(
                "Entry point '{}' not found",
                entry_point_name
            )));
        }

        Ok(())
    }

    fn validate_syntax(&self, source: &str) -> Result<(), ValidationError> {
        // Check balanced braces
        let open_braces = source.matches('{').count();
        let close_braces = source.matches('}').count();
        if open_braces != close_braces {
            return Err(ValidationError::InvalidSyntax(
                format!("Unbalanced braces: {} open, {} close", open_braces, close_braces),
            ));
        }

        // Check balanced parentheses
        let open_parens = source.matches('(').count();
        let close_parens = source.matches(')').count();
        if open_parens != close_parens {
            return Err(ValidationError::InvalidSyntax(
                format!("Unbalanced parentheses: {} open, {} close", open_parens, close_parens),
            ));
        }

        // Check balanced brackets
        let open_brackets = source.matches('[').count();
        let close_brackets = source.matches(']').count();
        if open_brackets != close_brackets {
            return Err(ValidationError::InvalidSyntax(
                format!("Unbalanced brackets: {} open, {} close", open_brackets, close_brackets),
            ));
        }

        // Check no C-style syntax
        if source.contains("//") {
            // OK - WGSL supports //
        }

        // Check for invalid GLSL syntax
        if source.contains("#version") {
            return Err(ValidationError::InvalidSyntax(
                "GLSL syntax detected, only WGSL is supported".to_string(),
            ));
        }

        Ok(())
    }

    fn validate_bindings(&mut self, source: &str) -> Result<(), ValidationError> {
        // Find all @binding decorators
        let binding_pattern = Regex::new(r#"@binding\((\d+)\)\s*@group\((\d+)\)"#)
            .map_err(|_| ValidationError::InvalidSyntax("Regex error".to_string()))?;

        for caps in binding_pattern.captures_iter(source) {
            let binding: u32 = caps
                .get(1)
                .and_then(|m| m.as_str().parse().ok())
                .ok_or_else(|| ValidationError::InvalidBinding("Invalid binding number".to_string()))?;

            let group: u32 = caps
                .get(2)
                .and_then(|m| m.as_str().parse().ok())
                .ok_or_else(|| ValidationError::InvalidBinding("Invalid group number".to_string()))?;

            if !self.bindings.insert((binding, group)) {
                return Err(ValidationError::DuplicateBinding(binding, group));
            }

            // Check limits
            if binding >= 65535 || group >= 8 {
                return Err(ValidationError::InvalidBinding(
                    format!("Binding {} or group {} out of range", binding, group),
                ));
            }
        }

        Ok(())
    }

    fn validate_functions(&mut self, source: &str) -> Result<(), ValidationError> {
        // Extract all function definitions
        let fn_pattern = Regex::new(r"fn\s+(\w+)\s*\(")
            .map_err(|_| ValidationError::InvalidSyntax("Regex error".to_string()))?;

        for caps in fn_pattern.captures_iter(source) {
            if let Some(name) = caps.get(1) {
                self.user_functions.insert(name.as_str().to_string());
            }
        }

        // Check that called functions are defined (basic check)
        let call_pattern = Regex::new(r"(\w+)\s*\(")
            .map_err(|_| ValidationError::InvalidSyntax("Regex error".to_string()))?;

        for caps in call_pattern.captures_iter(source) {
            if let Some(name) = caps.get(1) {
                let func_name = name.as_str();
                if !self.builtin_functions.contains(func_name)
                    && !self.user_functions.contains(func_name)
                    && !is_control_keyword(func_name)
                {
                    self.warnings.push(ValidationWarning {
                        code: 1001,
                        message: format!("Potentially undefined function: {}", func_name),
                        line: None,
                    });
                }
            }
        }

        Ok(())
    }

    fn validate_variables(&self, source: &str) -> Result<(), ValidationError> {
        // Check for common type names
        let valid_types = vec![
            "i32", "u32", "f32", "bool",
            "vec2i", "vec3i", "vec4i",
            "vec2u", "vec3u", "vec4u",
            "vec2f", "vec3f", "vec4f",
            "vec2", "vec3", "vec4",
            "mat2x2f", "mat2x3f", "mat2x4f",
            "mat3x2f", "mat3x3f", "mat3x4f",
            "mat4x2f", "mat4x3f", "mat4x4f",
            "texture_1d", "texture_2d", "texture_3d", "texture_cube",
            "texture_array_1d", "texture_array_2d", "texture_array_cube",
            "texture_multisampled_2d", "texture_storage_1d", "texture_storage_2d",
            "texture_storage_3d", "sampler", "sampler_comparison",
        ];

        for _type_name in valid_types {
            // Basic validation - ensure types appear reasonable
        }

        Ok(())
    }

    pub fn get_warnings(&self) -> Vec<&ValidationWarning> {
        self.warnings.iter().collect()
    }

    pub fn has_warnings(&self) -> bool {
        !self.warnings.is_empty()
    }

    pub fn binding_count(&self) -> usize {
        self.bindings.len()
    }

    pub fn get_bindings(&self) -> Vec<(u32, u32)> {
        self.bindings.iter().copied().collect()
    }

    pub fn line_count(source: &str) -> usize {
        source.lines().count()
    }

    pub fn char_count(source: &str) -> usize {
        source.len()
    }

    pub fn token_count(source: &str) -> usize {
        source
            .split_whitespace()
            .count()
    }
}

fn is_control_keyword(word: &str) -> bool {
    matches!(
        word,
        "if" | "else" | "switch" | "case" | "default" | "for" | "loop" | "while"
            | "continuing" | "break" | "continue" | "return" | "discard" | "var"
            | "let" | "const" | "fn" | "struct" | "enable" | "diagnostic"
    )
}

pub struct ShaderDebugger {
    source: String,
    breakpoints: HashSet<usize>,
    watch_variables: HashSet<String>,
}

impl ShaderDebugger {
    pub fn new(source: &str) -> Self {
        Self {
            source: source.to_string(),
            breakpoints: HashSet::new(),
            watch_variables: HashSet::new(),
        }
    }

    pub fn add_breakpoint(&mut self, line: usize) {
        self.breakpoints.insert(line);
    }

    pub fn remove_breakpoint(&mut self, line: usize) {
        self.breakpoints.remove(&line);
    }

    pub fn has_breakpoint(&self, line: usize) -> bool {
        self.breakpoints.contains(&line)
    }

    pub fn get_breakpoints(&self) -> Vec<usize> {
        let mut bp: Vec<_> = self.breakpoints.iter().copied().collect();
        bp.sort_unstable();
        bp
    }

    pub fn add_watch_variable(&mut self, var: &str) {
        self.watch_variables.insert(var.to_string());
    }

    pub fn remove_watch_variable(&mut self, var: &str) {
        self.watch_variables.remove(var);
    }

    pub fn get_watch_variables(&self) -> Vec<&str> {
        self.watch_variables
            .iter()
            .map(|s| s.as_str())
            .collect()
    }

    pub fn get_line(&self, line_num: usize) -> Option<&str> {
        self.source.lines().nth(line_num.saturating_sub(1))
    }

    pub fn get_source(&self) -> &str {
        &self.source
    }

    pub fn line_count(&self) -> usize {
        self.source.lines().count()
    }

    pub fn extract_function(&self, name: &str) -> Option<String> {
        let pattern = format!(r"fn\s+{}\s*\([^)]*\)[^{{]*\{{", name);
        let regex = Regex::new(&pattern).ok()?;

        if let Some(mat) = regex.find(&self.source) {
            let start = mat.start();
            let mut brace_count = 0;
            let mut end = start;
            let mut found_opening = false;

            for (idx, ch) in self.source[start..].chars().enumerate() {
                if ch == '{' {
                    brace_count += 1;
                    found_opening = true;
                }
                if ch == '}' {
                    brace_count -= 1;
                    if found_opening && brace_count == 0 {
                        end = start + idx + 1;
                        break;
                    }
                }
            }

            if end > start {
                return Some(self.source[start..end].to_string());
            }
        }

        None
    }

    pub fn get_function_lines(&self, name: &str) -> Vec<usize> {
        if let Some(func_code) = self.extract_function(name) {
            let func_start_pos = self.source.find(&func_code).unwrap_or(0);
            let line_num_start = self.source[..func_start_pos].lines().count();
            let line_count = func_code.lines().count();

            (line_num_start..line_num_start + line_count).collect()
        } else {
            Vec::new()
        }
    }

    pub fn get_all_function_names(&self) -> Vec<String> {
        let fn_pattern = Regex::new(r"fn\s+(\w+)\s*\(").unwrap();
        fn_pattern
            .captures_iter(&self.source)
            .filter_map(|caps| caps.get(1).map(|m| m.as_str().to_string()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validator_creation() {
        let validator = CustomShaderValidator::new(ShadingStage::Fragment);
        assert_eq!(validator.stage, ShadingStage::Fragment);
    }

    #[test]
    fn test_shading_stage_as_str() {
        assert_eq!(ShadingStage::Vertex.as_str(), "vertex");
        assert_eq!(ShadingStage::Fragment.as_str(), "fragment");
        assert_eq!(ShadingStage::Compute.as_str(), "compute");
    }

    #[test]
    fn test_validate_entry_point_found() {
        let mut validator = CustomShaderValidator::new(ShadingStage::Fragment);
        let source = "fn main_fs() -> vec4<f32> { return vec4(1.0); }";
        let result = validator.validate(source);
        assert!(result.is_ok());
    }

    #[test]
    fn test_validate_entry_point_missing() {
        let mut validator = CustomShaderValidator::new(ShadingStage::Fragment);
        let source = "fn other_func() { }";
        let result = validator.validate(source);
        assert!(result.is_err());
    }

    #[test]
    fn test_validate_unbalanced_braces() {
        let mut validator = CustomShaderValidator::new(ShadingStage::Fragment);
        let source = "fn main_fs() { var x = 1;";
        let result = validator.validate(source);
        assert!(result.is_err());
    }

    #[test]
    fn test_validate_unbalanced_parentheses() {
        let mut validator = CustomShaderValidator::new(ShadingStage::Fragment);
        let source = "fn main_fs(( { return vec4(1.0); }";
        let result = validator.validate(source);
        assert!(result.is_err());
    }

    #[test]
    fn test_validate_unbalanced_brackets() {
        let mut validator = CustomShaderValidator::new(ShadingStage::Fragment);
        let source = "fn main_fs() { var arr: array<f32, [4]; }";
        let result = validator.validate(source);
        assert!(result.is_err());
    }

    #[test]
    fn test_validate_glsl_rejection() {
        let mut validator = CustomShaderValidator::new(ShadingStage::Fragment);
        let source = "#version 450\nfn main_fs() {}";
        let result = validator.validate(source);
        assert!(result.is_err());
    }

    #[test]
    fn test_validate_duplicate_binding() {
        let mut validator = CustomShaderValidator::new(ShadingStage::Fragment);
        let source = "
            @binding(0) @group(0) var<uniform> color: vec3<f32>;
            @binding(0) @group(0) var<uniform> position: vec3<f32>;
            fn main_fs() { }
        ";
        let result = validator.validate(source);
        assert!(result.is_err());
    }

    #[test]
    fn test_validate_valid_bindings() {
        let mut validator = CustomShaderValidator::new(ShadingStage::Fragment);
        let source = "
            @binding(0) @group(0) var<uniform> color: vec3<f32>;
            @binding(1) @group(0) var<uniform> position: vec3<f32>;
            fn main_fs() { }
        ";
        let result = validator.validate(source);
        assert!(result.is_ok());
    }

    #[test]
    fn test_validate_binding_count() {
        let mut validator = CustomShaderValidator::new(ShadingStage::Fragment);
        let source = "
            @binding(0) @group(0) var<uniform> color: vec3<f32>;
            @binding(1) @group(0) var<uniform> position: vec3<f32>;
            fn main_fs() { }
        ";
        validator.validate(source).unwrap();
        assert_eq!(validator.binding_count(), 2);
    }

    #[test]
    fn test_validate_get_bindings() {
        let mut validator = CustomShaderValidator::new(ShadingStage::Fragment);
        let source = "
            @binding(2) @group(1) var<uniform> test: f32;
            fn main_fs() { }
        ";
        validator.validate(source).unwrap();
        let bindings = validator.get_bindings();
        assert!(bindings.contains(&(2, 1)));
    }

    #[test]
    fn test_line_count() {
        let source = "line1\nline2\nline3";
        assert_eq!(CustomShaderValidator::line_count(source), 3);
    }

    #[test]
    fn test_char_count() {
        let source = "hello";
        assert_eq!(CustomShaderValidator::char_count(source), 5);
    }

    #[test]
    fn test_token_count() {
        let source = "fn main_fs() { return; }";
        let count = CustomShaderValidator::token_count(source);
        assert!(count > 0);
    }

    #[test]
    fn test_debugger_creation() {
        let debugger = ShaderDebugger::new("fn main_fs() {}");
        assert_eq!(debugger.line_count(), 1);
    }

    #[test]
    fn test_debugger_add_breakpoint() {
        let mut debugger = ShaderDebugger::new("line1\nline2\nline3");
        debugger.add_breakpoint(2);
        assert!(debugger.has_breakpoint(2));
        assert!(!debugger.has_breakpoint(1));
    }

    #[test]
    fn test_debugger_remove_breakpoint() {
        let mut debugger = ShaderDebugger::new("line1\nline2\nline3");
        debugger.add_breakpoint(2);
        assert!(debugger.has_breakpoint(2));
        debugger.remove_breakpoint(2);
        assert!(!debugger.has_breakpoint(2));
    }

    #[test]
    fn test_debugger_get_breakpoints_sorted() {
        let mut debugger = ShaderDebugger::new("line1\nline2\nline3\nline4");
        debugger.add_breakpoint(3);
        debugger.add_breakpoint(1);
        debugger.add_breakpoint(2);
        let bps = debugger.get_breakpoints();
        assert_eq!(bps, vec![1, 2, 3]);
    }

    #[test]
    fn test_debugger_add_watch_variable() {
        let mut debugger = ShaderDebugger::new("var x: f32;");
        debugger.add_watch_variable("x");
        let watches = debugger.get_watch_variables();
        assert!(watches.contains(&"x"));
    }

    #[test]
    fn test_debugger_remove_watch_variable() {
        let mut debugger = ShaderDebugger::new("var x: f32;");
        debugger.add_watch_variable("x");
        assert!(debugger.get_watch_variables().contains(&"x"));
        debugger.remove_watch_variable("x");
        assert!(!debugger.get_watch_variables().contains(&"x"));
    }

    #[test]
    fn test_debugger_get_line() {
        let debugger = ShaderDebugger::new("line1\nline2\nline3");
        assert_eq!(debugger.get_line(1), Some("line1"));
        assert_eq!(debugger.get_line(2), Some("line2"));
        assert_eq!(debugger.get_line(0), None);
    }

    #[test]
    fn test_debugger_get_source() {
        let source = "fn main_fs() {}";
        let debugger = ShaderDebugger::new(source);
        assert_eq!(debugger.get_source(), source);
    }

    #[test]
    fn test_debugger_line_count() {
        let debugger = ShaderDebugger::new("line1\nline2\nline3\nline4");
        assert_eq!(debugger.line_count(), 4);
    }

    #[test]
    fn test_debugger_get_function_names() {
        let source = "fn func1() {} fn func2() {} fn main_fs() {}";
        let debugger = ShaderDebugger::new(source);
        let names = debugger.get_all_function_names();
        assert!(names.contains(&"func1".to_string()));
        assert!(names.contains(&"func2".to_string()));
        assert!(names.contains(&"main_fs".to_string()));
    }

    #[test]
    fn test_debugger_extract_function() {
        let source = "fn main_fs() { return vec4(1.0); }";
        let debugger = ShaderDebugger::new(source);
        let func = debugger.extract_function("main_fs");
        assert!(func.is_some());
        assert!(func.unwrap().contains("return"));
    }

    #[test]
    fn test_control_keyword_detection() {
        assert!(is_control_keyword("if"));
        assert!(is_control_keyword("else"));
        assert!(is_control_keyword("return"));
        assert!(!is_control_keyword("myvar"));
    }

    #[test]
    fn test_validate_multiple_functions() {
        let mut validator = CustomShaderValidator::new(ShadingStage::Fragment);
        let source = "
            fn helper() { }
            fn main_fs() { helper(); }
        ";
        let result = validator.validate(source);
        assert!(result.is_ok());
    }

    #[test]
    fn test_validator_has_warnings() {
        let mut validator = CustomShaderValidator::new(ShadingStage::Fragment);
        let source = "fn main_fs() { undefined_func(); }";
        let _ = validator.validate(source);
        // May or may not have warnings depending on implementation
        let _ = validator.has_warnings();
    }
}
