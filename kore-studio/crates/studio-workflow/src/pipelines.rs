//! Pipeline definitions: directed acyclic graphs of tasks.

use crate::tasks::{Task, TaskId};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fmt;
use uuid::Uuid;

/// Unique identifier for a pipeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PipelineId(pub u64);

impl fmt::Display for PipelineId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "pipeline_{}", self.0)
    }
}

/// Pipeline errors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PipelineError {
    /// Task not found.
    TaskNotFound(TaskId),
    /// Circular dependency detected.
    CircularDependency(TaskId),
    /// Task already exists.
    DuplicateTask(TaskId),
    /// Invalid dependency.
    InvalidDependency(String),
    /// Pipeline validation failed.
    ValidationFailed(String),
    /// Empty pipeline.
    EmptyPipeline,
}

impl fmt::Display for PipelineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PipelineError::TaskNotFound(id) => write!(f, "task {} not found in pipeline", id),
            PipelineError::CircularDependency(id) => {
                write!(f, "circular dependency involving task {}", id)
            }
            PipelineError::DuplicateTask(id) => write!(f, "task {} already exists in pipeline", id),
            PipelineError::InvalidDependency(msg) => write!(f, "invalid dependency: {}", msg),
            PipelineError::ValidationFailed(msg) => write!(f, "pipeline validation failed: {}", msg),
            PipelineError::EmptyPipeline => write!(f, "pipeline has no tasks"),
        }
    }
}

impl std::error::Error for PipelineError {}

/// A directed acyclic graph of tasks forming a workflow.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pipeline {
    /// Pipeline identifier.
    pub id: PipelineId,
    /// Pipeline name.
    pub name: String,
    /// All tasks in the pipeline.
    tasks: HashMap<TaskId, Task>,
    /// Dependencies: task_id -> set of task_ids it depends on.
    dependencies: HashMap<TaskId, HashSet<TaskId>>,
    /// Reverse dependencies: task_id -> set of tasks depending on it.
    dependents: HashMap<TaskId, HashSet<TaskId>>,
}

