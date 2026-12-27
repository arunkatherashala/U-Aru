use crate::render_job::{JobStatus, Priority, RenderJob};
use std::collections::{BinaryHeap, HashMap};
use std::cmp::Ordering;

/// Job wrapper for priority queue ordering
#[derive(Clone)]
struct QueuedJob {
    job: RenderJob,
    queue_position: usize,
}

impl PartialEq for QueuedJob {
    fn eq(&self, other: &Self) -> bool {
        self.job.id == other.job.id
    }
}

impl Eq for QueuedJob {}

impl PartialOrd for QueuedJob {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for QueuedJob {
    fn cmp(&self, other: &Self) -> Ordering {
        // Higher priority first (reverse for min-heap)
        match other.job.priority.cmp(&self.job.priority) {
            Ordering::Equal => {
                // If same priority, use queue position (earlier is higher)
                self.queue_position.cmp(&other.queue_position).reverse()
            }
            ord => ord.reverse(),
        }
    }
}

/// Render queue manager handling 100+ concurrent jobs
pub struct QueueManager {
    jobs: HashMap<String, RenderJob>,
    queue: BinaryHeap<QueuedJob>,
    max_concurrent_jobs: usize,
    running_jobs: Vec<String>,
    completed_jobs: Vec<String>,
    failed_jobs: Vec<String>,
    queue_counter: usize,
}

impl QueueManager {
    pub fn new() -> Self {
        Self {
            jobs: HashMap::new(),
            queue: BinaryHeap::new(),
            max_concurrent_jobs: 4,
            running_jobs: Vec::new(),
            completed_jobs: Vec::new(),
            failed_jobs: Vec::new(),
            queue_counter: 0,
        }
    }

    pub fn with_max_concurrent(mut self, max: usize) -> Self {
        self.max_concurrent_jobs = max;
        self
    }

    pub fn add_job(&mut self, job: RenderJob) -> String {
        let job_id = job.id.clone();
        self.jobs.insert(job_id.clone(), job);
        
        let queued = QueuedJob {
            job: self.jobs[&job_id].clone(),
            queue_position: self.queue_counter,
        };
        self.queue_counter += 1;
        self.queue.push(queued);
        
        job_id
    }

    pub fn get_job(&self, job_id: &str) -> Option<&RenderJob> {
        self.jobs.get(job_id)
    }

    pub fn get_job_mut(&mut self, job_id: &str) -> Option<&mut RenderJob> {
        self.jobs.get_mut(job_id)
    }

    pub fn start_next_job(&mut self) -> Option<String> {
        if self.running_jobs.len() >= self.max_concurrent_jobs {
            return None;
        }

        // Find next queued job
        while let Some(queued) = self.queue.pop() {
            if let Some(job) = self.jobs.get_mut(&queued.job.id) {
                if job.status == JobStatus::Queued {
                    job.start();
                    self.running_jobs.push(job.id.clone());
                    return Some(job.id.clone());
                }
            }
        }

        None
    }

    pub fn complete_job(&mut self, job_id: &str) -> bool {
        if let Some(job) = self.jobs.get_mut(job_id) {
            if job.status == JobStatus::Running {
                job.complete();
                self.running_jobs.retain(|id| id != job_id);
                self.completed_jobs.push(job_id.to_string());
                return true;
            }
        }
        false
    }

    pub fn fail_job(&mut self, job_id: &str) -> bool {
        if let Some(job) = self.jobs.get_mut(job_id) {
            if !job.status.is_terminal() {
                job.fail();
                self.running_jobs.retain(|id| id != job_id);
                self.failed_jobs.push(job_id.to_string());
                return true;
            }
        }
        false
    }

    pub fn pause_job(&mut self, job_id: &str) -> bool {
        if let Some(job) = self.jobs.get_mut(job_id) {
            job.pause();
            return true;
        }
        false
    }

    pub fn resume_job(&mut self, job_id: &str) -> bool {
        if let Some(job) = self.jobs.get_mut(job_id) {
            job.resume();
            return true;
        }
        false
    }

