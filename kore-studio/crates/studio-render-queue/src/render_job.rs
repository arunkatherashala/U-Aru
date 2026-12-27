//! Render Job Definition and Management
//!
//! Defines individual render jobs with frame ranges, resolution, format,
//! priority, and scheduling information. Supports comprehensive job tracking.

use std::fmt;
use std::collections::HashMap;

/// Unique identifier for render jobs
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct JobId(pub u32);

impl fmt::Display for JobId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Job({})", self.0)
    }
}

/// Render output format options
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RenderFormat {
    OpenEXR, PNG, JPEG, TGA, TIFF, ProRes, DNxHD,
}

impl fmt::Display for RenderFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OpenEXR => write!(f, "EXR"),
            Self::PNG => write!(f, "PNG"),
            Self::JPEG => write!(f, "JPEG"),
            Self::TGA => write!(f, "TGA"),
            Self::TIFF => write!(f, "TIFF"),
            Self::ProRes => write!(f, "ProRes"),
            Self::DNxHD => write!(f, "DNxHD"),
        }
    }
}

impl RenderFormat {
    pub fn supports_alpha(&self) -> bool {
        matches!(self, Self::OpenEXR | Self::PNG | Self::TGA | Self::TIFF)
    }

    pub fn supports_layers(&self) -> bool {
        matches!(self, Self::OpenEXR | Self::TIFF)
    }

    pub fn file_extension(&self) -> &'static str {
        match self {
            Self::OpenEXR => "exr",
            Self::PNG => "png",
            Self::JPEG => "jpg",
            Self::TGA => "tga",
            Self::TIFF => "tif",
            Self::ProRes => "mov",
            Self::DNxHD => "mov",
        }
    }
}

/// Frame range specification
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FrameRange {
    pub start: u32,
    pub end: u32,
    pub step: u32,
}

impl FrameRange {
    pub fn new(start: u32, end: u32) -> Result<Self, String> {
        if start > end {
            return Err("Start frame must be <= end frame".to_string());
        }
        Ok(Self { start, end, step: 1 })
    }

    pub fn with_step(start: u32, end: u32, step: u32) -> Result<Self, String> {
        if start > end {
            return Err("Start frame must be <= end frame".to_string());
        }
        if step == 0 {
            return Err("Step must be > 0".to_string());
        }
        Ok(Self { start, end, step })
    }

    pub fn frame_count(&self) -> u32 {
        if self.start > self.end { return 0; }
        ((self.end - self.start) / self.step) + 1
    }

    pub fn contains(&self, frame: u32) -> bool {
        frame >= self.start && frame <= self.end && (frame - self.start) % self.step == 0
    }

    pub fn frames(&self) -> Vec<u32> {
        let mut frames = Vec::new();
        let mut frame = self.start;
        while frame <= self.end {
            frames.push(frame);
            frame += self.step;
        }
        frames
    }
}

/// Resolution specification
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Resolution {
    pub width: u32,
    pub height: u32,
}

impl Resolution {
    pub fn new(width: u32, height: u32) -> Result<Self, String> {
        if width == 0 || height == 0 {
            return Err("Resolution must be > 0".to_string());
        }
        Ok(Self { width, height })
    }

    pub fn pixel_count(&self) -> u64 {
        (self.width as u64) * (self.height as u64)
    }

    pub fn aspect_ratio(&self) -> f32 {
        self.width as f32 / self.height as f32
    }

    pub fn hd_720p() -> Self {
        Self { width: 1280, height: 720 }
    }

    pub fn hd_1080p() -> Self {
        Self { width: 1920, height: 1080 }
    }

    pub fn uhd_4k() -> Self {
        Self { width: 3840, height: 2160 }
    }

    pub fn cinema_2k() -> Self {
        Self { width: 2048, height: 1080 }
    }

    pub fn cinema_4k() -> Self {
        Self { width: 4096, height: 2160 }
    }
}

impl fmt::Display for Resolution {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}x{}", self.width, self.height)
    }
}

/// Job priority level
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Priority {
    Low = 0, Normal = 1, High = 2, Critical = 3,
}

