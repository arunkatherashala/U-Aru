//! Scheduling and execution: running pipelines according to timing and dependencies.

use crate::pipelines::Pipeline;
use crate::tasks::{TaskId, TaskState, TaskStatus};
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;
use uuid::Uuid;

/// Unique execution context identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ExecutionId(pub u64);

impl fmt::Display for ExecutionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "exec_{}", self.0)
    }
}

/// Scheduler errors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SchedulerError {
    /// Execution not found.
    ExecutionNotFound(ExecutionId),
    /// Task not ready to execute.
    TaskNotReady(TaskId),
    /// No executable tasks (all waiting or completed).
    NoExecutableTasks,
    /// Scheduler internal error.
    InternalError(String),
    /// Max retries exceeded.
    MaxRetriesExceeded(TaskId),
}

impl fmt::Display for SchedulerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SchedulerError::ExecutionNotFound(id) => write!(f, "execution {} not found", id),
            SchedulerError::TaskNotReady(id) => write!(f, "task {} is not ready", id),
            SchedulerError::NoExecutableTasks => write!(f, "no executable tasks available"),
            SchedulerError::InternalError(msg) => write!(f, "scheduler error: {}", msg),
            SchedulerError::MaxRetriesExceeded(id) => {
                write!(f, "task {} exceeded max retries", id)
            }
        }
    }
}

impl std::error::Error for SchedulerError {}

/// Execution context for running a pipeline.
#[derive(Debug, Clone)]
pub struct ExecutionContext {
    /// Execution identifier.
    pub id: ExecutionId,
    /// Task execution statuses.
    statuses: Arc<RwLock<HashMap<TaskId, TaskStatus>>>,
}

impl ExecutionContext {
    /// Create a new execution context.
    pub fn new() -> Self {
        Self {
            id: ExecutionId(Uuid::new_v4().as_u64_pair().0),
            statuses: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Initialize task statuses from pipeline.
    pub fn initialize(&self, pipeline: &Pipeline) -> Result<(), SchedulerError> {
        let mut statuses = self.statuses.write();
        for task in pipeline.tasks() {
            statuses.insert(task.id, TaskStatus::new(task.id));
        }
        Ok(())
    }

    /// Get task status.
    pub fn get_status(&self, task_id: TaskId) -> Option<TaskStatus> {
        self.statuses.read().get(&task_id).cloned()
    }

    /// Update task status.
    pub fn set_status(&self, task_id: TaskId, status: TaskStatus) -> Result<(), SchedulerError> {
        self.statuses.write().insert(task_id, status);
        Ok(())
    }

    /// Check if a task is ready to execute.
    pub fn is_ready(
        &self,
        task_id: TaskId,
        dependencies: &[TaskId],
    ) -> bool {
        let statuses = self.statuses.read();

        // Check if task is pending
        if let Some(status) = statuses.get(&task_id) {
            if status.state != TaskState::Pending {
                return false;
            }
        } else {
            return false;
        }

        // All dependencies must be completed
        dependencies.iter().all(|dep_id| {
            statuses
                .get(dep_id)
                .map(|s| s.state == TaskState::Completed)
                .unwrap_or(false)
        })
    }

    /// Get all task statuses.
    pub fn all_statuses(&self) -> HashMap<TaskId, TaskStatus> {
        self.statuses.read().clone()
    }

    /// Check if execution is complete.
    pub fn is_complete(&self) -> bool {
        let statuses = self.statuses.read();
        !statuses.is_empty()
            && statuses
                .values()
                .all(|s| s.is_terminal())
    }

    /// Check if execution succeeded.
    pub fn succeeded(&self) -> bool {
        let statuses = self.statuses.read();
        !statuses.is_empty()
            && statuses
                .values()
                .all(|s| s.state == TaskState::Completed)
    }

    /// Get summary statistics.
    pub fn summary(&self) -> ExecutionSummary {
        let statuses = self.statuses.read();
        let total = statuses.len();
        let completed = statuses
            .values()
            .filter(|s| s.state == TaskState::Completed)
            .count();
        let failed = statuses
            .values()
            .filter(|s| s.state == TaskState::Failed)
            .count();
        let running = statuses
            .values()
            .filter(|s| s.state == TaskState::Running)
            .count();

        ExecutionSummary {
            total,
            completed,
            failed,
            running,
            pending: total - completed - failed - running,
        }
    }
}

impl Default for ExecutionContext {
    fn default() -> Self {
        Self::new()
    }
}

/// Execution summary statistics.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionSummary {
    pub total: usize,
    pub completed: usize,
    pub failed: usize,
    pub running: usize,
    pub pending: usize,
}

/// Pipeline scheduler for execution.
pub struct Scheduler {
    // Can be extended with configuration, thread pools, etc.
}

impl Scheduler {
    /// Create a new scheduler.
    pub fn new() -> Self {
        Self {}
    }

