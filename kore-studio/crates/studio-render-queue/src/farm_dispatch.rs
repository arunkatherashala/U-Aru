use crate::render_job::RenderJob;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Machine type in render farm
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MachineType {
    GPU,
    CPU,
    Hybrid,
}

impl MachineType {
    pub fn as_str(&self) -> &str {
        match self {
            MachineType::GPU => "gpu",
            MachineType::CPU => "cpu",
            MachineType::Hybrid => "hybrid",
        }
    }
}

/// Render node in the farm
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RenderNode {
    pub id: String,
    pub hostname: String,
    pub machine_type: MachineType,
    pub cores: u32,
    pub memory_gb: u32,
    pub available: bool,
    pub current_job: Option<String>,
    pub completed_frames: u32,
    pub performance_score: f32,
}

impl RenderNode {
    pub fn new(id: String, hostname: String, machine_type: MachineType, cores: u32) -> Self {
        Self {
            id,
            hostname,
            machine_type,
            cores,
            memory_gb: 16,
            available: true,
            current_job: None,
            completed_frames: 0,
            performance_score: 1.0,
        }
    }

    pub fn with_memory(mut self, memory_gb: u32) -> Self {
        self.memory_gb = memory_gb;
        self
    }

    pub fn assign_job(&mut self, job_id: String) -> bool {
        if self.available && self.current_job.is_none() {
            self.current_job = Some(job_id);
            self.available = false;
            return true;
        }
        false
    }

    pub fn complete_frame(&mut self) {
        self.completed_frames += 1;
    }

    pub fn free(&mut self) {
        self.current_job = None;
        self.available = true;
        self.completed_frames = 0;
    }
}

/// Render task for a single node
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RenderTask {
    pub id: String,
    pub job_id: String,
    pub frame_number: i32,
    pub node_id: Option<String>,
    pub status: TaskStatus,
    pub estimated_duration_seconds: u32,
    pub actual_duration_seconds: Option<u32>,
}

impl RenderTask {
    pub fn new(job_id: String, frame_number: i32) -> Self {
        Self {
            id: format!("{}_frame_{}", job_id, frame_number),
            job_id,
            frame_number,
            node_id: None,
            status: TaskStatus::Pending,
            estimated_duration_seconds: 300,
            actual_duration_seconds: None,
        }
    }

    pub fn assign_to_node(&mut self, node_id: String) {
        self.node_id = Some(node_id);
        self.status = TaskStatus::Assigned;
    }

    pub fn start(&mut self) {
        self.status = TaskStatus::Running;
    }

    pub fn complete(&mut self, duration_seconds: u32) {
        self.status = TaskStatus::Completed;
        self.actual_duration_seconds = Some(duration_seconds);
    }

    pub fn fail(&mut self) {
        self.status = TaskStatus::Failed;
    }
}

/// Status of a render task
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TaskStatus {
    Pending,
    Assigned,
    Running,
    Completed,
    Failed,
}

/// Render farm dispatcher for managing distributed rendering
pub struct FarmDispatcher {
    nodes: HashMap<String, RenderNode>,
    tasks: HashMap<String, RenderTask>,
    job_tasks: HashMap<String, Vec<String>>,
    dispatch_history: Vec<DispatchRecord>,
}

/// Record of task dispatch event
#[derive(Clone, Debug)]
pub struct DispatchRecord {
    pub task_id: String,
    pub node_id: String,
    pub job_id: String,
    pub timestamp: chrono::DateTime<chrono::Utc>,
}

impl FarmDispatcher {
    pub fn new() -> Self {
        Self {
            nodes: HashMap::new(),
            tasks: HashMap::new(),
            job_tasks: HashMap::new(),
            dispatch_history: Vec::new(),
        }
    }

    pub fn register_node(&mut self, node: RenderNode) -> String {
        let node_id = node.id.clone();
        self.nodes.insert(node_id.clone(), node);
        node_id
    }

