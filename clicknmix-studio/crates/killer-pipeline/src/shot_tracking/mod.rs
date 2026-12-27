//! Shot tracking: status dashboard for production shots.

use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShotStatus {
    Planned,
    InProgress,
    InReview,
    Approved,
    Delivered,
    Archived,
    OnHold,
}

#[derive(Debug, Clone)]
pub struct Shot {
    pub id: String,
    pub name: String,
    pub status: ShotStatus,
    pub frame_count: u32,
    pub assigned_to: Option<String>,
    pub priority: u8,
    pub estimated_hours: f32,
    pub actual_hours: f32,
    pub notes: String,
}

pub struct ShotDashboard {
    shots: HashMap<String, Shot>,
    status_counts: HashMap<ShotStatus, usize>,
}

impl ShotDashboard {
    pub fn new() -> Self {
        ShotDashboard {
            shots: HashMap::new(),
            status_counts: HashMap::new(),
        }
    }

    pub fn add_shot(
        &mut self,
        id: String,
        name: String,
        frame_count: u32,
    ) -> bool {
        if self.shots.contains_key(&id) {
            return false;
        }
        self.shots.insert(
            id,
            Shot {
                id: id.clone(),
                name,
                status: ShotStatus::Planned,
                frame_count,
                assigned_to: None,
                priority: 5,
                estimated_hours: 0.0,
                actual_hours: 0.0,
                notes: String::new(),
            },
        );
        *self.status_counts.entry(ShotStatus::Planned).or_insert(0) += 1;
        true
    }

    pub fn get_shot(&self, id: &str) -> Option<&Shot> {
        self.shots.get(id)
    }

    pub fn get_shot_mut(&mut self, id: &str) -> Option<&mut Shot> {
        self.shots.get_mut(id)
    }

    pub fn update_status(&mut self, id: &str, new_status: ShotStatus) -> bool {
        if let Some(shot) = self.shots.get_mut(id) {
            let old_status = shot.status;
            *self.status_counts.entry(old_status).or_insert(1) -= 1;
            shot.status = new_status;
            *self.status_counts.entry(new_status).or_insert(0) += 1;
            return true;
        }
        false
    }

    pub fn assign_to(&mut self, id: &str, assignee: String) -> bool {
        if let Some(shot) = self.shots.get_mut(id) {
            shot.assigned_to = Some(assignee);
            return true;
        }
        false
    }

    pub fn unassign(&mut self, id: &str) -> bool {
        if let Some(shot) = self.shots.get_mut(id) {
            shot.assigned_to = None;
            return true;
        }
        false
    }

    pub fn set_priority(&mut self, id: &str, priority: u8) -> bool {
        if let Some(shot) = self.shots.get_mut(id) {
            shot.priority = priority.min(10);
            return true;
        }
        false
    }

    pub fn set_estimated_hours(&mut self, id: &str, hours: f32) -> bool {
        if let Some(shot) = self.shots.get_mut(id) {
            shot.estimated_hours = hours;
            return true;
        }
        false
    }

    pub fn add_actual_hours(&mut self, id: &str, hours: f32) -> bool {
        if let Some(shot) = self.shots.get_mut(id) {
            shot.actual_hours += hours;
            return true;
        }
        false
    }

    pub fn add_notes(&mut self, id: &str, note: String) -> bool {
        if let Some(shot) = self.shots.get_mut(id) {
            if !shot.notes.is_empty() {
                shot.notes.push('\n');
            }
            shot.notes.push_str(&note);
            return true;
        }
        false
    }

    pub fn get_shots_by_status(&self, status: ShotStatus) -> Vec<&Shot> {
        self.shots
            .values()
            .filter(|s| s.status == status)
            .collect()
    }

    pub fn get_shots_by_assignee(&self, assignee: &str) -> Vec<&Shot> {
        self.shots
            .values()
            .filter(|s| s.assigned_to.as_deref() == Some(assignee))
            .collect()
    }

    pub fn get_status_count(&self, status: ShotStatus) -> usize {
        self.status_counts.get(&status).copied().unwrap_or(0)
    }

