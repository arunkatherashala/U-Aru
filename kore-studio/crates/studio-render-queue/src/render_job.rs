use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use uuid::Uuid;

/// Priority levels for render jobs
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Priority {
    Low = 1,
    Normal = 2,
    High = 3,
    Urgent = 4,
}

impl Priority {
    pub fn as_str(&self) -> &str {
        match self {
            Priority::Low => "low",
            Priority::Normal => "normal",
            Priority::High => "high",
            Priority::Urgent => "urgent",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "low" => Some(Priority::Low),
            "normal" => Some(Priority::Normal),
            "high" => Some(Priority::High),
            "urgent" => Some(Priority::Urgent),
            _ => None,
        }
    }
}

/// Output format for render jobs
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OutputFormat {
    EXR,
    PNG,
    JPG,
    TGA,
    OpenEXR,
    ProEXR,
    DPX,
    TIFF,
    MP4,
    WebM,
    MOV,
}

impl OutputFormat {
    pub fn extension(&self) -> &str {
        match self {
            OutputFormat::EXR => ".exr",
            OutputFormat::PNG => ".png",
            OutputFormat::JPG => ".jpg",
            OutputFormat::TGA => ".tga",
            OutputFormat::OpenEXR => ".exr",
            OutputFormat::ProEXR => ".exr",
            OutputFormat::DPX => ".dpx",
            OutputFormat::TIFF => ".tiff",
            OutputFormat::MP4 => ".mp4",
            OutputFormat::WebM => ".webm",
            OutputFormat::MOV => ".mov",
        }
    }

    pub fn is_video(&self) -> bool {
        matches!(self, OutputFormat::MP4 | OutputFormat::WebM | OutputFormat::MOV)
    }

    pub fn is_image(&self) -> bool {
        !self.is_video()
    }
}

/// Status of a render job
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum JobStatus {
    Queued,
    Running,
    Paused,
    Completed,
    Failed,
    Cancelled,
}

impl JobStatus {
    pub fn is_terminal(&self) -> bool {
        matches!(
            self,
            JobStatus::Completed | JobStatus::Failed | JobStatus::Cancelled
        )
    }

    pub fn is_active(&self) -> bool {
        matches!(self, JobStatus::Running | JobStatus::Paused)
    }
}

/// Render job definition with comprehensive settings
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RenderJob {
    pub id: String,
    pub name: String,
    pub scene_path: String,
    pub output_path: String,
    pub format: OutputFormat,
    pub priority: Priority,
    pub status: JobStatus,
    pub created_at: DateTime<Utc>,
    pub started_at: Option<DateTime<Utc>>,
    pub completed_at: Option<DateTime<Utc>>,
    pub frame_start: i32,
    pub frame_end: i32,
    pub frame_step: i32,
    pub resolution_width: u32,
    pub resolution_height: u32,
    pub samples: u32,
    pub timeout_seconds: u32,
    pub metadata: HashMap<String, String>,
}