    pub fn unregister_node(&mut self, node_id: &str) -> bool {
        self.nodes.remove(node_id).is_some()
    }

    pub fn get_node(&self, node_id: &str) -> Option<&RenderNode> {
        self.nodes.get(node_id)
    }

    pub fn get_node_mut(&mut self, node_id: &str) -> Option<&mut RenderNode> {
        self.nodes.get_mut(node_id)
    }

    pub fn create_tasks_for_job(&mut self, job: &RenderJob) -> Vec<String> {
        let mut task_ids = Vec::new();
        let mut frame = job.frame_start;

        while frame <= job.frame_end {
            let task = RenderTask::new(job.id.clone(), frame);
            let task_id = task.id.clone();
            self.tasks.insert(task_id.clone(), task);
            task_ids.push(task_id);
            frame += job.frame_step;
        }

        self.job_tasks.insert(job.id.clone(), task_ids.clone());
        task_ids
    }

    pub fn dispatch_task(&mut self, task_id: &str, node_id: &str) -> bool {
        // Find an available node
        let best_node = if let Some(node) = self.nodes.get(node_id) {
            if !node.available {
                // Try to find another available node
                self.find_best_available_node().map(|n| n.clone())
            } else {
                Some(node.clone())
            }
        } else {
            self.find_best_available_node().map(|n| n.clone())
        };

        if let Some(mut node) = best_node {
            if let Some(task) = self.tasks.get_mut(task_id) {
                if task.status == TaskStatus::Pending {
                    task.assign_to_node(node.id.clone());
                    task.start();

                    node.assign_job(task.job_id.clone());
                    self.nodes.insert(node.id.clone(), node.clone());

                    self.dispatch_history.push(DispatchRecord {
                        task_id: task_id.to_string(),
                        node_id: node.id.clone(),
                        job_id: task.job_id.clone(),
                        timestamp: chrono::Utc::now(),
                    });

                    return true;
                }
            }
        }
        false
    }

    pub fn complete_task(&mut self, task_id: &str, duration_seconds: u32) -> bool {
        if let Some(task) = self.tasks.get_mut(task_id) {
            if task.status == TaskStatus::Running {
                task.complete(duration_seconds);

                if let Some(node_id) = &task.node_id {
                    if let Some(node) = self.nodes.get_mut(node_id) {
                        node.complete_frame();
                    }
                }
                return true;
            }
        }
        false
    }

    pub fn fail_task(&mut self, task_id: &str) -> bool {
        if let Some(task) = self.tasks.get_mut(task_id) {
            if task.status != TaskStatus::Completed {
                task.fail();
                return true;
            }
        }
        false
    }

    pub fn free_node(&mut self, node_id: &str) -> bool {
        if let Some(node) = self.nodes.get_mut(node_id) {
            node.free();
            return true;
        }
        false
    }

    fn find_best_available_node(&self) -> Option<&RenderNode> {
        self.nodes
            .values()
            .filter(|n| n.available)
            .max_by(|a, b| {
                let a_score = a.cores as f32 * a.performance_score;
                let b_score = b.cores as f32 * b.performance_score;
                a_score.partial_cmp(&b_score).unwrap_or(std::cmp::Ordering::Equal)
            })
    }

    pub fn get_active_nodes(&self) -> Vec<&RenderNode> {
        self.nodes.values().filter(|n| !n.available).collect()
    }

    pub fn get_available_nodes(&self) -> Vec<&RenderNode> {
        self.nodes.values().filter(|n| n.available).collect()
    }

