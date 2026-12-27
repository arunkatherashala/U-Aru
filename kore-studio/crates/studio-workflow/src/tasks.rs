//! Task management: atomic units of work with state tracking and execution.

use serde::{Deserialize, Serialize};
use std::fmt;
use uuid::Uuid;

/// Unique identifier for a task.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct TaskId(pub u64);

impl fmt::Display for TaskId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "task_{}", self.0)
    }
}

/// Task execution mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TaskKind {
    /// Runs sequentially, blocks until completion.
    Synchronous,
    /// Runs asynchronously, non-blocking.
    Asynchronous,
    /// Runs in parallel with constraints.
    Parallel { max_workers: usize },
}

/// Current state of a task.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TaskState {
    /// Task is waiting for dependencies.
    Pending,
    /// Task is ready to execute.
    Ready,
    /// Task is currently executing.
    Running,
    /// Task completed successfully.
    Completed,
    /// Task failed with an error.
    Failed,
    /// Task was cancelled.
    Cancelled,
    /// Task is paused.
    Paused,
}

/// Execution status with timing information.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskStatus {
    pub id: TaskId,
    pub state: TaskState,
    pub start_time: Option<chrono::DateTime<chrono::Utc>>,
    pub end_time: Option<chrono::DateTime<chrono::Utc>>,
    pub attempts: u32,
    pub error_message: Option<String>,
}

impl TaskStatus {
    /// Create a new pending task status.
    pub fn new(id: TaskId) -> Self {
        Self {
            id,
            state: TaskState::Pending,
            start_time: None,
            end_time: None,
            attempts: 0,
            error_message: None,
        }
    }

    /// Get elapsed time if running or completed.
    pub fn elapsed(&self) -> Option<chrono::Duration> {
        match (self.start_time, self.end_time) {
            (Some(start), Some(end)) => Some(end - start),
            (Some(start), None) => Some(chrono::Utc::now() - start),
            _ => None,
        }
    }

    /// Check if task is in terminal state.
    pub fn is_terminal(&self) -> bool {
        matches!(
            self.state,
            TaskState::Completed | TaskState::Failed | TaskState::Cancelled
        )
    }
}

/// Task errors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TaskError {
    /// Task not found.
    NotFound(TaskId),
    /// Invalid task configuration.
    InvalidConfig(String),
    /// Task execution failed.
    ExecutionFailed(String),
    /// Task timed out.
    Timeout(TaskId),
    /// Task was cancelled.
    Cancelled(TaskId),
    /// Invalid state transition.
    InvalidTransition(String),
    /// Dependency not met.
    DependencyNotMet(TaskId),
    /// Resource unavailable.
    ResourceUnavailable(String),
}

impl fmt::Display for TaskError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TaskError::NotFound(id) => write!(f, "task {} not found", id),
            TaskError::InvalidConfig(msg) => write!(f, "invalid task config: {}", msg),
            TaskError::ExecutionFailed(msg) => write!(f, "execution failed: {}", msg),
            TaskError::Timeout(id) => write!(f, "task {} timed out", id),
            TaskError::Cancelled(id) => write!(f, "task {} was cancelled", id),
            TaskError::InvalidTransition(msg) => write!(f, "invalid state transition: {}", msg),
            TaskError::DependencyNotMet(id) => write!(f, "dependency not met for task {}", id),
            TaskError::ResourceUnavailable(msg) => write!(f, "resource unavailable: {}", msg),
        }
    }
}

impl std::error::Error for TaskError {}

/// A unit of work in a workflow.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Task {
    /// Unique identifier.
    pub id: TaskId,
    /// Human-readable name.
    pub name: String,
    /// Execution kind (sync/async/parallel).
    pub kind: TaskKind,
    /// Maximum retry attempts.
    pub max_retries: u32,
    /// Timeout in seconds.
    pub timeout_seconds: Option<u64>,
    /// Task-specific metadata/configuration.
    pub metadata: serde_json::Value,
    /// Input parameters.
    pub inputs: serde_json::Value,
    /// Output data.
    pub outputs: Option<serde_json::Value>,
}

impl Task {
    /// Create a new task.
    pub fn new(name: impl Into<String>, kind: TaskKind) -> Self {
        Self {
            id: TaskId(Uuid::new_v4().as_u64_pair().0),
            name: name.into(),
            kind,
            max_retries: 1,
            timeout_seconds: None,
            metadata: serde_json::json!({}),
            inputs: serde_json::json!({}),
            outputs: None,
        }
    }

    /// Set maximum retry attempts.
    pub fn with_retries(mut self, retries: u32) -> Self {
        self.max_retries = retries;
        self
    }

    /// Set timeout in seconds.
    pub fn with_timeout(mut self, seconds: u64) -> Self {
        self.timeout_seconds = Some(seconds);
        self
    }

