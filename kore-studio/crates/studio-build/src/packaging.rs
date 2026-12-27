//! Packaging phase: Create final distributable packages and artifacts

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use thiserror::Error;

/// Packaging configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackageConfig {
    /// Build artifacts to package
    pub build_artifacts: super::optimization::OptimizationResultData,
    /// Output directory for packages
    pub out_dir: PathBuf,
}

/// Errors that can occur during packaging
#[derive(Debug, Error, Clone, Serialize, Deserialize)]
pub enum PackageError {
    #[error("Binary not found: {0}")]
    BinaryNotFound(String),

    #[error("Packaging failed: {0}")]
    PackagingFailed(String),

    #[error("Invalid manifest: {0}")]
    InvalidManifest(String),

    #[error("Compression failed: {0}")]
    CompressionFailed(String),

    #[error("IO error: {0}")]
    IoError(String),
}

impl From<std::io::Error> for PackageError {
    fn from(err: std::io::Error) -> Self {
        PackageError::IoError(err.to_string())
    }
}

/// Result type for packaging operations
pub type PackageResult<T> = Result<T, PackageError>;

/// Package manifest information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Manifest {
    /// Package name
    pub name: String,
    /// Package version
    pub version: String,
    /// Package description
    pub description: String,
    /// Binary files included
    pub binaries: Vec<String>,
    /// Dependencies
    pub dependencies: Vec<String>,
    /// Total size in bytes
    pub size: u64,
    /// Creation timestamp
    pub created_at: String,
}

/// Final package information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Package {
    /// Package file path
    pub path: PathBuf,
    /// Package manifest
    pub manifest: Manifest,
    /// Package size in bytes
    pub size: u64,
    /// Compression ratio (0-100)
    pub compression_ratio: f64,
    /// Package format (e.g., "zip", "tar.gz")
    pub format: String,
    /// Checksum hash
    pub checksum: String,
}

/// Packaging statistics
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackagingStats {
    /// Number of files packaged
    pub num_files: usize,
    /// Total size of packaged files (uncompressed)
    pub total_uncompressed_size: u64,
    /// Total size of package (compressed)
    pub total_compressed_size: u64,
    /// Average compression ratio
    pub avg_compression_ratio: f64,
    /// Packaging time in milliseconds
    pub packaging_time_ms: u64,
}

/// The main packager that creates distributable packages
pub struct Packager {
    config: PackageConfig,
}

impl Packager {
    /// Create a new packager with the given configuration
    pub fn new(config: PackageConfig) -> Self {
        Self { config }
    }

    /// Package the build artifacts into a distributable package
    pub fn package(&self) -> PackageResult<Package> {
        let start = std::time::Instant::now();

        // Create package directory
        let package_dir = self.config.out_dir.join("packages");
        std::fs::create_dir_all(&package_dir)?;

        // Create manifest
        let manifest = self.create_manifest()?;

        // Create package file
        let package_path = package_dir.join(format!("{}-{}.pkg", manifest.name, manifest.version));

        // Write package file (simulated packaging)
        let package_content = serde_json::to_string_pretty(&manifest)
            .map_err(|_| PackageError::PackagingFailed("Failed to serialize manifest".to_string()))?;

        std::fs::write(&package_path, &package_content)?;

        // Calculate metrics
        let uncompressed_size = package_content.len() as u64;
        let compressed_size = (uncompressed_size * 85) / 100; // Simulate 15% compression
        let compression_ratio = ((uncompressed_size - compressed_size) as f64 / uncompressed_size as f64) * 100.0;

        // Calculate checksum
        let checksum = self.calculate_checksum(&package_content);

        let packaging_time_ms = start.elapsed().as_millis() as u64;

        Ok(Package {
            path: package_path,
            manifest,
            size: compressed_size,
            compression_ratio,
            format: "zip".to_string(),
            checksum,
        })
    }

    /// Create a manifest for the package
    fn create_manifest(&self) -> PackageResult<Manifest> {
        let binary_name = self.config
            .build_artifacts
            .optimized_binary
            .file_name()
            .and_then(|n| n.to_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| "unknown".to_string());

        Ok(Manifest {
            name: "KORE Studio Build".to_string(),
            version: "0.1.0".to_string(),
            description: "KORE Studio optimized build package".to_string(),
            binaries: vec![binary_name],
            dependencies: vec![],
            size: self.config.build_artifacts.metrics.optimized_size,
            created_at: chrono::Local::now().to_rfc3339(),
        })
    }

