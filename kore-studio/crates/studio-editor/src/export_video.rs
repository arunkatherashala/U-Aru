//! Video export with multiple format support
//!
//! Provides export functionality including:
//! - ProRes/DNxHR/H.264 export formats
//! - Frame rate conversion
//! - Resolution scaling
//! - Render queue management

use crate::{EditorError, Result};
use std::collections::VecDeque;

/// Supported export formats
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportFormat {
    /// ProRes 422 HQ
    ProRes422HQ,
    /// ProRes 422
    ProRes422,
    /// DNxHR HQX
    DNxHRHQX,
    /// H.264
    H264,
}

impl ExportFormat {
    /// Get file extension for format
    pub fn extension(&self) -> &'static str {
        match self {
            ExportFormat::ProRes422HQ | ExportFormat::ProRes422 => "mov",
            ExportFormat::DNxHRHQX => "mov",
            ExportFormat::H264 => "mp4",
        }
    }

    /// Get bitrate (kbps) for format
    pub fn bitrate(&self) -> u32 {
        match self {
            ExportFormat::ProRes422HQ => 500000,
            ExportFormat::ProRes422 => 300000,
            ExportFormat::DNxHRHQX => 350000,
            ExportFormat::H264 => 50000,
        }
    }

    /// Check if format is lossless
    pub fn is_lossless(&self) -> bool {
        matches!(self, ExportFormat::ProRes422HQ | ExportFormat::ProRes422 | ExportFormat::DNxHRHQX)
    }
}

/// Export settings
#[derive(Debug, Clone)]
pub struct ExportSettings {
    pub format: ExportFormat,
    pub output_path: String,
    pub width: u32,
    pub height: u32,
    pub frame_rate: f32,
    pub quality: u8,  // 1-100
    pub include_audio: bool,
    pub start_time: f64,
    pub end_time: f64,
}

impl ExportSettings {
    /// Create new export settings
    pub fn new(format: ExportFormat, output_path: String) -> Self {
        ExportSettings {
            format,
            output_path,
            width: 1920,
            height: 1080,
            frame_rate: 24.0,
            quality: 90,
            include_audio: true,
            start_time: 0.0,
            end_time: 0.0,
        }
    }

    /// Validate settings
    pub fn validate(&self) -> Result<()> {
        if self.width == 0 || self.height == 0 {
            return Err(EditorError::ExportFailed("Invalid resolution".to_string()));
        }

        if self.frame_rate < 1.0 || self.frame_rate > 120.0 {
            return Err(EditorError::ExportFailed("Invalid frame rate".to_string()));
        }

        if self.quality < 1 || self.quality > 100 {
            return Err(EditorError::ExportFailed("Quality must be 1-100".to_string()));
        }

        if self.start_time < 0.0 || self.end_time <= self.start_time {
            return Err(EditorError::ExportFailed("Invalid time range".to_string()));
        }

        if self.output_path.is_empty() {
            return Err(EditorError::ExportFailed("No output path specified".to_string()));
        }

        Ok(())
    }

    /// Calculate total duration
    pub fn duration(&self) -> f64 {
        self.end_time - self.start_time
    }

    /// Calculate total frames
    pub fn total_frames(&self) -> u32 {
        (self.duration() * self.frame_rate as f64) as u32
    }

    /// Calculate file size estimate (MB)
    pub fn estimated_size_mb(&self) -> f64 {
        let duration_seconds = self.duration();
        let bitrate_mbps = self.format.bitrate() as f64 / 1000.0;
        (duration_seconds * bitrate_mbps) / 8.0
    }

    /// Scale resolution maintaining aspect ratio
    pub fn scale_resolution(&mut self, scale: f32) {
        self.width = (self.width as f32 * scale) as u32;
        self.height = (self.height as f32 * scale) as u32;
    }
}

/// Export job state
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportJobState {
    Pending,
    Rendering,
    PostProcessing,
    Completed,
    Failed,
    Cancelled,
}

/// An export job
#[derive(Debug, Clone)]
pub struct ExportJob {
    pub id: u64,
    pub state: ExportJobState,
    pub settings: ExportSettings,
    pub progress: f32,  // 0.0 to 1.0
    pub frames_rendered: u32,
    pub error_message: Option<String>,
}

