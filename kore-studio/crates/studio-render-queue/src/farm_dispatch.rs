//! Render Farm Integration and Job Dispatch

use crate::render_job::JobId;
use std::collections::{HashMap, VecDeque};
use std::fmt;

/// Unique identifier for render nodes
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeId(pub u32);

impl fmt::Display for NodeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Node({})", self.0)
    }
}

/// Resource type on a render node
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ResourceType { CPU, GPU, RAM, Disk }

/// Node resource specification
#[derive(Debug, Clone, Copy)]
pub struct Resources {
    pub cpu_cores: u32,
    pub gpu_memory_mb: u32,
    pub ram_mb: u32,
    pub disk_mb: u32,
}

impl Resources {
    pub fn new(cpu_cores: u32, gpu_memory_mb: u32, ram_mb: u32, disk_mb: u32) -> Self {
        Self { cpu_cores, gpu_memory_mb, ram_mb, disk_mb }
    }

    pub fn get(&self, resource: ResourceType) -> u32 {
        match resource {
            ResourceType::CPU => self.cpu_cores,
            ResourceType::GPU => self.gpu_memory_mb,
            ResourceType::RAM => self.ram_mb,
            ResourceType::Disk => self.disk_mb,
        }
    }

    pub fn has_sufficient(&self, required: &Resources) -> bool {
        self.cpu_cores >= required.cpu_cores
            && self.gpu_memory_mb >= required.gpu_memory_mb
            && self.ram_mb >= required.ram_mb
            && self.disk_mb >= required.disk_mb
    }
}

/// Status of a render node
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NodeStatus { Idle, Rendering, Offline, Maintenance }

impl fmt::Display for NodeStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Idle => write!(f, "Idle"),
            Self::Rendering => write!(f, "Rendering"),
            Self::Offline => write!(f, "Offline"),
            Self::Maintenance => write!(f, "Maintenance"),
        }
    }
}

/// Individual render node information
#[derive(Debug, Clone)]
pub struct RenderNode {
    pub id: NodeId,
    pub name: String,
    pub status: NodeStatus,
    pub resources: Resources,
    pub current_job: Option<JobId>,
    pub current_frame: Option<u32>,
    pub total_jobs_completed: u32,
    pub ip_address: String,
}

impl RenderNode {
    pub fn new(id: NodeId, name: String, resources: Resources, ip_address: String) -> Self {
        Self { id, name, status: NodeStatus::Idle, resources, current_job: None,
            current_frame: None, total_jobs_completed: 0, ip_address }
    }

    pub fn is_available(&self) -> bool {
        self.status == NodeStatus::Idle && self.current_job.is_none()
    }

    pub fn start_job(&mut self, job_id: JobId, frame: u32) -> Result<(), String> {
        if !self.is_available() { return Err("Node not available".to_string()); }
        self.current_job = Some(job_id);
        self.current_frame = Some(frame);
        self.status = NodeStatus::Rendering;
        Ok(())
    }

    pub fn complete_job(&mut self) -> Result<JobId, String> {
        if let Some(job_id) = self.current_job {
            self.total_jobs_completed += 1;
            self.current_job = None;
            self.current_frame = None;
            self.status = NodeStatus::Idle;
            Ok(job_id)
        } else {
            Err("No job running".to_string())
        }
    }

    pub fn go_offline(&mut self) { self.status = NodeStatus::Offline; self.current_job = None; self.current_frame = None; }
    pub fn go_online(&mut self) { self.status = NodeStatus::Idle; }
    pub fn enter_maintenance(&mut self) { self.status = NodeStatus::Maintenance; }
    pub fn exit_maintenance(&mut self) { self.status = NodeStatus::Idle; }
}

/// Result from a render node
#[derive(Debug, Clone)]
pub struct RenderResult {
    pub job_id: JobId,
    pub frame: u32,
    pub node_id: NodeId,
    pub success: bool,
    pub output_path: Option<String>,
    pub error_message: Option<String>,
    pub render_time_ms: u32,
}

impl RenderResult {
    pub fn success(job_id: JobId, frame: u32, node_id: NodeId, output_path: String, render_time_ms: u32) -> Self {
        Self { job_id, frame, node_id, success: true, output_path: Some(output_path),
            error_message: None, render_time_ms }
    }

