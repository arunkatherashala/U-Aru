//! Compilation phase: Convert source code to object files and intermediate artifacts

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use thiserror::Error;

/// Compilation configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompilationConfig {
    /// Source directory
    pub src_dir: PathBuf,
    /// Output directory for compiled artifacts
    pub out_dir: PathBuf,
    /// Enable parallel compilation
    pub parallel: bool,
    /// Number of parallel jobs
    pub num_jobs: usize,
}

/// Errors that can occur during compilation
#[derive(Debug, Error, Clone, Serialize, Deserialize)]
pub enum CompileError {
    #[error("Source file not found: {0}")]
    SourceNotFound(String),

    #[error("Syntax error in {file}: {message}")]
    SyntaxError { file: String, message: String },

    #[error("Type error in {file}: {message}")]
    TypeError { file: String, message: String },

    #[error("Compilation failed: {0}")]
    CompilationFailed(String),

    #[error("Invalid configuration: {0}")]
    InvalidConfig(String),

    #[error("IO error: {0}")]
    IoError(String),
}

impl From<std::io::Error> for CompileError {
    fn from(err: std::io::Error) -> Self {
        CompileError::IoError(err.to_string())
    }
}

/// Result type for compilation operations
pub type CompileResult<T> = Result<T, CompileError>;

/// Compiled artifact information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompiledArtifact {
    /// Path to the compiled object file
    pub path: PathBuf,
    /// Original source file
    pub source: PathBuf,
    /// Artifact type (e.g., "object", "intermediate")
    pub artifact_type: String,
    /// Size in bytes
    pub size: u64,
    /// Hash of the contents
    pub hash: String,
}

/// Compilation result containing all artifacts
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompilationResult {
    /// All compiled artifacts
    pub artifacts: Vec<CompiledArtifact>,
    /// Total compilation time in milliseconds
    pub compilation_time_ms: u64,
    /// Number of files compiled
    pub files_compiled: usize,
    /// Whether all compilations succeeded
    pub success: bool,
}

/// The main compiler that orchestrates the compilation process
pub struct Compiler {
    config: CompilationConfig,
}

impl Compiler {
    /// Create a new compiler with the given configuration
    pub fn new(config: CompilationConfig) -> Self {
        Self { config }
    }

    /// Compile all source files in the configured source directory
    pub fn compile(&self) -> CompileResult<CompilationResult> {
        // Validate configuration
        if !self.config.src_dir.exists() {
            return Err(CompileError::InvalidConfig(format!(
                "Source directory does not exist: {}",
                self.config.src_dir.display()
            )));
        }

        // Find all source files
        let source_files = self.find_source_files()?;

        if source_files.is_empty() {
            return Ok(CompilationResult {
                artifacts: vec![],
                compilation_time_ms: 0,
                files_compiled: 0,
                success: true,
            });
        }

        // Compile each source file
        let mut artifacts = Vec::new();
        let mut compilation_time_ms = 0u64;

        for source_file in source_files {
            let start = std::time::Instant::now();
            match self.compile_file(&source_file) {
                Ok(artifact) => {
                    compilation_time_ms += start.elapsed().as_millis() as u64;
                    artifacts.push(artifact);
                }
                Err(e) => return Err(e),
            }
        }

        Ok(CompilationResult {
            artifacts: artifacts.clone(),
            compilation_time_ms,
            files_compiled: artifacts.len(),
            success: true,
        })
    }

    /// Find all source files in the source directory
    fn find_source_files(&self) -> CompileResult<Vec<PathBuf>> {
        let mut sources = Vec::new();
        self.walk_directory(&self.config.src_dir, &mut sources)?;
        Ok(sources)
    }

    /// Recursively walk directory to find source files
    fn walk_directory(&self, path: &Path, sources: &mut Vec<PathBuf>) -> CompileResult<()> {
        if let Ok(entries) = std::fs::read_dir(path) {
            for entry in entries {
                let entry = entry?;
                let path = entry.path();

                if path.is_dir() {
                    self.walk_directory(&path, sources)?;
                } else if self.is_source_file(&path) {
                    sources.push(path);
                }
            }
        }
        Ok(())
    }