impl Pipeline {
    /// Create a new pipeline.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            id: PipelineId(Uuid::new_v4().as_u64_pair().0),
            name: name.into(),
            tasks: HashMap::new(),
            dependencies: HashMap::new(),
            dependents: HashMap::new(),
        }
    }

    /// Add a task to the pipeline.
    pub fn add_task(&mut self, task: Task) -> Result<(), PipelineError> {
        if self.tasks.contains_key(&task.id) {
            return Err(PipelineError::DuplicateTask(task.id));
        }
        self.tasks.insert(task.id, task);
        self.dependencies.insert(task.id, HashSet::new());
        self.dependents.insert(task.id, HashSet::new());
        Ok(())
    }

    /// Get a task by ID.
    pub fn get_task(&self, id: TaskId) -> Result<&Task, PipelineError> {
        self.tasks
            .get(&id)
            .ok_or(PipelineError::TaskNotFound(id))
    }

    /// Add dependency: task_a depends on task_b.
    pub fn depend(&mut self, task_a: TaskId, task_b: TaskId) -> Result<(), PipelineError> {
        // Verify both tasks exist
        if !self.tasks.contains_key(&task_a) {
            return Err(PipelineError::TaskNotFound(task_a));
        }
        if !self.tasks.contains_key(&task_b) {
            return Err(PipelineError::TaskNotFound(task_b));
        }

        // Prevent self-dependency
        if task_a == task_b {
            return Err(PipelineError::InvalidDependency(
                "task cannot depend on itself".to_string(),
            ));
        }

        // Check for circular dependency before adding
        if self.would_create_cycle(task_a, task_b) {
            return Err(PipelineError::CircularDependency(task_a));
        }

        // Add dependency
        self.dependencies
            .entry(task_a)
            .or_insert_with(HashSet::new)
            .insert(task_b);
        self.dependents
            .entry(task_b)
            .or_insert_with(HashSet::new)
            .insert(task_a);

        Ok(())
    }

    /// Check if adding a dependency would create a cycle.
    fn would_create_cycle(&self, task_a: TaskId, task_b: TaskId) -> bool {
        // If task_b depends on task_a, then adding task_a -> task_b would create a cycle
        self.depends_on(task_b, task_a)
    }

    /// Check if task_a depends on task_b (transitively).
    fn depends_on(&self, task_a: TaskId, task_b: TaskId) -> bool {
        if task_a == task_b {
            return false;
        }

        let mut visited = HashSet::new();
        let mut queue = vec![task_a];

        while let Some(current) = queue.pop() {
            if visited.contains(&current) {
                continue;
            }
            visited.insert(current);

            if let Some(deps) = self.dependencies.get(&current) {
                if deps.contains(&task_b) {
                    return true;
                }
                queue.extend(deps);
            }
        }

        false
    }

    /// Get all tasks in execution order (topological sort).
    pub fn topological_sort(&self) -> Result<Vec<TaskId>, PipelineError> {
        if self.tasks.is_empty() {
            return Err(PipelineError::EmptyPipeline);
        }

        let mut result = Vec::new();
        let mut visited = HashSet::new();
        let mut visiting = HashSet::new();

        for task_id in self.tasks.keys() {
            if !visited.contains(task_id) {
                self.visit(*task_id, &mut visited, &mut visiting, &mut result)?;
            }
        }

        result.reverse();
        Ok(result)
    }

    fn visit(
        &self,
        task_id: TaskId,
        visited: &mut HashSet<TaskId>,
        visiting: &mut HashSet<TaskId>,
        result: &mut Vec<TaskId>,
    ) -> Result<(), PipelineError> {
        if visited.contains(&task_id) {
            return Ok(());
        }

        if visiting.contains(&task_id) {
            return Err(PipelineError::CircularDependency(task_id));
        }

        visiting.insert(task_id);

        if let Some(deps) = self.dependencies.get(&task_id) {
            for &dep in deps {
                self.visit(dep, visited, visiting, result)?;
            }
        }

        visiting.remove(&task_id);
        visited.insert(task_id);
        result.push(task_id);

        Ok(())
    }

    /// Get all tasks that must run before the given task.
    pub fn get_dependencies(&self, task_id: TaskId) -> Result<HashSet<TaskId>, PipelineError> {
        self.tasks
            .contains_key(&task_id)
            .then(|| self.dependencies.get(&task_id).cloned().unwrap_or_default())
            .ok_or(PipelineError::TaskNotFound(task_id))
    }

    /// Get all tasks that depend on the given task.
    pub fn get_dependents(&self, task_id: TaskId) -> Result<HashSet<TaskId>, PipelineError> {
        self.tasks
            .contains_key(&task_id)
            .then(|| self.dependents.get(&task_id).cloned().unwrap_or_default())
            .ok_or(PipelineError::TaskNotFound(task_id))
    }

    /// Get all tasks.
    pub fn tasks(&self) -> impl Iterator<Item = &Task> {
        self.tasks.values()
    }

    /// Get task count.
    pub fn task_count(&self) -> usize {
        self.tasks.len()
    }

    /// Validate pipeline structure.
    pub fn validate(&self) -> Result<(), PipelineError> {
        if self.tasks.is_empty() {
            return Err(PipelineError::EmptyPipeline);
        }

        // Validate all tasks
        for task in self.tasks() {
            if let Err(e) = task.validate() {
                return Err(PipelineError::ValidationFailed(e.to_string()));
            }
        }

        // Check for cycles
        self.topological_sort()?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tasks::TaskKind;

    #[test]
    fn test_pipeline_id_display() {
        let id = PipelineId(123);
        assert_eq!(id.to_string(), "pipeline_123");
    }

    #[test]
    fn test_pipeline_creation() {
        let pipeline = Pipeline::new("test_pipeline");
        assert_eq!(pipeline.name, "test_pipeline");
        assert_eq!(pipeline.task_count(), 0);
    }

    #[test]
    fn test_add_task() {
        let mut pipeline = Pipeline::new("test");
        let task = Task::new("task1", TaskKind::Synchronous);
        let task_id = task.id;
        pipeline.add_task(task).unwrap();
        assert_eq!(pipeline.task_count(), 1);
        assert!(pipeline.get_task(task_id).is_ok());
    }

    #[test]
    fn test_add_duplicate_task() {
        let mut pipeline = Pipeline::new("test");
        let task = Task::new("task1", TaskKind::Synchronous);
        let task_id = task.id;
        pipeline.add_task(task).unwrap();

        let task2 = Task {
            id: task_id,
            name: "task2".to_string(),
            kind: TaskKind::Synchronous,
            max_retries: 1,
            timeout_seconds: None,
            metadata: serde_json::json!({}),
            inputs: serde_json::json!({}),
            outputs: None,
        };
        assert!(matches!(
            pipeline.add_task(task2),
            Err(PipelineError::DuplicateTask(_))
        ));
    }

    #[test]
    fn test_simple_dependency() {
        let mut pipeline = Pipeline::new("test");
        let task1 = Task::new("task1", TaskKind::Synchronous);
        let task2 = Task::new("task2", TaskKind::Synchronous);
        let id1 = task1.id;
        let id2 = task2.id;

        pipeline.add_task(task1).unwrap();
        pipeline.add_task(task2).unwrap();
        pipeline.depend(id2, id1).unwrap();

        let deps = pipeline.get_dependencies(id2).unwrap();
        assert!(deps.contains(&id1));
    }

    #[test]
    fn test_self_dependency_rejected() {
        let mut pipeline = Pipeline::new("test");
        let task = Task::new("task1", TaskKind::Synchronous);
        let id = task.id;
        pipeline.add_task(task).unwrap();

        assert!(matches!(
            pipeline.depend(id, id),
            Err(PipelineError::InvalidDependency(_))
        ));
    }

    #[test]
    fn test_circular_dependency_detection() {
        let mut pipeline = Pipeline::new("test");
        let task1 = Task::new("task1", TaskKind::Synchronous);
        let task2 = Task::new("task2", TaskKind::Synchronous);
        let id1 = task1.id;
        let id2 = task2.id;

        pipeline.add_task(task1).unwrap();
        pipeline.add_task(task2).unwrap();
        pipeline.depend(id2, id1).unwrap();

        // This would create a cycle: id1 <- id2 <- id1
        assert!(matches!(
            pipeline.depend(id1, id2),
            Err(PipelineError::CircularDependency(_))
        ));
    }

    #[test]
    fn test_topological_sort_simple() {
        let mut pipeline = Pipeline::new("test");
        let task1 = Task::new("task1", TaskKind::Synchronous);
        let task2 = Task::new("task2", TaskKind::Synchronous);
        let id1 = task1.id;
        let id2 = task2.id;

        pipeline.add_task(task1).unwrap();
        pipeline.add_task(task2).unwrap();
        pipeline.depend(id2, id1).unwrap();

        let sorted = pipeline.topological_sort().unwrap();
        assert_eq!(sorted.len(), 2);
        assert_eq!(sorted[0], id1);
        assert_eq!(sorted[1], id2);
    }

    #[test]
    fn test_topological_sort_independent() {
        let mut pipeline = Pipeline::new("test");
        let task1 = Task::new("task1", TaskKind::Synchronous);
        let task2 = Task::new("task2", TaskKind::Synchronous);

        pipeline.add_task(task1).unwrap();
        pipeline.add_task(task2).unwrap();

        let sorted = pipeline.topological_sort().unwrap();
        assert_eq!(sorted.len(), 2);
    }

    #[test]
    fn test_topological_sort_complex() {
        let mut pipeline = Pipeline::new("test");
        let t1 = Task::new("t1", TaskKind::Synchronous);
        let t2 = Task::new("t2", TaskKind::Synchronous);
        let t3 = Task::new("t3", TaskKind::Synchronous);
        let t4 = Task::new("t4", TaskKind::Synchronous);

        let id1 = t1.id;
        let id2 = t2.id;
        let id3 = t3.id;
        let id4 = t4.id;

        pipeline.add_task(t1).unwrap();
        pipeline.add_task(t2).unwrap();
        pipeline.add_task(t3).unwrap();
        pipeline.add_task(t4).unwrap();

        // t2 -> t1
        pipeline.depend(id2, id1).unwrap();
        // t3 -> t1
        pipeline.depend(id3, id1).unwrap();
        // t4 -> t2, t3
        pipeline.depend(id4, id2).unwrap();
        pipeline.depend(id4, id3).unwrap();

        let sorted = pipeline.topological_sort().unwrap();
        assert_eq!(sorted.len(), 4);
        assert_eq!(sorted[0], id1);
        assert!(sorted[1] == id2 || sorted[1] == id3);
        assert_eq!(sorted[3], id4);
    }

    #[test]
    fn test_validate_empty_pipeline() {
        let pipeline = Pipeline::new("test");
        assert!(matches!(
            pipeline.validate(),
            Err(PipelineError::EmptyPipeline)
        ));
    }

    #[test]
    fn test_validate_valid_pipeline() {
        let mut pipeline = Pipeline::new("test");
        let task = Task::new("task1", TaskKind::Synchronous);
        pipeline.add_task(task).unwrap();
        assert!(pipeline.validate().is_ok());
    }

    #[test]
    fn test_get_dependents() {
        let mut pipeline = Pipeline::new("test");
        let task1 = Task::new("task1", TaskKind::Synchronous);
        let task2 = Task::new("task2", TaskKind::Synchronous);
        let id1 = task1.id;
        let id2 = task2.id;

        pipeline.add_task(task1).unwrap();
        pipeline.add_task(task2).unwrap();
        pipeline.depend(id2, id1).unwrap();

        let dependents = pipeline.get_dependents(id1).unwrap();
        assert!(dependents.contains(&id2));
    }

    #[test]
    fn test_pipeline_serialization() {
        let mut pipeline = Pipeline::new("serialize_test");
        let task = Task::new("task1", TaskKind::Synchronous);
        pipeline.add_task(task).unwrap();

        let json = serde_json::to_string(&pipeline).unwrap();
        let deserialized: Pipeline = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.name, pipeline.name);
        assert_eq!(deserialized.task_count(), pipeline.task_count());
    }

    #[test]
    fn test_depends_on_transitive() {
        let mut pipeline = Pipeline::new("test");
        let task1 = Task::new("task1", TaskKind::Synchronous);
        let task2 = Task::new("task2", TaskKind::Synchronous);
        let task3 = Task::new("task3", TaskKind::Synchronous);

        let id1 = task1.id;
        let id2 = task2.id;
        let id3 = task3.id;

        pipeline.add_task(task1).unwrap();
        pipeline.add_task(task2).unwrap();
        pipeline.add_task(task3).unwrap();

        pipeline.depend(id2, id1).unwrap();
        pipeline.depend(id3, id2).unwrap();

        // Check transitive dependency
        assert!(pipeline.depends_on(id3, id1));
    }

    #[test]
    fn test_task_not_found_in_dependencies() {
        let pipeline = Pipeline::new("test");
        let non_existent = TaskId(99999);
        assert!(matches!(
            pipeline.get_dependencies(non_existent),
            Err(PipelineError::TaskNotFound(_))
        ));
    }

    #[test]
    fn test_diamond_dependency() {
        let mut pipeline = Pipeline::new("test");
        let t1 = Task::new("t1", TaskKind::Synchronous);
        let t2 = Task::new("t2", TaskKind::Synchronous);
        let t3 = Task::new("t3", TaskKind::Synchronous);
        let t4 = Task::new("t4", TaskKind::Synchronous);

        let id1 = t1.id;
        let id2 = t2.id;
        let id3 = t3.id;
        let id4 = t4.id;

        pipeline.add_task(t1).unwrap();
        pipeline.add_task(t2).unwrap();
        pipeline.add_task(t3).unwrap();
        pipeline.add_task(t4).unwrap();

        pipeline.depend(id2, id1).unwrap();
        pipeline.depend(id3, id1).unwrap();
        pipeline.depend(id4, id2).unwrap();
        pipeline.depend(id4, id3).unwrap();

        let sorted = pipeline.topological_sort().unwrap();
        assert_eq!(sorted.len(), 4);
        assert_eq!(sorted[0], id1);
        assert_eq!(sorted[3], id4);
    }
}
