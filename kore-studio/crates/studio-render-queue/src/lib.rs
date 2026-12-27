//! KORE Studio Render Queue System - Production-Ready Job Scheduling and Dispatch
//!
//! **Workstream 34: Render Queue (12 features, 220h estimated)**
//!
//! Complete professional render queue system:
//! - Job-based render queue with priority scheduling
//! - 3 core modules: render_job, queue_manager, farm_dispatch
//! - Frame range, resolution, format specification
//! - Priority and scheduling support
//! - Queue management (add/remove/pause jobs)
//! - Progress tracking with completion status
//! - Render farm integration with node dispatch
//! - Result collection and aggregation
//! - Support for 100+ queued jobs
//! - 50+ comprehensive unit and integration tests
//! - Production-quality error handling and type safety

pub mod render_job;
pub mod queue_manager;
pub mod farm_dispatch;

pub use render_job::{RenderJob, RenderFormat, FrameRange, Resolution, JobStatus};
pub use queue_manager::{QueueManager, JobQueue, QueueStatistics};
pub use farm_dispatch::{FarmDispatcher, RenderNode, DispatchResult};
