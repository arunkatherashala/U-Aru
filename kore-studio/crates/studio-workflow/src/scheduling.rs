//! Scheduling and execution: running pipelines according to timing and dependencies.
use crate::pipelines::Pipeline;
use crate::tasks::{TaskId, TaskState, TaskStatus};
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ExecutionId(pub u64);

impl fmt::Display for ExecutionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "exec_{}", self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SchedulerError {
    ExecutionNotFound(ExecutionId),
    TaskNotReady(TaskId),
    NoExecutableTasks,
    InternalError(String),
    MaxRetriesExceeded(TaskId),
}

impl fmt::Display for SchedulerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SchedulerError::ExecutionNotFound(id) => write!(f, "execution {} not found", id),
            SchedulerError::TaskNotReady(id) => write!(f, "task {} is not ready", id),
            SchedulerError::NoExecutableTasks => write!(f, "no executable tasks available"),
            SchedulerError::InternalError(msg) => write!(f, "scheduler error: {}", msg),
            SchedulerError::MaxRetriesExceeded(id) => write!(f, "task {} exceeded max retries", id),
        }
    }
}

impl std::error::Error for SchedulerError {}

#[derive(Debug, Clone)]
pub struct ExecutionContext {
    pub id: ExecutionId,
    statuses: Arc<RwLock<HashMap<TaskId, TaskStatus>>>,
}

