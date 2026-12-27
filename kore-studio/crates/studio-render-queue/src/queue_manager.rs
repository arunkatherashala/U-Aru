//! Queue Management and Job Scheduling

use crate::render_job::{RenderJob, JobId, JobStatus, Priority, FrameRange, Resolution, RenderFormat};
use std::collections::{BinaryHeap, HashMap, VecDeque};
use std::cmp::Ordering;

#[derive(Debug, Clone)]
struct JobPriority {
    job_id: JobId,
    priority: Priority,
}

impl PartialEq for JobPriority {
    fn eq(&self, other: &Self) -> bool { self.job_id == other.job_id }
}

impl Eq for JobPriority {}

impl PartialOrd for JobPriority {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> { Some(self.cmp(other)) }
}

impl Ord for JobPriority {
    fn cmp(&self, other: &Self) -> Ordering {
        other.priority.cmp(&self.priority).then_with(|| self.job_id.cmp(&other.job_id))
    }
}

/// Job queue for managing render jobs
pub struct JobQueue {
    queue: VecDeque<JobId>,
    priority_queue: BinaryHeap<JobPriority>,
    all_jobs: HashMap<JobId, RenderJob>,
    running_jobs: Vec<JobId>,
    completed_jobs: Vec<JobId>,
    failed_jobs: Vec<JobId>,
    next_job_id: u32,
    use_priority: bool,
}

impl JobQueue {
    pub fn new() -> Self {
        Self {
            queue: VecDeque::new(),
            priority_queue: BinaryHeap::new(),
            all_jobs: HashMap::new(),
            running_jobs: Vec::new(),
            completed_jobs: Vec::new(),
            failed_jobs: Vec::new(),
            next_job_id: 1,
            use_priority: true,
        }
    }

    pub fn set_use_priority(&mut self, use_priority: bool) {
        self.use_priority = use_priority;
    }

    pub fn add_job(&mut self, mut job: RenderJob) -> Result<JobId, String> {
        if self.all_jobs.len() >= 100 {
            return Err("Queue at capacity".to_string());
        }

        job.id = JobId(self.next_job_id);
        self.next_job_id += 1;
        job.status = JobStatus::Queued;

        let job_id = job.id;
        self.all_jobs.insert(job_id, job);

        if self.use_priority {
            self.priority_queue.push(JobPriority {
                job_id,
                priority: self.all_jobs[&job_id].priority,
            });
        } else {
            self.queue.push_back(job_id);
        }

        Ok(job_id)
    }

    pub fn next_job(&mut self) -> Option<JobId> {
        let job_id = if self.use_priority {
            self.priority_queue.pop().map(|jp| jp.job_id)
        } else {
            self.queue.pop_front()
        };

        if let Some(id) = job_id {
            if !self.running_jobs.contains(&id) {
                self.running_jobs.push(id);
                return Some(id);
            }
        }
        None
    }

    pub fn get_job(&self, id: JobId) -> Option<&RenderJob> { self.all_jobs.get(&id) }
    pub fn get_job_mut(&mut self, id: JobId) -> Option<&mut RenderJob> { self.all_jobs.get_mut(&id) }

    pub fn pause_job(&mut self, id: JobId) -> Result<(), String> {
        if let Some(job) = self.get_job_mut(id) {
            job.pause();
            Ok(())
        } else {
            Err("Job not found".to_string())
        }
    }

    pub fn resume_job(&mut self, id: JobId) -> Result<(), String> {
        if let Some(job) = self.get_job_mut(id) {
            if job.status == JobStatus::Paused {
                job.resume();
                if self.use_priority {
                    self.priority_queue.push(JobPriority { job_id: id, priority: job.priority });
                } else {
                    self.queue.push_back(id);
                }
            }
            Ok(())
        } else {
            Err("Job not found".to_string())
        }
    }

    pub fn complete_job(&mut self, id: JobId) -> Result<(), String> {
        if let Some(job) = self.get_job_mut(id) {
            job.complete();
            self.running_jobs.retain(|&jid| jid != id);
            self.completed_jobs.push(id);
            Ok(())
        } else {
            Err("Job not found".to_string())
        }
    }

    pub fn fail_job(&mut self, id: JobId, error: String) -> Result<(), String> {
        if let Some(job) = self.get_job_mut(id) {
            job.fail(error);
            self.running_jobs.retain(|&jid| jid != id);
            self.failed_jobs.push(id);
            Ok(())
        } else {
            Err("Job not found".to_string())
        }
    }

    pub fn cancel_job(&mut self, id: JobId) -> Result<(), String> {
        if let Some(job) = self.get_job_mut(id) {
            job.cancel();
            self.running_jobs.retain(|&jid| jid != id);
            Ok(())
        } else {
            Err("Job not found".to_string())
        }
    }