    pub fn cancel_job(&mut self, job_id: &str) -> bool {
        if let Some(job) = self.jobs.get_mut(job_id) {
            if !job.status.is_terminal() {
                job.cancel();
                self.running_jobs.retain(|id| id != job_id);
                return true;
            }
        }
        false
    }

    pub fn total_jobs(&self) -> usize {
        self.jobs.len()
    }

    pub fn running_job_count(&self) -> usize {
        self.running_jobs.len()
    }

    pub fn completed_job_count(&self) -> usize {
        self.completed_jobs.len()
    }

    pub fn failed_job_count(&self) -> usize {
        self.failed_jobs.len()
    }

    pub fn queued_job_count(&self) -> usize {
        self.jobs.values().filter(|j| j.status == JobStatus::Queued).count()
    }

    pub fn get_running_jobs(&self) -> Vec<&RenderJob> {
        self.running_jobs
            .iter()
            .filter_map(|id| self.jobs.get(id))
            .collect()
    }

    pub fn get_completed_jobs(&self) -> Vec<&RenderJob> {
        self.completed_jobs
            .iter()
            .filter_map(|id| self.jobs.get(id))
            .collect()
    }

    pub fn get_failed_jobs(&self) -> Vec<&RenderJob> {
        self.failed_jobs
            .iter()
            .filter_map(|id| self.jobs.get(id))
            .collect()
    }

    pub fn get_queued_jobs(&self) -> Vec<&RenderJob> {
        self.jobs
            .values()
            .filter(|j| j.status == JobStatus::Queued)
            .collect()
    }

    pub fn total_work_units(&self) -> u64 {
        self.jobs.values().map(|j| j.estimated_work_units()).sum()
    }

    pub fn remaining_work_units(&self) -> u64 {
        self.jobs
            .values()
            .filter(|j| !j.status.is_terminal())
            .map(|j| j.estimated_work_units())
            .sum()
    }

    pub fn average_job_complexity(&self) -> u64 {
        if self.jobs.is_empty() {
            return 0;
        }
        self.total_work_units() / (self.jobs.len() as u64)
    }

    pub fn retry_failed_job(&mut self, job_id: &str) -> bool {
        if let Some(job) = self.jobs.get_mut(job_id) {
            if job.status == JobStatus::Failed {
                job.status = JobStatus::Queued;
                job.started_at = None;
                job.completed_at = None;
                self.failed_jobs.retain(|id| id != job_id);
                
                let queued = QueuedJob {
                    job: job.clone(),
                    queue_position: self.queue_counter,
                };
                self.queue_counter += 1;
                self.queue.push(queued);
                return true;
            }
        }
        false
    }

    pub fn clear_completed(&mut self) -> usize {
        let count = self.completed_jobs.len();
        for job_id in &self.completed_jobs {
            self.jobs.remove(job_id);
        }
        self.completed_jobs.clear();
        count
    }

    pub fn get_status_summary(&self) -> JobQueueSummary {
        JobQueueSummary {
            total_jobs: self.total_jobs(),
            running: self.running_job_count(),
            queued: self.queued_job_count(),
            completed: self.completed_job_count(),
            failed: self.failed_job_count(),
            total_work_units: self.total_work_units(),
            remaining_work_units: self.remaining_work_units(),
        }
    }
}

impl Default for QueueManager {
    fn default() -> Self {
        Self::new()
    }
}

/// Summary of queue statistics
#[derive(Clone, Debug)]
pub struct JobQueueSummary {
    pub total_jobs: usize,
    pub running: usize,
    pub queued: usize,
    pub completed: usize,
    pub failed: usize,
    pub total_work_units: u64,
    pub remaining_work_units: u64,
}

impl JobQueueSummary {
    pub fn completion_percentage(&self) -> f32 {
        if self.total_work_units == 0 {
            return 100.0;
        }
        ((self.total_work_units - self.remaining_work_units) as f32 / self.total_work_units as f32)
            * 100.0
    }

