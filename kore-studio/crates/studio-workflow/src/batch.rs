//! Batch processing: executing workflows in bulk over collections of data.
use crate::pipelines::Pipeline;
use crate::scheduling::Scheduler;
use serde::{Deserialize, Serialize};
use std::fmt;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct WorkflowRunId(pub u64);

impl fmt::Display for WorkflowRunId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "run_{}", self.0)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkflowRun {
    pub id: WorkflowRunId,
    pub input: serde_json::Value,
    pub output: Option<serde_json::Value>,
    pub success: bool,
    pub error: Option<String>,
    pub start_time: chrono::DateTime<chrono::Utc>,
    pub end_time: Option<chrono::DateTime<chrono::Utc>>,
}

impl WorkflowRun {
    pub fn new(input: serde_json::Value) -> Self {
        Self {
            id: WorkflowRunId(Uuid::new_v4().as_u64_pair().0),
            input,
            output: None,
            success: false,
            error: None,
            start_time: chrono::Utc::now(),
            end_time: None,
        }
    }

    pub fn succeed(mut self, output: serde_json::Value) -> Self {
        self.success = true;
        self.output = Some(output);
        self.end_time = Some(chrono::Utc::now());
        self
    }

    pub fn fail(mut self, error: String) -> Self {
        self.success = false;
        self.error = Some(error);
        self.end_time = Some(chrono::Utc::now());
        self
    }

