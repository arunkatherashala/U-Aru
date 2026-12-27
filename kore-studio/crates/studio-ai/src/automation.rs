//! Automation Engine - Handles automated tasks and workflows

use serde::{Deserialize, Serialize};
use crate::AIError;

/// Task execution status
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum TaskStatus {
    Pending,
    Running,
    Completed,
    Failed,
    Paused,
}

/// Task priority level
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum TaskPriority {
    Low,
    Medium,
    High,
    Critical,
}

/// An automation task
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AutomationTask {
    pub id: u32,
    pub name: String,
    pub status: TaskStatus,
    pub priority: TaskPriority,
    pub progress: f32,
    pub estimated_time_ms: u32,
}

/// Engine for managing automation tasks
pub struct AutomationEngine {
    tasks: Vec<AutomationTask>,
    next_id: u32,
}

impl AutomationEngine {
    /// Create a new automation engine
    pub fn new() -> Self {
        Self {
            tasks: Vec::new(),
            next_id: 1,
        }
    }

    /// Create a new automation task
    pub fn create_task(&mut self, name: String, priority: TaskPriority) -> Result<AutomationTask, AIError> {
        if name.is_empty() {
            return Err(AIError::InvalidInput("Task name cannot be empty".to_string()));
        }

        let estimated_time = self.estimate_task_time(&name, &priority);
        let task = AutomationTask {
            id: self.next_id,
            name: name.clone(),
            status: TaskStatus::Pending,
            priority: priority.clone(),
            progress: 0.0,
            estimated_time_ms: estimated_time,
        };

        self.next_id += 1;
        self.tasks.push(task.clone());
        Ok(task)
    }

    /// Start a task
    pub fn start_task(&mut self, task_id: u32) -> Result<(), AIError> {
        if let Some(task) = self.tasks.iter_mut().find(|t| t.id == task_id) {
            if task.status == TaskStatus::Pending {
                task.status = TaskStatus::Running;
                task.progress = 0.1;
                Ok(())
            } else {
                Err(AIError::ProcessingError("Task is not pending".to_string()))
            }
        } else {
            Err(AIError::ProcessingError("Task not found".to_string()))
        }
    }

    /// Complete a task
    pub fn complete_task(&mut self, task_id: u32) -> Result<(), AIError> {
        if let Some(task) = self.tasks.iter_mut().find(|t| t.id == task_id) {
            task.status = TaskStatus::Completed;
            task.progress = 1.0;
            Ok(())
        } else {
            Err(AIError::ProcessingError("Task not found".to_string()))
        }
    }

    /// Get all tasks
    pub fn get_tasks(&self) -> Vec<AutomationTask> {
        self.tasks.clone()
    }

    /// Get task by ID
    pub fn get_task(&self, task_id: u32) -> Option<AutomationTask> {
        self.tasks.iter().find(|t| t.id == task_id).cloned()
    }

    /// Estimate task time based on name and priority
    fn estimate_task_time(&self, name: &str, priority: &TaskPriority) -> u32 {
        let name_lower = name.to_lowercase();
        let base_time = if name_lower.contains("animation") {
            5000
        } else if name_lower.contains("rendering") {
            3000
        } else if name_lower.contains("export") {
            2000
        } else if name_lower.contains("import") {
            1500
        } else {
            1000
        };

        match priority {
            TaskPriority::Critical => base_time / 2,
            TaskPriority::High => base_time,
            TaskPriority::Medium => (base_time as f32 * 1.5) as u32,
            TaskPriority::Low => base_time * 2,
        }
    }
}

impl Default for AutomationEngine {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_engine_creation() {
        let engine = AutomationEngine::new();
        assert_eq!(engine.next_id, 1);
        assert!(engine.tasks.is_empty());
    }

    #[test]
    fn test_create_task() {
        let mut engine = AutomationEngine::new();
        let task = engine.create_task("Test Task".to_string(), TaskPriority::Medium).unwrap();
        assert_eq!(task.id, 1);
        assert_eq!(task.name, "Test Task");
        assert_eq!(task.status, TaskStatus::Pending);
    }

    #[test]
    fn test_create_multiple_tasks() {
        let mut engine = AutomationEngine::new();
        let _t1 = engine.create_task("Task 1".to_string(), TaskPriority::High).unwrap();
        let t2 = engine.create_task("Task 2".to_string(), TaskPriority::Low).unwrap();
        assert_eq!(t2.id, 2);
    }

    #[test]
    fn test_create_task_empty_name_error() {
        let mut engine = AutomationEngine::new();
        let result = engine.create_task("".to_string(), TaskPriority::Medium);
        assert!(result.is_err());
    }

    #[test]
    fn test_animation_task_time_estimation() {
        let mut engine = AutomationEngine::new();
        let task = engine.create_task("animation export".to_string(), TaskPriority::High).unwrap();
        assert!(task.estimated_time_ms > 0);
    }