impl fmt::Display for Priority {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Low => write!(f, "Low"),
            Self::Normal => write!(f, "Normal"),
            Self::High => write!(f, "High"),
            Self::Critical => write!(f, "Critical"),
        }
    }
}

/// Job execution status
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum JobStatus {
    Created, Queued, Running, Paused, Completed, Failed, Cancelled,
}

impl fmt::Display for JobStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Created => write!(f, "Created"),
            Self::Queued => write!(f, "Queued"),
            Self::Running => write!(f, "Running"),
            Self::Paused => write!(f, "Paused"),
            Self::Completed => write!(f, "Completed"),
            Self::Failed => write!(f, "Failed"),
            Self::Cancelled => write!(f, "Cancelled"),
        }
    }
}

/// Individual render job definition
#[derive(Debug, Clone)]
pub struct RenderJob {
    pub id: JobId,
    pub name: String,
    pub frame_range: FrameRange,
    pub resolution: Resolution,
    pub format: RenderFormat,
    pub priority: Priority,
    pub status: JobStatus,
    pub output_dir: String,
    pub scene_file: String,
    pub render_options: HashMap<String, String>,
    pub frames_completed: u32,
    pub current_frame: Option<u32>,
    pub error_message: Option<String>,
}

impl RenderJob {
    pub fn new(id: JobId, name: String, frame_range: FrameRange, resolution: Resolution,
        format: RenderFormat, priority: Priority, output_dir: String, scene_file: String) -> Self {
        Self {
            id, name, frame_range, resolution, format, priority, status: JobStatus::Created,
            output_dir, scene_file, render_options: HashMap::new(), frames_completed: 0,
            current_frame: None, error_message: None,
        }
    }

    pub fn total_frames(&self) -> u32 { self.frame_range.frame_count() }
    pub fn frames_remaining(&self) -> u32 { self.total_frames().saturating_sub(self.frames_completed) }
    pub fn progress(&self) -> f32 {
        let total = self.total_frames();
        if total == 0 { 1.0 } else { (self.frames_completed as f32) / (total as f32) }
    }
    pub fn estimated_time_remaining(&self, avg_frame_time_seconds: f32) -> f32 {
        self.frames_remaining() as f32 * avg_frame_time_seconds
    }

    pub fn set_option(&mut self, key: String, value: String) {
        self.render_options.insert(key, value);
    }

    pub fn get_option(&self, key: &str) -> Option<&String> {
        self.render_options.get(key)
    }

    pub fn start_frame(&mut self, frame: u32) -> Result<(), String> {
        if !self.frame_range.contains(frame) {
            return Err(format!("Frame {} not in range", frame));
        }
        self.current_frame = Some(frame);
        self.status = JobStatus::Running;
        Ok(())
    }

    pub fn complete_frame(&mut self) -> Result<(), String> {
        if self.current_frame.is_none() {
            return Err("No frame is currently running".to_string());
        }
        self.frames_completed += 1;
        self.current_frame = None;
        Ok(())
    }

    pub fn pause(&mut self) { self.status = JobStatus::Paused; }
    pub fn resume(&mut self) { if self.status == JobStatus::Paused { self.status = JobStatus::Running; } }
    pub fn fail(&mut self, error: String) { self.status = JobStatus::Failed; self.error_message = Some(error); }
    pub fn cancel(&mut self) { self.status = JobStatus::Cancelled; }
    pub fn complete(&mut self) { self.status = JobStatus::Completed; self.current_frame = None; }

