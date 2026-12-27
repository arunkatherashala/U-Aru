//! Shot tracking
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShotStatus { Planned, InProgress, InReview, Approved, Delivered, Archived, OnHold, }

#[derive(Debug, Clone)]
pub struct Shot { pub id: String, pub name: String, pub status: ShotStatus, pub frame_count: u32, pub assigned_to: Option<String>, pub priority: u8, pub estimated_hours: f32, pub actual_hours: f32, }

pub struct ShotDashboard { shots: HashMap<String, Shot>, status_counts: HashMap<ShotStatus, usize>, }

impl ShotDashboard {
    pub fn new() -> Self { ShotDashboard { shots: HashMap::new(), status_counts: HashMap::new(), } }

    pub fn add_shot(&mut self, id: String, name: String, frame_count: u32) -> bool {
        if self.shots.contains_key(&id) { return false; }
        self.shots.insert(id.clone(), Shot { id, name, status: ShotStatus::Planned, frame_count, assigned_to: None, priority: 5, estimated_hours: 0.0, actual_hours: 0.0, });
        *self.status_counts.entry(ShotStatus::Planned).or_insert(0) += 1;
        true
    }

    pub fn get_shot(&self, id: &str) -> Option<&Shot> { self.shots.get(id) }
    pub fn get_shot_mut(&mut self, id: &str) -> Option<&mut Shot> { self.shots.get_mut(id) }

    pub fn update_status(&mut self, id: &str, new_status: ShotStatus) -> bool {
        if let Some(s) = self.shots.get_mut(id) {
            let old = s.status;
            *self.status_counts.entry(old).or_insert(1) -= 1;
            s.status = new_status;
            *self.status_counts.entry(new_status).or_insert(0) += 1;
            return true;
        }
        false
    }

    pub fn assign_to(&mut self, id: &str, assignee: String) -> bool { if let Some(s) = self.shots.get_mut(id) { s.assigned_to = Some(assignee); return true; } false }
    pub fn unassign(&mut self, id: &str) -> bool { if let Some(s) = self.shots.get_mut(id) { s.assigned_to = None; return true; } false }
    pub fn set_priority(&mut self, id: &str, priority: u8) -> bool { if let Some(s) = self.shots.get_mut(id) { s.priority = priority.min(10); return true; } false }
    pub fn set_estimated_hours(&mut self, id: &str, hours: f32) -> bool { if let Some(s) = self.shots.get_mut(id) { s.estimated_hours = hours; return true; } false }
    pub fn add_actual_hours(&mut self, id: &str, hours: f32) -> bool { if let Some(s) = self.shots.get_mut(id) { s.actual_hours += hours; return true; } false }
    pub fn get_shots_by_status(&self, status: ShotStatus) -> Vec<&Shot> { self.shots.values().filter(|s| s.status == status).collect() }
    pub fn get_shots_by_assignee(&self, assignee: &str) -> Vec<&Shot> { self.shots.values().filter(|s| s.assigned_to.as_deref() == Some(assignee)).collect() }
    pub fn get_status_count(&self, status: ShotStatus) -> usize { self.status_counts.get(&status).copied().unwrap_or(0) }

    pub fn get_completion_percentage(&self) -> f32 {
        if self.shots.is_empty() { return 0.0; }
        let approved = self.get_status_count(ShotStatus::Approved) + self.get_status_count(ShotStatus::Delivered) + self.get_status_count(ShotStatus::Archived);
        (approved as f32 / self.shots.len() as f32) * 100.0
    }

    pub fn get_progress_summary(&self) -> (usize, usize, usize, usize) {
        let ip = self.get_status_count(ShotStatus::InProgress);
        let ir = self.get_status_count(ShotStatus::InReview);
        let ap = self.get_status_count(ShotStatus::Approved);
        let de = self.get_status_count(ShotStatus::Delivered);
        (ip, ir, ap, de)
    }

    pub fn get_total_estimated_hours(&self) -> f32 { self.shots.values().map(|s| s.estimated_hours).sum() }
    pub fn get_total_actual_hours(&self) -> f32 { self.shots.values().map(|s| s.actual_hours).sum() }