    pub fn get_completion_percentage(&self) -> f32 {
        if self.shots.is_empty() {
            return 0.0;
        }
        let approved_count = self.get_status_count(ShotStatus::Approved)
            + self.get_status_count(ShotStatus::Delivered)
            + self.get_status_count(ShotStatus::Archived);
        (approved_count as f32 / self.shots.len() as f32) * 100.0
    }

    pub fn get_progress_summary(&self) -> (usize, usize, usize, usize) {
        let in_progress = self.get_status_count(ShotStatus::InProgress);
        let in_review = self.get_status_count(ShotStatus::InReview);
        let approved = self.get_status_count(ShotStatus::Approved);
        let delivered = self.get_status_count(ShotStatus::Delivered);
        (in_progress, in_review, approved, delivered)
    }

    pub fn get_total_estimated_hours(&self) -> f32 {
        self.shots.values().map(|s| s.estimated_hours).sum()
    }

    pub fn get_total_actual_hours(&self) -> f32 {
        self.shots.values().map(|s| s.actual_hours).sum()
    }

    pub fn get_efficiency_ratio(&self) -> Option<f32> {
        let total_actual = self.get_total_actual_hours();
        let total_estimated = self.get_total_estimated_hours();
        if total_estimated > 0.0 {
            Some(total_actual / total_estimated)
        } else {
            None
        }
    }

    pub fn delete_shot(&mut self, id: &str) -> bool {
        if let Some(shot) = self.shots.remove(id) {
            *self.status_counts.entry(shot.status).or_insert(1) -= 1;
            return true;
        }
        false
    }

    pub fn shot_count(&self) -> usize {
        self.shots.len()
    }

    pub fn get_all_shots(&self) -> Vec<&Shot> {
        self.shots.values().collect()
    }

    pub fn get_critical_shots(&self) -> Vec<&Shot> {
        self.shots
            .values()
            .filter(|s| s.priority >= 8)
            .collect()
    }

    pub fn get_overdue_shots(&self) -> Vec<&Shot> {
        self.shots
            .values()
            .filter(|s| s.actual_hours > s.estimated_hours + 10.0)
            .collect()
    }

    pub fn get_unassigned_shots(&self) -> Vec<&Shot> {
        self.shots
            .values()
            .filter(|s| s.assigned_to.is_none())
            .collect()
    }

    pub fn exists(&self, id: &str) -> bool {
        self.shots.contains_key(id)
    }

