use serde::{Deserialize, Serialize};
use uuid::Uuid;
use std::collections::HashMap;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum ExportFormat { FBX, GLTF, USD, OpenUSD, Maya, Alembic, Houdini, Cinema4D, Blender, MP4, ProRes, DPX, EXR }

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum QualityPreset { Draft, Preview, Production, Master }

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum ExportStatus { Pending, Preparing, Processing, PostProcessing, Completed, Failed, Cancelled }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ExportSettings {
    pub format: ExportFormat, pub quality: QualityPreset,
    pub include_metadata: bool, pub include_animations: bool,
    pub include_materials: bool, pub include_textures: bool,
    pub compress: bool, pub compression_level: u8,
}

impl ExportSettings {
    pub fn new(format: ExportFormat, quality: QualityPreset) -> Self {
        Self {
            format, quality, include_metadata: true, include_animations: false,
            include_materials: false, include_textures: false, compress: false, compression_level: 5,
        }
    }

    pub fn with_animations(mut self) -> Self { self.include_animations = true; self }
    pub fn with_materials(mut self) -> Self { self.include_materials = true; self }
    pub fn with_textures(mut self) -> Self { self.include_textures = true; self }
    pub fn with_compression(mut self, level: u8) -> Self { self.compress = true; self.compression_level = level.min(9); self }
    pub fn get_estimated_file_size(&self, base_size: u64) -> u64 {
        let mut multiplier = 1.0;
        if self.include_textures { multiplier *= 3.5; }
        if self.include_animations { multiplier *= 2.0; }
        if self.include_materials { multiplier *= 1.2; }
        let compressed_size = if self.compress {
            (base_size as f64 * (1.0 - self.compression_level as f64 * 0.08)) as u64
        } else { base_size };
        (compressed_size as f64 * multiplier) as u64
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ExportPackage {
    pub package_id: String, pub asset_id: String, pub format: ExportFormat,
    pub quality: QualityPreset, pub file_path: String, pub file_size_bytes: u64,
    pub checksum: String, pub metadata: HashMap<String, String>, pub dependencies: Vec<String>,
}

impl ExportPackage {
    pub fn new(asset_id: String, format: ExportFormat, quality: QualityPreset, file_path: String, file_size_bytes: u64, checksum: String) -> Self {
        Self {
            package_id: Uuid::new_v4().to_string(), asset_id, format, quality,
            file_path, file_size_bytes, checksum, metadata: HashMap::new(), dependencies: Vec::new(),
        }
    }

    pub fn add_dependency(&mut self, dep: String) {
        if !self.dependencies.contains(&dep) {
            self.dependencies.push(dep);
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ExportJob {
    pub job_id: String, pub asset_id: String, pub settings: ExportSettings,
    pub status: ExportStatus, pub error_message: Option<String>, pub progress_percentage: f32,
    pub output_package: Option<ExportPackage>,
}

impl ExportJob {
    pub fn new(asset_id: String, settings: ExportSettings) -> Self {
        Self {
            job_id: Uuid::new_v4().to_string(), asset_id, settings,
            status: ExportStatus::Pending, error_message: None, progress_percentage: 0.0,
            output_package: None,
        }
    }

    pub fn start(&mut self) { self.status = ExportStatus::Preparing; self.progress_percentage = 5.0; }
    pub fn fail(&mut self, error: String) { self.status = ExportStatus::Failed; self.error_message = Some(error); }
    pub fn complete(&mut self, pkg: ExportPackage) { self.status = ExportStatus::Completed; self.progress_percentage = 100.0; self.output_package = Some(pkg); }
    pub fn is_complete(&self) -> bool { self.status == ExportStatus::Completed }
}

pub struct ExportManager {
    jobs: HashMap<String, ExportJob>, packages: HashMap<String, ExportPackage>,
    asset_exports: HashMap<String, Vec<String>>,
}

impl ExportManager {
    pub fn new() -> Self { Self { jobs: HashMap::new(), packages: HashMap::new(), asset_exports: HashMap::new() } }

    pub fn create_export_job(&mut self, job: ExportJob) -> Result<String, String> {
        let job_id = job.job_id.clone();
        let asset_id = job.asset_id.clone();
        self.jobs.insert(job_id.clone(), job);
        self.asset_exports.entry(asset_id).or_insert_with(Vec::new).push(job_id.clone());
        Ok(job_id)
    }

    pub fn get_export_job(&self, job_id: &str) -> Option<&ExportJob> { self.jobs.get(job_id) }
    pub fn total_jobs_count(&self) -> usize { self.jobs.len() }
    pub fn get_success_rate(&self) -> f32 {
        if self.jobs.is_empty() { 0.0 } else {
            let successful = self.jobs.values().filter(|j| j.status == ExportStatus::Completed).count();
            (successful as f32 / self.jobs.len() as f32) * 100.0
        }
    }
    pub fn get_total_exported_data_bytes(&self) -> u64 { self.packages.values().map(|p| p.file_size_bytes).sum() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_export_settings() {
        let s = ExportSettings::new(ExportFormat::FBX, QualityPreset::Production);
        assert_eq!(s.format, ExportFormat::FBX);
    }

    #[test]
    fn test_export_settings_with_features() {
        let s = ExportSettings::new(ExportFormat::GLTF, QualityPreset::Preview).with_animations().with_materials();
        assert!(s.include_animations);
        assert!(s.include_materials);
    }

    #[test]
    fn test_export_settings_compression() {
        let s = ExportSettings::new(ExportFormat::FBX, QualityPreset::Production).with_compression(7);
        assert!(s.compress);
        assert_eq!(s.compression_level, 7);
    }

    #[test]
    fn test_export_settings_file_size() {
        let s = ExportSettings::new(ExportFormat::FBX, QualityPreset::Production).with_animations().with_textures();
        let est = s.get_estimated_file_size(1_000_000);
        assert!(est > 1_000_000);
    }

    #[test]
    fn test_export_package() {
        let p = ExportPackage::new("a1".to_string(), ExportFormat::FBX, QualityPreset::Production, "/exp/a1.fbx".to_string(), 2_048_576, "abc");
        assert_eq!(p.asset_id, "a1");
    }

    #[test]
    fn test_export_package_dependencies() {
        let mut p = ExportPackage::new("a1".to_string(), ExportFormat::FBX, QualityPreset::Production, "/exp/a1.fbx".to_string(), 2_048_576, "abc");
        p.add_dependency("t1".to_string());
        p.add_dependency("t1".to_string());
        assert_eq!(p.dependencies.len(), 1);
    }

    #[test]
    fn test_export_job() {
        let s = ExportSettings::new(ExportFormat::FBX, QualityPreset::Production);
        let j = ExportJob::new("a1".to_string(), s);
        assert_eq!(j.status, ExportStatus::Pending);
    }

    #[test]
    fn test_export_job_lifecycle() {
        let s = ExportSettings::new(ExportFormat::FBX, QualityPreset::Production);
        let mut j = ExportJob::new("a1".to_string(), s);
        j.start();
        assert_eq!(j.status, ExportStatus::Preparing);
    }

    #[test]
    fn test_export_job_failure() {
        let s = ExportSettings::new(ExportFormat::FBX, QualityPreset::Production);
        let mut j = ExportJob::new("a1".to_string(), s);
        j.fail("Error".to_string());
        assert_eq!(j.status, ExportStatus::Failed);
    }

    #[test]
    fn test_export_manager() {
        let mut m = ExportManager::new();
        let s = ExportSettings::new(ExportFormat::FBX, QualityPreset::Production);
        let j = ExportJob::new("a1".to_string(), s);
        m.create_export_job(j).unwrap();
        assert_eq!(m.total_jobs_count(), 1);
    }

    #[test]
    fn test_export_manager_success() {
        let mut m = ExportManager::new();
        for i in 0..4 {
            let s = ExportSettings::new(ExportFormat::FBX, QualityPreset::Production);
            let mut j = ExportJob::new(format!("a{}", i), s);
            if i < 3 {
                let p = ExportPackage::new(format!("a{}", i), ExportFormat::FBX, QualityPreset::Production, format!("/exp/a{}.fbx", i), 1_048_576, "c");
                j.complete(p);
            } else {
                j.fail("E".to_string());
            }
            m.create_export_job(j).unwrap();
        }
        assert_eq!(m.get_success_rate(), 75.0);
    }

    #[test]
    fn test_large_export_collection() {
        let mut m = ExportManager::new();
        for i in 0..1000 {
            let fmt = match i % 3 { 0 => ExportFormat::FBX, 1 => ExportFormat::GLTF, _ => ExportFormat::USD };
            let s = ExportSettings::new(fmt, QualityPreset::Production);
            let j = ExportJob::new(format!("a{:04}", i), s);
            m.create_export_job(j).unwrap();
        }
        assert_eq!(m.total_jobs_count(), 1000);
    }

    #[test]
    fn test_export_format_enum() {
        assert_eq!(ExportFormat::FBX, ExportFormat::FBX);
        assert_ne!(ExportFormat::FBX, ExportFormat::GLTF);
    }

    #[test]
    fn test_export_status_enum() {
        assert_eq!(ExportStatus::Pending, ExportStatus::Pending);
        assert_ne!(ExportStatus::Pending, ExportStatus::Completed);
    }

    #[test]
    fn test_quality_preset_enum() {
        assert_eq!(QualityPreset::Production, QualityPreset::Production);
    }
}
