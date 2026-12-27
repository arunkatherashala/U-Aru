//! KORE Studio Build System: Compilation, Linking, Optimization, and Packaging
//!
//! This module provides a comprehensive build system for KORE Studio projects,
//! handling all stages of the build process from compilation to final packaging.
//!
//! # Modules
//!
//! * [`compilation`] - Source file compilation and artifact generation
//! * [`linking`] - Object linking and dependency resolution
//! * [`optimization`] - Build optimization and runtime performance tuning
//! * [`packaging`] - Final packaging, distribution, and artifact management

pub mod compilation;
pub mod linking;
pub mod optimization;
pub mod packaging;

pub use compilation::{CompilationConfig, CompileError, CompileResult, Compiler};
pub use linking::{Linker, LinkConfig, LinkError, LinkResult};
pub use optimization::{Optimizer, OptimizationConfig, OptimizationLevel};
pub use packaging::{Package, PackageConfig, PackageError, Packager};

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use thiserror::Error;

/// Represents the overall build configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BuildConfig {
    /// Source directory
    pub src_dir: PathBuf,
    /// Output directory for build artifacts
    pub out_dir: PathBuf,
    /// Optimization level for the build
    pub optimization_level: OptimizationLevel,
    /// Whether to enable parallel compilation
    pub parallel: bool,
    /// Maximum number of parallel jobs
    pub num_jobs: usize,
}

impl Default for BuildConfig {
    fn default() -> Self {
        Self {
            src_dir: PathBuf::from("src"),
            out_dir: PathBuf::from("target"),
            optimization_level: OptimizationLevel::Release,
            parallel: true,
            num_jobs: num_cpus::get(),
        }
    }
}

/// Result type for build operations
pub type BuildResult<T> = Result<T, BuildError>;

/// Unified build error type
#[derive(Debug, Error)]
pub enum BuildError {
    #[error("Compilation error: {0}")]
    Compilation(#[from] CompileError),

    #[error("Linking error: {0}")]
    Linking(#[from] LinkError),

    #[error("Packaging error: {0}")]
    Packaging(#[from] PackageError),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Configuration error: {0}")]
    Config(String),
}

/// Main build orchestrator
pub struct BuildOrchestrator {
    config: BuildConfig,
}

impl BuildOrchestrator {
    /// Create a new build orchestrator with the given configuration
    pub fn new(config: BuildConfig) -> Self {
        Self { config }
    }

    /// Run a full build: compile -> link -> optimize -> package
    pub fn build(&self) -> BuildResult<Package> {
        // Create output directory if it doesn't exist
        std::fs::create_dir_all(&self.config.out_dir)?;

        // Phase 1: Compilation
        let compiler = Compiler::new(CompilationConfig {
            src_dir: self.config.src_dir.clone(),
            out_dir: self.config.out_dir.clone(),
            parallel: self.config.parallel,
            num_jobs: self.config.num_jobs,
        });
        let artifacts = compiler.compile()?;

        // Phase 2: Linking
        let linker = Linker::new(LinkConfig {
            artifacts_dir: self.config.out_dir.clone(),
            out_dir: self.config.out_dir.clone(),
        });
        let linked = linker.link(artifacts)?;

        // Phase 3: Optimization
        let optimizer = Optimizer::new(OptimizationConfig {
            optimization_level: self.config.optimization_level.clone(),
            out_dir: self.config.out_dir.clone(),
        });
        let optimized = optimizer.optimize(linked)?;

        // Phase 4: Packaging
        let packager = Packager::new(PackageConfig {
            build_artifacts: optimized,
            out_dir: self.config.out_dir.clone(),
        });
        let package = packager.package()?;

        Ok(package)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_build_config() {
        let config = BuildConfig::default();
        assert_eq!(config.src_dir, PathBuf::from("src"));
        assert_eq!(config.out_dir, PathBuf::from("target"));
        assert!(config.parallel);
    }

    #[test]
    fn test_build_config_custom() {
        let config = BuildConfig {
            src_dir: PathBuf::from("custom/src"),
            out_dir: PathBuf::from("custom/out"),
            optimization_level: OptimizationLevel::Debug,
            parallel: false,
            num_jobs: 1,
        };

        assert_eq!(config.src_dir, PathBuf::from("custom/src"));
        assert_eq!(config.out_dir, PathBuf::from("custom/out"));
        assert!(!config.parallel);
        assert_eq!(config.num_jobs, 1);
    }

    #[test]
    fn test_build_orchestrator_creation() {
        let config = BuildConfig::default();
        let _orchestrator = BuildOrchestrator::new(config);
    }
}
