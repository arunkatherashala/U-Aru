use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use chrono::{DateTime, Utc};
use uuid::Uuid;

/// Supported export formats
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum ExportFormat {
    FBX,
    GLTF,
    USD,
    OpenUSD,
    Maya,
    Alembic,
    Houdini,
    Cinema4D,
    Blender,
    MP4,
    ProRes,
    DPX,
    EXR,
}

/// Export quality preset
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum QualityPreset {
    Draft,
    Preview,
    Production,
    Master,
}

/// Export settings
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ExportSettings {
    pub format: ExportFormat,
    pub quality: QualityPreset,
    pub include_metadata: bool,
    pub include_animations: bool,
    pub include_materials: bool,
    pub include_textures: bool,
    pub compress: bool,
    pub compression_level: u8, // 0-9
    pub custom_options: HashMap<String, String>,
}

impl ExportSettings {
    pub fn new(format: ExportFormat, quality: QualityPreset) -> Self {
        Self {
            format,
            quality,
            include_metadata: true,
            include_animations: false,
            include_materials: false,
            include_textures: false,
            compress: false,
            compression_level: 5,
            custom_options: HashMap::new(),
        }
    }

    pub fn with_animations(mut self) -> Self {
        self.include_animations = true;
        self
    }

    pub fn with_materials(mut self) -> Self {
        self.include_materials = true;
        self
    }

    pub fn with_textures(mut self) -> Self {
        self.include_textures = true;
        self
    }

    pub fn with_compression(mut self, level: u8) -> Self {
        self.compress = true;
        self.compression_level = level.min(9);
        self
    }

    pub fn set_custom_option(&mut self, key: String, value: String) {
        self.custom_options.insert(key, value);
    }

    pub fn get_estimated_file_size(&self, base_size: u64) -> u64 {
        let mut multiplier = 1.0;

        if self.include_textures {
            multiplier *= 3.5;
        }
        if self.include_animations {
            multiplier *= 2.0;
        }
        if self.include_materials {
            multiplier *= 1.2;
        }

        let compressed_size = if self.compress {
            (base_size as f64 * (1.0 - self.compression_level as f64 * 0.08)) as u64
        } else {
            base_size
        };

        (compressed_size as f64 * multiplier) as u64
    }
}

/// Export job status
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum ExportStatus {
    Pending,
    Preparing,
    Processing,
    PostProcessing,
    Completed,
    Failed,
    Cancelled,
}

/// Export delivery package
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ExportPackage {
    pub package_id: String,
    pub asset_id: String,
    pub format: ExportFormat,
    pub quality: QualityPreset,
    pub file_path: String,
    pub file_size_bytes: u64,
    pub checksum: String,
    pub created_at: DateTime<Utc>,
    pub metadata: HashMap<String, String>,
    pub dependencies: Vec<String>,
}

impl ExportPackage {
    pub fn new(
        asset_id: String,
        format: ExportFormat,
        quality: QualityPreset,
        file_path: String,
        file_size_bytes: u64,
        checksum: String,
    ) -> Self {
        Self {
            package_id: Uuid::new_v4().to_string(),
            asset_id,
            format,
            quality,
            file_path,
            file_size_bytes,
            checksum,
            created_at: Utc::now(),
            metadata: HashMap::new(),
            dependencies: Vec::new(),
        }
    }

    pub fn add_dependency(&mut self, dep_package_id: String) {
        if !self.dependencies.contains(&dep_package_id) {
            self.dependencies.push(dep_package_id);
        }
    }

    pub fn set_metadata(&mut self, key: String, value: String) {
        self.metadata.insert(key, value);
    }

    pub fn get_metadata(&self, key: &str) -> Option<&String> {
        self.metadata.get(key)
    }
}