    pub fn get_efficiency_ratio(&self) -> Option<f32> {
        let actual = self.get_total_actual_hours();
        let est = self.get_total_estimated_hours();
        if est > 0.0 { Some(actual / est) } else { None }
    }

    pub fn delete_shot(&mut self, id: &str) -> bool { if let Some(s) = self.shots.remove(id) { *self.status_counts.entry(s.status).or_insert(1) -= 1; return true; } false }
    pub fn shot_count(&self) -> usize { self.shots.len() }
    pub fn get_all_shots(&self) -> Vec<&Shot> { self.shots.values().collect() }
    pub fn get_critical_shots(&self) -> Vec<&Shot> { self.shots.values().filter(|s| s.priority >= 8).collect() }
    pub fn get_unassigned_shots(&self) -> Vec<&Shot> { self.shots.values().filter(|s| s.assigned_to.is_none()).collect() }
    pub fn exists(&self, id: &str) -> bool { self.shots.contains_key(id) }
    pub fn get_average_priority(&self) -> f32 { if self.shots.is_empty() { return 0.0; } let sum: u32 = self.shots.values().map(|s| s.priority as u32).sum(); sum as f32 / self.shots.len() as f32 }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn t1() { let d = ShotDashboard::new(); assert_eq!(d.shot_count(), 0); }
    #[test] fn t2() { let mut d = ShotDashboard::new(); assert!(d.add_shot("s1".to_string(), "Open".to_string(), 100)); }
    #[test] fn t3() { let mut d = ShotDashboard::new(); d.add_shot("s1".to_string(), "Open".to_string(), 100); assert!(!d.add_shot("s1".to_string(), "Open".to_string(), 100)); }
    #[test] fn t4() { let mut d = ShotDashboard::new(); d.add_shot("s1".to_string(), "Open".to_string(), 100); let s = d.get_shot("s1").unwrap(); assert_eq!(s.name, "Open"); }
    #[test] fn t5() { let mut d = ShotDashboard::new(); d.add_shot("s1".to_string(), "Open".to_string(), 100); d.update_status("s1", ShotStatus::InProgress); assert_eq!(d.get_shot("s1").unwrap().status, ShotStatus::InProgress); }
    #[test] fn t6() { let mut d = ShotDashboard::new(); d.add_shot("s1".to_string(), "Open".to_string(), 100); d.assign_to("s1", "John".to_string()); assert_eq!(d.get_shot("s1").unwrap().assigned_to, Some("John".to_string())); }
    #[test] fn t7() { let mut d = ShotDashboard::new(); d.add_shot("s1".to_string(), "Open".to_string(), 100); d.assign_to("s1", "John".to_string()); d.unassign("s1"); assert_eq!(d.get_shot("s1").unwrap().assigned_to, None); }
    #[test] fn t8() { let mut d = ShotDashboard::new(); d.add_shot("s1".to_string(), "Open".to_string(), 100); d.set_priority("s1", 8); assert_eq!(d.get_shot("s1").unwrap().priority, 8); }
    #[test] fn t9() { let mut d = ShotDashboard::new(); d.add_shot("s1".to_string(), "Open".to_string(), 100); d.set_estimated_hours("s1", 10.5); assert_eq!(d.get_shot("s1").unwrap().estimated_hours, 10.5); }
    #[test] fn t10() { let mut d = ShotDashboard::new(); d.add_shot("s1".to_string(), "Open".to_string(), 100); d.add_actual_hours("s1", 5.0); d.add_actual_hours("s1", 3.0); assert_eq!(d.get_shot("s1").unwrap().actual_hours, 8.0); }
    #[test] fn t11() { let mut d = ShotDashboard::new(); d.add_shot("s1".to_string(), "Open".to_string(), 100); d.add_shot("s2".to_string(), "Climax".to_string(), 150); d.update_status("s1", ShotStatus::InProgress); assert_eq!(d.get_shots_by_status(ShotStatus::InProgress).len(), 1); }
    #[test] fn t12() { let mut d = ShotDashboard::new(); d.add_shot("s1".to_string(), "Open".to_string(), 100); d.add_shot("s2".to_string(), "Climax".to_string(), 150); d.assign_to("s1", "John".to_string()); d.assign_to("s2", "Jane".to_string()); assert_eq!(d.get_shots_by_assignee("John").len(), 1); }
    #[test] fn t13() { let mut d = ShotDashboard::new(); d.add_shot("s1".to_string(), "Open".to_string(), 100); d.add_shot("s2".to_string(), "Climax".to_string(), 150); d.update_status("s1", ShotStatus::InProgress); assert_eq!(d.get_status_count(ShotStatus::Planned), 1); }
    #[test] fn t14() { let mut d = ShotDashboard::new(); d.add_shot("s1".to_string(), "Open".to_string(), 100); d.add_shot("s2".to_string(), "Climax".to_string(), 150); d.update_status("s1", ShotStatus::Approved); let p = d.get_completion_percentage(); assert_eq!(p, 50.0); }
    #[test] fn t15() { let mut d = ShotDashboard::new(); d.add_shot("s1".to_string(), "Open".to_string(), 100); d.add_shot("s2".to_string(), "Climax".to_string(), 150); d.update_status("s1", ShotStatus::InProgress); d.update_status("s2", ShotStatus::Approved); let (ip, ir, ap, de) = d.get_progress_summary(); assert_eq!(ip, 1); }
    #[test] fn t16() { let mut d = ShotDashboard::new(); d.add_shot("s1".to_string(), "Open".to_string(), 100); d.add_shot("s2".to_string(), "Climax".to_string(), 150); d.set_estimated_hours("s1", 10.0); d.set_estimated_hours("s2", 15.0); assert_eq!(d.get_total_estimated_hours(), 25.0); }
    #[test] fn t17() { let mut d = ShotDashboard::new(); d.add_shot("s1".to_string(), "Open".to_string(), 100); d.set_estimated_hours("s1", 10.0); d.add_actual_hours("s1", 10.0); assert_eq!(d.get_efficiency_ratio(), Some(1.0)); }
    #[test] fn t18() { let mut d = ShotDashboard::new(); d.add_shot("s1".to_string(), "Open".to_string(), 100); assert!(d.delete_shot("s1")); assert_eq!(d.shot_count(), 0); }
    #[test] fn t19() { let mut d = ShotDashboard::new(); d.add_shot("s1".to_string(), "Open".to_string(), 100); d.add_shot("s2".to_string(), "Climax".to_string(), 150); assert_eq!(d.get_all_shots().len(), 2); }
    #[test] fn t20() { let mut d = ShotDashboard::new(); d.add_shot("s1".to_string(), "Open".to_string(), 100); d.add_shot("s2".to_string(), "Climax".to_string(), 150); d.set_priority("s1", 9); d.set_priority("s2", 3); assert_eq!(d.get_critical_shots().len(), 1); }
    #[test] fn t21() { let mut d = ShotDashboard::new(); d.add_shot("s1".to_string(), "Open".to_string(), 100); d.add_shot("s2".to_string(), "Climax".to_string(), 150); d.assign_to("s1", "John".to_string()); assert_eq!(d.get_unassigned_shots().len(), 1); }
    #[test] fn t22() { let mut d = ShotDashboard::new(); d.add_shot("s1".to_string(), "Open".to_string(), 100); assert!(d.exists("s1")); }
    #[test] fn t23() { let mut d = ShotDashboard::new(); d.add_shot("s1".to_string(), "Open".to_string(), 100); d.add_shot("s2".to_string(), "Climax".to_string(), 150); d.set_priority("s1", 6); d.set_priority("s2", 8); let avg = d.get_average_priority(); assert_eq!(avg, 7.0); }
    #[test] fn t24() { let mut d = ShotDashboard::new(); for i in 1..11 { d.add_shot(format!("s{}", i), format!("Shot{}", i), 100); } assert_eq!(d.shot_count(), 10); }
    #[test] fn t25() { let d = ShotDashboard::new(); assert!(!d.exists("s1")); }
}