    pub fn elapsed(&self) -> chrono::Duration {
        let end = self.end_time.unwrap_or_else(chrono::Utc::now);
        end - self.start_time
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchConfig {
    pub max_workers: usize,
    pub continue_on_error: bool,
    pub timeout_per_run: Option<u64>,
}

impl BatchConfig {
    pub fn new() -> Self {
        Self {
            max_workers: 4,
            continue_on_error: false,
            timeout_per_run: None,
        }
    }

    pub fn with_max_workers(mut self, workers: usize) -> Self {
        self.max_workers = workers.max(1);
        self
    }

    pub fn with_continue_on_error(mut self, continue_on_error: bool) -> Self {
        self.continue_on_error = continue_on_error;
        self
    }

    pub fn with_timeout(mut self, seconds: u64) -> Self {
        self.timeout_per_run = Some(seconds);
        self
    }
}

impl Default for BatchConfig {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchResult {
    pub runs: Vec<WorkflowRun>,
    pub total: usize,
    pub succeeded: usize,
    pub failed: usize,
    pub start_time: chrono::DateTime<chrono::Utc>,
    pub end_time: Option<chrono::DateTime<chrono::Utc>>,
}

impl BatchResult {
    pub fn new() -> Self {
        Self {
            runs: Vec::new(),
            total: 0,
            succeeded: 0,
            failed: 0,
            start_time: chrono::Utc::now(),
            end_time: None,
        }
    }

    pub fn add_run(&mut self, run: WorkflowRun) {
        if run.success {
            self.succeeded += 1;
        } else {
            self.failed += 1;
        }
        self.total += 1;
        self.runs.push(run);
    }

    pub fn finish(mut self) -> Self {
        self.end_time = Some(chrono::Utc::now());
        self
    }

    pub fn success_rate(&self) -> f64 {
        if self.total == 0 { 0.0 } else { self.succeeded as f64 / self.total as f64 }
    }

    pub fn elapsed(&self) -> chrono::Duration {
        let end = self.end_time.unwrap_or_else(chrono::Utc::now);
        end - self.start_time
    }

    pub fn all_succeeded(&self) -> bool {
        self.failed == 0 && self.total > 0
    }
}

impl Default for BatchResult {
    fn default() -> Self {
        Self::new()
    }
}

pub struct BatchProcessor {
    config: BatchConfig,
    scheduler: Scheduler,
}

impl BatchProcessor {
    pub fn new(config: BatchConfig) -> Self {
        Self {
            config,
            scheduler: Scheduler::new(),
        }
    }

    pub async fn process(&self, pipeline: &Pipeline, inputs: Vec<serde_json::Value>) -> Result<BatchResult, String> {
        let mut result = BatchResult::new();
        for input in inputs {
            let mut run = WorkflowRun::new(input);
            match self.scheduler.run(pipeline).await {
                Ok(context) => {
                    if context.succeeded() {
                        run = run.succeed(serde_json::json!({ "status": "success" }));
                    } else {
                        let summary = context.summary();
                        run = run.fail(format!("execution incomplete: {} completed, {} failed", summary.completed, summary.failed));
                    }
                }
                Err(e) => {
                    run = run.fail(format!("scheduler error: {}", e));
                    if !self.config.continue_on_error {
                        result.add_run(run);
                        result.end_time = Some(chrono::Utc::now());
                        return Err(format!("batch processing failed: {}", e));
                    }
                }
            }
            result.add_run(run);
        }
        Ok(result.finish())
    }

    pub fn config(&self) -> &BatchConfig {
        &self.config
    }

    pub fn config_mut(&mut self) -> &mut BatchConfig {
        &mut self.config
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tasks::{Task, TaskKind};

    #[test]
    fn test_workflow_run_id_display() { assert_eq!(WorkflowRunId(789).to_string(), "run_789"); }
    #[test]
    fn test_workflow_run_creation() {
        let input = serde_json::json!({ "key": "value" });
        let run = WorkflowRun::new(input.clone());
        assert_eq!(run.input, input);
        assert!(!run.success);
        assert!(run.output.is_none());
        assert!(run.error.is_none());
    }
    #[test]
    fn test_workflow_run_succeed() {
        let run = WorkflowRun::new(serde_json::json!({}));
        let output = serde_json::json!({ "result": "success" });
        let run = run.succeed(output.clone());
        assert!(run.success);
        assert_eq!(run.output, Some(output));
        assert!(run.error.is_none());
        assert!(run.end_time.is_some());
    }
    #[test]
    fn test_workflow_run_fail() {
        let run = WorkflowRun::new(serde_json::json!({}));
        let run = run.fail("test error".to_string());
        assert!(!run.success);
        assert!(run.output.is_none());
        assert_eq!(run.error, Some("test error".to_string()));
        assert!(run.end_time.is_some());
    }
    #[test]
    fn test_batch_config_creation() {
        let config = BatchConfig::new();
        assert_eq!(config.max_workers, 4);
        assert!(!config.continue_on_error);
        assert!(config.timeout_per_run.is_none());
    }
    #[test]
    fn test_batch_config_builder() {
        let config = BatchConfig::new()
            .with_max_workers(8)
            .with_continue_on_error(true)
            .with_timeout(60);
        assert_eq!(config.max_workers, 8);
        assert!(config.continue_on_error);
        assert_eq!(config.timeout_per_run, Some(60));
    }
    #[test]
    fn test_batch_config_min_workers() {
        let config = BatchConfig::new().with_max_workers(0);
        assert_eq!(config.max_workers, 1);
    }
    #[test]
    fn test_batch_result_creation() {
        let result = BatchResult::new();
        assert_eq!(result.total, 0);
        assert_eq!(result.succeeded, 0);
        assert_eq!(result.failed, 0);
    }
    #[test]
    fn test_batch_result_add_successful_run() {
        let mut result = BatchResult::new();
        let run = WorkflowRun::new(serde_json::json!({}))
            .succeed(serde_json::json!({ "status": "ok" }));
        result.add_run(run);
        assert_eq!(result.total, 1);
        assert_eq!(result.succeeded, 1);
        assert_eq!(result.failed, 0);
    }
    #[test]
    fn test_batch_result_add_failed_run() {
        let mut result = BatchResult::new();
        let run = WorkflowRun::new(serde_json::json!({})).fail("error".to_string());
        result.add_run(run);
        assert_eq!(result.total, 1);
        assert_eq!(result.succeeded, 0);
        assert_eq!(result.failed, 1);
    }
    #[test]
    fn test_batch_result_success_rate() {
        let mut result = BatchResult::new();
        for i in 0..10 {
            let run = if i < 7 {
                WorkflowRun::new(serde_json::json!({}))
                    .succeed(serde_json::json!({ "status": "ok" }))
            } else {
                WorkflowRun::new(serde_json::json!({})).fail("error".to_string())
            };
            result.add_run(run);
        }
        assert_eq!(result.success_rate(), 0.7);
    }
    #[test]
    fn test_batch_result_all_succeeded() {
        let mut result = BatchResult::new();
        for _ in 0..5 {
            let run = WorkflowRun::new(serde_json::json!({}))
                .succeed(serde_json::json!({ "status": "ok" }));
            result.add_run(run);
        }
        assert!(result.all_succeeded());
    }
    #[test]
    fn test_batch_result_not_all_succeeded() {
        let mut result = BatchResult::new();
        result.add_run(WorkflowRun::new(serde_json::json!({}))
            .succeed(serde_json::json!({ "status": "ok" })));
        result.add_run(WorkflowRun::new(serde_json::json!({})).fail("error".to_string()));
        assert!(!result.all_succeeded());
    }
    #[test]
    fn test_batch_result_finish() {
        let result = BatchResult::new().finish();
        assert!(result.end_time.is_some());
    }
    #[test]
    fn test_batch_processor_creation() {
        let config = BatchConfig::new();
        let processor = BatchProcessor::new(config);
        assert_eq!(processor.config().max_workers, 4);
    }
    #[tokio::test]
    async fn test_batch_processor_simple() {
        let config = BatchConfig::new();
        let processor = BatchProcessor::new(config);
        let mut p = Pipeline::new("test");
        let t = Task::new("t1", TaskKind::Synchronous);
        p.add_task(t).unwrap();
        let inputs = vec![
            serde_json::json!({ "id": 1 }),
            serde_json::json!({ "id": 2 }),
        ];
        let result = processor.process(&p, inputs).await;
        assert!(result.is_ok());
        let batch_result = result.unwrap();
        assert_eq!(batch_result.total, 2);
        assert_eq!(batch_result.succeeded, 2);
    }
    #[tokio::test]
    async fn test_batch_processor_empty() {
        let config = BatchConfig::new();
        let processor = BatchProcessor::new(config);
        let mut p = Pipeline::new("test");
        p.add_task(Task::new("t1", TaskKind::Synchronous)).unwrap();
        let result = processor.process(&p, vec![]).await;
        assert!(result.is_ok());
        assert_eq!(result.unwrap().total, 0);
    }
    #[test]
    fn test_batch_result_empty_success_rate() {
        let result = BatchResult::new();
        assert_eq!(result.success_rate(), 0.0);
    }
    #[test]
    fn test_workflow_run_elapsed() {
        let run = WorkflowRun::new(serde_json::json!({}))
            .succeed(serde_json::json!({ "status": "ok" }));
        assert!(run.elapsed().num_milliseconds() >= 0);
    }
    #[test]
    fn test_batch_result_elapsed() {
        let result = BatchResult::new().finish();
        assert!(result.elapsed().num_milliseconds() >= 0);
    }
    #[test]
    fn test_workflow_run_serialization() {
        let run = WorkflowRun::new(serde_json::json!({ "key": "value" }))
            .succeed(serde_json::json!({ "result": "success" }));
        let json = serde_json::to_string(&run).unwrap();
        let deserialized: WorkflowRun = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.input, run.input);
        assert_eq!(deserialized.output, run.output);
        assert_eq!(deserialized.success, run.success);
    }
    #[test]
    fn test_batch_config_default() {
        let config = BatchConfig::default();
        assert_eq!(config.max_workers, 4);
    }
    #[test]
    fn test_batch_result_default() {
        let result = BatchResult::default();
        assert_eq!(result.total, 0);
    }
    #[test]
    fn test_batch_processor_config_mut() {
        let config = BatchConfig::new();
        let mut processor = BatchProcessor::new(config);
        processor.config_mut().max_workers = 16;
        assert_eq!(processor.config().max_workers, 16);
    }
    #[test]
    fn test_workflow_run_with_multiple_runs() {
        for i in 0..10 {
            let run = WorkflowRun::new(serde_json::json!({ "id": i }));
            if i % 2 == 0 {
                let _ = run.succeed(serde_json::json!({ "ok": true }));
            } else {
                let _ = run.fail("error".to_string());
            }
        }
    }
    #[test]
    fn test_batch_result_metrics() {
        let mut result = BatchResult::new();
        for i in 0..20 {
            let run = if i < 15 {
                WorkflowRun::new(serde_json::json!({ "i": i }))
                    .succeed(serde_json::json!({ "ok": true }))
            } else {
                WorkflowRun::new(serde_json::json!({ "i": i }))
                    .fail("error".to_string())
            };
            result.add_run(run);
        }
        assert_eq!(result.total, 20);
        assert_eq!(result.succeeded, 15);
        assert_eq!(result.failed, 5);
        assert_eq!(result.success_rate(), 0.75);
        assert!(!result.all_succeeded());
    }
}