    pub fn remove_job(&mut self, id: JobId) -> Result<RenderJob, String> {
        if let Some(job) = self.all_jobs.remove(&id) {
            self.running_jobs.retain(|&jid| jid != id);
            self.completed_jobs.retain(|&jid| jid != id);
            self.failed_jobs.retain(|&jid| jid != id);
            Ok(job)
        } else {
            Err("Job not found".to_string())
        }
    }

    pub fn queued_count(&self) -> usize { self.queue.len() + self.priority_queue.len() }
    pub fn running_count(&self) -> usize { self.running_jobs.len() }
    pub fn completed_count(&self) -> usize { self.completed_jobs.len() }
    pub fn failed_count(&self) -> usize { self.failed_jobs.len() }
    pub fn total_job_count(&self) -> usize { self.all_jobs.len() }
    pub fn get_running_jobs(&self) -> Vec<JobId> { self.running_jobs.clone() }

    pub fn clear_completed(&mut self) -> usize {
        let count = self.completed_jobs.len();
        for id in self.completed_jobs.drain(..) {
            self.all_jobs.remove(&id);
        }
        count
    }

    pub fn get_all_jobs(&self) -> Vec<JobId> { self.all_jobs.keys().copied().collect() }
}

impl Default for JobQueue {
    fn default() -> Self { Self::new() }
}

/// Queue manager with comprehensive statistics
pub struct QueueManager {
    queue: JobQueue,
}

impl QueueManager {
    pub fn new() -> Self { Self { queue: JobQueue::new() } }

    pub fn add_job(&mut self, job: RenderJob) -> Result<JobId, String> { self.queue.add_job(job) }
    pub fn next_job(&mut self) -> Option<JobId> { self.queue.next_job() }
    pub fn get_job(&self, id: JobId) -> Option<&RenderJob> { self.queue.get_job(id) }
    pub fn get_job_mut(&mut self, id: JobId) -> Option<&mut RenderJob> { self.queue.get_job_mut(id) }
    pub fn pause_job(&mut self, id: JobId) -> Result<(), String> { self.queue.pause_job(id) }
    pub fn resume_job(&mut self, id: JobId) -> Result<(), String> { self.queue.resume_job(id) }
    pub fn complete_job(&mut self, id: JobId) -> Result<(), String> { self.queue.complete_job(id) }
    pub fn fail_job(&mut self, id: JobId, error: String) -> Result<(), String> { self.queue.fail_job(id, error) }
    pub fn cancel_job(&mut self, id: JobId) -> Result<(), String> { self.queue.cancel_job(id) }
    pub fn remove_job(&mut self, id: JobId) -> Result<RenderJob, String> { self.queue.remove_job(id) }

    pub fn get_statistics(&self) -> QueueStatistics {
        let mut total_frames = 0u32;
        let mut completed_frames = 0u32;
        let mut total_data_size = 0u64;

        for job in self.queue.all_jobs.values() {
            total_frames += job.total_frames();
            completed_frames += job.frames_completed;
            total_data_size += job.estimated_data_size();
        }

        QueueStatistics {
            total_jobs: self.queue.total_job_count(),
            queued_jobs: self.queue.queued_count(),
            running_jobs: self.queue.running_count(),
            completed_jobs: self.queue.completed_count(),
            failed_jobs: self.queue.failed_count(),
            total_frames,
            completed_frames,
            total_data_size,
        }
    }
}

impl Default for QueueManager {
    fn default() -> Self { Self::new() }
}

/// Statistics about the render queue
#[derive(Debug, Clone, Copy)]
pub struct QueueStatistics {
    pub total_jobs: usize,
    pub queued_jobs: usize,
    pub running_jobs: usize,
    pub completed_jobs: usize,
    pub failed_jobs: usize,
    pub total_frames: u32,
    pub completed_frames: u32,
    pub total_data_size: u64,
}

impl QueueStatistics {
    pub fn overall_progress(&self) -> f32 {
        if self.total_frames == 0 { 1.0 } else { self.completed_frames as f32 / self.total_frames as f32 }
    }

