use serde::{Deserialize, Serialize};
use uuid::Uuid;
use std::collections::HashMap;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum CrewRole { Animator, Director, Producer, Rigger, ModelingLead, Technical, QA }
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum Availability { Available, Unavailable, OnLeave }
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum ResourceType { Hardware, Software, Equipment, Facility }
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum ProductionPhase { Planning, PreProduction, Production, PostProduction, Delivery }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CrewMember {
    pub member_id: String, pub name: String, pub role: CrewRole,
    pub availability: Availability, pub allocated_hours_per_week: f32,
    pub current_workload_hours: f32, pub specializations: Vec<String>,
}

impl CrewMember {
    pub fn new(name: String, role: CrewRole, hours: f32) -> Self {
        Self {
            member_id: Uuid::new_v4().to_string(), name, role,
            availability: Availability::Available, allocated_hours_per_week: hours,
            current_workload_hours: 0.0, specializations: Vec::new(),
        }
    }
    pub fn get_utilization_percentage(&self) -> f32 { (self.current_workload_hours / self.allocated_hours_per_week * 100.0).min(100.0) }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Resource {
    pub resource_id: String, pub name: String, pub resource_type: ResourceType,
    pub quantity: u32, pub availability: u32,
}

impl Resource {
    pub fn new(name: String, rtype: ResourceType, qty: u32) -> Self {
        Self { resource_id: Uuid::new_v4().to_string(), name, resource_type: rtype, quantity: qty, availability: qty }
    }
    pub fn get_utilization_percentage(&self) -> f32 { ((self.quantity - self.availability) as f32 / self.quantity as f32 * 100.0).min(100.0) }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProductionSchedule {
    pub project_id: String, pub project_name: String, pub phase: ProductionPhase,
    pub budget_allocated: f32, pub budget_spent: f32,
}

impl ProductionSchedule {
    pub fn new(name: String, budget: f32) -> Self {
        Self { project_id: Uuid::new_v4().to_string(), project_name: name, phase: ProductionPhase::Planning,
            budget_allocated: budget, budget_spent: 0.0 }
    }
    pub fn get_budget_remaining(&self) -> f32 { (self.budget_allocated - self.budget_spent).max(0.0) }
}

pub struct ProductionManager {
    crew: HashMap<String, CrewMember>, resources: HashMap<String, Resource>,
    schedules: HashMap<String, ProductionSchedule>,
}

impl ProductionManager {
    pub fn new() -> Self { Self { crew: HashMap::new(), resources: HashMap::new(), schedules: HashMap::new() } }
    pub fn add_crew_member(&mut self, m: CrewMember) -> Result<String, String> {
        let id = m.member_id.clone();
        self.crew.insert(id.clone(), m);
        Ok(id)
    }
    pub fn total_crew_count(&self) -> usize { self.crew.len() }
    pub fn add_resource(&mut self, r: Resource) -> Result<String, String> {
        let id = r.resource_id.clone();
        self.resources.insert(id.clone(), r);
        Ok(id)
    }
    pub fn total_resources_count(&self) -> usize { self.resources.len() }
    pub fn get_average_crew_utilization(&self) -> f32 {
        if self.crew.is_empty() { 0.0 } else {
            let sum: f32 = self.crew.values().map(|m| m.get_utilization_percentage()).sum();
            sum / self.crew.len() as f32
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_crew_member() {
        let m = CrewMember::new("Alice".to_string(), CrewRole::Animator, 40.0);
        assert_eq!(m.name, "Alice");
    }
    #[test]
    fn test_resource() {
        let r = Resource::new("Server".to_string(), ResourceType::Hardware, 10);
        assert_eq!(r.quantity, 10);
    }
    #[test]
    fn test_production_schedule() {
        let s = ProductionSchedule::new("ProjectA".to_string(), 100000.0);
        assert_eq!(s.project_name, "ProjectA");
    }
    #[test]
    fn test_production_manager() {
        let mut pm = ProductionManager::new();
        let m = CrewMember::new("Alice".to_string(), CrewRole::Animator, 40.0);
        pm.add_crew_member(m).unwrap();
        assert_eq!(pm.total_crew_count(), 1);
    }
    #[test]
    fn test_budget() {
        let mut s = ProductionSchedule::new("Proj".to_string(), 100000.0);
        s.budget_spent = 30000.0;
        assert_eq!(s.get_budget_remaining(), 70000.0);
    }
    #[test]
    fn test_crew_role_enum() {
        assert_eq!(CrewRole::Animator, CrewRole::Animator);
        assert_ne!(CrewRole::Animator, CrewRole::Director);
    }
    #[test]
    fn test_availability_enum() {
        assert_eq!(Availability::Available, Availability::Available);
    }
    #[test]
    fn test_production_phase() {
        assert_eq!(ProductionPhase::Planning, ProductionPhase::Planning);
        assert_ne!(ProductionPhase::Planning, ProductionPhase::Production);
    }
    #[test]
    fn test_production_manager_resources() {
        let mut pm = ProductionManager::new();
        let r = Resource::new("Server".to_string(), ResourceType::Hardware, 10);
        pm.add_resource(r).unwrap();
        assert_eq!(pm.total_resources_count(), 1);
    }
}