    pub fn estimated_data_size(&self) -> u64 {
        let frame_count = self.total_frames() as u64;
        let pixel_count = self.resolution.pixel_count();
        match self.format {
            RenderFormat::OpenEXR => pixel_count * 16 * frame_count,
            RenderFormat::PNG => pixel_count * 3 * frame_count,
            RenderFormat::JPEG => pixel_count / 4 * frame_count,
            RenderFormat::TGA => pixel_count * 4 * frame_count,
            RenderFormat::TIFF => pixel_count * 4 * frame_count,
            RenderFormat::ProRes => pixel_count * 2 * frame_count,
            RenderFormat::DNxHD => pixel_count * 2 * frame_count,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_job_id() {
        assert_ne!(JobId(1), JobId(2));
        assert!(JobId(1) < JobId(2));
    }

    #[test]
    fn test_render_format() {
        assert!(RenderFormat::OpenEXR.supports_alpha());
        assert!(RenderFormat::OpenEXR.supports_layers());
        assert!(!RenderFormat::JPEG.supports_alpha());
        assert_eq!(RenderFormat::PNG.file_extension(), "png");
    }

    #[test]
    fn test_frame_range_valid() {
        let range = FrameRange::new(1, 100).unwrap();
        assert_eq!(range.frame_count(), 100);
        assert!(range.contains(50));
        assert!(!range.contains(101));
    }

    #[test]
    fn test_frame_range_invalid() { assert!(FrameRange::new(100, 1).is_err()); }

    #[test]
    fn test_frame_range_with_step() {
        let range = FrameRange::with_step(1, 100, 5).unwrap();
        assert_eq!(range.frame_count(), 20);
        assert!(range.contains(1));
        assert!(range.contains(6));
        assert!(!range.contains(2));
    }

    #[test]
    fn test_frame_range_frames() {
        let range = FrameRange::new(1, 5).unwrap();
        assert_eq!(range.frames(), vec![1, 2, 3, 4, 5]);
    }

    #[test]
    fn test_resolution_valid() {
        let res = Resolution::new(1920, 1080).unwrap();
        assert_eq!(res.width, 1920);
    }

    #[test]
    fn test_resolution_invalid() {
        assert!(Resolution::new(0, 1080).is_err());
        assert!(Resolution::new(1920, 0).is_err());
    }

    #[test]
    fn test_resolution_presets() {
        assert_eq!(Resolution::hd_1080p().width, 1920);
        assert_eq!(Resolution::uhd_4k().width, 3840);
    }

    #[test]
    fn test_resolution_aspect_ratio() {
        let res = Resolution::new(1920, 1080).unwrap();
        assert!((res.aspect_ratio() - 16.0/9.0).abs() < 0.01);
    }

    #[test]
    fn test_resolution_pixel_count() {
        let res = Resolution::new(100, 50).unwrap();
        assert_eq!(res.pixel_count(), 5000);
    }

    #[test]
    fn test_priority_ordering() {
        assert!(Priority::Low < Priority::Normal);
        assert!(Priority::Normal < Priority::High);
        assert!(Priority::High < Priority::Critical);
    }

    #[test]
    fn test_render_job_creation() {
        let job = RenderJob::new(JobId(1), "test".to_string(), FrameRange::new(1, 100).unwrap(),
            Resolution::hd_1080p(), RenderFormat::PNG, Priority::Normal, "/out".to_string(), "/scene".to_string());
        assert_eq!(job.id, JobId(1));
        assert_eq!(job.status, JobStatus::Created);
        assert_eq!(job.total_frames(), 100);
    }

    #[test]
    fn test_render_job_progress() {
        let mut job = RenderJob::new(JobId(1), "test".to_string(), FrameRange::new(1, 10).unwrap(),
            Resolution::hd_1080p(), RenderFormat::PNG, Priority::Normal, "/out".to_string(), "/scene".to_string());
        assert_eq!(job.progress(), 0.0);
        job.frames_completed = 5;
        assert_eq!(job.progress(), 0.5);
    }

    #[test]
    fn test_render_job_frame_ops() {
        let mut job = RenderJob::new(JobId(1), "test".to_string(), FrameRange::new(1, 10).unwrap(),
            Resolution::hd_1080p(), RenderFormat::PNG, Priority::Normal, "/out".to_string(), "/scene".to_string());
        assert!(job.start_frame(1).is_ok());
        assert_eq!(job.status, JobStatus::Running);
        assert!(job.complete_frame().is_ok());
        assert_eq!(job.frames_completed, 1);
    }

    #[test]
    fn test_render_job_invalid_frame() {
        let mut job = RenderJob::new(JobId(1), "test".to_string(), FrameRange::new(1, 10).unwrap(),
            Resolution::hd_1080p(), RenderFormat::PNG, Priority::Normal, "/out".to_string(), "/scene".to_string());
        assert!(job.start_frame(100).is_err());
    }

    #[test]
    fn test_render_job_pause_resume() {
        let mut job = RenderJob::new(JobId(1), "test".to_string(), FrameRange::new(1, 10).unwrap(),
            Resolution::hd_1080p(), RenderFormat::PNG, Priority::Normal, "/out".to_string(), "/scene".to_string());
        job.status = JobStatus::Running;
        job.pause();
        assert_eq!(job.status, JobStatus::Paused);
        job.resume();
        assert_eq!(job.status, JobStatus::Running);
    }

    #[test]
    fn test_render_job_fail() {
        let mut job = RenderJob::new(JobId(1), "test".to_string(), FrameRange::new(1, 10).unwrap(),
            Resolution::hd_1080p(), RenderFormat::PNG, Priority::Normal, "/out".to_string(), "/scene".to_string());
        job.fail("Error".to_string());
        assert_eq!(job.status, JobStatus::Failed);
        assert_eq!(job.error_message, Some("Error".to_string()));
    }

    #[test]
    fn test_render_job_options() {
        let mut job = RenderJob::new(JobId(1), "test".to_string(), FrameRange::new(1, 10).unwrap(),
            Resolution::hd_1080p(), RenderFormat::PNG, Priority::Normal, "/out".to_string(), "/scene".to_string());
        job.set_option("samples".to_string(), "256".to_string());
        assert_eq!(job.get_option("samples"), Some(&"256".to_string()));
    }

    #[test]
    fn test_render_job_data_size() {
        let job_exr = RenderJob::new(JobId(1), "test".to_string(), FrameRange::new(1, 10).unwrap(),
            Resolution::new(100, 100).unwrap(), RenderFormat::OpenEXR, Priority::Normal, "/out".to_string(), "/scene".to_string());
        let job_png = RenderJob::new(JobId(2), "test".to_string(), FrameRange::new(1, 10).unwrap(),
            Resolution::new(100, 100).unwrap(), RenderFormat::PNG, Priority::Normal, "/out".to_string(), "/scene".to_string());
        assert!(job_exr.estimated_data_size() > job_png.estimated_data_size());
    }

    #[test]
    fn test_render_job_complete() {
        let mut job = RenderJob::new(JobId(1), "test".to_string(), FrameRange::new(1, 10).unwrap(),
            Resolution::hd_1080p(), RenderFormat::PNG, Priority::Normal, "/out".to_string(), "/scene".to_string());
        job.status = JobStatus::Running;
        job.current_frame = Some(1);
        job.complete();
        assert_eq!(job.status, JobStatus::Completed);
        assert_eq!(job.current_frame, None);
    }

    #[test]
    fn test_render_job_estimated_time() {
        let mut job = RenderJob::new(JobId(1), "test".to_string(), FrameRange::new(1, 10).unwrap(),
            Resolution::hd_1080p(), RenderFormat::PNG, Priority::Normal, "/out".to_string(), "/scene".to_string());
        job.frames_completed = 2;
        assert_eq!(job.estimated_time_remaining(2.0), 16.0);
    }

    #[test]
    fn test_render_job_cancel() {
        let mut job = RenderJob::new(JobId(1), "test".to_string(), FrameRange::new(1, 10).unwrap(),
            Resolution::hd_1080p(), RenderFormat::PNG, Priority::Normal, "/out".to_string(), "/scene".to_string());
        job.cancel();
        assert_eq!(job.status, JobStatus::Cancelled);
    }

    #[test]
    fn test_render_job_clone() {
        let job1 = RenderJob::new(JobId(1), "test".to_string(), FrameRange::new(1, 10).unwrap(),
            Resolution::hd_1080p(), RenderFormat::PNG, Priority::Normal, "/out".to_string(), "/scene".to_string());
        let job2 = job1.clone();
        assert_eq!(job1.id, job2.id);
    }
}
