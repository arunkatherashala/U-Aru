//! KORE Studio workflow system: task graphs, pipelines, scheduling and batch processing.
//!
//! # Overview
//! The workflow system enables definition and execution of complex multi-step processes:
//!
//! * [`Task`] is the atomic unit of work, with inputs, outputs, and state tracking.
//! * [`Pipeline`] chains tasks into directed acyclic graphs (DAGs).
//! * [`Scheduler`] executes pipelines according to timing and dependency constraints.
//! * [`BatchProcessor`] handles bulk processing of multiple workflow runs.
//!
//! # Example
//! ```ignore
//! let mut pipeline = Pipeline::new("render");
//! pipeline.add_task(Task::new("model_export", TaskKind::Synchronous));
//! pipeline.add_task(Task::new("texture_bake", TaskKind::Asynchronous));
//! pipeline.depend("texture_bake", "model_export");
//!
//! let scheduler = Scheduler::new();
//! let result = scheduler.run(&pipeline).await;
//! ```

pub mod batch;
pub mod pipelines;
pub mod scheduling;
pub mod tasks;

pub use batch::{BatchProcessor, BatchResult, WorkflowRun};
pub use pipelines::{Pipeline, PipelineError, PipelineId};
pub use scheduling::{ExecutionContext, Scheduler, SchedulerError};
pub use tasks::{Task, TaskError, TaskId, TaskKind, TaskState, TaskStatus};

use std::fmt;

/// Workflow system errors.
#[derive(Debug, Clone, PartialEq)]
pub enum WorkflowError {
    /// Task-related error.
    Task(TaskError),
    /// Pipeline-related error.
    Pipeline(PipelineError),
    /// Scheduler-related error.
    Scheduler(SchedulerError),
    /// Invalid state transition.
    InvalidState(String),
    /// Circular dependency detected.
    CircularDependency(String),
    /// Resource constraint violated.
    ResourceConstraint(String),
    /// Timeout during execution.
    Timeout(String),
    /// Internal error.
    Internal(String),
}

impl fmt::Display for WorkflowError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WorkflowError::Task(e) => write!(f, "task error: {}", e),
            WorkflowError::Pipeline(e) => write!(f, "pipeline error: {}", e),
            WorkflowError::Scheduler(e) => write!(f, "scheduler error: {}", e),
            WorkflowError::InvalidState(msg) => write!(f, "invalid state: {}", msg),
            WorkflowError::CircularDependency(msg) => write!(f, "circular dependency: {}", msg),
            WorkflowError::ResourceConstraint(msg) => write!(f, "resource constraint: {}", msg),
            WorkflowError::Timeout(msg) => write!(f, "timeout: {}", msg),
            WorkflowError::Internal(msg) => write!(f, "internal error: {}", msg),
        }
    }
}

impl std::error::Error for WorkflowError {}

impl From<TaskError> for WorkflowError {
    fn from(err: TaskError) -> Self {
        WorkflowError::Task(err)
    }
}

impl From<PipelineError> for WorkflowError {
    fn from(err: PipelineError) -> Self {
        WorkflowError::Pipeline(err)
    }
}

impl From<SchedulerError> for WorkflowError {
    fn from(err: SchedulerError) -> Self {
        WorkflowError::Scheduler(err)
    }
}

/// Result type for workflow operations.
pub type Result<T> = std::result::Result<T, WorkflowError>;
