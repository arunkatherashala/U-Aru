use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use sha2::{Sha256, Digest};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetPackage {
    pub package_id: String,
    pub name: String,
    pub version: String,
    pub asset_ids: Vec<String>,
    pub metadata: HashMap<String, String>,
    pub compression_type: CompressionType,
    pub file_size_bytes: u64,
    pub compressed_size_bytes: u64,
    pub checksum: String,
    pub created_at: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum CompressionType {
    None,
    ZIP,
    GZIP,
    BROTLI,
    ZSTD,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackageManifest {
    pub package_id: String,
    pub version: String,
    pub asset_entries: Vec<PackageEntry>,
    pub total_size: u64,
    pub entry_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackageEntry {
    pub asset_id: String,
    pub path: String,
    pub file_size: u64,
    pub checksum: String,
}

pub struct AssetPacker {
    packages: HashMap<String, AssetPackage>,
    manifests: HashMap<String, PackageManifest>,
    package_history: Vec<PackageOperation>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackageOperation {
    pub operation_type: OperationType,
    pub package_id: String,
    pub timestamp: String,
    pub details: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum OperationType {
    Create,
    Merge,
    Extract,
    Delete,
    Update,
}

impl AssetPacker {
    pub fn new() -> Self {
        AssetPacker {
            packages: HashMap::new(),
            manifests: HashMap::new(),
            package_history: Vec::new(),
        }
    }

    pub fn create_package(
        &mut self,
        name: &str,
        version: &str,
        asset_ids: Vec<String>,
        compression: CompressionType,
    ) -> Result<String, String> {
        if name.is_empty() || version.is_empty() {
            return Err("Name and version cannot be empty".to_string());
        }

        if asset_ids.is_empty() {
            return Err("Package must contain at least one asset".to_string());
        }

        let package_id = self.generate_package_id();

        let file_size = self.calculate_file_size(&asset_ids);
        let compressed_size = self.calculate_compressed_size(&asset_ids, &compression);
        let checksum = self.generate_checksum(&asset_ids);

        let package = AssetPackage {
            package_id: package_id.clone(),
            name: name.to_string(),
            version: version.to_string(),
            asset_ids: asset_ids.clone(),
            metadata: HashMap::new(),
            compression_type: compression,
            file_size_bytes: file_size,
            compressed_size_bytes: compressed_size,
            checksum,
            created_at: "2024-01-01".to_string(),
            description: String::new(),
        };

        self.packages.insert(package_id.clone(), package);

        // Create manifest
        let manifest = self.create_manifest(&package_id, &asset_ids)?;
        self.manifests.insert(package_id.clone(), manifest);

        // Record operation
        self.package_history.push(PackageOperation {
            operation_type: OperationType::Create,
            package_id: package_id.clone(),
            timestamp: "2024-01-01".to_string(),
            details: format!("Created package with {} assets", asset_ids.len()),
        });

        Ok(package_id)
    }

    fn create_manifest(&self, package_id: &str, asset_ids: &[String]) -> Result<PackageManifest, String> {
        let mut entries = Vec::new();
        let mut total_size = 0u64;

        for asset_id in asset_ids {
            let entry = PackageEntry {
                asset_id: asset_id.clone(),
                path: format!("/assets/{}", asset_id),
                file_size: 1024, // Simulated
                checksum: self.generate_checksum(&[asset_id.clone()]),
            };
            total_size += entry.file_size;
            entries.push(entry);
        }

        Ok(PackageManifest {
            package_id: package_id.to_string(),
            version: "1.0".to_string(),
            asset_entries: entries.clone(),
            total_size,
            entry_count: entries.len(),
        })
    }

    pub fn merge_packages(
        &mut self,
        new_name: &str,
        package_ids: Vec<String>,
    ) -> Result<String, String> {
        if new_name.is_empty() {
            return Err("Package name cannot be empty".to_string());
        }

        if package_ids.is_empty() {
            return Err("Must provide at least one package to merge".to_string());
        }

        let mut all_assets = Vec::new();
        for pid in &package_ids {
            let package = self.packages.get(pid)
                .ok_or_else(|| format!("Package {} not found", pid))?;
            all_assets.extend(package.asset_ids.clone());
        }

        // Remove duplicates
        all_assets.sort();
        all_assets.dedup();

        // Merge using the most common compression type
        let compression = self.get_most_common_compression(&package_ids)?;

        let merged_id = self.create_package(
            new_name,
            "1.0",
            all_assets,
            compression,
        )?;

        // Record merge operation
        self.package_history.push(PackageOperation {
            operation_type: OperationType::Merge,
            package_id: merged_id.clone(),
            timestamp: "2024-01-01".to_string(),
            details: format!("Merged {} packages", package_ids.len()),
        });

        Ok(merged_id)
    }

    fn get_most_common_compression(&self, package_ids: &[String]) -> Result<CompressionType, String> {
        let mut compression_counts: HashMap<String, usize> = HashMap::new();

        for pid in package_ids {
            let package = self.packages.get(pid)
                .ok_or_else(|| format!("Package {} not found", pid))?;
            let comp_type = format!("{:?}", package.compression_type);
            *compression_counts.entry(comp_type).or_insert(0) += 1;
        }

        let most_common = compression_counts
            .iter()
            .max_by_key(|&(_, count)| count)
            .map(|(comp_type, _)| comp_type.clone())
            .ok_or_else(|| "No packages to analyze".to_string())?;

        match most_common.as_str() {
            "ZIP" => Ok(CompressionType::ZIP),
            "GZIP" => Ok(CompressionType::GZIP),
            "BROTLI" => Ok(CompressionType::BROTLI),
            "ZSTD" => Ok(CompressionType::ZSTD),
            _ => Ok(CompressionType::None),
        }
    }

    pub fn get_package(&self, package_id: &str) -> Option<AssetPackage> {
        self.packages.get(package_id).cloned()
    }

    pub fn delete_package(&mut self, package_id: &str) -> Result<(), String> {
        if self.packages.remove(package_id).is_none() {
            return Err("Package not found".to_string());
        }

        self.manifests.remove(package_id);

        self.package_history.push(PackageOperation {
            operation_type: OperationType::Delete,
            package_id: package_id.to_string(),
            timestamp: "2024-01-01".to_string(),
            details: "Package deleted".to_string(),
        });

        Ok(())
    }

    pub fn get_manifest(&self, package_id: &str) -> Option<PackageManifest> {
        self.manifests.get(package_id).cloned()
    }

    pub fn list_packages(&self) -> Vec<AssetPackage> {
        self.packages.values().cloned().collect()
    }

    pub fn get_package_count(&self) -> usize {
        self.packages.len()
    }

    pub fn get_total_package_size(&self) -> u64 {
        self.packages.values()
            .map(|p| p.file_size_bytes)
            .sum()
    }

    pub fn get_total_compressed_size(&self) -> u64 {
        self.packages.values()
            .map(|p| p.compressed_size_bytes)
            .sum()
    }

    pub fn get_compression_ratio(&self) -> f32 {
        let total_original = self.get_total_package_size();
        let total_compressed = self.get_total_compressed_size();

        if total_original == 0 {
            return 1.0;
        }

        total_compressed as f32 / total_original as f32
    }

    pub fn extract_assets(&self, package_id: &str) -> Result<Vec<String>, String> {
        let package = self.packages.get(package_id)
            .ok_or_else(|| "Package not found".to_string())?;

        Ok(package.asset_ids.clone())
    }

    pub fn add_package_metadata(&mut self, package_id: &str, key: String, value: String) -> Result<(), String> {
        let package = self.packages.get_mut(package_id)
            .ok_or_else(|| "Package not found".to_string())?;

        package.metadata.insert(key, value);
        Ok(())
    }

    pub fn get_package_metadata(&self, package_id: &str) -> Option<HashMap<String, String>> {
        self.packages.get(package_id).map(|p| p.metadata.clone())
    }

    pub fn get_history(&self) -> Vec<PackageOperation> {
        self.package_history.clone()
    }

    pub fn search_packages(&self, search_term: &str) -> Vec<AssetPackage> {
        self.packages
            .values()
            .filter(|p| {
                p.name.to_lowercase().contains(&search_term.to_lowercase())
                    || p.description.to_lowercase().contains(&search_term.to_lowercase())
            })
            .cloned()
            .collect()
    }

    fn generate_package_id(&self) -> String {
        use std::time::{SystemTime, UNIX_EPOCH};
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        // Add counter to ensure uniqueness
        let counter = self.packages.len();
        format!("pkg_{}_{}", now, counter)
    }

    fn calculate_file_size(&self, _asset_ids: &[String]) -> u64 {
        // Simulated calculation
        _asset_ids.len() as u64 * 1024 * 10
    }

    fn calculate_compressed_size(&self, _asset_ids: &[String], compression: &CompressionType) -> u64 {
        let original = self.calculate_file_size(_asset_ids);

        match compression {
            CompressionType::None => original,
            CompressionType::ZIP => (original as f32 * 0.7) as u64,
            CompressionType::GZIP => (original as f32 * 0.6) as u64,
            CompressionType::BROTLI => (original as f32 * 0.5) as u64,
            CompressionType::ZSTD => (original as f32 * 0.55) as u64,
        }
    }

    fn generate_checksum(&self, asset_ids: &[String]) -> String {
        let mut hasher = Sha256::new();
        for asset_id in asset_ids {
            hasher.update(asset_id.as_bytes());
        }
        format!("{:x}", hasher.finalize())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new_packer() {
        let packer = AssetPacker::new();
        assert_eq!(packer.get_package_count(), 0);
    }

    #[test]
    fn test_create_package() {
        let mut packer = AssetPacker::new();
        let asset_ids = vec!["asset1".to_string(), "asset2".to_string()];

        let result = packer.create_package(
            "Test Package",
            "1.0",
            asset_ids,
            CompressionType::ZIP,
        );

        assert!(result.is_ok());
        assert_eq!(packer.get_package_count(), 1);
    }

    #[test]
    fn test_create_package_empty_name() {
        let mut packer = AssetPacker::new();
        let result = packer.create_package(
            "",
            "1.0",
            vec!["asset1".to_string()],
            CompressionType::ZIP,
        );

        assert!(result.is_err());
    }

    #[test]
    fn test_create_package_no_assets() {
        let mut packer = AssetPacker::new();
        let result = packer.create_package(
            "Test Package",
            "1.0",
            vec![],
            CompressionType::ZIP,
        );

        assert!(result.is_err());
    }

    #[test]
    fn test_get_package() {
        let mut packer = AssetPacker::new();
        let asset_ids = vec!["asset1".to_string()];
        let package_id = packer.create_package(
            "Test Package",
            "1.0",
            asset_ids,
            CompressionType::ZIP,
        ).unwrap();

        let package = packer.get_package(&package_id);
        assert!(package.is_some());
        assert_eq!(package.unwrap().name, "Test Package");
    }

    #[test]
    fn test_delete_package() {
        let mut packer = AssetPacker::new();
        let asset_ids = vec!["asset1".to_string()];
        let package_id = packer.create_package(
            "Test Package",
            "1.0",
            asset_ids,
            CompressionType::ZIP,
        ).unwrap();

        let result = packer.delete_package(&package_id);
        assert!(result.is_ok());
        assert_eq!(packer.get_package_count(), 0);
    }

    #[test]
    fn test_merge_packages() {
        let mut packer = AssetPacker::new();

        let pkg1 = packer.create_package(
            "Package 1",
            "1.0",
            vec!["asset1".to_string(), "asset2".to_string()],
            CompressionType::ZIP,
        ).unwrap();

        let pkg2 = packer.create_package(
            "Package 2",
            "1.0",
            vec!["asset3".to_string(), "asset4".to_string()],
            CompressionType::ZIP,
        ).unwrap();

        let merged = packer.merge_packages("Merged", vec![pkg1, pkg2]).unwrap();
        let package = packer.get_package(&merged).unwrap();

        assert_eq!(package.asset_ids.len(), 4);
    }

    #[test]
    fn test_merge_with_duplicate_assets() {
        let mut packer = AssetPacker::new();

        let pkg1 = packer.create_package(
            "Package 1",
            "1.0",
            vec!["asset1".to_string(), "asset2".to_string()],
            CompressionType::ZIP,
        ).unwrap();

        let pkg2 = packer.create_package(
            "Package 2",
            "1.0",
            vec!["asset2".to_string(), "asset3".to_string()],
            CompressionType::ZIP,
        ).unwrap();

        let merged = packer.merge_packages("Merged", vec![pkg1, pkg2]).unwrap();
        let package = packer.get_package(&merged).unwrap();

        // Duplicates removed, so should have 3 unique assets
        assert_eq!(package.asset_ids.len(), 3);
    }

    #[test]
    fn test_get_manifest() {
        let mut packer = AssetPacker::new();
        let asset_ids = vec!["asset1".to_string(), "asset2".to_string()];
        let package_id = packer.create_package(
            "Test Package",
            "1.0",
            asset_ids,
            CompressionType::ZIP,
        ).unwrap();

        let manifest = packer.get_manifest(&package_id);
        assert!(manifest.is_some());
        assert_eq!(manifest.unwrap().entry_count, 2);
    }

    #[test]
    fn test_list_packages() {
        let mut packer = AssetPacker::new();

        for i in 0..5 {
            packer.create_package(
                &format!("Package {}", i),
                "1.0",
                vec![format!("asset{}", i)],
                CompressionType::ZIP,
            ).unwrap();
        }

        let packages = packer.list_packages();
        assert_eq!(packages.len(), 5);
    }

    #[test]
    fn test_extraction() {
        let mut packer = AssetPacker::new();
        let asset_ids = vec!["asset1".to_string(), "asset2".to_string(), "asset3".to_string()];
        let package_id = packer.create_package(
            "Test Package",
            "1.0",
            asset_ids.clone(),
            CompressionType::ZIP,
        ).unwrap();

        let extracted = packer.extract_assets(&package_id).unwrap();
        assert_eq!(extracted.len(), 3);
    }

    #[test]
    fn test_package_metadata() {
        let mut packer = AssetPacker::new();
        let package_id = packer.create_package(
            "Test Package",
            "1.0",
            vec!["asset1".to_string()],
            CompressionType::ZIP,
        ).unwrap();

        packer.add_package_metadata(&package_id, "author".to_string(), "John Doe".to_string()).unwrap();
        let metadata = packer.get_package_metadata(&package_id).unwrap();

        assert_eq!(metadata.get("author"), Some(&"John Doe".to_string()));
    }

    #[test]
    fn test_compression_types() {
        let mut packer = AssetPacker::new();

        packer.create_package("Pkg1", "1.0", vec!["a1".to_string()], CompressionType::ZIP).unwrap();
        packer.create_package("Pkg2", "1.0", vec!["a2".to_string()], CompressionType::GZIP).unwrap();
        packer.create_package("Pkg3", "1.0", vec!["a3".to_string()], CompressionType::BROTLI).unwrap();

        let packages = packer.list_packages();
        assert!(packages.iter().any(|p| p.compression_type == CompressionType::ZIP));
        assert!(packages.iter().any(|p| p.compression_type == CompressionType::GZIP));
        assert!(packages.iter().any(|p| p.compression_type == CompressionType::BROTLI));
    }

    #[test]
    fn test_compression_ratio() {
        let mut packer = AssetPacker::new();
        packer.create_package(
            "Test Package",
            "1.0",
            vec!["asset1".to_string()],
            CompressionType::GZIP,
        ).unwrap();

        let ratio = packer.get_compression_ratio();
        assert!(ratio > 0.0 && ratio < 1.0);
    }

    #[test]
    fn test_total_sizes() {
        let mut packer = AssetPacker::new();

        for i in 0..3 {
            packer.create_package(
                &format!("Package {}", i),
                "1.0",
                vec![format!("asset{}", i)],
                CompressionType::ZIP,
            ).unwrap();
        }

        assert!(packer.get_total_package_size() > 0);
        assert!(packer.get_total_compressed_size() > 0);
    }

    #[test]
    fn test_search_packages() {
        let mut packer = AssetPacker::new();

        packer.create_package("Character Package", "1.0", vec!["asset1".to_string()], CompressionType::ZIP).unwrap();
        packer.create_package("Environment Package", "1.0", vec!["asset2".to_string()], CompressionType::ZIP).unwrap();

        let results = packer.search_packages("Character");
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].name, "Character Package");
    }

    #[test]
    fn test_package_history() {
        let mut packer = AssetPacker::new();

        let pkg_id = packer.create_package(
            "Test Package",
            "1.0",
            vec!["asset1".to_string()],
            CompressionType::ZIP,
        ).unwrap();

        packer.delete_package(&pkg_id).unwrap();

        let history = packer.get_history();
        assert!(history.len() >= 2);
    }

    #[test]
    fn test_large_package_creation() {
        let mut packer = AssetPacker::new();

        let mut assets = Vec::new();
        for i in 0..1000 {
            assets.push(format!("asset_{}", i));
        }

        let pkg_id = packer.create_package(
            "Large Package",
            "1.0",
            assets,
            CompressionType::ZSTD,
        ).unwrap();

        let package = packer.get_package(&pkg_id).unwrap();
        assert_eq!(package.asset_ids.len(), 1000);
    }
}
