use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use chrono::{DateTime, Utc};
use uuid::Uuid;

/// Role type for crew members
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum CrewRole {
    Director,
    Producer,
    AnimationLead,
    Animator,
    ModelingLead,
    Modeler,
    RiggingLead,
    Rigger,
    TextureLead,
    TextureArtist,
    FXLead,
    FXArtist,
    CompositorLead,
    Compositor,
    Technical,
    QA,
}

/// Availability status
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum Availability {
    Available,
    PartiallyAvailable,
    Unavailable,
    OnLeave,
}

/// Crew member information
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CrewMember {
    pub member_id: String,
    pub name: String,
    pub role: CrewRole,
    pub availability: Availability,
    pub allocated_hours_per_week: f32,
    pub current_workload_hours: f32,
    pub specializations: Vec<String>,
    pub assigned_projects: Vec<String>,
    pub joined_at: DateTime<Utc>,
}

impl CrewMember {
    pub fn new(name: String, role: CrewRole, hours_per_week: f32) -> Self {
        Self {
            member_id: Uuid::new_v4().to_string(),
            name,
            role,
            availability: Availability::Available,
            allocated_hours_per_week: hours_per_week,
            current_workload_hours: 0.0,
            specializations: Vec::new(),
            assigned_projects: Vec::new(),
            joined_at: Utc::now(),
        }
    }

    pub fn add_specialization(&mut self, skill: String) {
        if !self.specializations.contains(&skill) {
            self.specializations.push(skill);
        }
    }

    pub fn has_specialization(&self, skill: &str) -> bool {
        self.specializations.iter().any(|s| s == skill)
    }

    pub fn get_available_capacity(&self) -> f32 {
        (self.allocated_hours_per_week - self.current_workload_hours).max(0.0)
    }

    pub fn can_take_work(&self, hours_needed: f32) -> bool {
        self.availability == Availability::Available && self.get_available_capacity() >= hours_needed
    }

    pub fn assign_work(&mut self, project_id: String, hours: f32) -> Result<(), String> {
        if !self.can_take_work(hours) {
            return Err("Insufficient capacity or unavailable".to_string());
        }
        self.current_workload_hours += hours;
        self.assigned_projects.push(project_id);
        Ok(())
    }

    pub fn complete_work(&mut self, hours: f32) {
        self.current_workload_hours = (self.current_workload_hours - hours).max(0.0);
    }

    pub fn get_utilization_percentage(&self) -> f32 {
        (self.current_workload_hours / self.allocated_hours_per_week * 100.0).min(100.0)
    }
}

/// Resource type enumeration
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum ResourceType {
    Hardware,
    Software,
    Equipment,
    Facility,
}

/// Production resource
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Resource {
    pub resource_id: String,
    pub name: String,
    pub resource_type: ResourceType,
    pub quantity: u32,
    pub availability: u32,
    pub allocation_map: HashMap<String, u32>, // project_id -> allocated_quantity
    pub created_at: DateTime<Utc>,
    pub metadata: HashMap<String, String>,
}

impl Resource {
    pub fn new(name: String, resource_type: ResourceType, quantity: u32) -> Self {
        Self {
            resource_id: Uuid::new_v4().to_string(),
            name,
            resource_type,
            quantity,
            availability: quantity,
            allocation_map: HashMap::new(),
            created_at: Utc::now(),
            metadata: HashMap::new(),
        }
    }

    pub fn allocate(&mut self, project_id: String, amount: u32) -> Result<(), String> {
        if amount > self.availability {
            return Err(format!("Insufficient resources available. Requested: {}, Available: {}", amount, self.availability));
        }

        self.availability -= amount;
        *self.allocation_map.entry(project_id).or_insert(0) += amount;
        Ok(())
    }

    pub fn deallocate(&mut self, project_id: &str, amount: u32) -> Result<(), String> {
        let allocated = self.allocation_map.get(project_id).copied().unwrap_or(0);
        if amount > allocated {
            return Err(format!("Cannot deallocate {} units, only {} allocated", amount, allocated));
        }

        self.availability += amount;
        let new_amount = allocated - amount;
        if new_amount == 0 {
            self.allocation_map.remove(project_id);
        } else {
            self.allocation_map.insert(project_id.to_string(), new_amount);
        }
        Ok(())
    }