    #[test]
    fn test_rendering_task_time_estimation() {
        let mut engine = AutomationEngine::new();
        let task = engine.create_task("rendering scene".to_string(), TaskPriority::Medium).unwrap();
        assert!(task.estimated_time_ms > 0);
    }

    #[test]
    fn test_start_task() {
        let mut engine = AutomationEngine::new();
        let task = engine.create_task("Test".to_string(), TaskPriority::Medium).unwrap();
        let result = engine.start_task(task.id);
        assert!(result.is_ok());
        let started_task = engine.get_task(task.id).unwrap();
        assert_eq!(started_task.status, TaskStatus::Running);
    }

    #[test]
    fn test_complete_task() {
        let mut engine = AutomationEngine::new();
        let task = engine.create_task("Test".to_string(), TaskPriority::Medium).unwrap();
        engine.start_task(task.id).unwrap();
        let result = engine.complete_task(task.id);
        assert!(result.is_ok());
        let completed = engine.get_task(task.id).unwrap();
        assert_eq!(completed.status, TaskStatus::Completed);
        assert_eq!(completed.progress, 1.0);
    }

    #[test]
    fn test_get_all_tasks() {
        let mut engine = AutomationEngine::new();
        engine.create_task("Task 1".to_string(), TaskPriority::High).unwrap();
        engine.create_task("Task 2".to_string(), TaskPriority::Low).unwrap();
        let tasks = engine.get_tasks();
        assert_eq!(tasks.len(), 2);
    }

    #[test]
    fn test_get_task_by_id() {
        let mut engine = AutomationEngine::new();
        let task = engine.create_task("Test".to_string(), TaskPriority::Medium).unwrap();
        let retrieved = engine.get_task(task.id);
        assert!(retrieved.is_some());
        assert_eq!(retrieved.unwrap().id, task.id);
    }

    #[test]
    fn test_get_nonexistent_task() {
        let engine = AutomationEngine::new();
        let result = engine.get_task(999);
        assert!(result.is_none());
    }

    #[test]
    fn test_priority_ordering() {
        let p1 = TaskPriority::Low;
        let p2 = TaskPriority::High;
        assert!(p1 < p2);
    }

    #[test]
    fn test_critical_task_time_less_than_high() {
        let mut engine = AutomationEngine::new();
        let critical = engine.create_task("animation export".to_string(), TaskPriority::Critical).unwrap();
        let high = engine.create_task("animation export".to_string(), TaskPriority::High).unwrap();
        assert!(critical.estimated_time_ms < high.estimated_time_ms);
    }

    #[test]
    fn test_low_priority_task_time_more_than_high() {
        let mut engine = AutomationEngine::new();
        let high = engine.create_task("task".to_string(), TaskPriority::High).unwrap();
        let low = engine.create_task("task".to_string(), TaskPriority::Low).unwrap();
        assert!(low.estimated_time_ms > high.estimated_time_ms);
    }

    #[test]
    fn test_deterministic_task_creation() {
        let mut e1 = AutomationEngine::new();
        let mut e2 = AutomationEngine::new();
        let t1 = e1.create_task("test animation".to_string(), TaskPriority::High).unwrap();
        let t2 = e2.create_task("test animation".to_string(), TaskPriority::High).unwrap();
        assert_eq!(t1.estimated_time_ms, t2.estimated_time_ms);
    }

    #[test]
    fn test_task_status_enum_equality() {
        let s1 = TaskStatus::Pending;
        let s2 = TaskStatus::Pending;
        assert_eq!(s1, s2);
    }

    #[test]
    fn test_start_running_task_error() {
        let mut engine = AutomationEngine::new();
        let task = engine.create_task("Test".to_string(), TaskPriority::Medium).unwrap();
        engine.start_task(task.id).unwrap();
        let result = engine.start_task(task.id);
        assert!(result.is_err());
    }

    #[test]
    fn test_complete_nonexistent_task_error() {
        let mut engine = AutomationEngine::new();
        let result = engine.complete_task(999);
        assert!(result.is_err());
    }

    #[test]
    fn test_default_implementation() {
        let engine = AutomationEngine::default();
        assert_eq!(engine.next_id, 1);
    }

    #[test]
    fn test_export_task_time() {
        let mut engine = AutomationEngine::new();
        let task = engine.create_task("export file".to_string(), TaskPriority::Medium).unwrap();
        assert!(task.estimated_time_ms > 0);
    }

    #[test]
    fn test_import_task_time() {
        let mut engine = AutomationEngine::new();
        let task = engine.create_task("import media".to_string(), TaskPriority::Medium).unwrap();
        assert!(task.estimated_time_ms > 0);
    }

    #[test]
    fn test_case_insensitive_task_name_matching() {
        let mut e1 = AutomationEngine::new();
        let mut e2 = AutomationEngine::new();
        let t1 = e1.create_task("ANIMATION TASK".to_string(), TaskPriority::High).unwrap();
        let t2 = e2.create_task("animation task".to_string(), TaskPriority::High).unwrap();
        assert_eq!(t1.estimated_time_ms, t2.estimated_time_ms);
    }
}