    /// Run a pipeline synchronously.
    pub async fn run(&self, pipeline: &Pipeline) -> Result<ExecutionContext, SchedulerError> {
        pipeline
            .validate()
            .map_err(|e| SchedulerError::InternalError(e.to_string()))?;

        let context = ExecutionContext::new();
        context.initialize(pipeline).map_err(|e| {
            SchedulerError::InternalError(format!("failed to initialize context: {}", e))
        })?;

        let sorted = pipeline
            .topological_sort()
            .map_err(|e| SchedulerError::InternalError(e.to_string()))?;

        for task_id in sorted {
            let task = pipeline.get_task(task_id).map_err(|e| {
                SchedulerError::InternalError(format!("task lookup failed: {}", e))
            })?;

            let deps = pipeline.get_dependencies(task_id).map_err(|e| {
                SchedulerError::InternalError(format!("dependency lookup failed: {}", e))
            })?;

            if !context.is_ready(task_id, &deps.into_iter().collect::<Vec<_>>()) {
                return Err(SchedulerError::TaskNotReady(task_id));
            }

            // Update task status to running
            let mut status = context.get_status(task_id).unwrap();
            status.state = TaskState::Running;
            status.start_time = Some(chrono::Utc::now());
            context.set_status(task_id, status.clone())?;

            // Execute task (simulate execution)
            self.execute_task(&context, task).await?;

            // Update task status to completed
            status.state = TaskState::Completed;
            status.end_time = Some(chrono::Utc::now());
            context.set_status(task_id, status)?;
        }

        Ok(context)
    }

    /// Execute a single task.
    async fn execute_task(
        &self,
        _context: &ExecutionContext,
        task: &crate::tasks::Task,
    ) -> Result<(), SchedulerError> {
        // Simulate task execution
        if let Some(timeout) = task.timeout_seconds {
            let duration = std::time::Duration::from_secs(timeout);
            tokio::time::sleep(duration).await;
        } else {
            tokio::time::sleep(std::time::Duration::from_millis(1)).await;
        }
        Ok(())
    }
}

impl Default for Scheduler {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tasks::{Task, TaskKind};

    #[test]
    fn test_execution_id_display() {
        let id = ExecutionId(456);
        assert_eq!(id.to_string(), "exec_456");
    }

    #[test]
    fn test_execution_context_creation() {
        let context = ExecutionContext::new();
        assert!(!context.is_complete());
    }

    #[test]
    fn test_execution_context_initialize() {
        let context = ExecutionContext::new();
        let mut pipeline = Pipeline::new("test");
        let task = Task::new("task1", TaskKind::Synchronous);
        let task_id = task.id;

        pipeline.add_task(task).unwrap();
        context.initialize(&pipeline).unwrap();

        let status = context.get_status(task_id);
        assert!(status.is_some());
        assert_eq!(status.unwrap().state, TaskState::Pending);
    }

    #[test]
    fn test_execution_context_set_status() {
        let context = ExecutionContext::new();
        let task_id = TaskId(1);
        let mut status = TaskStatus::new(task_id);
        status.state = TaskState::Running;

        assert!(context.set_status(task_id, status.clone()).is_ok());
        assert_eq!(context.get_status(task_id).unwrap().state, TaskState::Running);
    }

    #[test]
    fn test_is_ready_all_dependencies_met() {
        let context = ExecutionContext::new();
        let task_id = TaskId(1);
        let dep1 = TaskId(2);
        let dep2 = TaskId(3);

        let mut status = TaskStatus::new(task_id);
        context.set_status(task_id, status).unwrap();

        let mut dep_status = TaskStatus::new(dep1);
        dep_status.state = TaskState::Completed;
        context.set_status(dep1, dep_status).unwrap();

        let mut dep_status = TaskStatus::new(dep2);
        dep_status.state = TaskState::Completed;
        context.set_status(dep2, dep_status).unwrap();

        assert!(context.is_ready(task_id, &[dep1, dep2]));
    }

    #[test]
    fn test_is_ready_dependency_not_complete() {
        let context = ExecutionContext::new();
        let task_id = TaskId(1);
        let dep1 = TaskId(2);

        let status = TaskStatus::new(task_id);
        context.set_status(task_id, status).unwrap();

        let dep_status = TaskStatus::new(dep1);
        context.set_status(dep1, dep_status).unwrap();

        assert!(!context.is_ready(task_id, &[dep1]));
    }

    #[test]
    fn test_execution_complete() {
        let context = ExecutionContext::new();
        let task_id = TaskId(1);
        let mut status = TaskStatus::new(task_id);
        status.state = TaskState::Completed;
        context.set_status(task_id, status).unwrap();

        assert!(context.is_complete());
    }