    pub fn failure(job_id: JobId, frame: u32, node_id: NodeId, error: String) -> Self {
        Self { job_id, frame, node_id, success: false, output_path: None,
            error_message: Some(error), render_time_ms: 0 }
    }
}

/// Dispatch result
#[derive(Debug, Clone)]
pub enum DispatchResult {
    Dispatched { node_id: NodeId, frame: u32 },
    NoAvailableNodes,
    InsufficientResources,
    JobNotFound,
}

/// Farm dispatcher managing render nodes and job dispatch
pub struct FarmDispatcher {
    nodes: HashMap<NodeId, RenderNode>,
    result_queue: VecDeque<RenderResult>,
    next_node_id: u32,
    dispatch_history: Vec<(JobId, NodeId)>,
}

impl FarmDispatcher {
    pub fn new() -> Self {
        Self {
            nodes: HashMap::new(),
            result_queue: VecDeque::new(),
            next_node_id: 1,
            dispatch_history: Vec::new(),
        }
    }

    pub fn add_node(&mut self, name: String, resources: Resources, ip_address: String) -> NodeId {
        let id = NodeId(self.next_node_id);
        self.next_node_id += 1;
        let node = RenderNode::new(id, name, resources, ip_address);
        self.nodes.insert(id, node);
        id
    }

    pub fn get_node(&self, id: NodeId) -> Option<&RenderNode> { self.nodes.get(&id) }
    pub fn get_node_mut(&mut self, id: NodeId) -> Option<&mut RenderNode> { self.nodes.get_mut(&id) }

    pub fn get_available_nodes(&self) -> Vec<NodeId> {
        self.nodes.values().filter(|n| n.is_available()).map(|n| n.id).collect()
    }

    pub fn get_online_nodes(&self) -> Vec<NodeId> {
        self.nodes.values().filter(|n| n.status != NodeStatus::Offline).map(|n| n.id).collect()
    }

    pub fn node_count(&self) -> usize { self.nodes.len() }
    pub fn available_node_count(&self) -> usize { self.get_available_nodes().len() }

    pub fn dispatch_job(&mut self, job_id: JobId, frame: u32) -> DispatchResult {
        let available_nodes = self.get_available_nodes();
        if available_nodes.is_empty() { return DispatchResult::NoAvailableNodes; }

        for node_id in available_nodes {
            if let Some(node) = self.get_node_mut(node_id) {
                if node.start_job(job_id, frame).is_ok() {
                    self.dispatch_history.push((job_id, node_id));
                    return DispatchResult::Dispatched { node_id, frame };
                }
            }
        }

        DispatchResult::InsufficientResources
    }

    pub fn submit_result(&mut self, result: RenderResult) -> Result<(), String> {
        if let Some(node) = self.get_node_mut(result.node_id) {
            if result.success {
                node.complete_job()?;
            } else {
                node.current_job = None;
                node.current_frame = None;
                node.status = NodeStatus::Idle;
            }
        } else {
            return Err("Node not found".to_string());
        }

        self.result_queue.push_back(result);
        Ok(())
    }

    pub fn next_result(&mut self) -> Option<RenderResult> { self.result_queue.pop_front() }
    pub fn pending_result_count(&self) -> usize { self.result_queue.len() }
    pub fn get_dispatch_history(&self) -> &[(JobId, NodeId)] { &self.dispatch_history }
    pub fn clear_history(&mut self) { self.dispatch_history.clear(); }

    pub fn get_farm_status(&self) -> FarmStatus {
        let total_nodes = self.nodes.len();
        let idle_nodes = self.nodes.values().filter(|n| n.status == NodeStatus::Idle).count();
        let rendering_nodes = self.nodes.values().filter(|n| n.status == NodeStatus::Rendering).count();
        let offline_nodes = self.nodes.values().filter(|n| n.status == NodeStatus::Offline).count();

        let total_cpu = self.nodes.values().map(|n| n.resources.cpu_cores as u64).sum();
        let total_gpu = self.nodes.values().map(|n| n.resources.gpu_memory_mb as u64).sum();
        let total_ram = self.nodes.values().map(|n| n.resources.ram_mb as u64).sum();

        FarmStatus {
            total_nodes, idle_nodes, rendering_nodes, offline_nodes,
            total_cpu, total_gpu_mb: total_gpu, total_ram_mb: total_ram,
            pending_results: self.pending_result_count(),
        }
    }
}

