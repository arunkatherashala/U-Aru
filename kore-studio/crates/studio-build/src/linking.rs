//! Linking phase: Combine object files and resolve external dependencies

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use thiserror::Error;

/// Linking configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LinkConfig {
    /// Directory containing compiled artifacts
    pub artifacts_dir: PathBuf,
    /// Output directory for linked binaries
    pub out_dir: PathBuf,
}

/// Errors that can occur during linking
#[derive(Debug, Error, Clone, Serialize, Deserialize)]
pub enum LinkError {
    #[error("Artifact not found: {0}")]
    ArtifactNotFound(String),

    #[error("Unresolved symbol: {0}")]
    UnresolvedSymbol(String),

    #[error("Duplicate symbol: {0}")]
    DuplicateSymbol(String),

    #[error("Linking failed: {0}")]
    LinkingFailed(String),

    #[error("Invalid library: {0}")]
    InvalidLibrary(String),

    #[error("Circular dependency: {0}")]
    CircularDependency(String),

    #[error("IO error: {0}")]
    IoError(String),
}

impl From<std::io::Error> for LinkError {
    fn from(err: std::io::Error) -> Self {
        LinkError::IoError(err.to_string())
    }
}

/// Result type for linking operations
pub type LinkResult<T> = Result<T, LinkError>;

/// Represents a symbol reference in a module
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub struct Symbol {
    /// Symbol name
    pub name: String,
    /// Whether this is an external symbol
    pub is_external: bool,
}

/// Linked binary information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LinkedBinary {
    /// Path to the linked binary
    pub path: PathBuf,
    /// Input object files
    pub objects: Vec<PathBuf>,
    /// Linked libraries
    pub libraries: Vec<String>,
    /// Resolved symbols
    pub symbols: Vec<Symbol>,
    /// Size of the binary in bytes
    pub size: u64,
}

/// Result of the linking phase
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LinkingResult {
    /// Successfully linked binaries
    pub binaries: Vec<LinkedBinary>,
    /// Total linking time in milliseconds
    pub link_time_ms: u64,
    /// Whether all linking succeeded
    pub success: bool,
    /// Detailed linking statistics
    pub stats: HashMap<String, String>,
}

/// The main linker that orchestrates the linking process
pub struct Linker {
    config: LinkConfig,
}

impl Linker {
    /// Create a new linker with the given configuration
    pub fn new(config: LinkConfig) -> Self {
        Self { config }
    }

    /// Link compiled artifacts into binaries
    pub fn link(&self, compilation_result: super::compilation::CompilationResult) -> LinkResult<LinkingResult> {
        let start = std::time::Instant::now();

        // Validate artifacts
        if compilation_result.artifacts.is_empty() {
            return Ok(LinkingResult {
                binaries: vec![],
                link_time_ms: 0,
                success: true,
                stats: HashMap::new(),
            });
        }

        // Resolve symbols
        let symbols = self.resolve_symbols(&compilation_result.artifacts)?;

        // Create output directory
        std::fs::create_dir_all(&self.config.out_dir)?;

        // Link artifacts into a single binary
        let binary = self.create_binary(&compilation_result.artifacts, &symbols)?;

        let link_time_ms = start.elapsed().as_millis() as u64;

        // Collect statistics
        let mut stats = HashMap::new();
        stats.insert(
            "num_objects".to_string(),
            compilation_result.artifacts.len().to_string(),
        );
        stats.insert("link_time_ms".to_string(), link_time_ms.to_string());
        stats.insert("binary_size_bytes".to_string(), binary.size.to_string());
        stats.insert("num_symbols".to_string(), symbols.len().to_string());

        Ok(LinkingResult {
            binaries: vec![binary],
            link_time_ms,
            success: true,
            stats,
        })
    }

    /// Resolve symbols from artifacts
    fn resolve_symbols(
        &self,
        artifacts: &[super::compilation::CompiledArtifact],
    ) -> LinkResult<Vec<Symbol>> {
        let mut symbols = HashSet::new();

        for artifact in artifacts {
            // Extract symbol names from artifact (simplified)
            if let Ok(content) = std::fs::read_to_string(&artifact.path) {
                // Simple heuristic: extract identifiers
                for word in content.split_whitespace() {
                    if word.chars().all(|c| c.is_alphanumeric() || c == '_') && !word.is_empty() {
                        symbols.insert(Symbol {
                            name: word.to_string(),
                            is_external: false,
                        });
                    }
                }
            }
        }

        Ok(symbols.into_iter().collect())
    }