    pub fn success_rate(&self) -> f32 {
        let done = self.completed + self.failed;
        if done == 0 {
            return 0.0;
        }
        (self.completed as f32 / done as f32) * 100.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render_job::{Priority, RenderJob};

    fn create_test_job(name: &str) -> RenderJob {
        RenderJob::new(
            name.to_string(),
            format!("/scene{}.blend", name),
            format!("/output{}/", name),
        )
    }

    #[test]
    fn test_queue_manager_creation() {
        let manager = QueueManager::new();
        assert_eq!(manager.total_jobs(), 0);
        assert_eq!(manager.running_job_count(), 0);
    }

    #[test]
    fn test_add_job() {
        let mut manager = QueueManager::new();
        let job = create_test_job("test1");
        let job_id = manager.add_job(job);
        assert_eq!(manager.total_jobs(), 1);
        assert!(manager.get_job(&job_id).is_some());
    }

    #[test]
    fn test_add_multiple_jobs() {
        let mut manager = QueueManager::new();
        for i in 0..10 {
            manager.add_job(create_test_job(&format!("job{}", i)));
        }
        assert_eq!(manager.total_jobs(), 10);
    }

    #[test]
    fn test_start_next_job() {
        let mut manager = QueueManager::new();
        let job = create_test_job("test");
        let job_id = manager.add_job(job);
        
        let started = manager.start_next_job();
        assert_eq!(started, Some(job_id.clone()));
        assert_eq!(manager.running_job_count(), 1);
        assert_eq!(manager.get_job(&job_id).unwrap().status, JobStatus::Running);
    }

    #[test]
    fn test_start_multiple_jobs_respects_concurrency() {
        let mut manager = QueueManager::new().with_max_concurrent(2);
        for i in 0..5 {
            manager.add_job(create_test_job(&format!("job{}", i)));
        }
        
        manager.start_next_job();
        manager.start_next_job();
        assert_eq!(manager.running_job_count(), 2);
        
        let third = manager.start_next_job();
        assert_eq!(third, None);
    }

    #[test]
    fn test_complete_job() {
        let mut manager = QueueManager::new();
        let job = create_test_job("test");
        let job_id = manager.add_job(job);
        manager.start_next_job();
        
        assert!(manager.complete_job(&job_id));
        assert_eq!(manager.completed_job_count(), 1);
        assert_eq!(manager.get_job(&job_id).unwrap().status, JobStatus::Completed);
    }

    #[test]
    fn test_fail_job() {
        let mut manager = QueueManager::new();
        let job = create_test_job("test");
        let job_id = manager.add_job(job);
        manager.start_next_job();
        
        assert!(manager.fail_job(&job_id));
        assert_eq!(manager.failed_job_count(), 1);
        assert_eq!(manager.get_job(&job_id).unwrap().status, JobStatus::Failed);
    }

    #[test]
    fn test_pause_resume_job() {
        let mut manager = QueueManager::new();
        let job = create_test_job("test");
        let job_id = manager.add_job(job);
        manager.start_next_job();
        
        manager.pause_job(&job_id);
        assert_eq!(manager.get_job(&job_id).unwrap().status, JobStatus::Paused);
        
        manager.resume_job(&job_id);
        assert_eq!(manager.get_job(&job_id).unwrap().status, JobStatus::Running);
    }

    #[test]
    fn test_cancel_job() {
        let mut manager = QueueManager::new();
        let job = create_test_job("test");
        let job_id = manager.add_job(job);
        
        assert!(manager.cancel_job(&job_id));
        assert_eq!(manager.get_job(&job_id).unwrap().status, JobStatus::Cancelled);
    }

    #[test]
    fn test_priority_scheduling() {
        let mut manager = QueueManager::new().with_max_concurrent(1);
        
        let normal_job = create_test_job("normal");
        let normal_id = manager.add_job(normal_job);
        
        let high_job = create_test_job("high").with_priority(Priority::High);
        let high_id = manager.add_job(high_job);
        
        manager.start_next_job();
        manager.complete_job(&normal_id);
        manager.start_next_job();
        
        // The high priority job should have been started
        assert_eq!(
            manager.get_job(&high_id).unwrap().status,
            JobStatus::Running
        );
    }

    #[test]
    fn test_total_work_units() {
        let mut manager = QueueManager::new();
        let job1 = create_test_job("j1").with_frames(1, 10, 1);
        let job2 = create_test_job("j2").with_frames(1, 20, 1);
        
        manager.add_job(job1);
        manager.add_job(job2);
        
        let total = manager.total_work_units();
        assert!(total > 0);
    }

    #[test]
    fn test_remaining_work_units() {
        let mut manager = QueueManager::new();
        let job = create_test_job("test");
        let job_id = manager.add_job(job);
        
        let total = manager.total_work_units();
        let remaining = manager.remaining_work_units();
        assert_eq!(total, remaining);
        
        manager.start_next_job();
        manager.complete_job(&job_id);
        
        assert_eq!(manager.remaining_work_units(), 0);
    }

    #[test]
    fn test_average_job_complexity() {
        let mut manager = QueueManager::new();
        for _ in 0..10 {
            manager.add_job(create_test_job("test"));
        }
        
        assert!(manager.average_job_complexity() > 0);
    }

    #[test]
    fn test_retry_failed_job() {
        let mut manager = QueueManager::new();
        let job = create_test_job("test");
        let job_id = manager.add_job(job);
        manager.start_next_job();
        manager.fail_job(&job_id);
        
        assert!(manager.retry_failed_job(&job_id));
        assert_eq!(manager.get_job(&job_id).unwrap().status, JobStatus::Queued);
        assert_eq!(manager.failed_job_count(), 0);
    }

    #[test]
    fn test_clear_completed() {
        let mut manager = QueueManager::new();
        for i in 0..5 {
            let job = create_test_job(&format!("job{}", i));
            let job_id = manager.add_job(job);
            manager.start_next_job();
            manager.complete_job(&job_id);
        }
        
        assert_eq!(manager.completed_job_count(), 5);
        let cleared = manager.clear_completed();
        assert_eq!(cleared, 5);
        assert_eq!(manager.total_jobs(), 0);
    }

    #[test]
    fn test_get_running_jobs() {
        let mut manager = QueueManager::new();
        for i in 0..3 {
            manager.add_job(create_test_job(&format!("job{}", i)));
        }
        manager.start_next_job();
        
        let running = manager.get_running_jobs();
        assert_eq!(running.len(), 1);
    }

    #[test]
    fn test_job_queue_summary() {
        let mut manager = QueueManager::new();
        for i in 0..5 {
            manager.add_job(create_test_job(&format!("job{}", i)));
        }
        manager.start_next_job();
        
        let summary = manager.get_status_summary();
        assert_eq!(summary.total_jobs, 5);
        assert_eq!(summary.running, 1);
        assert_eq!(summary.queued, 4);
    }

    #[test]
    fn test_completion_percentage() {
        let summary = JobQueueSummary {
            total_jobs: 100,
            running: 10,
            queued: 20,
            completed: 60,
            failed: 10,
            total_work_units: 1000,
            remaining_work_units: 500,
        };
        
        assert!((summary.completion_percentage() - 50.0).abs() < 0.01);
    }

    #[test]
    fn test_success_rate() {
        let summary = JobQueueSummary {
            total_jobs: 100,
            running: 0,
            queued: 0,
            completed: 90,
            failed: 10,
            total_work_units: 1000,
            remaining_work_units: 0,
        };
        
        assert!((summary.success_rate() - 90.0).abs() < 0.01);
    }

    #[test]
    fn test_large_queue_capacity() {
        let mut manager = QueueManager::new();
        for i in 0..150 {
            manager.add_job(create_test_job(&format!("job{}", i)));
        }
        assert_eq!(manager.total_jobs(), 150);
    }
}