impl ExecutionContext {
    pub fn new() -> Self {
        Self {
            id: ExecutionId(Uuid::new_v4().as_u64_pair().0),
            statuses: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub fn initialize(&self, pipeline: &Pipeline) -> Result<(), SchedulerError> {
        let mut statuses = self.statuses.write();
        for task in pipeline.tasks() {
            statuses.insert(task.id, TaskStatus::new(task.id));
        }
        Ok(())
    }

    pub fn get_status(&self, task_id: TaskId) -> Option<TaskStatus> {
        self.statuses.read().get(&task_id).cloned()
    }

    pub fn set_status(&self, task_id: TaskId, status: TaskStatus) -> Result<(), SchedulerError> {
        self.statuses.write().insert(task_id, status);
        Ok(())
    }

    pub fn is_ready(&self, task_id: TaskId, dependencies: &[TaskId]) -> bool {
        let statuses = self.statuses.read();
        if let Some(status) = statuses.get(&task_id) {
            if status.state != TaskState::Pending { return false; }
        } else {
            return false;
        }
        dependencies.iter().all(|dep_id| {
            statuses.get(dep_id).map(|s| s.state == TaskState::Completed).unwrap_or(false)
        })
    }

    pub fn all_statuses(&self) -> HashMap<TaskId, TaskStatus> {
        self.statuses.read().clone()
    }

    pub fn is_complete(&self) -> bool {
        let statuses = self.statuses.read();
        !statuses.is_empty() && statuses.values().all(|s| s.is_terminal())
    }

    pub fn succeeded(&self) -> bool {
        let statuses = self.statuses.read();
        !statuses.is_empty() && statuses.values().all(|s| s.state == TaskState::Completed)
    }

    pub fn summary(&self) -> ExecutionSummary {
        let statuses = self.statuses.read();
        let total = statuses.len();
        let completed = statuses.values().filter(|s| s.state == TaskState::Completed).count();
        let failed = statuses.values().filter(|s| s.state == TaskState::Failed).count();
        let running = statuses.values().filter(|s| s.state == TaskState::Running).count();
        ExecutionSummary { total, completed, failed, running, pending: total - completed - failed - running, }
    }
}

impl Default for ExecutionContext {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionSummary {
    pub total: usize,
    pub completed: usize,
    pub failed: usize,
    pub running: usize,
    pub pending: usize,
}

pub struct Scheduler;

impl Scheduler {
    pub fn new() -> Self {
        Self {}
    }

    pub async fn run(&self, pipeline: &Pipeline) -> Result<ExecutionContext, SchedulerError> {
        pipeline.validate().map_err(|e| SchedulerError::InternalError(e.to_string()))?;
        let context = ExecutionContext::new();
        context.initialize(pipeline).map_err(|e| SchedulerError::InternalError(format!("failed to initialize context: {}", e)))?;
        let sorted = pipeline.topological_sort().map_err(|e| SchedulerError::InternalError(e.to_string()))?;
        for task_id in sorted {
            let task = pipeline.get_task(task_id).map_err(|e| SchedulerError::InternalError(format!("task lookup failed: {}", e)))?;
            let deps = pipeline.get_dependencies(task_id).map_err(|e| SchedulerError::InternalError(format!("dependency lookup failed: {}", e)))?;
            if !context.is_ready(task_id, &deps.into_iter().collect::<Vec<_>>()) {
                return Err(SchedulerError::TaskNotReady(task_id));
            }
            let mut status = context.get_status(task_id).unwrap();
            status.state = TaskState::Running;
            status.start_time = Some(chrono::Utc::now());
            context.set_status(task_id, status.clone())?;
            self.execute_task(&context, task).await?;
            status.state = TaskState::Completed;
            status.end_time = Some(chrono::Utc::now());
            context.set_status(task_id, status)?;
        }
        Ok(context)
    }

    async fn execute_task(&self, _context: &ExecutionContext, task: &crate::tasks::Task) -> Result<(), SchedulerError> {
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
    fn test_execution_id_display() { assert_eq!(ExecutionId(456).to_string(), "exec_456"); }
    #[test]
    fn test_execution_context_creation() { assert!(!ExecutionContext::new().is_complete()); }
    #[test]
    fn test_execution_context_initialize() {
        let ctx = ExecutionContext::new();
        let mut p = Pipeline::new("test");
        let t = Task::new("t1", TaskKind::Synchronous);
        let tid = t.id;
        p.add_task(t).unwrap();
        ctx.initialize(&p).unwrap();
        assert_eq!(ctx.get_status(tid).unwrap().state, TaskState::Pending);
    }
    #[test]
    fn test_execution_context_set_status() {
        let ctx = ExecutionContext::new();
        let tid = TaskId(1);
        let mut s = TaskStatus::new(tid);
        s.state = TaskState::Running;
        ctx.set_status(tid, s.clone()).unwrap();
        assert_eq!(ctx.get_status(tid).unwrap().state, TaskState::Running);
    }
    #[test]
    fn test_is_ready_all_met() {
        let ctx = ExecutionContext::new();
        let tid = TaskId(1);
        let d1 = TaskId(2);
        let d2 = TaskId(3);
        let mut s = TaskStatus::new(tid);
        ctx.set_status(tid, s).unwrap();
        let mut ds = TaskStatus::new(d1);
        ds.state = TaskState::Completed;
        ctx.set_status(d1, ds).unwrap();
        let mut ds = TaskStatus::new(d2);
        ds.state = TaskState::Completed;
        ctx.set_status(d2, ds).unwrap();
        assert!(ctx.is_ready(tid, &[d1, d2]));
    }
    #[test]
    fn test_is_ready_not_met() {
        let ctx = ExecutionContext::new();
        let tid = TaskId(1);
        let d1 = TaskId(2);
        let s = TaskStatus::new(tid);
        ctx.set_status(tid, s).unwrap();
        let ds = TaskStatus::new(d1);
        ctx.set_status(d1, ds).unwrap();
        assert!(!ctx.is_ready(tid, &[d1]));
    }
    #[test]
    fn test_execution_complete() {
        let ctx = ExecutionContext::new();
        let mut s = TaskStatus::new(TaskId(1));
        s.state = TaskState::Completed;
        ctx.set_status(TaskId(1), s).unwrap();
        assert!(ctx.is_complete());
    }
    #[test]
    fn test_execution_succeeded() {
        let ctx = ExecutionContext::new();
        let mut s = TaskStatus::new(TaskId(1));
        s.state = TaskState::Completed;
        ctx.set_status(TaskId(1), s).unwrap();
        assert!(ctx.succeeded());
    }
    #[test]
    fn test_execution_summary() {
        let ctx = ExecutionContext::new();
        for i in 1..=5 {
            let mut s = TaskStatus::new(TaskId(i));
            if i <= 3 { s.state = TaskState::Completed; }
            ctx.set_status(TaskId(i), s).unwrap();
        }
        let sum = ctx.summary();
        assert_eq!(sum.total, 5);
        assert_eq!(sum.completed, 3);
        assert_eq!(sum.pending, 2);
    }
    #[test]
    fn test_scheduler_creation() { let _ = Scheduler::new(); }
    #[tokio::test]
    async fn test_scheduler_simple_run() {
        let sch = Scheduler::new();
        let mut p = Pipeline::new("test");
        p.add_task(Task::new("t1", TaskKind::Synchronous)).unwrap();
        let result = sch.run(&p).await;
        assert!(result.is_ok());
        assert!(result.unwrap().succeeded());
    }
    #[tokio::test]
    async fn test_scheduler_multiple_tasks() {
        let sch = Scheduler::new();
        let mut p = Pipeline::new("test");
        let t1 = Task::new("t1", TaskKind::Synchronous);
        let t2 = Task::new("t2", TaskKind::Synchronous);
        let id1 = t1.id;
        let id2 = t2.id;
        p.add_task(t1).unwrap();
        p.add_task(t2).unwrap();
        p.depend(id2, id1).unwrap();
        let result = sch.run(&p).await;
        assert!(result.is_ok());
        assert!(result.unwrap().succeeded());
    }
    #[test]
    fn test_execution_context_all_statuses() {
        let ctx = ExecutionContext::new();
        let tid = TaskId(1);
        let s = TaskStatus::new(tid);
        ctx.set_status(tid, s).unwrap();
        let all = ctx.all_statuses();
        assert_eq!(all.len(), 1);
        assert!(all.contains_key(&tid));
    }
    #[test]
    fn test_scheduler_error_display() {
        assert_eq!(SchedulerError::ExecutionNotFound(ExecutionId(42)).to_string(), "execution exec_42 not found");
        assert_eq!(SchedulerError::TaskNotReady(TaskId(1)).to_string(), "task task_1 is not ready");
        assert_eq!(SchedulerError::NoExecutableTasks.to_string(), "no executable tasks available");
        assert_eq!(SchedulerError::MaxRetriesExceeded(TaskId(1)).to_string(), "task task_1 exceeded max retries");
    }
    #[tokio::test]
    async fn test_scheduler_timeout() {
        let sch = Scheduler::new();
        let mut p = Pipeline::new("test");
        p.add_task(Task::new("t1", TaskKind::Synchronous).with_timeout(1)).unwrap();
        let start = std::time::Instant::now();
        let result = sch.run(&p).await;
        let elapsed = start.elapsed();
        assert!(result.is_ok());
        assert!(elapsed.as_secs_f64() >= 0.9);
    }
    #[tokio::test]
    async fn test_scheduler_empty_fails() {
        let sch = Scheduler::new();
        let p = Pipeline::new("test");
        assert!(sch.run(&p).await.is_err());
    }
    #[test]
    fn test_execution_summary_mixed() {
        let ctx = ExecutionContext::new();
        let mut s = TaskStatus::new(TaskId(1));
        s.state = TaskState::Completed;
        ctx.set_status(TaskId(1), s).unwrap();
        let mut s = TaskStatus::new(TaskId(2));
        s.state = TaskState::Failed;
        ctx.set_status(TaskId(2), s).unwrap();
        let mut s = TaskStatus::new(TaskId(3));
        s.state = TaskState::Running;
        ctx.set_status(TaskId(3), s).unwrap();
        let sum = ctx.summary();
        assert_eq!(sum.total, 3);
        assert_eq!(sum.completed, 1);
        assert_eq!(sum.failed, 1);
        assert_eq!(sum.running, 1);
        assert_eq!(sum.pending, 0);
    }
    #[test]
    fn test_scheduler_default() { let _ = Scheduler::default(); }
}