/// Export job tracking
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ExportJob {
    pub job_id: String,
    pub asset_id: String,
    pub settings: ExportSettings,
    pub status: ExportStatus,
    pub started_at: Option<DateTime<Utc>>,
    pub completed_at: Option<DateTime<Utc>>,
    pub error_message: Option<String>,
    pub progress_percentage: f32,
    pub output_package: Option<ExportPackage>,
    pub estimated_duration_seconds: f32,
    pub actual_duration_seconds: Option<f32>,
}

impl ExportJob {
    pub fn new(asset_id: String, settings: ExportSettings) -> Self {
        Self {
            job_id: Uuid::new_v4().to_string(),
            asset_id,
            settings,
            status: ExportStatus::Pending,
            started_at: None,
            completed_at: None,
            error_message: None,
            progress_percentage: 0.0,
            output_package: None,
            estimated_duration_seconds: 30.0,
            actual_duration_seconds: None,
        }
    }

    pub fn start(&mut self) {
        self.status = ExportStatus::Preparing;
        self.started_at = Some(Utc::now());
        self.progress_percentage = 5.0;
    }

    pub fn set_progress(&mut self, percentage: f32) {
        self.progress_percentage = percentage.max(0.0).min(100.0);
    }

    pub fn complete(&mut self, package: ExportPackage) {
        self.status = ExportStatus::Completed;
        self.completed_at = Some(Utc::now());
        self.progress_percentage = 100.0;

        if let Some(start) = self.started_at {
            if let Some(end) = self.completed_at {
                self.actual_duration_seconds = Some((end - start).num_seconds() as f32);
            }
        }

        self.output_package = Some(package);
    }

    pub fn fail(&mut self, error: String) {
        self.status = ExportStatus::Failed;
        self.completed_at = Some(Utc::now());
        self.error_message = Some(error);
    }

    pub fn cancel(&mut self) {
        self.status = ExportStatus::Cancelled;
        self.completed_at = Some(Utc::now());
    }

    pub fn get_time_elapsed(&self) -> Option<f32> {
        if let Some(start) = self.started_at {
            let end = self.completed_at.unwrap_or_else(Utc::now);
            Some((end - start).num_seconds() as f32)
        } else {
            None
        }
    }

    pub fn is_complete(&self) -> bool {
        self.status == ExportStatus::Completed
    }

    pub fn is_failed(&self) -> bool {
        self.status == ExportStatus::Failed
    }
}

/// Multi-format export manager
pub struct ExportManager {
    jobs: HashMap<String, ExportJob>,
    packages: HashMap<String, ExportPackage>,
    asset_exports: HashMap<String, Vec<String>>, // asset_id -> export_job_ids
    format_stats: HashMap<ExportFormat, usize>,
}

impl ExportManager {
    pub fn new() -> Self {
        Self {
            jobs: HashMap::new(),
            packages: HashMap::new(),
            asset_exports: HashMap::new(),
            format_stats: HashMap::new(),
        }
    }

    pub fn create_export_job(&mut self, job: ExportJob) -> Result<String, String> {
        if self.jobs.contains_key(&job.job_id) {
            return Err(format!("Job {} already exists", job.job_id));
        }

        let job_id = job.job_id.clone();
        let asset_id = job.asset_id.clone();
        let format = job.settings.format.clone();

        self.jobs.insert(job_id.clone(), job);
        self.asset_exports
            .entry(asset_id)
            .or_insert_with(Vec::new)
            .push(job_id.clone());

        *self.format_stats.entry(format).or_insert(0) += 1;

        Ok(job_id)
    }

    pub fn get_export_job(&self, job_id: &str) -> Option<&ExportJob> {
        self.jobs.get(job_id)
    }

    pub fn get_export_job_mut(&mut self, job_id: &str) -> Option<&mut ExportJob> {
        self.jobs.get_mut(job_id)
    }

    pub fn register_export_package(&mut self, package: ExportPackage) -> Result<String, String> {
        if self.packages.contains_key(&package.package_id) {
            return Err(format!("Package {} already exists", package.package_id));
        }

        let package_id = package.package_id.clone();
        self.packages.insert(package_id.clone(), package);
        Ok(package_id)
    }