    #[test]
    fn test_execution_succeeded() {
        let context = ExecutionContext::new();
        let task_id = TaskId(1);
        let mut status = TaskStatus::new(task_id);
        status.state = TaskState::Completed;
        context.set_status(task_id, status).unwrap();

        assert!(context.succeeded());
    }

    #[test]
    fn test_execution_summary() {
        let context = ExecutionContext::new();

        for i in 1..=5 {
            let mut status = TaskStatus::new(TaskId(i));
            if i <= 3 {
                status.state = TaskState::Completed;
            } else {
                status.state = TaskState::Pending;
            }
            context.set_status(TaskId(i), status).unwrap();
        }

        let summary = context.summary();
        assert_eq!(summary.total, 5);
        assert_eq!(summary.completed, 3);
        assert_eq!(summary.pending, 2);
    }

    #[test]
    fn test_scheduler_creation() {
        let scheduler = Scheduler::new();
        let _: Scheduler = scheduler;
    }

    #[tokio::test]
    async fn test_scheduler_simple_run() {
        let scheduler = Scheduler::new();
        let mut pipeline = Pipeline::new("test");
        let task = Task::new("task1", TaskKind::Synchronous);
        pipeline.add_task(task).unwrap();

        let result = scheduler.run(&pipeline).await;
        assert!(result.is_ok());
        let context = result.unwrap();
        assert!(context.succeeded());
    }

    #[tokio::test]
    async fn test_scheduler_multiple_tasks() {
        let scheduler = Scheduler::new();
        let mut pipeline = Pipeline::new("test");

        let task1 = Task::new("task1", TaskKind::Synchronous);
        let task2 = Task::new("task2", TaskKind::Synchronous);
        let id1 = task1.id;
        let id2 = task2.id;

        pipeline.add_task(task1).unwrap();
        pipeline.add_task(task2).unwrap();
        pipeline.depend(id2, id1).unwrap();

        let result = scheduler.run(&pipeline).await;
        assert!(result.is_ok());
        let context = result.unwrap();
        assert!(context.succeeded());
    }

    #[test]
    fn test_execution_context_all_statuses() {
        let context = ExecutionContext::new();
        let task_id = TaskId(1);
        let status = TaskStatus::new(task_id);
        context.set_status(task_id, status).unwrap();

        let all = context.all_statuses();
        assert_eq!(all.len(), 1);
        assert!(all.contains_key(&task_id));
    }

    #[test]
    fn test_scheduler_error_display() {
        let err = SchedulerError::ExecutionNotFound(ExecutionId(42));
        assert_eq!(err.to_string(), "execution exec_42 not found");

        let err = SchedulerError::TaskNotReady(TaskId(1));
        assert_eq!(err.to_string(), "task task_1 is not ready");

        let err = SchedulerError::NoExecutableTasks;
        assert_eq!(err.to_string(), "no executable tasks available");

        let err = SchedulerError::MaxRetriesExceeded(TaskId(1));
        assert_eq!(err.to_string(), "task task_1 exceeded max retries");
    }

    #[tokio::test]
    async fn test_scheduler_respects_timeout() {
        let scheduler = Scheduler::new();
        let mut pipeline = Pipeline::new("test");
        let task = Task::new("task_with_timeout", TaskKind::Synchronous).with_timeout(1);
        pipeline.add_task(task).unwrap();

        let start = std::time::Instant::now();
        let result = scheduler.run(&pipeline).await;
        let elapsed = start.elapsed();

        assert!(result.is_ok());
        assert!(elapsed.as_secs_f64() >= 0.9); // Allow some margin
    }

    #[tokio::test]
    async fn test_scheduler_empty_pipeline_fails() {
        let scheduler = Scheduler::new();
        let pipeline = Pipeline::new("test");
        let result = scheduler.run(&pipeline).await;
        assert!(result.is_err());
    }

    #[test]
    fn test_execution_summary_mixed_states() {
        let context = ExecutionContext::new();

        let mut status1 = TaskStatus::new(TaskId(1));
        status1.state = TaskState::Completed;
        context.set_status(TaskId(1), status1).unwrap();

        let mut status2 = TaskStatus::new(TaskId(2));
        status2.state = TaskState::Failed;
        context.set_status(TaskId(2), status2).unwrap();

        let mut status3 = TaskStatus::new(TaskId(3));
        status3.state = TaskState::Running;
        context.set_status(TaskId(3), status3).unwrap();

        let summary = context.summary();
        assert_eq!(summary.total, 3);
        assert_eq!(summary.completed, 1);
        assert_eq!(summary.failed, 1);
        assert_eq!(summary.running, 1);
        assert_eq!(summary.pending, 0);
    }
}