    pub fn get_job_tasks(&self, job_id: &str) -> Vec<&RenderTask> {
        self.job_tasks
            .get(job_id)
            .map(|task_ids| {
                task_ids
                    .iter()
                    .filter_map(|id| self.tasks.get(id))
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn get_job_progress(&self, job_id: &str) -> JobProgress {
        let tasks = self.get_job_tasks(job_id);
        let total = tasks.len() as u32;
        let completed = tasks.iter().filter(|t| t.status == TaskStatus::Completed).count() as u32;
        let failed = tasks.iter().filter(|t| t.status == TaskStatus::Failed).count() as u32;
        let running = tasks.iter().filter(|t| t.status == TaskStatus::Running).count() as u32;

        JobProgress {
            job_id: job_id.to_string(),
            total_frames: total,
            completed_frames: completed,
            failed_frames: failed,
            running_frames: running,
            pending_frames: total - completed - failed - running,
        }
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn task_count(&self) -> usize {
        self.tasks.len()
    }

    pub fn get_farm_utilization(&self) -> FarmUtilization {
        let active = self.get_active_nodes().len();
        let available = self.get_available_nodes().len();
        let total = self.nodes.len();

        FarmUtilization {
            total_nodes: total,
            active_nodes: active,
            available_nodes: available,
            utilization_percentage: if total > 0 {
                (active as f32 / total as f32) * 100.0
            } else {
                0.0
            },
        }
    }

    pub fn get_dispatch_history(&self) -> &[DispatchRecord] {
        &self.dispatch_history
    }

    pub fn clear_history(&mut self) -> usize {
        let count = self.dispatch_history.len();
        self.dispatch_history.clear();
        count
    }
}

impl Default for FarmDispatcher {
    fn default() -> Self {
        Self::new()
    }
}

/// Job progress in render farm
#[derive(Clone, Debug)]
pub struct JobProgress {
    pub job_id: String,
    pub total_frames: u32,
    pub completed_frames: u32,
    pub failed_frames: u32,
    pub running_frames: u32,
    pub pending_frames: u32,
}

impl JobProgress {
    pub fn completion_percentage(&self) -> f32 {
        if self.total_frames == 0 {
            return 100.0;
        }
        (self.completed_frames as f32 / self.total_frames as f32) * 100.0
    }

    pub fn success_rate(&self) -> f32 {
        let done = self.completed_frames + self.failed_frames;
        if done == 0 {
            return 0.0;
        }
        (self.completed_frames as f32 / done as f32) * 100.0
    }
}

/// Farm utilization metrics
#[derive(Clone, Debug)]
pub struct FarmUtilization {
    pub total_nodes: usize,
    pub active_nodes: usize,
    pub available_nodes: usize,
    pub utilization_percentage: f32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_render_node_creation() {
        let node = RenderNode::new(
            "node1".to_string(),
            "render1.local".to_string(),
            MachineType::GPU,
            8,
        );
        assert_eq!(node.id, "node1");
        assert!(node.available);
        assert!(node.current_job.is_none());
    }

    #[test]
    fn test_render_node_assign_job() {
        let mut node = RenderNode::new(
            "node1".to_string(),
            "render1.local".to_string(),
            MachineType::GPU,
            8,
        );
        assert!(node.assign_job("job1".to_string()));
        assert!(!node.available);
        assert_eq!(node.current_job, Some("job1".to_string()));
    }

    #[test]
    fn test_render_node_assign_job_twice() {
        let mut node = RenderNode::new(
            "node1".to_string(),
            "render1.local".to_string(),
            MachineType::GPU,
            8,
        );
        assert!(node.assign_job("job1".to_string()));
        assert!(!node.assign_job("job2".to_string()));
    }

    #[test]
    fn test_render_node_free() {
        let mut node = RenderNode::new(
            "node1".to_string(),
            "render1.local".to_string(),
            MachineType::GPU,
            8,
        );
        node.assign_job("job1".to_string());
        node.complete_frame();
        assert_eq!(node.completed_frames, 1);

        node.free();
        assert!(node.available);
        assert!(node.current_job.is_none());
        assert_eq!(node.completed_frames, 0);
    }

    #[test]
    fn test_render_task_creation() {
        let task = RenderTask::new("job1".to_string(), 1);
        assert_eq!(task.frame_number, 1);
        assert_eq!(task.status, TaskStatus::Pending);
    }

    #[test]
    fn test_render_task_lifecycle() {
        let mut task = RenderTask::new("job1".to_string(), 1);
        task.assign_to_node("node1".to_string());
        assert_eq!(task.status, TaskStatus::Assigned);

        task.start();
        assert_eq!(task.status, TaskStatus::Running);

        task.complete(300);
        assert_eq!(task.status, TaskStatus::Completed);
        assert_eq!(task.actual_duration_seconds, Some(300));
    }

    #[test]
    fn test_farm_dispatcher_creation() {
        let dispatcher = FarmDispatcher::new();
        assert_eq!(dispatcher.node_count(), 0);
        assert_eq!(dispatcher.task_count(), 0);
    }

    #[test]
    fn test_register_node() {
        let mut dispatcher = FarmDispatcher::new();
        let node = RenderNode::new(
            "node1".to_string(),
            "render1.local".to_string(),
            MachineType::GPU,
            8,
        );
        dispatcher.register_node(node);
        assert_eq!(dispatcher.node_count(), 1);
    }

    #[test]
    fn test_unregister_node() {
        let mut dispatcher = FarmDispatcher::new();
        let node = RenderNode::new(
            "node1".to_string(),
            "render1.local".to_string(),
            MachineType::GPU,
            8,
        );
        dispatcher.register_node(node);
        assert!(dispatcher.unregister_node("node1"));
        assert_eq!(dispatcher.node_count(), 0);
    }

    #[test]
    fn test_create_tasks_for_job() {
        let mut dispatcher = FarmDispatcher::new();

        let job = crate::render_job::RenderJob::new(
            "test".to_string(),
            "/scene.blend".to_string(),
            "/output/".to_string(),
        ).with_frames(1, 10, 1);

        let task_ids = dispatcher.create_tasks_for_job(&job);
        assert_eq!(task_ids.len(), 10);
        assert_eq!(dispatcher.task_count(), 10);
    }

    #[test]
    fn test_dispatch_task() {
        let mut dispatcher = FarmDispatcher::new();
        let node = RenderNode::new(
            "node1".to_string(),
            "render1.local".to_string(),
            MachineType::GPU,
            8,
        );
        dispatcher.register_node(node);

        let job = crate::render_job::RenderJob::new(
            "job1".to_string(),
            "/scene.blend".to_string(),
            "/output/".to_string(),
        ).with_frames(1, 5, 1);

        let task_ids = dispatcher.create_tasks_for_job(&job);
        assert!(dispatcher.dispatch_task(&task_ids[0], "node1"));
    }

    #[test]
    fn test_complete_task() {
        let mut dispatcher = FarmDispatcher::new();
        let node = RenderNode::new(
            "node1".to_string(),
            "render1.local".to_string(),
            MachineType::GPU,
            8,
        );
        dispatcher.register_node(node);

        let job = crate::render_job::RenderJob::new(
            "job1".to_string(),
            "/scene.blend".to_string(),
            "/output/".to_string(),
        ).with_frames(1, 5, 1);

        let task_ids = dispatcher.create_tasks_for_job(&job);
        dispatcher.dispatch_task(&task_ids[0], "node1");

        assert!(dispatcher.complete_task(&task_ids[0], 300));
    }

    #[test]
    fn test_job_progress() {
        let mut dispatcher = FarmDispatcher::new();
        let node = RenderNode::new(
            "node1".to_string(),
            "render1.local".to_string(),
            MachineType::GPU,
            8,
        );
        dispatcher.register_node(node);

        let job = crate::render_job::RenderJob::new(
            "job1".to_string(),
            "/scene.blend".to_string(),
            "/output/".to_string(),
        ).with_frames(1, 10, 1);

        let job_id = job.id.clone();
        let task_ids = dispatcher.create_tasks_for_job(&job);

        for i in 0..5 {
            dispatcher.dispatch_task(&task_ids[i], "node1");
            dispatcher.complete_task(&task_ids[i], 300);
        }

        let progress = dispatcher.get_job_progress(&job_id);
        assert_eq!(progress.total_frames, 10);
        assert_eq!(progress.completed_frames, 5);
    }

    #[test]
    fn test_farm_utilization() {
        let mut dispatcher = FarmDispatcher::new();

        for i in 0..4 {
            let node = RenderNode::new(
                format!("node{}", i),
                format!("render{}.local", i),
                MachineType::GPU,
                8,
            );
            dispatcher.register_node(node);
        }

        let util = dispatcher.get_farm_utilization();
        assert_eq!(util.total_nodes, 4);
        assert_eq!(util.active_nodes, 0);
        assert_eq!(util.available_nodes, 4);
    }

    #[test]
    fn test_active_vs_available_nodes() {
        let mut dispatcher = FarmDispatcher::new();

        for i in 0..4 {
            let node = RenderNode::new(
                format!("node{}", i),
                format!("render{}.local", i),
                MachineType::GPU,
                8,
            );
            dispatcher.register_node(node);
        }

        let job = crate::render_job::RenderJob::new(
            "job1".to_string(),
            "/scene.blend".to_string(),
            "/output/".to_string(),
        ).with_frames(1, 10, 1);

        let task_ids = dispatcher.create_tasks_for_job(&job);

        dispatcher.dispatch_task(&task_ids[0], "node1");
        dispatcher.dispatch_task(&task_ids[1], "node2");

        let active = dispatcher.get_active_nodes();
        let available = dispatcher.get_available_nodes();
        assert_eq!(active.len(), 2);
        assert_eq!(available.len(), 2);
    }

    #[test]
    fn test_dispatch_history() {
        let mut dispatcher = FarmDispatcher::new();
        let node = RenderNode::new(
            "node1".to_string(),
            "render1.local".to_string(),
            MachineType::GPU,
            8,
        );
        dispatcher.register_node(node);

        let job = crate::render_job::RenderJob::new(
            "job1".to_string(),
            "/scene.blend".to_string(),
            "/output/".to_string(),
        ).with_frames(1, 5, 1);

        let task_ids = dispatcher.create_tasks_for_job(&job);
        dispatcher.dispatch_task(&task_ids[0], "node1");

        assert_eq!(dispatcher.get_dispatch_history().len(), 1);
    }

    #[test]
    fn test_clear_history() {
        let mut dispatcher = FarmDispatcher::new();
        let node = RenderNode::new(
            "node1".to_string(),
            "render1.local".to_string(),
            MachineType::GPU,
            8,
        );
        dispatcher.register_node(node);

        let job = crate::render_job::RenderJob::new(
            "job1".to_string(),
            "/scene.blend".to_string(),
            "/output/".to_string(),
        ).with_frames(1, 5, 1);

        let task_ids = dispatcher.create_tasks_for_job(&job);
        dispatcher.dispatch_task(&task_ids[0], "node1");

        let cleared = dispatcher.clear_history();
        assert_eq!(cleared, 1);
        assert_eq!(dispatcher.get_dispatch_history().len(), 0);
    }

    #[test]
    fn test_job_progress_completion_percentage() {
        let progress = JobProgress {
            job_id: "job1".to_string(),
            total_frames: 100,
            completed_frames: 50,
            failed_frames: 10,
            running_frames: 20,
            pending_frames: 20,
        };

        assert!((progress.completion_percentage() - 50.0).abs() < 0.01);
    }

    #[test]
    fn test_job_progress_success_rate() {
        let progress = JobProgress {
            job_id: "job1".to_string(),
            total_frames: 100,
            completed_frames: 90,
            failed_frames: 10,
            running_frames: 0,
            pending_frames: 0,
        };

        assert!((progress.success_rate() - 90.0).abs() < 0.01);
    }
}