    /// Check if a file is a compilable source file
    fn is_source_file(&self, path: &Path) -> bool {
        path.extension()
            .and_then(|ext| ext.to_str())
            .map(|ext| {
                matches!(
                    ext,
                    "rs" | "c" | "cpp" | "h" | "hpp" | "glsl" | "hlsl" | "spv"
                )
            })
            .unwrap_or(false)
    }

    /// Compile a single source file
    fn compile_file(&self, source_path: &Path) -> CompileResult<CompiledArtifact> {
        // Validate the file exists
        if !source_path.exists() {
            return Err(CompileError::SourceNotFound(
                source_path.to_string_lossy().to_string(),
            ));
        }

        // Read the file to validate it
        let content = std::fs::read_to_string(source_path)?;

        // Perform basic syntax validation
        self.validate_syntax(&content, source_path)?;

        // Generate output path
        let output_path = self.generate_output_path(source_path);

        // Create parent directories
        if let Some(parent) = output_path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        // Write compiled artifact (simulated - in real implementation this would be actual compilation)
        let artifact_content = format!(
            "COMPILED: {} -> {:?}",
            source_path.display(),
            output_path
        );
        std::fs::write(&output_path, &artifact_content)?;

        // Calculate hash
        let hash = format!("{:x}", fxhash::hash64(&artifact_content));

        // Get file size
        let size = artifact_content.len() as u64;

        Ok(CompiledArtifact {
            path: output_path,
            source: source_path.to_path_buf(),
            artifact_type: "object".to_string(),
            size,
            hash,
        })
    }

    /// Generate output path for a source file
    fn generate_output_path(&self, source_path: &Path) -> PathBuf {
        let file_stem = source_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("unknown");

        self.config
            .out_dir
            .join("compilation")
            .join(format!("{}.o", file_stem))
    }

    /// Validate basic syntax of a source file
    fn validate_syntax(&self, content: &str, _source_path: &Path) -> CompileResult<()> {
        // Basic validation: check for matching braces and brackets
        let mut brace_count = 0;
        let mut bracket_count = 0;
        let mut paren_count = 0;

        for ch in content.chars() {
            match ch {
                '{' => brace_count += 1,
                '}' => brace_count -= 1,
                '[' => bracket_count += 1,
                ']' => bracket_count -= 1,
                '(' => paren_count += 1,
                ')' => paren_count -= 1,
                _ => {}
            }
        }

        if brace_count != 0 || bracket_count != 0 || paren_count != 0 {
            return Err(CompileError::SyntaxError {
                file: "unknown".to_string(),
                message: "Mismatched braces, brackets, or parentheses".to_string(),
            });
        }

        Ok(())
    }