    pub fn get_export_package(&self, package_id: &str) -> Option<&ExportPackage> {
        self.packages.get(package_id)
    }

    pub fn get_exports_for_asset(&self, asset_id: &str) -> Vec<&ExportJob> {
        self.asset_exports
            .get(asset_id)
            .unwrap_or(&Vec::new())
            .iter()
            .filter_map(|job_id| self.jobs.get(job_id))
            .collect()
    }

    pub fn get_jobs_by_format(&self, format: &ExportFormat) -> Vec<&ExportJob> {
        self.jobs
            .values()
            .filter(|job| job.settings.format == *format)
            .collect()
    }

    pub fn get_jobs_by_status(&self, status: &ExportStatus) -> Vec<&ExportJob> {
        self.jobs
            .values()
            .filter(|job| job.status == *status)
            .collect()
    }

    pub fn get_pending_jobs(&self) -> Vec<&ExportJob> {
        self.get_jobs_by_status(&ExportStatus::Pending)
    }

    pub fn get_in_progress_jobs(&self) -> Vec<&ExportJob> {
        self.jobs
            .values()
            .filter(|job| {
                job.status == ExportStatus::Preparing
                    || job.status == ExportStatus::Processing
                    || job.status == ExportStatus::PostProcessing
            })
            .collect()
    }

    pub fn get_completed_jobs(&self) -> Vec<&ExportJob> {
        self.get_jobs_by_status(&ExportStatus::Completed)
    }

    pub fn get_failed_jobs(&self) -> Vec<&ExportJob> {
        self.get_jobs_by_status(&ExportStatus::Failed)
    }

    pub fn total_jobs_count(&self) -> usize {
        self.jobs.len()
    }

    pub fn total_packages_count(&self) -> usize {
        self.packages.len()
    }

    pub fn get_success_rate(&self) -> f32 {
        if self.jobs.is_empty() {
            return 0.0;
        }
        let successful = self.jobs
            .values()
            .filter(|job| job.status == ExportStatus::Completed)
            .count();
        (successful as f32 / self.jobs.len() as f32) * 100.0
    }

    pub fn get_total_exported_data_bytes(&self) -> u64 {
        self.packages.values().map(|p| p.file_size_bytes).sum()
    }