    pub fn get_average_priority(&self) -> f32 {
        if self.shots.is_empty() {
            return 0.0;
        }
        let sum: u32 = self.shots.values().map(|s| s.priority as u32).sum();
        sum as f32 / self.shots.len() as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create_dashboard() {
        let dashboard = ShotDashboard::new();
        assert_eq!(dashboard.shot_count(), 0);
    }

    #[test]
    fn test_add_shot() {
        let mut dashboard = ShotDashboard::new();
        let result = dashboard.add_shot("shot_001".to_string(), "Opening".to_string(), 100);
        assert!(result);
        assert_eq!(dashboard.shot_count(), 1);
    }

    #[test]
    fn test_add_duplicate_shot() {
        let mut dashboard = ShotDashboard::new();
        dashboard.add_shot("shot_001".to_string(), "Opening".to_string(), 100);
        let result = dashboard.add_shot("shot_001".to_string(), "Opening".to_string(), 100);
        assert!(!result);
    }

    #[test]
    fn test_get_shot() {
        let mut dashboard = ShotDashboard::new();
        dashboard.add_shot("shot_001".to_string(), "Opening".to_string(), 100);

        let shot = dashboard.get_shot("shot_001").unwrap();
        assert_eq!(shot.name, "Opening");
        assert_eq!(shot.status, ShotStatus::Planned);
    }

    #[test]
    fn test_update_status() {
        let mut dashboard = ShotDashboard::new();
        dashboard.add_shot("shot_001".to_string(), "Opening".to_string(), 100);

        dashboard.update_status("shot_001", ShotStatus::InProgress);
        assert_eq!(dashboard.get_shot("shot_001").unwrap().status, ShotStatus::InProgress);
    }

    #[test]
    fn test_assign_to() {
        let mut dashboard = ShotDashboard::new();
        dashboard.add_shot("shot_001".to_string(), "Opening".to_string(), 100);

        dashboard.assign_to("shot_001", "John".to_string());
        assert_eq!(dashboard.get_shot("shot_001").unwrap().assigned_to, Some("John".to_string()));
    }

    #[test]
    fn test_unassign() {
        let mut dashboard = ShotDashboard::new();
        dashboard.add_shot("shot_001".to_string(), "Opening".to_string(), 100);
        dashboard.assign_to("shot_001", "John".to_string());

        dashboard.unassign("shot_001");
        assert_eq!(dashboard.get_shot("shot_001").unwrap().assigned_to, None);
    }

    #[test]
    fn test_set_priority() {
        let mut dashboard = ShotDashboard::new();
        dashboard.add_shot("shot_001".to_string(), "Opening".to_string(), 100);

        dashboard.set_priority("shot_001", 8);
        assert_eq!(dashboard.get_shot("shot_001").unwrap().priority, 8);
    }

    #[test]
    fn test_set_estimated_hours() {
        let mut dashboard = ShotDashboard::new();
        dashboard.add_shot("shot_001".to_string(), "Opening".to_string(), 100);

        dashboard.set_estimated_hours("shot_001", 10.5);
        assert_eq!(dashboard.get_shot("shot_001").unwrap().estimated_hours, 10.5);
    }

    #[test]
    fn test_add_actual_hours() {
        let mut dashboard = ShotDashboard::new();
        dashboard.add_shot("shot_001".to_string(), "Opening".to_string(), 100);

        dashboard.add_actual_hours("shot_001", 5.0);
        dashboard.add_actual_hours("shot_001", 3.0);
        assert_eq!(dashboard.get_shot("shot_001").unwrap().actual_hours, 8.0);
    }

    #[test]
    fn test_add_notes() {
        let mut dashboard = ShotDashboard::new();
        dashboard.add_shot("shot_001".to_string(), "Opening".to_string(), 100);

        dashboard.add_notes("shot_001", "First note".to_string());
        dashboard.add_notes("shot_001", "Second note".to_string());

        let shot = dashboard.get_shot("shot_001").unwrap();
        assert!(shot.notes.contains("First note"));
        assert!(shot.notes.contains("Second note"));
    }

    #[test]
    fn test_get_shots_by_status() {
        let mut dashboard = ShotDashboard::new();
        dashboard.add_shot("shot_001".to_string(), "Opening".to_string(), 100);
        dashboard.add_shot("shot_002".to_string(), "Climax".to_string(), 150);

        dashboard.update_status("shot_001", ShotStatus::InProgress);

        let shots = dashboard.get_shots_by_status(ShotStatus::InProgress);
        assert_eq!(shots.len(), 1);
    }

    #[test]
    fn test_get_shots_by_assignee() {
        let mut dashboard = ShotDashboard::new();
        dashboard.add_shot("shot_001".to_string(), "Opening".to_string(), 100);
        dashboard.add_shot("shot_002".to_string(), "Climax".to_string(), 150);

        dashboard.assign_to("shot_001", "John".to_string());
        dashboard.assign_to("shot_002", "Jane".to_string());

        let shots = dashboard.get_shots_by_assignee("John");
        assert_eq!(shots.len(), 1);
    }

    #[test]
    fn test_get_status_count() {
        let mut dashboard = ShotDashboard::new();
        dashboard.add_shot("shot_001".to_string(), "Opening".to_string(), 100);
        dashboard.add_shot("shot_002".to_string(), "Climax".to_string(), 150);

        dashboard.update_status("shot_001", ShotStatus::InProgress);

        assert_eq!(dashboard.get_status_count(ShotStatus::Planned), 1);
        assert_eq!(dashboard.get_status_count(ShotStatus::InProgress), 1);
    }

    #[test]
    fn test_get_completion_percentage() {
        let mut dashboard = ShotDashboard::new();
        dashboard.add_shot("shot_001".to_string(), "Opening".to_string(), 100);
        dashboard.add_shot("shot_002".to_string(), "Climax".to_string(), 150);

        dashboard.update_status("shot_001", ShotStatus::Approved);

        let percentage = dashboard.get_completion_percentage();
        assert_eq!(percentage, 50.0);
    }

    #[test]
    fn test_get_progress_summary() {
        let mut dashboard = ShotDashboard::new();
        dashboard.add_shot("shot_001".to_string(), "Opening".to_string(), 100);
        dashboard.add_shot("shot_002".to_string(), "Climax".to_string(), 150);

        dashboard.update_status("shot_001", ShotStatus::InProgress);
        dashboard.update_status("shot_002", ShotStatus::Approved);

        let (in_progress, in_review, approved, delivered) = dashboard.get_progress_summary();
        assert_eq!(in_progress, 1);
        assert_eq!(approved, 1);
    }

    #[test]
    fn test_total_hours() {
        let mut dashboard = ShotDashboard::new();
        dashboard.add_shot("shot_001".to_string(), "Opening".to_string(), 100);
        dashboard.add_shot("shot_002".to_string(), "Climax".to_string(), 150);

        dashboard.set_estimated_hours("shot_001", 10.0);
        dashboard.set_estimated_hours("shot_002", 15.0);

        assert_eq!(dashboard.get_total_estimated_hours(), 25.0);
    }

    #[test]
    fn test_efficiency_ratio() {
        let mut dashboard = ShotDashboard::new();
        dashboard.add_shot("shot_001".to_string(), "Opening".to_string(), 100);

        dashboard.set_estimated_hours("shot_001", 10.0);
        dashboard.add_actual_hours("shot_001", 10.0);

        assert_eq!(dashboard.get_efficiency_ratio(), Some(1.0));
    }

    #[test]
    fn test_delete_shot() {
        let mut dashboard = ShotDashboard::new();
        dashboard.add_shot("shot_001".to_string(), "Opening".to_string(), 100);

        let result = dashboard.delete_shot("shot_001");
        assert!(result);
        assert_eq!(dashboard.shot_count(), 0);
    }

    #[test]
    fn test_get_all_shots() {
        let mut dashboard = ShotDashboard::new();
        dashboard.add_shot("shot_001".to_string(), "Opening".to_string(), 100);
        dashboard.add_shot("shot_002".to_string(), "Climax".to_string(), 150);

        let shots = dashboard.get_all_shots();
        assert_eq!(shots.len(), 2);
    }

    #[test]
    fn test_get_critical_shots() {
        let mut dashboard = ShotDashboard::new();
        dashboard.add_shot("shot_001".to_string(), "Opening".to_string(), 100);
        dashboard.add_shot("shot_002".to_string(), "Climax".to_string(), 150);

        dashboard.set_priority("shot_001", 9);
        dashboard.set_priority("shot_002", 3);

        let critical = dashboard.get_critical_shots();
        assert_eq!(critical.len(), 1);
    }

    #[test]
    fn test_get_overdue_shots() {
        let mut dashboard = ShotDashboard::new();
        dashboard.add_shot("shot_001".to_string(), "Opening".to_string(), 100);
        dashboard.add_shot("shot_002".to_string(), "Climax".to_string(), 150);

        dashboard.set_estimated_hours("shot_001", 10.0);
        dashboard.add_actual_hours("shot_001", 25.0);

        let overdue = dashboard.get_overdue_shots();
        assert_eq!(overdue.len(), 1);
    }

    #[test]
    fn test_get_unassigned_shots() {
        let mut dashboard = ShotDashboard::new();
        dashboard.add_shot("shot_001".to_string(), "Opening".to_string(), 100);
        dashboard.add_shot("shot_002".to_string(), "Climax".to_string(), 150);

        dashboard.assign_to("shot_001", "John".to_string());

        let unassigned = dashboard.get_unassigned_shots();
        assert_eq!(unassigned.len(), 1);
    }

    #[test]
    fn test_exists() {
        let mut dashboard = ShotDashboard::new();
        dashboard.add_shot("shot_001".to_string(), "Opening".to_string(), 100);

        assert!(dashboard.exists("shot_001"));
        assert!(!dashboard.exists("shot_002"));
    }

    #[test]
    fn test_average_priority() {
        let mut dashboard = ShotDashboard::new();
        dashboard.add_shot("shot_001".to_string(), "Opening".to_string(), 100);
        dashboard.add_shot("shot_002".to_string(), "Climax".to_string(), 150);

        dashboard.set_priority("shot_001", 6);
        dashboard.set_priority("shot_002", 8);

        let avg = dashboard.get_average_priority();
        assert_eq!(avg, 7.0);
    }
}