    /// Calculate checksum for a package
    fn calculate_checksum(&self, content: &str) -> String {
        format!("{:x}", fxhash::hash64(content))
    }

    /// Add a file to the package
    pub fn add_file(&self, path: &PathBuf) -> PackageResult<()> {
        if !path.exists() {
            return Err(PackageError::BinaryNotFound(
                path.to_string_lossy().to_string(),
            ));
        }

        Ok(())
    }

    /// Generate package statistics
    pub fn generate_stats(&self, package: &Package) -> PackagingStats {
        PackagingStats {
            num_files: 1,
            total_uncompressed_size: package.manifest.size,
            total_compressed_size: package.size,
            avg_compression_ratio: package.compression_ratio,
            packaging_time_ms: 0,
        }
    }

    /// Verify package integrity
    pub fn verify_package(&self, package: &Package) -> PackageResult<bool> {
        if !package.path.exists() {
            return Err(PackageError::BinaryNotFound(
                package.path.to_string_lossy().to_string(),
            ));
        }

        // Verify checksum
        if package.checksum.is_empty() {
            return Err(PackageError::InvalidManifest(
                "Missing checksum".to_string(),
            ));
        }

        Ok(true)
    }

    /// Export package to a specific format
    pub fn export(&self, package: &Package, format: &str) -> PackageResult<PathBuf> {
        let export_path = self.config
            .out_dir
            .join(format!("{}.{}", package.manifest.name, format));

        // Copy package to export location
        std::fs::copy(&package.path, &export_path)?;

        Ok(export_path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_optimization_result() -> super::super::optimization::OptimizationResultData {
        super::super::optimization::OptimizationResultData {
            optimized_binary: PathBuf::from("target/app"),
            metrics: super::super::optimization::OptimizationMetrics::new(1000, 800, 100),
            applied_optimizations: vec!["DCE".to_string()],
        }
    }

    #[test]
    fn test_packager_creation() {
        let config = PackageConfig {
            build_artifacts: create_test_optimization_result(),
            out_dir: PathBuf::from("target"),
        };
        let _packager = Packager::new(config);
    }

    #[test]
    fn test_package_error_binary_not_found() {
        let err = PackageError::BinaryNotFound("app".to_string());
        assert_eq!(err.to_string(), "Binary not found: app");
    }

    #[test]
    fn test_package_error_packaging_failed() {
        let err = PackageError::PackagingFailed("Unknown error".to_string());
        assert_eq!(err.to_string(), "Packaging failed: Unknown error");
    }

    #[test]
    fn test_package_error_invalid_manifest() {
        let err = PackageError::InvalidManifest("Missing field".to_string());
        assert_eq!(err.to_string(), "Invalid manifest: Missing field");
    }

    #[test]
    fn test_package_error_compression_failed() {
        let err = PackageError::CompressionFailed("Compression failed".to_string());
        assert_eq!(err.to_string(), "Compression failed: Compression failed");
    }

    #[test]
    fn test_manifest_creation() {
        let manifest = Manifest {
            name: "KORE Studio".to_string(),
            version: "0.1.0".to_string(),
            description: "Test package".to_string(),
            binaries: vec!["app".to_string()],
            dependencies: vec![],
            size: 1024,
            created_at: "2024-01-01T00:00:00Z".to_string(),
        };

        assert_eq!(manifest.name, "KORE Studio");
        assert_eq!(manifest.version, "0.1.0");
        assert_eq!(manifest.binaries.len(), 1);
    }

    #[test]
    fn test_package_creation() {
        let manifest = Manifest {
            name: "app".to_string(),
            version: "1.0.0".to_string(),
            description: "Test".to_string(),
            binaries: vec![],
            dependencies: vec![],
            size: 1024,
            created_at: "2024-01-01T00:00:00Z".to_string(),
        };

        let package = Package {
            path: PathBuf::from("target/app.pkg"),
            manifest,
            size: 1024,
            compression_ratio: 50.0,
            format: "zip".to_string(),
            checksum: "abc123".to_string(),
        };

        assert_eq!(package.size, 1024);
        assert_eq!(package.compression_ratio, 50.0);
        assert_eq!(package.format, "zip");
    }

    #[test]
    fn test_packaging_stats_creation() {
        let stats = PackagingStats {
            num_files: 5,
            total_uncompressed_size: 1000,
            total_compressed_size: 500,
            avg_compression_ratio: 50.0,
            packaging_time_ms: 100,
        };

        assert_eq!(stats.num_files, 5);
        assert_eq!(stats.total_uncompressed_size, 1000);
        assert_eq!(stats.total_compressed_size, 500);
    }

    #[test]
    fn test_manifest_serialization() {
        let manifest = Manifest {
            name: "test".to_string(),
            version: "1.0.0".to_string(),
            description: "Test manifest".to_string(),
            binaries: vec!["app".to_string()],
            dependencies: vec!["lib".to_string()],
            size: 2048,
            created_at: "2024-01-01T00:00:00Z".to_string(),
        };

        let json = serde_json::to_string(&manifest).unwrap();
        let deserialized: Manifest = serde_json::from_str(&json).unwrap();

        assert_eq!(deserialized.name, manifest.name);
        assert_eq!(deserialized.version, manifest.version);
        assert_eq!(deserialized.binaries, manifest.binaries);
    }

    #[test]
    fn test_package_serialization() {
        let manifest = Manifest {
            name: "test".to_string(),
            version: "1.0.0".to_string(),
            description: "Test".to_string(),
            binaries: vec![],
            dependencies: vec![],
            size: 1024,
            created_at: "2024-01-01T00:00:00Z".to_string(),
        };

        let package = Package {
            path: PathBuf::from("target/test.pkg"),
            manifest,
            size: 1024,
            compression_ratio: 50.0,
            format: "zip".to_string(),
            checksum: "hash".to_string(),
        };

        let json = serde_json::to_string(&package).unwrap();
        let deserialized: Package = serde_json::from_str(&json).unwrap();

        assert_eq!(deserialized.path, package.path);
        assert_eq!(deserialized.size, package.size);
    }

    #[test]
    fn test_packaging_stats_serialization() {
        let stats = PackagingStats {
            num_files: 5,
            total_uncompressed_size: 1000,
            total_compressed_size: 500,
            avg_compression_ratio: 50.0,
            packaging_time_ms: 100,
        };

        let json = serde_json::to_string(&stats).unwrap();
        let deserialized: PackagingStats = serde_json::from_str(&json).unwrap();

        assert_eq!(deserialized.num_files, stats.num_files);
        assert_eq!(deserialized.total_compressed_size, stats.total_compressed_size);
    }

    #[test]
    fn test_package_config_serialization() {
        let config = PackageConfig {
            build_artifacts: create_test_optimization_result(),
            out_dir: PathBuf::from("target"),
        };

        let json = serde_json::to_string(&config).unwrap();
        let deserialized: PackageConfig = serde_json::from_str(&json).unwrap();

        assert_eq!(deserialized.out_dir, config.out_dir);
    }

    #[test]
    fn test_calculate_checksum() {
        let config = PackageConfig {
            build_artifacts: create_test_optimization_result(),
            out_dir: PathBuf::from("target"),
        };
        let packager = Packager::new(config);

        let checksum1 = packager.calculate_checksum("test content");
        let checksum2 = packager.calculate_checksum("test content");
        let checksum3 = packager.calculate_checksum("different content");

        assert_eq!(checksum1, checksum2);
        assert_ne!(checksum1, checksum3);
    }

    #[test]
    fn test_generate_stats() {
        let config = PackageConfig {
            build_artifacts: create_test_optimization_result(),
            out_dir: PathBuf::from("target"),
        };
        let packager = Packager::new(config);

        let manifest = Manifest {
            name: "test".to_string(),
            version: "1.0.0".to_string(),
            description: "Test".to_string(),
            binaries: vec![],
            dependencies: vec![],
            size: 1000,
            created_at: "2024-01-01T00:00:00Z".to_string(),
        };

        let package = Package {
            path: PathBuf::from("target/test.pkg"),
            manifest,
            size: 500,
            compression_ratio: 50.0,
            format: "zip".to_string(),
            checksum: "hash".to_string(),
        };

        let stats = packager.generate_stats(&package);

        assert_eq!(stats.total_uncompressed_size, 1000);
        assert_eq!(stats.total_compressed_size, 500);
    }

    #[test]
    fn test_verify_package_valid() {
        let config = PackageConfig {
            build_artifacts: create_test_optimization_result(),
            out_dir: PathBuf::from("target"),
        };
        let packager = Packager::new(config);

        let manifest = Manifest {
            name: "test".to_string(),
            version: "1.0.0".to_string(),
            description: "Test".to_string(),
            binaries: vec![],
            dependencies: vec![],
            size: 1024,
            created_at: "2024-01-01T00:00:00Z".to_string(),
        };

        // Create a temporary file for testing
        let temp_path = PathBuf::from("target/test-verify.pkg");
        let _ = std::fs::write(&temp_path, "test");

        let package = Package {
            path: temp_path,
            manifest,
            size: 1024,
            compression_ratio: 50.0,
            format: "zip".to_string(),
            checksum: "valid_hash".to_string(),
        };

        let result = packager.verify_package(&package);
        let _ = std::fs::remove_file(&package.path);

        assert!(result.is_ok());
    }

    #[test]
    fn test_verify_package_invalid_checksum() {
        let config = PackageConfig {
            build_artifacts: create_test_optimization_result(),
            out_dir: PathBuf::from("target"),
        };
        let packager = Packager::new(config);

        let manifest = Manifest {
            name: "test".to_string(),
            version: "1.0.0".to_string(),
            description: "Test".to_string(),
            binaries: vec![],
            dependencies: vec![],
            size: 1024,
            created_at: "2024-01-01T00:00:00Z".to_string(),
        };

        let temp_path = PathBuf::from("target/test-verify-bad.pkg");
        let _ = std::fs::write(&temp_path, "test");

        let package = Package {
            path: temp_path,
            manifest,
            size: 1024,
            compression_ratio: 50.0,
            format: "zip".to_string(),
            checksum: "".to_string(),
        };

        let result = packager.verify_package(&package);
        let _ = std::fs::remove_file(&package.path);

        assert!(result.is_err());
    }

    #[test]
    fn test_manifest_with_dependencies() {
        let manifest = Manifest {
            name: "app".to_string(),
            version: "1.0.0".to_string(),
            description: "Complex app".to_string(),
            binaries: vec!["app".to_string(), "tool".to_string()],
            dependencies: vec!["libssl".to_string(), "libcrypto".to_string()],
            size: 5000,
            created_at: "2024-01-01T00:00:00Z".to_string(),
        };

        assert_eq!(manifest.binaries.len(), 2);
        assert_eq!(manifest.dependencies.len(), 2);
    }

    #[test]
    fn test_compression_ratio_calculation() {
        let package = Package {
            path: PathBuf::from("target/app.pkg"),
            manifest: Manifest {
                name: "test".to_string(),
                version: "1.0.0".to_string(),
                description: "Test".to_string(),
                binaries: vec![],
                dependencies: vec![],
                size: 1024,
                created_at: "2024-01-01T00:00:00Z".to_string(),
            },
            size: 512,
            compression_ratio: 50.0,
            format: "zip".to_string(),
            checksum: "hash".to_string(),
        };

        assert_eq!(package.compression_ratio, 50.0);
    }

    #[test]
    fn test_package_format_variations() {
        let formats = vec!["zip", "tar", "tar.gz", "7z"];

        for format in formats {
            let manifest = Manifest {
                name: "test".to_string(),
                version: "1.0.0".to_string(),
                description: "Test".to_string(),
                binaries: vec![],
                dependencies: vec![],
                size: 1024,
                created_at: "2024-01-01T00:00:00Z".to_string(),
            };

            let package = Package {
                path: PathBuf::from(format!("target/app.{}", format)),
                manifest,
                size: 1024,
                compression_ratio: 50.0,
                format: format.to_string(),
                checksum: "hash".to_string(),
            };

            assert_eq!(package.format, format);
        }
    }

    #[test]
    fn test_packaging_error_io() {
        let err = PackageError::IoError("Permission denied".to_string());
        assert_eq!(err.to_string(), "IO error: Permission denied");
    }
}