impl Default for FarmDispatcher {
    fn default() -> Self { Self::new() }
}

/// Overall farm status summary
#[derive(Debug, Clone, Copy)]
pub struct FarmStatus {
    pub total_nodes: usize,
    pub idle_nodes: usize,
    pub rendering_nodes: usize,
    pub offline_nodes: usize,
    pub total_cpu: u64,
    pub total_gpu_mb: u64,
    pub total_ram_mb: u64,
    pub pending_results: usize,
}

impl FarmStatus {
    pub fn utilization(&self) -> f32 {
        if self.total_nodes == 0 { 0.0 } else { self.rendering_nodes as f32 / self.total_nodes as f32 }
    }

    pub fn online_nodes(&self) -> usize { self.total_nodes - self.offline_nodes }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_node(id: u32, cpu: u32) -> RenderNode {
        RenderNode::new(NodeId(id), format!("node_{}", id),
            Resources::new(cpu, 2048, 16384, 1_000_000), format!("192.168.1.{}", id))
    }

    #[test] fn test_node_id() { assert_ne!(NodeId(1), NodeId(2)); assert!(NodeId(1) < NodeId(2)); }
    #[test] fn test_resources() { let res = Resources::new(8, 2048, 16384, 1_000_000); assert_eq!(res.cpu_cores, 8); assert_eq!(res.get(ResourceType::GPU), 2048); }
    #[test] fn test_resources_sufficient() { let avail = Resources::new(8, 2048, 16384, 1_000_000); let req = Resources::new(4, 1024, 8192, 500_000); assert!(avail.has_sufficient(&req)); }
    #[test] fn test_resources_insufficient() { let avail = Resources::new(4, 1024, 8192, 500_000); let req = Resources::new(8, 2048, 16384, 1_000_000); assert!(!avail.has_sufficient(&req)); }
    #[test] fn test_render_node_creation() { let node = create_test_node(1, 8); assert_eq!(node.id, NodeId(1)); assert_eq!(node.status, NodeStatus::Idle); assert!(node.is_available()); }
    #[test] fn test_render_node_start_job() { let mut node = create_test_node(1, 8); assert!(node.start_job(JobId(1), 1).is_ok()); assert_eq!(node.current_job, Some(JobId(1))); assert_eq!(node.status, NodeStatus::Rendering); }
    #[test] fn test_render_node_complete_job() { let mut node = create_test_node(1, 8); node.start_job(JobId(1), 1).unwrap(); assert_eq!(node.complete_job().unwrap(), JobId(1)); assert_eq!(node.total_jobs_completed, 1); assert_eq!(node.status, NodeStatus::Idle); }
    #[test] fn test_render_node_offline() { let mut node = create_test_node(1, 8); node.go_offline(); assert_eq!(node.status, NodeStatus::Offline); assert!(!node.is_available()); }
    #[test] fn test_render_node_maintenance() { let mut node = create_test_node(1, 8); node.enter_maintenance(); assert_eq!(node.status, NodeStatus::Maintenance); node.exit_maintenance(); assert_eq!(node.status, NodeStatus::Idle); }
    #[test] fn test_render_result_success() { let result = RenderResult::success(JobId(1), 1, NodeId(1), "/out/frame.exr".to_string(), 2500); assert!(result.success); assert_eq!(result.output_path, Some("/out/frame.exr".to_string())); }
    #[test] fn test_render_result_failure() { let result = RenderResult::failure(JobId(1), 1, NodeId(1), "OOM".to_string()); assert!(!result.success); assert_eq!(result.error_message, Some("OOM".to_string())); }
    #[test] fn test_farm_dispatcher_creation() { let d = FarmDispatcher::new(); assert_eq!(d.node_count(), 0); }
    #[test] fn test_add_node() { let mut d = FarmDispatcher::new(); let res = Resources::new(8, 2048, 16384, 1_000_000); let id = d.add_node("n1".to_string(), res, "192.168.1.1".to_string()); assert_eq!(d.node_count(), 1); assert!(d.get_node(id).is_some()); }
    #[test] fn test_available_nodes() { let mut d = FarmDispatcher::new(); let res = Resources::new(8, 2048, 16384, 1_000_000); let id1 = d.add_node("n1".to_string(), res, "192.168.1.1".to_string()); d.add_node("n2".to_string(), res, "192.168.1.2".to_string()); assert_eq!(d.available_node_count(), 2); if let Some(n) = d.get_node_mut(id1) { n.go_offline(); } assert_eq!(d.available_node_count(), 1); }
    #[test] fn test_online_nodes() { let mut d = FarmDispatcher::new(); let res = Resources::new(8, 2048, 16384, 1_000_000); let id1 = d.add_node("n1".to_string(), res, "192.168.1.1".to_string()); d.add_node("n2".to_string(), res, "192.168.1.2".to_string()); assert_eq!(d.get_online_nodes().len(), 2); if let Some(n) = d.get_node_mut(id1) { n.go_offline(); } assert_eq!(d.get_online_nodes().len(), 1); }
    #[test] fn test_submit_result() { let mut d = FarmDispatcher::new(); let res = Resources::new(8, 2048, 16384, 1_000_000); let id = d.add_node("n1".to_string(), res, "192.168.1.1".to_string()); let r = RenderResult::success(JobId(1), 1, id, "/out/frame.exr".to_string(), 2500); assert!(d.submit_result(r).is_ok()); assert_eq!(d.pending_result_count(), 1); }
    #[test] fn test_next_result() { let mut d = FarmDispatcher::new(); let res = Resources::new(8, 2048, 16384, 1_000_000); let id = d.add_node("n1".to_string(), res, "192.168.1.1".to_string()); d.submit_result(RenderResult::success(JobId(1), 1, id, "/out/f1.exr".to_string(), 2500)).unwrap(); d.submit_result(RenderResult::success(JobId(1), 2, id, "/out/f2.exr".to_string(), 2500)).unwrap(); assert_eq!(d.next_result().unwrap().frame, 1); assert_eq!(d.next_result().unwrap().frame, 2); assert!(d.next_result().is_none()); }
    #[test] fn test_farm_status() { let mut d = FarmDispatcher::new(); let res = Resources::new(8, 2048, 16384, 1_000_000); d.add_node("n1".to_string(), res, "192.168.1.1".to_string()); d.add_node("n2".to_string(), res, "192.168.1.2".to_string()); let s = d.get_farm_status(); assert_eq!(s.total_nodes, 2); assert_eq!(s.idle_nodes, 2); assert_eq!(s.total_cpu, 16); assert_eq!(s.utilization(), 0.0); }
    #[test] fn test_dispatch_history() { let mut d = FarmDispatcher::new(); let res = Resources::new(8, 2048, 16384, 1_000_000); d.add_node("n1".to_string(), res, "192.168.1.1".to_string()); assert_eq!(d.get_dispatch_history().len(), 0); d.clear_history(); assert_eq!(d.get_dispatch_history().len(), 0); }
    #[test] fn test_farm_status_utilization() { let mut s = FarmStatus { total_nodes: 10, idle_nodes: 3, rendering_nodes: 7, offline_nodes: 0, total_cpu: 80, total_gpu_mb: 20480, total_ram_mb: 163840, pending_results: 5 }; assert_eq!(s.utilization(), 0.7); assert_eq!(s.online_nodes(), 10); s.offline_nodes = 2; assert_eq!(s.online_nodes(), 8); }
    #[test] fn test_dispatch_job() { let mut d = FarmDispatcher::new(); let res = Resources::new(8, 2048, 16384, 1_000_000); d.add_node("n1".to_string(), res, "192.168.1.1".to_string()); match d.dispatch_job(JobId(1), 1) { DispatchResult::Dispatched { node_id, frame } => { assert_eq!(frame, 1); assert_eq!(node_id.0, 1); }, _ => panic!("Expected dispatch success"), } }
}