impl ExportJob {
    /// Create a new export job
    pub fn new(id: u64, settings: ExportSettings) -> Self {
        ExportJob {
            id,
            state: ExportJobState::Pending,
            settings,
            progress: 0.0,
            frames_rendered: 0,
            error_message: None,
        }
    }

    /// Update progress
    pub fn update_progress(&mut self, frames: u32) {
        self.frames_rendered = frames;
        self.progress = frames as f32 / self.settings.total_frames() as f32;
        self.progress = self.progress.min(1.0);
    }

    /// Mark as completed
    pub fn complete(&mut self) {
        self.state = ExportJobState::Completed;
        self.progress = 1.0;
    }

    /// Mark as failed
    pub fn fail(&mut self, error: String) {
        self.state = ExportJobState::Failed;
        self.error_message = Some(error);
    }

    /// Cancel the job
    pub fn cancel(&mut self) {
        self.state = ExportJobState::Cancelled;
    }

    /// Is job done?
    pub fn is_done(&self) -> bool {
        matches!(self.state, ExportJobState::Completed | ExportJobState::Failed | ExportJobState::Cancelled)
    }
}

/// Render queue managing multiple export jobs
pub struct RenderQueue {
    queue: VecDeque<ExportJob>,
    active_job: Option<ExportJob>,
    completed_jobs: Vec<ExportJob>,
    next_job_id: u64,
}

impl RenderQueue {
    /// Create a new render queue
    pub fn new() -> Self {
        RenderQueue {
            queue: VecDeque::new(),
            active_job: None,
            completed_jobs: Vec::new(),
            next_job_id: 1,
        }
    }

    /// Add a job to the queue
    pub fn add_job(&mut self, settings: ExportSettings) -> Result<u64> {
        settings.validate()?;

        let id = self.next_job_id;
        self.next_job_id += 1;

        let job = ExportJob::new(id, settings);
        self.queue.push_back(job);

        Ok(id)
    }

    /// Get next job to render
    pub fn get_next_job(&mut self) -> Option<ExportJob> {
        if self.active_job.is_some() {
            return None;  // Still processing
        }

        self.queue.pop_front().map(|job| {
            self.active_job = Some(job.clone());
            job
        })
    }

    /// Complete current job
    pub fn complete_job(&mut self) -> Result<()> {
        if let Some(mut job) = self.active_job.take() {
            job.complete();
            self.completed_jobs.push(job);
            Ok(())
        } else {
            Err(EditorError::ExportFailed("No active job".to_string()))
        }
    }

    /// Fail current job
    pub fn fail_job(&mut self, error: String) -> Result<()> {
        if let Some(mut job) = self.active_job.take() {
            job.fail(error);
            self.completed_jobs.push(job);
            Ok(())
        } else {
            Err(EditorError::ExportFailed("No active job".to_string()))
        }
    }

    /// Cancel a queued job
    pub fn cancel_job(&mut self, job_id: u64) -> Result<()> {
        // Try to cancel in queue
        if let Some(pos) = self.queue.iter().position(|j| j.id == job_id) {
            self.queue.remove(pos);
            return Ok(());
        }

        // Try to cancel active job
        if let Some(ref active) = self.active_job {
            if active.id == job_id {
                if let Some(mut job) = self.active_job.take() {
                    job.cancel();
                    self.completed_jobs.push(job);
                    return Ok(());
                }
            }
        }

        Err(EditorError::ExportFailed("Job not found".to_string()))
    }

    /// Update active job progress
    pub fn update_progress(&mut self, frames: u32) -> Result<()> {
        if let Some(ref mut job) = self.active_job {
            job.update_progress(frames);
            Ok(())
        } else {
            Err(EditorError::ExportFailed("No active job".to_string()))
        }
    }

    /// Get active job
    pub fn get_active_job(&self) -> Option<&ExportJob> {
        self.active_job.as_ref()
    }