    /// Create a linked binary from artifacts
    fn create_binary(
        &self,
        artifacts: &[super::compilation::CompiledArtifact],
        symbols: &[Symbol],
    ) -> LinkResult<LinkedBinary> {
        let binary_path = self.config.out_dir.join("studio-build");

        // Create linked binary content
        let mut content = String::from("LINKED BINARY\n");
        content.push_str(&format!("Objects: {}\n", artifacts.len()));

        for artifact in artifacts {
            content.push_str(&format!("  - {}\n", artifact.path.display()));
        }

        content.push_str(&format!("Symbols: {}\n", symbols.len()));
        for symbol in symbols.iter().take(10) {
            content.push_str(&format!("  - {}\n", symbol.name));
        }

        std::fs::write(&binary_path, &content)?;

        let size = content.len() as u64;

        Ok(LinkedBinary {
            path: binary_path,
            objects: artifacts.iter().map(|a| a.path.clone()).collect(),
            libraries: vec![],
            symbols: symbols.to_vec(),
            size,
        })
    }

    /// Check for unresolved symbols
    pub fn check_unresolved(&self, binary: &LinkedBinary) -> LinkResult<Vec<String>> {
        let mut unresolved = Vec::new();

        for symbol in &binary.symbols {
            if symbol.is_external && binary.libraries.is_empty() {
                unresolved.push(symbol.name.clone());
            }
        }

        Ok(unresolved)
    }

    /// Check for duplicate symbols
    pub fn check_duplicates(&self, binary: &LinkedBinary) -> LinkResult<Vec<String>> {
        let mut seen = HashSet::new();
        let mut duplicates = Vec::new();

        for symbol in &binary.symbols {
            if !seen.insert(&symbol.name) {
                duplicates.push(symbol.name.clone());
            }
        }

        Ok(duplicates)
    }

    /// Validate dependencies (detect cycles)
    pub fn validate_dependencies(
        &self,
        dependencies: &HashMap<String, Vec<String>>,
    ) -> LinkResult<()> {
        let mut visited = HashSet::new();
        let mut rec_stack = HashSet::new();

        for key in dependencies.keys() {
            if !visited.contains(key) {
                self.has_cycle(key, dependencies, &mut visited, &mut rec_stack)?;
            }
        }

        Ok(())
    }