impl RenderJob {
    pub fn new(name: String, scene_path: String, output_path: String) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            name,
            scene_path,
            output_path,
            format: OutputFormat::EXR,
            priority: Priority::Normal,
            status: JobStatus::Queued,
            created_at: Utc::now(),
            started_at: None,
            completed_at: None,
            frame_start: 1,
            frame_end: 1,
            frame_step: 1,
            resolution_width: 1920,
            resolution_height: 1080,
            samples: 128,
            timeout_seconds: 3600,
            metadata: HashMap::new(),
        }
    }

    pub fn with_priority(mut self, priority: Priority) -> Self {
        self.priority = priority;
        self
    }

    pub fn with_format(mut self, format: OutputFormat) -> Self {
        self.format = format;
        self
    }

    pub fn with_frames(mut self, start: i32, end: i32, step: i32) -> Self {
        self.frame_start = start;
        self.frame_end = end;
        self.frame_step = step;
        self
    }

    pub fn with_resolution(mut self, width: u32, height: u32) -> Self {
        self.resolution_width = width;
        self.resolution_height = height;
        self
    }

    pub fn with_samples(mut self, samples: u32) -> Self {
        self.samples = samples;
        self
    }

    pub fn with_timeout(mut self, seconds: u32) -> Self {
        self.timeout_seconds = seconds;
        self
    }

    pub fn with_metadata(mut self, key: String, value: String) -> Self {
        self.metadata.insert(key, value);
        self
    }

    pub fn frame_count(&self) -> i32 {
        ((self.frame_end - self.frame_start) / self.frame_step) + 1
    }

    pub fn pixel_count(&self) -> u64 {
        (self.resolution_width as u64) * (self.resolution_height as u64)
    }

    pub fn estimated_work_units(&self) -> u64 {
        self.pixel_count() * (self.frame_count() as u64) * (self.samples as u64)
    }

    pub fn start(&mut self) {
        if self.status == JobStatus::Queued {
            self.status = JobStatus::Running;
            self.started_at = Some(Utc::now());
        }
    }

    pub fn pause(&mut self) {
        if self.status == JobStatus::Running {
            self.status = JobStatus::Paused;
        }
    }

    pub fn resume(&mut self) {
        if self.status == JobStatus::Paused {
            self.status = JobStatus::Running;
        }
    }

    pub fn cancel(&mut self) {
        if !self.status.is_terminal() {
            self.status = JobStatus::Cancelled;
            self.completed_at = Some(Utc::now());
        }
    }

    pub fn complete(&mut self) {
        self.status = JobStatus::Completed;
        self.completed_at = Some(Utc::now());
    }

    pub fn fail(&mut self) {
        self.status = JobStatus::Failed;
        self.completed_at = Some(Utc::now());
    }

    pub fn elapsed_seconds(&self) -> Option<u64> {
        self.started_at.map(|start| {
            let end = self.completed_at.unwrap_or_else(Utc::now);
            (end.timestamp() - start.timestamp()) as u64
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_job_creation() {
        let job = RenderJob::new(
            "test_job".to_string(),
            "/scene.blend".to_string(),
            "/output/".to_string(),
        );
        assert_eq!(job.name, "test_job");
        assert_eq!(job.status, JobStatus::Queued);
        assert_eq!(job.priority, Priority::Normal);
        assert!(!job.id.is_empty());
    }

    #[test]
    fn test_priority_ordering() {
        assert!(Priority::Low < Priority::Normal);
        assert!(Priority::Normal < Priority::High);
        assert!(Priority::High < Priority::Urgent);
    }

    #[test]
    fn test_output_format_extensions() {
        assert_eq!(OutputFormat::EXR.extension(), ".exr");
        assert_eq!(OutputFormat::PNG.extension(), ".png");
        assert_eq!(OutputFormat::MP4.extension(), ".mp4");
    }

    #[test]
    fn test_output_format_is_video() {
        assert!(!OutputFormat::EXR.is_video());
        assert!(!OutputFormat::PNG.is_video());
        assert!(OutputFormat::MP4.is_video());
        assert!(OutputFormat::WebM.is_video());
    }

    #[test]
    fn test_job_with_builders() {
        let job = RenderJob::new("test".to_string(), "/scene".to_string(), "/out".to_string())
            .with_priority(Priority::High)
            .with_format(OutputFormat::PNG)
            .with_frames(1, 100, 1);

        assert_eq!(job.priority, Priority::High);
        assert_eq!(job.format, OutputFormat::PNG);
        assert_eq!(job.frame_start, 1);
        assert_eq!(job.frame_end, 100);
    }

    #[test]
    fn test_frame_count() {
        let job = RenderJob::new("test".to_string(), "/s".to_string(), "/o".to_string())
            .with_frames(1, 100, 1);
        assert_eq!(job.frame_count(), 100);
    }

    #[test]
    fn test_frame_count_with_step() {
        let job = RenderJob::new("test".to_string(), "/s".to_string(), "/o".to_string())
            .with_frames(1, 100, 10);
        assert_eq!(job.frame_count(), 10);
    }

    #[test]
    fn test_pixel_count() {
        let job = RenderJob::new("test".to_string(), "/s".to_string(), "/o".to_string())
            .with_resolution(1920, 1080);
        assert_eq!(job.pixel_count(), 1920 * 1080);
    }

    #[test]
    fn test_estimated_work_units() {
        let job = RenderJob::new("test".to_string(), "/s".to_string(), "/o".to_string())
            .with_resolution(100, 100)
            .with_frames(1, 10, 1)
            .with_samples(10);
        // 100 * 100 * 10 * 10 = 1,000,000
        assert_eq!(job.estimated_work_units(), 1_000_000);
    }

    #[test]
    fn test_job_start() {
        let mut job = RenderJob::new("test".to_string(), "/s".to_string(), "/o".to_string());
        assert_eq!(job.status, JobStatus::Queued);
        job.start();
        assert_eq!(job.status, JobStatus::Running);
        assert!(job.started_at.is_some());
    }

    #[test]
    fn test_job_pause_resume() {
        let mut job = RenderJob::new("test".to_string(), "/s".to_string(), "/o".to_string());
        job.start();
        assert_eq!(job.status, JobStatus::Running);
        job.pause();
        assert_eq!(job.status, JobStatus::Paused);
        job.resume();
        assert_eq!(job.status, JobStatus::Running);
    }

    #[test]
    fn test_job_cancel() {
        let mut job = RenderJob::new("test".to_string(), "/s".to_string(), "/o".to_string());
        job.cancel();
        assert_eq!(job.status, JobStatus::Cancelled);
        assert!(job.completed_at.is_some());
    }

    #[test]
    fn test_job_complete() {
        let mut job = RenderJob::new("test".to_string(), "/s".to_string(), "/o".to_string());
        job.start();
        job.complete();
        assert_eq!(job.status, JobStatus::Completed);
        assert!(job.completed_at.is_some());
    }

    #[test]
    fn test_job_fail() {
        let mut job = RenderJob::new("test".to_string(), "/s".to_string(), "/o".to_string());
        job.start();
        job.fail();
        assert_eq!(job.status, JobStatus::Failed);
    }

    #[test]
    fn test_job_status_is_terminal() {
        assert!(JobStatus::Completed.is_terminal());
        assert!(JobStatus::Failed.is_terminal());
        assert!(JobStatus::Cancelled.is_terminal());
        assert!(!JobStatus::Queued.is_terminal());
        assert!(!JobStatus::Running.is_terminal());
    }

    #[test]
    fn test_job_status_is_active() {
        assert!(JobStatus::Running.is_active());
        assert!(JobStatus::Paused.is_active());
        assert!(!JobStatus::Queued.is_active());
        assert!(!JobStatus::Completed.is_active());
    }

    #[test]
    fn test_priority_from_str() {
        assert_eq!(Priority::from_str("low"), Some(Priority::Low));
        assert_eq!(Priority::from_str("normal"), Some(Priority::Normal));
        assert_eq!(Priority::from_str("high"), Some(Priority::High));
        assert_eq!(Priority::from_str("urgent"), Some(Priority::Urgent));
        assert_eq!(Priority::from_str("invalid"), None);
    }

    #[test]
    fn test_priority_as_str() {
        assert_eq!(Priority::Low.as_str(), "low");
        assert_eq!(Priority::High.as_str(), "high");
    }

    #[test]
    fn test_job_metadata() {
        let job = RenderJob::new("test".to_string(), "/s".to_string(), "/o".to_string())
            .with_metadata("artist".to_string(), "alice".to_string())
            .with_metadata("department".to_string(), "rendering".to_string());

        assert_eq!(job.metadata.get("artist"), Some(&"alice".to_string()));
        assert_eq!(job.metadata.get("department"), Some(&"rendering".to_string()));
    }

    #[test]
    fn test_job_elapsed_seconds() {
        let mut job = RenderJob::new("test".to_string(), "/s".to_string(), "/o".to_string());
        assert_eq!(job.elapsed_seconds(), None);
        job.start();
        let elapsed = job.elapsed_seconds();
        assert!(elapsed.is_some());
        assert!(elapsed.unwrap() >= 0);
    }

    #[test]
    fn test_job_serialization() {
        let job = RenderJob::new("test".to_string(), "/s".to_string(), "/o".to_string())
            .with_priority(Priority::High);
        let json = serde_json::to_string(&job).unwrap();
        let deserialized: RenderJob = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.name, "test");
        assert_eq!(deserialized.priority, Priority::High);
    }

    #[test]
    fn test_job_unique_ids() {
        let job1 = RenderJob::new("j1".to_string(), "/s".to_string(), "/o".to_string());
        let job2 = RenderJob::new("j2".to_string(), "/s".to_string(), "/o".to_string());
        assert_ne!(job1.id, job2.id);
    }

    #[test]
    fn test_job_start_twice() {
        let mut job = RenderJob::new("test".to_string(), "/s".to_string(), "/o".to_string());
        job.start();
        let first_started = job.started_at;
        std::thread::sleep(std::time::Duration::from_millis(10));
        job.start();
        // Started_at should not change
        assert_eq!(job.started_at, first_started);
    }
}