    /// Get all queued jobs
    pub fn get_queued_jobs(&self) -> Vec<&ExportJob> {
        self.queue.iter().collect()
    }

    /// Get completed jobs
    pub fn get_completed_jobs(&self) -> &[ExportJob] {
        &self.completed_jobs
    }

    /// Get queue length
    pub fn queue_length(&self) -> usize {
        self.queue.len() + if self.active_job.is_some() { 1 } else { 0 }
    }

    /// Clear completed jobs
    pub fn clear_completed(&mut self) {
        self.completed_jobs.clear();
    }
}

impl Default for RenderQueue {
    fn default() -> Self {
        Self::new()
    }
}

/// Video exporter
pub struct Exporter;

impl Exporter {
    /// Start an export job
    pub fn start_export(settings: ExportSettings) -> Result<()> {
        settings.validate()?;
        // Actual export implementation would go here
        Ok(())
    }

    /// Convert frame rate
    pub fn convert_frame_rate(source_fps: f32, target_fps: f32, frame_count: u32) -> u32 {
        ((frame_count as f32) * target_fps / source_fps).round() as u32
    }

    /// Scale resolution maintaining aspect ratio
    pub fn scale_resolution(width: u32, height: u32, scale: f32) -> (u32, u32) {
        ((width as f32 * scale) as u32, (height as f32 * scale) as u32)
    }