    pub fn remaining_frames(&self) -> u32 {
        self.total_frames.saturating_sub(self.completed_frames)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_job(id: u32) -> RenderJob {
        RenderJob::new(
            JobId(id),
            format!("job_{}", id),
            FrameRange::new(1, 10).unwrap(),
            Resolution::hd_1080p(),
            RenderFormat::PNG,
            Priority::Normal,
            "/output".to_string(),
            "/scene".to_string(),
        )
    }

    #[test] fn test_job_queue_creation() { let queue = JobQueue::new(); assert_eq!(queue.total_job_count(), 0); }
    #[test] fn test_add_job() { let mut queue = JobQueue::new(); let job = create_test_job(1); assert!(queue.add_job(job).is_ok()); assert_eq!(queue.total_job_count(), 1); }
    #[test] fn test_add_multiple_jobs() { let mut queue = JobQueue::new(); for i in 1..=10 { assert!(queue.add_job(create_test_job(i)).is_ok()); } assert_eq!(queue.total_job_count(), 10); }
    #[test] fn test_queue_capacity_limit() { let mut queue = JobQueue::new(); for i in 1..=100 { assert!(queue.add_job(create_test_job(i)).is_ok()); } assert!(queue.add_job(create_test_job(101)).is_err()); }
    #[test] fn test_get_job() { let mut queue = JobQueue::new(); let id = queue.add_job(create_test_job(1)).unwrap(); assert_eq!(queue.get_job(id).unwrap().name, "job_1"); }
    #[test] fn test_next_job_fifo() { let mut queue = JobQueue::new(); queue.set_use_priority(false); for i in 1..=3 { queue.add_job(create_test_job(i)).unwrap(); } assert_eq!(queue.next_job().unwrap().0, 1); assert_eq!(queue.next_job().unwrap().0, 2); }
    #[test] fn test_pause_resume_job() { let mut queue = JobQueue::new(); let id = queue.add_job(create_test_job(1)).unwrap(); assert!(queue.pause_job(id).is_ok()); assert_eq!(queue.get_job(id).unwrap().status, JobStatus::Paused); assert!(queue.resume_job(id).is_ok()); assert_eq!(queue.get_job(id).unwrap().status, JobStatus::Running); }
    #[test] fn test_complete_job() { let mut queue = JobQueue::new(); let id = queue.add_job(create_test_job(1)).unwrap(); assert!(queue.complete_job(id).is_ok()); assert_eq!(queue.get_job(id).unwrap().status, JobStatus::Completed); assert_eq!(queue.completed_count(), 1); }
    #[test] fn test_fail_job() { let mut queue = JobQueue::new(); let id = queue.add_job(create_test_job(1)).unwrap(); assert!(queue.fail_job(id, "OOM".to_string()).is_ok()); assert_eq!(queue.get_job(id).unwrap().status, JobStatus::Failed); assert_eq!(queue.failed_count(), 1); }
    #[test] fn test_cancel_job() { let mut queue = JobQueue::new(); let id = queue.add_job(create_test_job(1)).unwrap(); assert!(queue.cancel_job(id).is_ok()); assert_eq!(queue.get_job(id).unwrap().status, JobStatus::Cancelled); }
    #[test] fn test_remove_job() { let mut queue = JobQueue::new(); let id = queue.add_job(create_test_job(1)).unwrap(); assert!(queue.remove_job(id).is_ok()); assert_eq!(queue.total_job_count(), 0); }
    #[test] fn test_queue_manager() { let mut manager = QueueManager::new(); let id = manager.add_job(create_test_job(1)).unwrap(); let stats = manager.get_statistics(); assert_eq!(stats.total_jobs, 1); assert_eq!(stats.queued_jobs, 1); assert_eq!(stats.total_frames, 10); }
    #[test] fn test_queue_statistics() { let mut manager = QueueManager::new(); for i in 1..=5 { manager.add_job(create_test_job(i)).unwrap(); } let stats = manager.get_statistics(); assert_eq!(stats.total_jobs, 5); assert_eq!(stats.total_frames, 50); }
    #[test] fn test_overall_progress() { let mut stats = QueueStatistics { total_jobs: 1, queued_jobs: 0, running_jobs: 1, completed_jobs: 0, failed_jobs: 0, total_frames: 100, completed_frames: 50, total_data_size: 1_000_000 }; assert_eq!(stats.overall_progress(), 0.5); stats.completed_frames = 100; assert_eq!(stats.overall_progress(), 1.0); }
    #[test] fn test_clear_completed() { let mut queue = JobQueue::new(); let id1 = queue.add_job(create_test_job(1)).unwrap(); let id2 = queue.add_job(create_test_job(2)).unwrap(); queue.complete_job(id1).unwrap(); queue.complete_job(id2).unwrap(); assert_eq!(queue.completed_count(), 2); assert_eq!(queue.clear_completed(), 2); assert_eq!(queue.total_job_count(), 0); }
    #[test] fn test_priority_scheduling() { let mut queue = JobQueue::new(); queue.set_use_priority(true); let mut job_low = create_test_job(1); job_low.priority = Priority::Low; queue.add_job(job_low).unwrap(); let mut job_high = create_test_job(2); job_high.priority = Priority::High; queue.add_job(job_high).unwrap(); assert_eq!(queue.next_job().unwrap().0, 2); }
    #[test] fn test_running_job_tracking() { let mut queue = JobQueue::new(); let id = queue.add_job(create_test_job(1)).unwrap(); queue.next_job(); assert_eq!(queue.running_count(), 1); assert!(queue.get_running_jobs().contains(&id)); }
}