    pub fn get_allocation(&self, project_id: &str) -> u32 {
        self.allocation_map.get(project_id).copied().unwrap_or(0)
    }

    pub fn get_utilization_percentage(&self) -> f32 {
        ((self.quantity - self.availability) as f32 / self.quantity as f32 * 100.0).min(100.0)
    }
}

/// Production schedule and tracking
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProductionSchedule {
    pub project_id: String,
    pub project_name: String,
    pub start_date: DateTime<Utc>,
    pub target_completion: DateTime<Utc>,
    pub actual_completion: Option<DateTime<Utc>>,
    pub phase: ProductionPhase,
    pub budget_allocated: f32,
    pub budget_spent: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum ProductionPhase {
    Planning,
    PreProduction,
    Production,
    PostProduction,
    Delivery,
}

impl ProductionSchedule {
    pub fn new(project_name: String, start: DateTime<Utc>, target: DateTime<Utc>, budget: f32) -> Self {
        Self {
            project_id: Uuid::new_v4().to_string(),
            project_name,
            start_date: start,
            target_completion: target,
            actual_completion: None,
            phase: ProductionPhase::Planning,
            budget_allocated: budget,
            budget_spent: 0.0,
        }
    }

    pub fn advance_phase(&mut self, new_phase: ProductionPhase) {
        self.phase = new_phase;
    }

    pub fn complete_project(&mut self) {
        self.actual_completion = Some(Utc::now());
        self.phase = ProductionPhase::Delivery;
    }

    pub fn is_on_schedule(&self) -> bool {
        Utc::now() <= self.target_completion || self.actual_completion.is_some()
    }

    pub fn get_budget_remaining(&self) -> f32 {
        (self.budget_allocated - self.budget_spent).max(0.0)
    }

    pub fn spend_budget(&mut self, amount: f32) -> Result<(), String> {
        if self.budget_spent + amount > self.budget_allocated {
            return Err("Budget exceeded".to_string());
        }
        self.budget_spent += amount;
        Ok(())
    }

    pub fn get_budget_percentage_spent(&self) -> f32 {
        (self.budget_spent / self.budget_allocated * 100.0).min(100.0)
    }
}

/// Production management system
pub struct ProductionManager {
    crew: HashMap<String, CrewMember>,
    resources: HashMap<String, Resource>,
    schedules: HashMap<String, ProductionSchedule>,
    role_index: HashMap<CrewRole, Vec<String>>, // role -> member_ids
}

impl ProductionManager {
    pub fn new() -> Self {
        Self {
            crew: HashMap::new(),
            resources: HashMap::new(),
            schedules: HashMap::new(),
            role_index: HashMap::new(),
        }
    }

    pub fn add_crew_member(&mut self, member: CrewMember) -> Result<String, String> {
        if self.crew.contains_key(&member.member_id) {
            return Err(format!("Crew member {} already exists", member.member_id));
        }

        let member_id = member.member_id.clone();
        let role = member.role.clone();

        self.crew.insert(member_id.clone(), member);
        self.role_index
            .entry(role)
            .or_insert_with(Vec::new)
            .push(member_id.clone());

        Ok(member_id)
    }

    pub fn get_crew_member(&self, member_id: &str) -> Option<&CrewMember> {
        self.crew.get(member_id)
    }

    pub fn get_crew_by_role(&self, role: &CrewRole) -> Vec<&CrewMember> {
        self.role_index
            .get(role)
            .unwrap_or(&Vec::new())
            .iter()
            .filter_map(|id| self.crew.get(id))
            .collect()
    }

    pub fn get_available_crew(&self) -> Vec<&CrewMember> {
        self.crew
            .values()
            .filter(|m| m.availability == Availability::Available)
            .collect()
    }

    pub fn add_resource(&mut self, resource: Resource) -> Result<String, String> {
        if self.resources.contains_key(&resource.resource_id) {
            return Err(format!("Resource {} already exists", resource.resource_id));
        }

        let resource_id = resource.resource_id.clone();
        self.resources.insert(resource_id.clone(), resource);
        Ok(resource_id)
    }

    pub fn get_resource(&self, resource_id: &str) -> Option<&Resource> {
        self.resources.get(resource_id)
    }

    pub fn get_resource_mut(&mut self, resource_id: &str) -> Option<&mut Resource> {
        self.resources.get_mut(resource_id)
    }

    pub fn create_production_schedule(&mut self, schedule: ProductionSchedule) -> Result<String, String> {
        if self.schedules.contains_key(&schedule.project_id) {
            return Err(format!("Schedule {} already exists", schedule.project_id));
        }

        let project_id = schedule.project_id.clone();
        self.schedules.insert(project_id.clone(), schedule);
        Ok(project_id)
    }

    pub fn get_production_schedule(&self, project_id: &str) -> Option<&ProductionSchedule> {
        self.schedules.get(project_id)
    }

    pub fn get_production_schedule_mut(&mut self, project_id: &str) -> Option<&mut ProductionSchedule> {
        self.schedules.get_mut(project_id)
    }

    pub fn get_all_schedules(&self) -> Vec<&ProductionSchedule> {
        self.schedules.values().collect()
    }

    pub fn get_active_projects(&self) -> Vec<&ProductionSchedule> {
        self.schedules
            .values()
            .filter(|s| s.actual_completion.is_none())
            .collect()
    }

    pub fn total_crew_count(&self) -> usize {
        self.crew.len()
    }

    pub fn total_resources_count(&self) -> usize {
        self.resources.len()
    }

    pub fn get_average_crew_utilization(&self) -> f32 {
        if self.crew.is_empty() {
            return 0.0;
        }
        let total: f32 = self.crew.values().map(|m| m.get_utilization_percentage()).sum();
        total / self.crew.len() as f32
    }

    pub fn get_average_resource_utilization(&self) -> f32 {
        if self.resources.is_empty() {
            return 0.0;
        }
        let total: f32 = self.resources.values().map(|r| r.get_utilization_percentage()).sum();
        total / self.resources.len() as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_crew_member_creation() {
        let member = CrewMember::new(
            "Alice Smith".to_string(),
            CrewRole::Animator,
            40.0,
        );

        assert_eq!(member.name, "Alice Smith");
        assert_eq!(member.role, CrewRole::Animator);
        assert_eq!(member.allocated_hours_per_week, 40.0);
        assert_eq!(member.availability, Availability::Available);
    }

    #[test]
    fn test_crew_member_specialization() {
        let mut member = CrewMember::new(
            "Alice Smith".to_string(),
            CrewRole::Animator,
            40.0,
        );

        member.add_specialization("motion_capture".to_string());
        member.add_specialization("facial_animation".to_string());

        assert!(member.has_specialization("motion_capture"));
        assert!(member.has_specialization("facial_animation"));
        assert!(!member.has_specialization("rigging"));
    }

    #[test]
    fn test_crew_member_no_duplicate_specialization() {
        let mut member = CrewMember::new(
            "Alice Smith".to_string(),
            CrewRole::Animator,
            40.0,
        );

        member.add_specialization("motion_capture".to_string());
        member.add_specialization("motion_capture".to_string());

        assert_eq!(member.specializations.len(), 1);
    }

    #[test]
    fn test_crew_member_capacity() {
        let member = CrewMember::new(
            "Alice Smith".to_string(),
            CrewRole::Animator,
            40.0,
        );

        assert_eq!(member.get_available_capacity(), 40.0);
        assert!(member.can_take_work(20.0));
        assert!(member.can_take_work(40.0));
        assert!(!member.can_take_work(50.0));
    }

    #[test]
    fn test_crew_member_assign_work() {
        let mut member = CrewMember::new(
            "Alice Smith".to_string(),
            CrewRole::Animator,
            40.0,
        );

        let result = member.assign_work("project1".to_string(), 20.0);
        assert!(result.is_ok());
        assert_eq!(member.current_workload_hours, 20.0);
        assert_eq!(member.get_available_capacity(), 20.0);
    }

    #[test]
    fn test_crew_member_assign_work_exceeds_capacity() {
        let mut member = CrewMember::new(
            "Alice Smith".to_string(),
            CrewRole::Animator,
            40.0,
        );

        let result = member.assign_work("project1".to_string(), 50.0);
        assert!(result.is_err());
    }

    #[test]
    fn test_crew_member_utilization() {
        let mut member = CrewMember::new(
            "Alice Smith".to_string(),
            CrewRole::Animator,
            40.0,
        );

        member.assign_work("project1".to_string(), 30.0).unwrap();
        assert_eq!(member.get_utilization_percentage(), 75.0);
    }

    #[test]
    fn test_resource_creation() {
        let resource = Resource::new(
            "Render Server".to_string(),
            ResourceType::Hardware,
            10,
        );

        assert_eq!(resource.name, "Render Server");
        assert_eq!(resource.resource_type, ResourceType::Hardware);
        assert_eq!(resource.quantity, 10);
        assert_eq!(resource.availability, 10);
    }

    #[test]
    fn test_resource_allocation() {
        let mut resource = Resource::new(
            "Render Server".to_string(),
            ResourceType::Hardware,
            10,
        );

        resource.allocate("project1".to_string(), 4).unwrap();
        assert_eq!(resource.availability, 6);
        assert_eq!(resource.get_allocation("project1"), 4);
    }

    #[test]
    fn test_resource_allocation_exceeds_available() {
        let mut resource = Resource::new(
            "Render Server".to_string(),
            ResourceType::Hardware,
            10,
        );

        let result = resource.allocate("project1".to_string(), 15);
        assert!(result.is_err());
    }

    #[test]
    fn test_resource_deallocation() {
        let mut resource = Resource::new(
            "Render Server".to_string(),
            ResourceType::Hardware,
            10,
        );

        resource.allocate("project1".to_string(), 4).unwrap();
        resource.deallocate("project1", 2).unwrap();

        assert_eq!(resource.availability, 8);
        assert_eq!(resource.get_allocation("project1"), 2);
    }

    #[test]
    fn test_resource_full_deallocation() {
        let mut resource = Resource::new(
            "Render Server".to_string(),
            ResourceType::Hardware,
            10,
        );

        resource.allocate("project1".to_string(), 4).unwrap();
        resource.deallocate("project1", 4).unwrap();

        assert_eq!(resource.availability, 10);
        assert!(!resource.allocation_map.contains_key("project1"));
    }

    #[test]
    fn test_resource_utilization() {
        let mut resource = Resource::new(
            "Render Server".to_string(),
            ResourceType::Hardware,
            10,
        );

        resource.allocate("project1".to_string(), 7).unwrap();
        assert_eq!(resource.get_utilization_percentage(), 70.0);
    }

    #[test]
    fn test_production_schedule_creation() {
        let start = Utc::now();
        let target = start + chrono::Duration::days(30);
        let schedule = ProductionSchedule::new(
            "Project Alpha".to_string(),
            start,
            target,
            100000.0,
        );

        assert_eq!(schedule.project_name, "Project Alpha");
        assert_eq!(schedule.phase, ProductionPhase::Planning);
        assert_eq!(schedule.budget_allocated, 100000.0);
    }

    #[test]
    fn test_production_schedule_phase_advancement() {
        let start = Utc::now();
        let target = start + chrono::Duration::days(30);
        let mut schedule = ProductionSchedule::new(
            "Project Alpha".to_string(),
            start,
            target,
            100000.0,
        );

        schedule.advance_phase(ProductionPhase::Production);
        assert_eq!(schedule.phase, ProductionPhase::Production);
    }

    #[test]
    fn test_production_schedule_budget() {
        let start = Utc::now();
        let target = start + chrono::Duration::days(30);
        let mut schedule = ProductionSchedule::new(
            "Project Alpha".to_string(),
            start,
            target,
            100000.0,
        );

        schedule.spend_budget(30000.0).unwrap();
        assert_eq!(schedule.budget_spent, 30000.0);
        assert_eq!(schedule.get_budget_remaining(), 70000.0);
    }

    #[test]
    fn test_production_schedule_budget_exceeded() {
        let start = Utc::now();
        let target = start + chrono::Duration::days(30);
        let mut schedule = ProductionSchedule::new(
            "Project Alpha".to_string(),
            start,
            target,
            100000.0,
        );

        let result = schedule.spend_budget(150000.0);
        assert!(result.is_err());
    }

    #[test]
    fn test_production_manager_creation() {
        let manager = ProductionManager::new();
        assert_eq!(manager.total_crew_count(), 0);
        assert_eq!(manager.total_resources_count(), 0);
    }

    #[test]
    fn test_production_manager_add_crew() {
        let mut manager = ProductionManager::new();
        let member = CrewMember::new(
            "Alice Smith".to_string(),
            CrewRole::Animator,
            40.0,
        );

        let result = manager.add_crew_member(member);
        assert!(result.is_ok());
        assert_eq!(manager.total_crew_count(), 1);
    }

    #[test]
    fn test_production_manager_get_crew_by_role() {
        let mut manager = ProductionManager::new();

        for i in 0..3 {
            let member = CrewMember::new(
                format!("Animator {}", i),
                CrewRole::Animator,
                40.0,
            );
            manager.add_crew_member(member).unwrap();
        }

        let animators = manager.get_crew_by_role(&CrewRole::Animator);
        assert_eq!(animators.len(), 3);
    }

    #[test]
    fn test_production_manager_add_resource() {
        let mut manager = ProductionManager::new();
        let resource = Resource::new(
            "Render Server".to_string(),
            ResourceType::Hardware,
            10,
        );

        let result = manager.add_resource(resource);
        assert!(result.is_ok());
        assert_eq!(manager.total_resources_count(), 1);
    }

    #[test]
    fn test_production_manager_create_schedule() {
        let mut manager = ProductionManager::new();
        let start = Utc::now();
        let target = start + chrono::Duration::days(30);
        let schedule = ProductionSchedule::new(
            "Project Alpha".to_string(),
            start,
            target,
            100000.0,
        );

        let result = manager.create_production_schedule(schedule);
        assert!(result.is_ok());
    }

    #[test]
    fn test_production_manager_average_crew_utilization() {
        let mut manager = ProductionManager::new();

        let mut member1 = CrewMember::new(
            "Alice".to_string(),
            CrewRole::Animator,
            40.0,
        );
        let mut member2 = CrewMember::new(
            "Bob".to_string(),
            CrewRole::Animator,
            40.0,
        );

        member1.assign_work("project1".to_string(), 20.0).unwrap();
        member2.assign_work("project1".to_string(), 40.0).unwrap();

        manager.add_crew_member(member1).unwrap();
        manager.add_crew_member(member2).unwrap();

        let avg_util = manager.get_average_crew_utilization();
        assert_eq!(avg_util, 75.0);
    }

    #[test]
    fn test_production_manager_average_resource_utilization() {
        let mut manager = ProductionManager::new();

        let mut resource1 = Resource::new("Server1".to_string(), ResourceType::Hardware, 10);
        let mut resource2 = Resource::new("Server2".to_string(), ResourceType::Hardware, 10);

        resource1.allocate("proj1".to_string(), 5).unwrap();
        resource2.allocate("proj1".to_string(), 10).unwrap();

        manager.add_resource(resource1).unwrap();
        manager.add_resource(resource2).unwrap();

        let avg_util = manager.get_average_resource_utilization();
        assert_eq!(avg_util, 75.0);
    }

    #[test]
    fn test_crew_role_enum() {
        assert_eq!(CrewRole::Animator, CrewRole::Animator);
        assert_ne!(CrewRole::Animator, CrewRole::Director);
    }

    #[test]
    fn test_production_phase_enum() {
        assert_eq!(ProductionPhase::Planning, ProductionPhase::Planning);
        assert_ne!(ProductionPhase::Planning, ProductionPhase::Production);
    }
}