    /// Get detailed information about compilation
    pub fn get_compilation_stats(&self, result: &CompilationResult) -> HashMap<String, String> {
        let mut stats = HashMap::new();
        stats.insert(
            "files_compiled".to_string(),
            result.files_compiled.to_string(),
        );
        stats.insert(
            "compilation_time_ms".to_string(),
            result.compilation_time_ms.to_string(),
        );
        let total_size: u64 = result.artifacts.iter().map(|a| a.size).sum();
        stats.insert("total_artifact_size_bytes".to_string(), total_size.to_string());
        stats
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_compiler_creation() {
        let config = CompilationConfig {
            src_dir: PathBuf::from("src"),
            out_dir: PathBuf::from("target"),
            parallel: true,
            num_jobs: 4,
        };
        let _compiler = Compiler::new(config);
    }

    #[test]
    fn test_compile_error_source_not_found() {
        let err = CompileError::SourceNotFound("test.rs".to_string());
        assert_eq!(
            err.to_string(),
            "Source file not found: test.rs"
        );
    }

    #[test]
    fn test_compile_error_syntax_error() {
        let err = CompileError::SyntaxError {
            file: "test.rs".to_string(),
            message: "Missing semicolon".to_string(),
        };
        assert!(err.to_string().contains("Syntax error"));
        assert!(err.to_string().contains("test.rs"));
    }

    #[test]
    fn test_compile_error_type_error() {
        let err = CompileError::TypeError {
            file: "test.rs".to_string(),
            message: "Type mismatch".to_string(),
        };
        assert!(err.to_string().contains("Type error"));
    }

    #[test]
    fn test_compile_error_compilation_failed() {
        let err = CompileError::CompilationFailed("Unknown error".to_string());
        assert_eq!(err.to_string(), "Compilation failed: Unknown error");
    }

    #[test]
    fn test_compile_error_invalid_config() {
        let err = CompileError::InvalidConfig("Invalid path".to_string());
        assert_eq!(err.to_string(), "Configuration error: Invalid path");
    }

    #[test]
    fn test_compile_error_io_error() {
        let err = CompileError::IoError("Permission denied".to_string());
        assert_eq!(err.to_string(), "IO error: Permission denied");
    }

    #[test]
    fn test_compiled_artifact_creation() {
        let artifact = CompiledArtifact {
            path: PathBuf::from("target/test.o"),
            source: PathBuf::from("src/test.rs"),
            artifact_type: "object".to_string(),
            size: 1024,
            hash: "abc123".to_string(),
        };

        assert_eq!(artifact.path, PathBuf::from("target/test.o"));
        assert_eq!(artifact.source, PathBuf::from("src/test.rs"));
        assert_eq!(artifact.artifact_type, "object");
        assert_eq!(artifact.size, 1024);
    }

    #[test]
    fn test_compilation_result_creation() {
        let result = CompilationResult {
            artifacts: vec![],
            compilation_time_ms: 100,
            files_compiled: 0,
            success: true,
        };

        assert!(result.success);
        assert_eq!(result.compilation_time_ms, 100);
        assert_eq!(result.files_compiled, 0);
    }

    #[test]
    fn test_compilation_result_with_artifacts() {
        let artifacts = vec![
            CompiledArtifact {
                path: PathBuf::from("target/test1.o"),
                source: PathBuf::from("src/test1.rs"),
                artifact_type: "object".to_string(),
                size: 1024,
                hash: "hash1".to_string(),
            },
            CompiledArtifact {
                path: PathBuf::from("target/test2.o"),
                source: PathBuf::from("src/test2.rs"),
                artifact_type: "object".to_string(),
                size: 2048,
                hash: "hash2".to_string(),
            },
        ];

        let result = CompilationResult {
            artifacts: artifacts.clone(),
            compilation_time_ms: 200,
            files_compiled: 2,
            success: true,
        };

        assert_eq!(result.artifacts.len(), 2);
        assert_eq!(result.files_compiled, 2);
    }

    #[test]
    fn test_validate_syntax_balanced_braces() {
        let config = CompilationConfig {
            src_dir: PathBuf::from("src"),
            out_dir: PathBuf::from("target"),
            parallel: true,
            num_jobs: 4,
        };
        let compiler = Compiler::new(config);

        let valid_code = "fn main() { let x = [1, 2]; }";
        assert!(compiler.validate_syntax(valid_code, &PathBuf::from("test.rs")).is_ok());
    }

    #[test]
    fn test_validate_syntax_unbalanced_braces() {
        let config = CompilationConfig {
            src_dir: PathBuf::from("src"),
            out_dir: PathBuf::from("target"),
            parallel: true,
            num_jobs: 4,
        };
        let compiler = Compiler::new(config);

        let invalid_code = "fn main() { let x = [1, 2; }";
        assert!(compiler
            .validate_syntax(invalid_code, &PathBuf::from("test.rs"))
            .is_err());
    }

    #[test]
    fn test_is_source_file_rust() {
        let config = CompilationConfig {
            src_dir: PathBuf::from("src"),
            out_dir: PathBuf::from("target"),
            parallel: true,
            num_jobs: 4,
        };
        let compiler = Compiler::new(config);

        assert!(compiler.is_source_file(&PathBuf::from("test.rs")));
    }

    #[test]
    fn test_is_source_file_c() {
        let config = CompilationConfig {
            src_dir: PathBuf::from("src"),
            out_dir: PathBuf::from("target"),
            parallel: true,
            num_jobs: 4,
        };
        let compiler = Compiler::new(config);

        assert!(compiler.is_source_file(&PathBuf::from("test.c")));
        assert!(compiler.is_source_file(&PathBuf::from("test.h")));
    }

    #[test]
    fn test_is_source_file_cpp() {
        let config = CompilationConfig {
            src_dir: PathBuf::from("src"),
            out_dir: PathBuf::from("target"),
            parallel: true,
            num_jobs: 4,
        };
        let compiler = Compiler::new(config);

        assert!(compiler.is_source_file(&PathBuf::from("test.cpp")));
        assert!(compiler.is_source_file(&PathBuf::from("test.hpp")));
    }

    #[test]
    fn test_is_source_file_shader() {
        let config = CompilationConfig {
            src_dir: PathBuf::from("src"),
            out_dir: PathBuf::from("target"),
            parallel: true,
            num_jobs: 4,
        };
        let compiler = Compiler::new(config);

        assert!(compiler.is_source_file(&PathBuf::from("test.glsl")));
        assert!(compiler.is_source_file(&PathBuf::from("test.hlsl")));
        assert!(compiler.is_source_file(&PathBuf::from("test.spv")));
    }

    #[test]
    fn test_is_source_file_non_source() {
        let config = CompilationConfig {
            src_dir: PathBuf::from("src"),
            out_dir: PathBuf::from("target"),
            parallel: true,
            num_jobs: 4,
        };
        let compiler = Compiler::new(config);

        assert!(!compiler.is_source_file(&PathBuf::from("test.txt")));
        assert!(!compiler.is_source_file(&PathBuf::from("test.json")));
        assert!(!compiler.is_source_file(&PathBuf::from("test.o")));
    }

    #[test]
    fn test_generate_output_path() {
        let config = CompilationConfig {
            src_dir: PathBuf::from("src"),
            out_dir: PathBuf::from("target"),
            parallel: true,
            num_jobs: 4,
        };
        let compiler = Compiler::new(config);

        let output = compiler.generate_output_path(&PathBuf::from("src/test.rs"));
        assert!(output.ends_with("compilation/test.o"));
    }

    #[test]
    fn test_compilation_config_serialization() {
        let config = CompilationConfig {
            src_dir: PathBuf::from("src"),
            out_dir: PathBuf::from("target"),
            parallel: true,
            num_jobs: 4,
        };

        let json = serde_json::to_string(&config).unwrap();
        let deserialized: CompilationConfig = serde_json::from_str(&json).unwrap();

        assert_eq!(deserialized.src_dir, config.src_dir);
        assert_eq!(deserialized.out_dir, config.out_dir);
        assert_eq!(deserialized.parallel, config.parallel);
        assert_eq!(deserialized.num_jobs, config.num_jobs);
    }

    #[test]
    fn test_compiled_artifact_serialization() {
        let artifact = CompiledArtifact {
            path: PathBuf::from("target/test.o"),
            source: PathBuf::from("src/test.rs"),
            artifact_type: "object".to_string(),
            size: 1024,
            hash: "abc123".to_string(),
        };

        let json = serde_json::to_string(&artifact).unwrap();
        let deserialized: CompiledArtifact = serde_json::from_str(&json).unwrap();

        assert_eq!(deserialized.path, artifact.path);
        assert_eq!(deserialized.source, artifact.source);
        assert_eq!(deserialized.artifact_type, artifact.artifact_type);
    }

    #[test]
    fn test_compilation_result_serialization() {
        let result = CompilationResult {
            artifacts: vec![],
            compilation_time_ms: 100,
            files_compiled: 0,
            success: true,
        };

        let json = serde_json::to_string(&result).unwrap();
        let deserialized: CompilationResult = serde_json::from_str(&json).unwrap();

        assert_eq!(deserialized.compilation_time_ms, result.compilation_time_ms);
        assert_eq!(deserialized.files_compiled, result.files_compiled);
        assert_eq!(deserialized.success, result.success);
    }

    #[test]
    fn test_get_compilation_stats() {
        let config = CompilationConfig {
            src_dir: PathBuf::from("src"),
            out_dir: PathBuf::from("target"),
            parallel: true,
            num_jobs: 4,
        };
        let compiler = Compiler::new(config);

        let artifacts = vec![
            CompiledArtifact {
                path: PathBuf::from("target/test1.o"),
                source: PathBuf::from("src/test1.rs"),
                artifact_type: "object".to_string(),
                size: 1000,
                hash: "hash1".to_string(),
            },
        ];

        let result = CompilationResult {
            artifacts,
            compilation_time_ms: 150,
            files_compiled: 1,
            success: true,
        };

        let stats = compiler.get_compilation_stats(&result);

        assert_eq!(stats.get("files_compiled").unwrap(), "1");
        assert_eq!(stats.get("compilation_time_ms").unwrap(), "150");
        assert_eq!(stats.get("total_artifact_size_bytes").unwrap(), "1000");
    }
}