    pub fn delete_export_job(&mut self, job_id: &str) -> Result<(), String> {
        if let Some(job) = self.jobs.remove(job_id) {
            if let Some(exports) = self.asset_exports.get_mut(&job.asset_id) {
                exports.retain(|id| id != job_id);
            }
            *self.format_stats.get_mut(&job.settings.format).unwrap() -= 1;
            Ok(())
        } else {
            Err(format!("Job {} not found", job_id))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_export_format_enum() {
        assert_eq!(ExportFormat::FBX, ExportFormat::FBX);
        assert_ne!(ExportFormat::FBX, ExportFormat::GLTF);
    }

    #[test]
    fn test_export_settings_creation() {
        let settings = ExportSettings::new(ExportFormat::FBX, QualityPreset::Production);
        assert_eq!(settings.format, ExportFormat::FBX);
        assert_eq!(settings.quality, QualityPreset::Production);
        assert!(settings.include_metadata);
    }

    #[test]
    fn test_export_settings_with_animations() {
        let settings = ExportSettings::new(ExportFormat::GLTF, QualityPreset::Preview)
            .with_animations();
        assert!(settings.include_animations);
    }

    #[test]
    fn test_export_settings_with_materials() {
        let settings = ExportSettings::new(ExportFormat::GLTF, QualityPreset::Preview)
            .with_materials();
        assert!(settings.include_materials);
    }

    #[test]
    fn test_export_settings_with_textures() {
        let settings = ExportSettings::new(ExportFormat::GLTF, QualityPreset::Preview)
            .with_textures();
        assert!(settings.include_textures);
    }

    #[test]
    fn test_export_settings_with_compression() {
        let settings = ExportSettings::new(ExportFormat::FBX, QualityPreset::Production)
            .with_compression(7);
        assert!(settings.compress);
        assert_eq!(settings.compression_level, 7);
    }

    #[test]
    fn test_export_settings_compression_clamped() {
        let settings = ExportSettings::new(ExportFormat::FBX, QualityPreset::Production)
            .with_compression(15);
        assert_eq!(settings.compression_level, 9);
    }

    #[test]
    fn test_export_settings_custom_options() {
        let mut settings = ExportSettings::new(ExportFormat::FBX, QualityPreset::Production);
        settings.set_custom_option("smooth_groups".to_string(), "true".to_string());
        assert_eq!(settings.get_custom_option("smooth_groups"), Some(&"true".to_string()));
    }

    #[test]
    fn test_export_settings_file_size_estimate() {
        let settings = ExportSettings::new(ExportFormat::FBX, QualityPreset::Production)
            .with_animations()
            .with_textures();

        let base = 1_000_000;
        let estimated = settings.get_estimated_file_size(base);
        assert!(estimated > base); // Should be larger due to animations and textures
    }

    #[test]
    fn test_export_settings_file_size_with_compression() {
        let settings = ExportSettings::new(ExportFormat::FBX, QualityPreset::Production)
            .with_compression(5);

        let base = 1_000_000;
        let estimated = settings.get_estimated_file_size(base);
        assert!(estimated < base); // Compression should reduce size
    }

    #[test]
    fn test_export_package_creation() {
        let package = ExportPackage::new(
            "asset1".to_string(),
            ExportFormat::FBX,
            QualityPreset::Production,
            "/exports/asset1_v1.fbx".to_string(),
            2_048_576,
            "abc123def456".to_string(),
        );

        assert_eq!(package.asset_id, "asset1");
        assert_eq!(package.format, ExportFormat::FBX);
        assert_eq!(package.file_size_bytes, 2_048_576);
    }

    #[test]
    fn test_export_package_dependencies() {
        let mut package = ExportPackage::new(
            "asset1".to_string(),
            ExportFormat::FBX,
            QualityPreset::Production,
            "/exports/asset1_v1.fbx".to_string(),
            2_048_576,
            "abc123def456".to_string(),
        );

        package.add_dependency("texture_pkg1".to_string());
        package.add_dependency("material_pkg1".to_string());

        assert!(package.dependencies.contains(&"texture_pkg1".to_string()));
    }

    #[test]
    fn test_export_package_no_duplicate_dependencies() {
        let mut package = ExportPackage::new(
            "asset1".to_string(),
            ExportFormat::FBX,
            QualityPreset::Production,
            "/exports/asset1_v1.fbx".to_string(),
            2_048_576,
            "abc123def456".to_string(),
        );

        package.add_dependency("texture_pkg1".to_string());
        package.add_dependency("texture_pkg1".to_string());

        assert_eq!(package.dependencies.len(), 1);
    }

    #[test]
    fn test_export_package_metadata() {
        let mut package = ExportPackage::new(
            "asset1".to_string(),
            ExportFormat::FBX,
            QualityPreset::Production,
            "/exports/asset1_v1.fbx".to_string(),
            2_048_576,
            "abc123def456".to_string(),
        );

        package.set_metadata("producer".to_string(), "alice".to_string());
        package.set_metadata("date".to_string(), "2026-12-27".to_string());

        assert_eq!(package.get_metadata("producer"), Some(&"alice".to_string()));
    }

    #[test]
    fn test_export_job_creation() {
        let settings = ExportSettings::new(ExportFormat::FBX, QualityPreset::Production);
        let job = ExportJob::new("asset1".to_string(), settings);

        assert_eq!(job.asset_id, "asset1");
        assert_eq!(job.status, ExportStatus::Pending);
        assert_eq!(job.progress_percentage, 0.0);
    }

    #[test]
    fn test_export_job_lifecycle() {
        let settings = ExportSettings::new(ExportFormat::FBX, QualityPreset::Production);
        let mut job = ExportJob::new("asset1".to_string(), settings);

        job.start();
        assert_eq!(job.status, ExportStatus::Preparing);
        assert!(job.started_at.is_some());

        job.set_progress(50.0);
        assert_eq!(job.progress_percentage, 50.0);

        let package = ExportPackage::new(
            "asset1".to_string(),
            ExportFormat::FBX,
            QualityPreset::Production,
            "/exports/asset1.fbx".to_string(),
            2_048_576,
            "checksum".to_string(),
        );

        job.complete(package);
        assert_eq!(job.status, ExportStatus::Completed);
        assert_eq!(job.progress_percentage, 100.0);
        assert!(job.output_package.is_some());
    }

    #[test]
    fn test_export_job_failure() {
        let settings = ExportSettings::new(ExportFormat::FBX, QualityPreset::Production);
        let mut job = ExportJob::new("asset1".to_string(), settings);

        job.start();
        job.fail("Corrupted file".to_string());

        assert_eq!(job.status, ExportStatus::Failed);
        assert!(job.error_message.is_some());
        assert_eq!(job.error_message, Some("Corrupted file".to_string()));
    }

    #[test]
    fn test_export_job_cancellation() {
        let settings = ExportSettings::new(ExportFormat::FBX, QualityPreset::Production);
        let mut job = ExportJob::new("asset1".to_string(), settings);

        job.start();
        job.cancel();

        assert_eq!(job.status, ExportStatus::Cancelled);
        assert!(job.completed_at.is_some());
    }

    #[test]
    fn test_export_manager_creation() {
        let manager = ExportManager::new();
        assert_eq!(manager.total_jobs_count(), 0);
        assert_eq!(manager.total_packages_count(), 0);
    }

    #[test]
    fn test_export_manager_create_job() {
        let mut manager = ExportManager::new();
        let settings = ExportSettings::new(ExportFormat::FBX, QualityPreset::Production);
        let job = ExportJob::new("asset1".to_string(), settings);

        let result = manager.create_export_job(job);
        assert!(result.is_ok());
        assert_eq!(manager.total_jobs_count(), 1);
    }

    #[test]
    fn test_export_manager_get_job() {
        let mut manager = ExportManager::new();
        let settings = ExportSettings::new(ExportFormat::FBX, QualityPreset::Production);
        let job = ExportJob::new("asset1".to_string(), settings);
        let job_id = job.job_id.clone();

        manager.create_export_job(job).unwrap();
        let retrieved = manager.get_export_job(&job_id);

        assert!(retrieved.is_some());
        assert_eq!(retrieved.unwrap().asset_id, "asset1");
    }

    #[test]
    fn test_export_manager_get_exports_for_asset() {
        let mut manager = ExportManager::new();

        for i in 0..3 {
            let settings = ExportSettings::new(
                if i % 2 == 0 { ExportFormat::FBX } else { ExportFormat::GLTF },
                QualityPreset::Production,
            );
            let job = ExportJob::new("asset1".to_string(), settings);
            manager.create_export_job(job).unwrap();
        }

        let exports = manager.get_exports_for_asset("asset1");
        assert_eq!(exports.len(), 3);
    }

    #[test]
    fn test_export_manager_get_jobs_by_format() {
        let mut manager = ExportManager::new();

        for i in 0..5 {
            let settings = ExportSettings::new(
                if i < 3 { ExportFormat::FBX } else { ExportFormat::GLTF },
                QualityPreset::Production,
            );
            let job = ExportJob::new(format!("asset{}", i), settings);
            manager.create_export_job(job).unwrap();
        }

        let fbx_jobs = manager.get_jobs_by_format(&ExportFormat::FBX);
        let gltf_jobs = manager.get_jobs_by_format(&ExportFormat::GLTF);

        assert_eq!(fbx_jobs.len(), 3);
        assert_eq!(gltf_jobs.len(), 2);
    }

    #[test]
    fn test_export_manager_success_rate() {
        let mut manager = ExportManager::new();

        for i in 0..4 {
            let settings = ExportSettings::new(ExportFormat::FBX, QualityPreset::Production);
            let mut job = ExportJob::new(format!("asset{}", i), settings);

            if i < 3 {
                let pkg = ExportPackage::new(
                    format!("asset{}", i),
                    ExportFormat::FBX,
                    QualityPreset::Production,
                    format!("/exports/asset{}.fbx", i),
                    1_048_576,
                    "checksum".to_string(),
                );
                job.complete(pkg);
            } else {
                job.fail("Error".to_string());
            }

            manager.create_export_job(job).unwrap();
        }

        assert_eq!(manager.get_success_rate(), 75.0);
    }

    #[test]
    fn test_export_manager_pending_jobs() {
        let mut manager = ExportManager::new();

        for i in 0..4 {
            let settings = ExportSettings::new(ExportFormat::FBX, QualityPreset::Production);
            let mut job = ExportJob::new(format!("asset{}", i), settings);

            if i < 2 {
                job.start();
            }

            manager.create_export_job(job).unwrap();
        }

        let pending = manager.get_pending_jobs();
        assert_eq!(pending.len(), 2);
    }

    #[test]
    fn test_export_manager_total_exported_data() {
        let mut manager = ExportManager::new();
        let pkg1 = ExportPackage::new(
            "asset1".to_string(),
            ExportFormat::FBX,
            QualityPreset::Production,
            "/exports/asset1.fbx".to_string(),
            1_000_000,
            "checksum1".to_string(),
        );
        let pkg2 = ExportPackage::new(
            "asset2".to_string(),
            ExportFormat::GLTF,
            QualityPreset::Production,
            "/exports/asset2.gltf".to_string(),
            2_000_000,
            "checksum2".to_string(),
        );

        manager.register_export_package(pkg1).unwrap();
        manager.register_export_package(pkg2).unwrap();

        assert_eq!(manager.get_total_exported_data_bytes(), 3_000_000);
    }

    #[test]
    fn test_export_manager_delete_job() {
        let mut manager = ExportManager::new();
        let settings = ExportSettings::new(ExportFormat::FBX, QualityPreset::Production);
        let job = ExportJob::new("asset1".to_string(), settings);
        let job_id = job.job_id.clone();

        manager.create_export_job(job).unwrap();
        assert_eq!(manager.total_jobs_count(), 1);

        manager.delete_export_job(&job_id).unwrap();
        assert_eq!(manager.total_jobs_count(), 0);
    }

    #[test]
    fn test_quality_preset_enum() {
        assert_eq!(QualityPreset::Production, QualityPreset::Production);
        assert_ne!(QualityPreset::Draft, QualityPreset::Production);
    }

    #[test]
    fn test_export_job_get_time_elapsed() {
        let settings = ExportSettings::new(ExportFormat::FBX, QualityPreset::Production);
        let mut job = ExportJob::new("asset1".to_string(), settings);

        assert!(job.get_time_elapsed().is_none());

        job.start();
        assert!(job.get_time_elapsed().is_some());
    }

    #[test]
    fn test_large_export_collection() {
        let mut manager = ExportManager::new();

        for i in 0..1000 {
            let format = match i % 7 {
                0 => ExportFormat::FBX,
                1 => ExportFormat::GLTF,
                2 => ExportFormat::USD,
                3 => ExportFormat::Alembic,
                4 => ExportFormat::EXR,
                5 => ExportFormat::ProRes,
                _ => ExportFormat::MP4,
            };

            let settings = ExportSettings::new(format, QualityPreset::Production);
            let job = ExportJob::new(format!("asset_{:04}", i), settings);
            manager.create_export_job(job).unwrap();
        }

        assert_eq!(manager.total_jobs_count(), 1000);
    }
}

impl ExportSettings {
    pub fn get_custom_option(&self, key: &str) -> Option<&String> {
        self.custom_options.get(key)
    }
}