    /// Get recommended export settings for platform
    pub fn get_platform_settings(platform: &str) -> ExportSettings {
        match platform {
            "broadcast" => {
                ExportSettings {
                    format: ExportFormat::ProRes422,
                    output_path: String::new(),
                    width: 1920,
                    height: 1080,
                    frame_rate: 23.976,
                    quality: 95,
                    include_audio: true,
                    start_time: 0.0,
                    end_time: 0.0,
                }
            }
            "web" => {
                ExportSettings {
                    format: ExportFormat::H264,
                    output_path: String::new(),
                    width: 1280,
                    height: 720,
                    frame_rate: 30.0,
                    quality: 75,
                    include_audio: true,
                    start_time: 0.0,
                    end_time: 0.0,
                }
            }
            _ => ExportSettings::new(ExportFormat::H264, String::new()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_export_format_extension() {
        assert_eq!(ExportFormat::ProRes422.extension(), "mov");
        assert_eq!(ExportFormat::H264.extension(), "mp4");
    }

    #[test]
    fn test_export_format_bitrate() {
        assert!(ExportFormat::ProRes422HQ.bitrate() > ExportFormat::ProRes422.bitrate());
        assert!(ExportFormat::ProRes422.bitrate() > ExportFormat::H264.bitrate());
    }

    #[test]
    fn test_export_format_lossless() {
        assert!(ExportFormat::ProRes422.is_lossless());
        assert!(!ExportFormat::H264.is_lossless());
    }

    #[test]
    fn test_export_settings_new() {
        let settings = ExportSettings::new(ExportFormat::H264, "output.mp4".to_string());
        assert_eq!(settings.width, 1920);
        assert_eq!(settings.height, 1080);
    }

    #[test]
    fn test_export_settings_validate() {
        let mut settings = ExportSettings::new(ExportFormat::H264, "output.mp4".to_string());
        settings.start_time = 0.0;
        settings.end_time = 10.0;

        assert!(settings.validate().is_ok());
    }

    #[test]
    fn test_export_settings_invalid_resolution() {
        let mut settings = ExportSettings::new(ExportFormat::H264, "output.mp4".to_string());
        settings.width = 0;
        settings.start_time = 0.0;
        settings.end_time = 10.0;

        assert!(settings.validate().is_err());
    }

    #[test]
    fn test_export_settings_duration() {
        let mut settings = ExportSettings::new(ExportFormat::H264, "output.mp4".to_string());
        settings.start_time = 0.0;
        settings.end_time = 10.0;

        assert_eq!(settings.duration(), 10.0);
    }

    #[test]
    fn test_export_settings_total_frames() {
        let mut settings = ExportSettings::new(ExportFormat::H264, "output.mp4".to_string());
        settings.frame_rate = 24.0;
        settings.start_time = 0.0;
        settings.end_time = 1.0;

        assert_eq!(settings.total_frames(), 24);
    }

    #[test]
    fn test_export_settings_scale_resolution() {
        let mut settings = ExportSettings::new(ExportFormat::H264, "output.mp4".to_string());
        settings.scale_resolution(0.5);

        assert_eq!(settings.width, 960);
        assert_eq!(settings.height, 540);
    }

    #[test]
    fn test_export_job_creation() {
        let settings = ExportSettings::new(ExportFormat::H264, "output.mp4".to_string());
        let job = ExportJob::new(1, settings);

        assert_eq!(job.state, ExportJobState::Pending);
        assert_eq!(job.progress, 0.0);
    }

    #[test]
    fn test_export_job_update_progress() {
        let mut settings = ExportSettings::new(ExportFormat::H264, "output.mp4".to_string());
        settings.frame_rate = 24.0;
        settings.start_time = 0.0;
        settings.end_time = 1.0;

        let mut job = ExportJob::new(1, settings);
        job.update_progress(12);

        assert!(job.progress > 0.4 && job.progress < 0.6);
    }

    #[test]
    fn test_export_job_complete() {
        let settings = ExportSettings::new(ExportFormat::H264, "output.mp4".to_string());
        let mut job = ExportJob::new(1, settings);

        job.complete();
        assert_eq!(job.state, ExportJobState::Completed);
        assert_eq!(job.progress, 1.0);
    }

    #[test]
    fn test_render_queue_add_job() {
        let mut queue = RenderQueue::new();
        let mut settings = ExportSettings::new(ExportFormat::H264, "output.mp4".to_string());
        settings.start_time = 0.0;
        settings.end_time = 10.0;

        let id = queue.add_job(settings).unwrap();
        assert_eq!(queue.queue_length(), 1);
    }

    #[test]
    fn test_render_queue_get_next_job() {
        let mut queue = RenderQueue::new();
        let mut settings = ExportSettings::new(ExportFormat::H264, "output.mp4".to_string());
        settings.start_time = 0.0;
        settings.end_time = 10.0;

        queue.add_job(settings).unwrap();
        let job = queue.get_next_job();

        assert!(job.is_some());
        assert_eq!(queue.queue_length(), 1);  // Still active
    }

    #[test]
    fn test_render_queue_complete_job() {
        let mut queue = RenderQueue::new();
        let mut settings = ExportSettings::new(ExportFormat::H264, "output.mp4".to_string());
        settings.start_time = 0.0;
        settings.end_time = 10.0;

        queue.add_job(settings).unwrap();
        queue.get_next_job();
        queue.complete_job().unwrap();

        let completed = queue.get_completed_jobs();
        assert_eq!(completed.len(), 1);
        assert_eq!(completed[0].state, ExportJobState::Completed);
    }

    #[test]
    fn test_render_queue_cancel_job() {
        let mut queue = RenderQueue::new();
        let mut settings = ExportSettings::new(ExportFormat::H264, "output.mp4".to_string());
        settings.start_time = 0.0;
        settings.end_time = 10.0;

        let id = queue.add_job(settings).unwrap();
        queue.cancel_job(id).unwrap();

        assert_eq!(queue.queue_length(), 0);
    }

    #[test]
    fn test_exporter_convert_frame_rate() {
        let result = Exporter::convert_frame_rate(24.0, 30.0, 240);
        assert_eq!(result, 300);
    }

    #[test]
    fn test_exporter_scale_resolution() {
        let (w, h) = Exporter::scale_resolution(1920, 1080, 0.5);
        assert_eq!(w, 960);
        assert_eq!(h, 540);
    }

    #[test]
    fn test_exporter_platform_settings_broadcast() {
        let settings = Exporter::get_platform_settings("broadcast");
        assert_eq!(settings.format, ExportFormat::ProRes422);
        assert!(settings.quality >= 90);
    }

    #[test]
    fn test_exporter_platform_settings_web() {
        let settings = Exporter::get_platform_settings("web");
        assert_eq!(settings.format, ExportFormat::H264);
        assert_eq!(settings.width, 1280);
    }
}