    /// Check if there's a cycle in the dependency graph
    fn has_cycle(
        &self,
        node: &str,
        dependencies: &HashMap<String, Vec<String>>,
        visited: &mut HashSet<String>,
        rec_stack: &mut HashSet<String>,
    ) -> LinkResult<()> {
        visited.insert(node.to_string());
        rec_stack.insert(node.to_string());

        if let Some(deps) = dependencies.get(node) {
            for dep in deps {
                if !visited.contains(dep) {
                    self.has_cycle(dep, dependencies, visited, rec_stack)?;
                } else if rec_stack.contains(dep) {
                    return Err(LinkError::CircularDependency(format!(
                        "Cycle detected: {} -> {}",
                        node, dep
                    )));
                }
            }
        }

        rec_stack.remove(node);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_linker_creation() {
        let config = LinkConfig {
            artifacts_dir: PathBuf::from("target/compilation"),
            out_dir: PathBuf::from("target/linked"),
        };
        let _linker = Linker::new(config);
    }

    #[test]
    fn test_link_error_artifact_not_found() {
        let err = LinkError::ArtifactNotFound("test.o".to_string());
        assert_eq!(err.to_string(), "Artifact not found: test.o");
    }

    #[test]
    fn test_link_error_unresolved_symbol() {
        let err = LinkError::UnresolvedSymbol("main".to_string());
        assert_eq!(err.to_string(), "Unresolved symbol: main");
    }

    #[test]
    fn test_link_error_duplicate_symbol() {
        let err = LinkError::DuplicateSymbol("foo".to_string());
        assert_eq!(err.to_string(), "Duplicate symbol: foo");
    }

    #[test]
    fn test_link_error_linking_failed() {
        let err = LinkError::LinkingFailed("Generic error".to_string());
        assert_eq!(err.to_string(), "Linking failed: Generic error");
    }

    #[test]
    fn test_link_error_invalid_library() {
        let err = LinkError::InvalidLibrary("libc.a".to_string());
        assert_eq!(err.to_string(), "Invalid library: libc.a");
    }

    #[test]
    fn test_link_error_circular_dependency() {
        let err = LinkError::CircularDependency("a -> b -> a".to_string());
        assert_eq!(err.to_string(), "Circular dependency: a -> b -> a");
    }

    #[test]
    fn test_symbol_creation() {
        let symbol = Symbol {
            name: "main".to_string(),
            is_external: false,
        };

        assert_eq!(symbol.name, "main");
        assert!(!symbol.is_external);
    }

    #[test]
    fn test_symbol_external() {
        let symbol = Symbol {
            name: "malloc".to_string(),
            is_external: true,
        };

        assert!(symbol.is_external);
    }

    #[test]
    fn test_symbol_equality() {
        let sym1 = Symbol {
            name: "foo".to_string(),
            is_external: false,
        };
        let sym2 = Symbol {
            name: "foo".to_string(),
            is_external: false,
        };

        assert_eq!(sym1, sym2);
    }

    #[test]
    fn test_linked_binary_creation() {
        let binary = LinkedBinary {
            path: PathBuf::from("target/app"),
            objects: vec![PathBuf::from("target/test.o")],
            libraries: vec!["c".to_string()],
            symbols: vec![],
            size: 2048,
        };

        assert_eq!(binary.path, PathBuf::from("target/app"));
        assert_eq!(binary.size, 2048);
    }

    #[test]
    fn test_linking_result_creation() {
        let result = LinkingResult {
            binaries: vec![],
            link_time_ms: 50,
            success: true,
            stats: HashMap::new(),
        };

        assert!(result.success);
        assert_eq!(result.link_time_ms, 50);
    }

    #[test]
    fn test_linking_result_with_binary() {
        let binary = LinkedBinary {
            path: PathBuf::from("target/app"),
            objects: vec![],
            libraries: vec![],
            symbols: vec![],
            size: 1024,
        };

        let result = LinkingResult {
            binaries: vec![binary.clone()],
            link_time_ms: 100,
            success: true,
            stats: HashMap::new(),
        };

        assert_eq!(result.binaries.len(), 1);
        assert_eq!(result.binaries[0].path, PathBuf::from("target/app"));
    }

    #[test]
    fn test_symbol_serialization() {
        let symbol = Symbol {
            name: "test".to_string(),
            is_external: true,
        };

        let json = serde_json::to_string(&symbol).unwrap();
        let deserialized: Symbol = serde_json::from_str(&json).unwrap();

        assert_eq!(deserialized.name, symbol.name);
        assert_eq!(deserialized.is_external, symbol.is_external);
    }

    #[test]
    fn test_linked_binary_serialization() {
        let binary = LinkedBinary {
            path: PathBuf::from("target/app"),
            objects: vec![PathBuf::from("test.o")],
            libraries: vec!["c".to_string()],
            symbols: vec![],
            size: 2048,
        };

        let json = serde_json::to_string(&binary).unwrap();
        let deserialized: LinkedBinary = serde_json::from_str(&json).unwrap();

        assert_eq!(deserialized.path, binary.path);
        assert_eq!(deserialized.size, binary.size);
    }

    #[test]
    fn test_linking_result_serialization() {
        let result = LinkingResult {
            binaries: vec![],
            link_time_ms: 100,
            success: true,
            stats: HashMap::new(),
        };

        let json = serde_json::to_string(&result).unwrap();
        let deserialized: LinkingResult = serde_json::from_str(&json).unwrap();

        assert_eq!(deserialized.link_time_ms, result.link_time_ms);
        assert_eq!(deserialized.success, result.success);
    }

    #[test]
    fn test_check_unresolved_no_symbols() {
        let config = LinkConfig {
            artifacts_dir: PathBuf::from("target"),
            out_dir: PathBuf::from("target"),
        };
        let linker = Linker::new(config);

        let binary = LinkedBinary {
            path: PathBuf::from("target/app"),
            objects: vec![],
            libraries: vec![],
            symbols: vec![],
            size: 0,
        };

        let unresolved = linker.check_unresolved(&binary).unwrap();
        assert!(unresolved.is_empty());
    }

    #[test]
    fn test_check_unresolved_with_external_symbols() {
        let config = LinkConfig {
            artifacts_dir: PathBuf::from("target"),
            out_dir: PathBuf::from("target"),
        };
        let linker = Linker::new(config);

        let binary = LinkedBinary {
            path: PathBuf::from("target/app"),
            objects: vec![],
            libraries: vec![],
            symbols: vec![Symbol {
                name: "malloc".to_string(),
                is_external: true,
            }],
            size: 0,
        };

        let unresolved = linker.check_unresolved(&binary).unwrap();
        assert_eq!(unresolved.len(), 1);
        assert_eq!(unresolved[0], "malloc");
    }

    #[test]
    fn test_check_unresolved_with_library() {
        let config = LinkConfig {
            artifacts_dir: PathBuf::from("target"),
            out_dir: PathBuf::from("target"),
        };
        let linker = Linker::new(config);

        let binary = LinkedBinary {
            path: PathBuf::from("target/app"),
            objects: vec![],
            libraries: vec!["c".to_string()],
            symbols: vec![Symbol {
                name: "malloc".to_string(),
                is_external: true,
            }],
            size: 0,
        };

        let unresolved = linker.check_unresolved(&binary).unwrap();
        assert!(unresolved.is_empty());
    }

    #[test]
    fn test_check_duplicates_no_duplicates() {
        let config = LinkConfig {
            artifacts_dir: PathBuf::from("target"),
            out_dir: PathBuf::from("target"),
        };
        let linker = Linker::new(config);

        let binary = LinkedBinary {
            path: PathBuf::from("target/app"),
            objects: vec![],
            libraries: vec![],
            symbols: vec![
                Symbol {
                    name: "foo".to_string(),
                    is_external: false,
                },
                Symbol {
                    name: "bar".to_string(),
                    is_external: false,
                },
            ],
            size: 0,
        };

        let duplicates = linker.check_duplicates(&binary).unwrap();
        assert!(duplicates.is_empty());
    }

    #[test]
    fn test_check_duplicates_with_duplicates() {
        let config = LinkConfig {
            artifacts_dir: PathBuf::from("target"),
            out_dir: PathBuf::from("target"),
        };
        let linker = Linker::new(config);

        let binary = LinkedBinary {
            path: PathBuf::from("target/app"),
            objects: vec![],
            libraries: vec![],
            symbols: vec![
                Symbol {
                    name: "foo".to_string(),
                    is_external: false,
                },
                Symbol {
                    name: "foo".to_string(),
                    is_external: true,
                },
            ],
            size: 0,
        };

        let duplicates = linker.check_duplicates(&binary).unwrap();
        assert_eq!(duplicates.len(), 1);
    }

    #[test]
    fn test_validate_dependencies_no_cycles() {
        let config = LinkConfig {
            artifacts_dir: PathBuf::from("target"),
            out_dir: PathBuf::from("target"),
        };
        let linker = Linker::new(config);

        let mut deps = HashMap::new();
        deps.insert("a".to_string(), vec!["b".to_string(), "c".to_string()]);
        deps.insert("b".to_string(), vec!["c".to_string()]);
        deps.insert("c".to_string(), vec![]);

        assert!(linker.validate_dependencies(&deps).is_ok());
    }

    #[test]
    fn test_validate_dependencies_with_cycle() {
        let config = LinkConfig {
            artifacts_dir: PathBuf::from("target"),
            out_dir: PathBuf::from("target"),
        };
        let linker = Linker::new(config);

        let mut deps = HashMap::new();
        deps.insert("a".to_string(), vec!["b".to_string()]);
        deps.insert("b".to_string(), vec!["a".to_string()]);

        assert!(linker.validate_dependencies(&deps).is_err());
    }

    #[test]
    fn test_link_config_serialization() {
        let config = LinkConfig {
            artifacts_dir: PathBuf::from("target/artifacts"),
            out_dir: PathBuf::from("target/output"),
        };

        let json = serde_json::to_string(&config).unwrap();
        let deserialized: LinkConfig = serde_json::from_str(&json).unwrap();

        assert_eq!(deserialized.artifacts_dir, config.artifacts_dir);
        assert_eq!(deserialized.out_dir, config.out_dir);
    }

    #[test]
    fn test_symbol_collection_in_binary() {
        let sym1 = Symbol {
            name: "foo".to_string(),
            is_external: false,
        };
        let sym2 = Symbol {
            name: "bar".to_string(),
            is_external: false,
        };

        let binary = LinkedBinary {
            path: PathBuf::from("target/app"),
            objects: vec![],
            libraries: vec![],
            symbols: vec![sym1, sym2],
            size: 0,
        };

        assert_eq!(binary.symbols.len(), 2);
    }
}