    /// Set input data.
    pub fn with_inputs(mut self, inputs: serde_json::Value) -> Self {
        self.inputs = inputs;
        self
    }

    /// Set metadata.
    pub fn with_metadata(mut self, metadata: serde_json::Value) -> Self {
        self.metadata = metadata;
        self
    }

    /// Validate task configuration.
    pub fn validate(&self) -> Result<(), TaskError> {
        if self.name.is_empty() {
            return Err(TaskError::InvalidConfig("task name cannot be empty".to_string()));
        }
        if self.max_retries > 100 {
            return Err(TaskError::InvalidConfig(
                "max_retries cannot exceed 100".to_string(),
            ));
        }
        if let Some(timeout) = self.timeout_seconds {
            if timeout == 0 {
                return Err(TaskError::InvalidConfig(
                    "timeout must be greater than 0".to_string(),
                ));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_task_id_display() {
        let id = TaskId(42);
        assert_eq!(id.to_string(), "task_42");
    }

    #[test]
    fn test_task_kind_equality() {
        assert_eq!(TaskKind::Synchronous, TaskKind::Synchronous);
        assert_ne!(TaskKind::Synchronous, TaskKind::Asynchronous);
    }

    #[test]
    fn test_task_state_equality() {
        assert_eq!(TaskState::Pending, TaskState::Pending);
        assert_ne!(TaskState::Pending, TaskState::Running);
    }

    #[test]
    fn test_task_status_new() {
        let id = TaskId(1);
        let status = TaskStatus::new(id);
        assert_eq!(status.id, id);
        assert_eq!(status.state, TaskState::Pending);
        assert_eq!(status.attempts, 0);
        assert!(status.start_time.is_none());
        assert!(status.end_time.is_none());
    }

    #[test]
    fn test_task_status_is_terminal() {
        let mut status = TaskStatus::new(TaskId(1));
        assert!(!status.is_terminal());
        status.state = TaskState::Completed;
        assert!(status.is_terminal());
        status.state = TaskState::Failed;
        assert!(status.is_terminal());
        status.state = TaskState::Cancelled;
        assert!(status.is_terminal());
    }

    #[test]
    fn test_task_creation() {
        let task = Task::new("test_task", TaskKind::Synchronous);
        assert_eq!(task.name, "test_task");
        assert_eq!(task.kind, TaskKind::Synchronous);
        assert_eq!(task.max_retries, 1);
        assert!(task.timeout_seconds.is_none());
    }

    #[test]
    fn test_task_with_builder_methods() {
        let task = Task::new("test_task", TaskKind::Asynchronous)
            .with_retries(3)
            .with_timeout(60);

        assert_eq!(task.max_retries, 3);
        assert_eq!(task.timeout_seconds, Some(60));
    }

    #[test]
    fn test_task_validate_success() {
        let task = Task::new("valid_task", TaskKind::Synchronous);
        assert!(task.validate().is_ok());
    }

    #[test]
    fn test_task_validate_empty_name() {
        let task = Task {
            id: TaskId(1),
            name: String::new(),
            kind: TaskKind::Synchronous,
            max_retries: 1,
            timeout_seconds: None,
            metadata: serde_json::json!({}),
            inputs: serde_json::json!({}),
            outputs: None,
        };
        assert!(matches!(
            task.validate(),
            Err(TaskError::InvalidConfig(_))
        ));
    }

    #[test]
    fn test_task_validate_invalid_timeout() {
        let task = Task::new("test_task", TaskKind::Synchronous).with_timeout(0);
        assert!(matches!(
            task.validate(),
            Err(TaskError::InvalidConfig(_))
        ));
    }

    #[test]
    fn test_task_validate_max_retries_too_high() {
        let task = Task::new("test_task", TaskKind::Synchronous).with_retries(101);
        assert!(matches!(
            task.validate(),
            Err(TaskError::InvalidConfig(_))
        ));
    }

    #[test]
    fn test_task_error_display() {
        let err = TaskError::NotFound(TaskId(42));
        assert_eq!(err.to_string(), "task task_42 not found");

        let err = TaskError::InvalidConfig("bad config".to_string());
        assert_eq!(err.to_string(), "invalid task config: bad config");

        let err = TaskError::Timeout(TaskId(1));
        assert_eq!(err.to_string(), "task task_1 timed out");
    }

    #[test]
    fn test_task_serialization() {
        let task = Task::new("serialize_test", TaskKind::Synchronous).with_retries(2);
        let json = serde_json::to_string(&task).unwrap();
        let deserialized: Task = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.name, task.name);
        assert_eq!(deserialized.kind, task.kind);
        assert_eq!(deserialized.max_retries, task.max_retries);
    }

    #[test]
    fn test_task_kind_parallel() {
        let kind = TaskKind::Parallel { max_workers: 4 };
        assert_eq!(
            kind,
            TaskKind::Parallel { max_workers: 4 }
        );
    }
}
