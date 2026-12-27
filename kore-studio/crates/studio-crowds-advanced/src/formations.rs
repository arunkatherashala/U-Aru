use glam::Vec3;
use std::collections::HashMap;

/// Formation type enumeration
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormationType {
    Line,
    Circle,
    Column,
    Diamond,
    Wedge,
    Box,
}

/// Formation slot for group positioning
#[derive(Clone, Debug)]
pub struct FormationSlot {
    pub id: u32,
    pub local_offset: Vec3,
    pub target_position: Vec3,
    pub is_occupied: bool,
    pub occupant_id: Option<u32>,
}

impl FormationSlot {
    pub fn new(id: u32, local_offset: Vec3) -> Self {
        Self {
            id,
            local_offset,
            target_position: Vec3::ZERO,
            is_occupied: false,
            occupant_id: None,
        }
    }

    pub fn occupy(&mut self, agent_id: u32) {
        self.is_occupied = true;
        self.occupant_id = Some(agent_id);
    }

    pub fn vacate(&mut self) {
        self.is_occupied = false;
        self.occupant_id = None;
    }
}

/// Formation manager for group movement
#[derive(Clone, Debug)]
pub struct Formation {
    pub id: u32,
    pub formation_type: FormationType,
    pub anchor_point: Vec3,
    pub anchor_direction: Vec3,
    pub slots: Vec<FormationSlot>,
    pub members: Vec<u32>,
    pub spacing: f32,
}

impl Formation {
    pub fn new(id: u32, formation_type: FormationType, spacing: f32) -> Self {
        Self {
            id,
            formation_type,
            anchor_point: Vec3::ZERO,
            anchor_direction: Vec3::new(0.0, 0.0, 1.0),
            slots: Vec::new(),
            members: Vec::new(),
            spacing,
        }
    }

    pub fn create_line_formation(spacing: f32, count: usize) -> Self {
        let mut formation = Self::new(0, FormationType::Line, spacing);

        for i in 0..count {
            let offset = Vec3::new(0.0, 0.0, i as f32 * spacing);
            formation.slots.push(FormationSlot::new(i as u32, offset));
        }

        formation
    }

    pub fn create_circle_formation(radius: f32, count: usize) -> Self {
        let mut formation = Self::new(0, FormationType::Circle, radius);

        let angle_step = std::f32::consts::TAU / count as f32;

        for i in 0..count {
            let angle = angle_step * i as f32;
            let offset = Vec3::new(
                radius * angle.cos(),
                0.0,
                radius * angle.sin(),
            );
            formation.slots.push(FormationSlot::new(i as u32, offset));
        }

        formation
    }

    pub fn create_column_formation(spacing: f32, count: usize) -> Self {
        let mut formation = Self::new(0, FormationType::Column, spacing);

        for i in 0..count {
            let offset = Vec3::new(i as f32 * spacing, 0.0, 0.0);
            formation.slots.push(FormationSlot::new(i as u32, offset));
        }

        formation
    }

    pub fn create_wedge_formation(spacing: f32, width: usize) -> Self {
        let mut formation = Self::new(0, FormationType::Wedge, spacing);

        let mut slot_id = 0;
        for row in 0..width {
            let cols = row + 1;
            let row_offset = row as f32 * spacing;

            for col in 0..cols {
                let col_offset = (col as f32 - cols as f32 / 2.0) * spacing;
                let offset = Vec3::new(col_offset, 0.0, row_offset);
                formation.slots.push(FormationSlot::new(slot_id, offset));
                slot_id += 1;
            }
        }

        formation
    }

    pub fn create_diamond_formation(spacing: f32, size: usize) -> Self {
        let mut formation = Self::new(0, FormationType::Diamond, spacing);

        let mut slot_id = 0;
        for row in 0..size {
            let distance = (size as i32 - 1 - row as i32).abs() as f32;
            let cols = size as i32 - distance as i32;
            let row_offset = row as f32 * spacing;

            for col in 0..cols {
                let col_offset = (col as f32 - cols as f32 / 2.0) * spacing;
                let offset = Vec3::new(col_offset, 0.0, row_offset);
                formation.slots.push(FormationSlot::new(slot_id, offset));
                slot_id += 1;
            }
        }

        formation
    }

    pub fn create_box_formation(spacing: f32, width: usize, depth: usize) -> Self {
        let mut formation = Self::new(0, FormationType::Box, spacing);

        let mut slot_id = 0;
        for z in 0..depth {
            for x in 0..width {
                let offset = Vec3::new(
                    x as f32 * spacing - (width as f32 / 2.0) * spacing,
                    0.0,
                    z as f32 * spacing,
                );
                formation.slots.push(FormationSlot::new(slot_id, offset));
                slot_id += 1;
            }
        }

        formation
    }

    pub fn set_anchor(&mut self, point: Vec3, direction: Vec3) {
        self.anchor_point = point;
        self.anchor_direction = direction.normalize();
        self.update_slot_positions();
    }

    pub fn update_slot_positions(&mut self) {
        for slot in &mut self.slots {
            // Rotate offset based on anchor direction
            let forward = self.anchor_direction;
            let right = Vec3::new(-forward.z, 0.0, forward.x).normalize();

            let rotated_offset = slot.local_offset.x * right + slot.local_offset.z * forward;
            slot.target_position = self.anchor_point + rotated_offset;
        }
    }

    pub fn add_member(&mut self, agent_id: u32) -> bool {
        if self.members.len() < self.slots.len() {
            let slot_index = self.members.len();
            self.slots[slot_index].occupy(agent_id);
            self.members.push(agent_id);
            true
        } else {
            false
        }
    }

    pub fn remove_member(&mut self, agent_id: u32) -> bool {
        if let Some(pos) = self.members.iter().position(|&id| id == agent_id) {
            self.slots[pos].vacate();
            self.members.remove(pos);

            // Reorganize remaining members
            for (i, member_id) in self.members.iter().copied().collect::<Vec<_>>().iter().enumerate() {
                self.slots[i].occupy(*member_id);
            }

            true
        } else {
            false
        }
    }

    pub fn get_slot_target(&self, member_id: u32) -> Option<Vec3> {
        self.members
            .iter()
            .position(|&id| id == member_id)
            .and_then(|pos| self.slots.get(pos))
            .map(|slot| slot.target_position)
    }

    pub fn member_count(&self) -> usize {
        self.members.len()
    }

    pub fn capacity(&self) -> usize {
        self.slots.len()
    }

    pub fn is_full(&self) -> bool {
        self.members.len() >= self.slots.len()
    }

    pub fn get_center(&self) -> Vec3 {
        if self.members.is_empty() {
            self.anchor_point
        } else {
            self.anchor_point
        }
    }
}

/// Group behavior system
pub struct GroupBehavior {
    pub cohesion_strength: f32,
    pub separation_strength: f32,
    pub alignment_strength: f32,
    pub desired_velocity: Vec3,
}

impl GroupBehavior {
    pub fn new() -> Self {
        Self {
            cohesion_strength: 1.0,
            separation_strength: 1.0,
            alignment_strength: 1.0,
            desired_velocity: Vec3::ZERO,
        }
    }

    pub fn with_cohesion(mut self, strength: f32) -> Self {
        self.cohesion_strength = strength;
        self
    }

    pub fn with_separation(mut self, strength: f32) -> Self {
        self.separation_strength = strength;
        self
    }

    pub fn with_alignment(mut self, strength: f32) -> Self {
        self.alignment_strength = strength;
        self
    }

    pub fn set_desired_velocity(&mut self, velocity: Vec3) {
        self.desired_velocity = velocity;
    }

    pub fn calculate_cohesion(
        &self,
        current_pos: Vec3,
        members: &[(u32, Vec3)],
    ) -> Vec3 {
        if members.is_empty() {
            return Vec3::ZERO;
        }

        let center = members.iter().map(|(_, pos)| *pos).sum::<Vec3>() / members.len() as f32;
        (center - current_pos).normalize() * self.cohesion_strength
    }

    pub fn calculate_separation(
        &self,
        current_pos: Vec3,
        members: &[(u32, Vec3)],
        separation_distance: f32,
    ) -> Vec3 {
        let mut steer = Vec3::ZERO;
        let mut count = 0;

        for (_, member_pos) in members {
            let distance = current_pos.distance(*member_pos);
            if distance > 0.0 && distance < separation_distance {
                let diff = (current_pos - member_pos).normalize();
                steer += diff / distance;
                count += 1;
            }
        }

        if count > 0 {
            steer.normalize() * self.separation_strength
        } else {
            Vec3::ZERO
        }
    }

    pub fn calculate_alignment(
        &self,
        members: &[(u32, Vec3, Vec3)],
    ) -> Vec3 {
        if members.is_empty() {
            return Vec3::ZERO;
        }

        let avg_velocity = members.iter().map(|(_, _, vel)| *vel).sum::<Vec3>() / members.len() as f32;

        if avg_velocity.length() > 0.0 {
            avg_velocity.normalize() * self.alignment_strength
        } else {
            Vec3::ZERO
        }
    }
}

impl Default for GroupBehavior {
    fn default() -> Self {
        Self::new()
    }
}

/// Formation manager for multiple formations
pub struct FormationManager {
    formations: HashMap<u32, Formation>,
    next_id: u32,
}

impl FormationManager {
    pub fn new() -> Self {
        Self {
            formations: HashMap::new(),
            next_id: 0,
        }
    }

    pub fn create_formation(&mut self, formation_type: FormationType, spacing: f32, size: usize) -> u32 {
        let id = self.next_id;
        self.next_id += 1;

        let formation = match formation_type {
            FormationType::Line => Formation::create_line_formation(spacing, size),
            FormationType::Circle => Formation::create_circle_formation(spacing, size),
            FormationType::Column => Formation::create_column_formation(spacing, size),
            FormationType::Wedge => Formation::create_wedge_formation(spacing, size),
            FormationType::Diamond => Formation::create_diamond_formation(spacing, size),
            FormationType::Box => {
                let width = (size as f32).sqrt().ceil() as usize;
                Formation::create_box_formation(spacing, width, (size + width - 1) / width)
            }
        };

        self.formations.insert(id, formation);
        id
    }

    pub fn get_formation(&self, id: u32) -> Option<&Formation> {
        self.formations.get(&id)
    }

    pub fn get_formation_mut(&mut self, id: u32) -> Option<&mut Formation> {
        self.formations.get_mut(&id)
    }

    pub fn formation_count(&self) -> usize {
        self.formations.len()
    }

    pub fn remove_formation(&mut self, id: u32) -> Option<Formation> {
        self.formations.remove(&id)
    }
}

impl Default for FormationManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_formation_slot_creation() {
        let slot = FormationSlot::new(0, Vec3::ZERO);
        assert_eq!(slot.id, 0);
        assert!(!slot.is_occupied);
        assert_eq!(slot.occupant_id, None);
    }

    #[test]
    fn test_formation_slot_occupy() {
        let mut slot = FormationSlot::new(0, Vec3::ZERO);
        slot.occupy(42);
        assert!(slot.is_occupied);
        assert_eq!(slot.occupant_id, Some(42));
    }

    #[test]
    fn test_formation_slot_vacate() {
        let mut slot = FormationSlot::new(0, Vec3::ZERO);
        slot.occupy(42);
        slot.vacate();
        assert!(!slot.is_occupied);
        assert_eq!(slot.occupant_id, None);
    }

    #[test]
    fn test_line_formation_creation() {
        let formation = Formation::create_line_formation(2.0, 5);
        assert_eq!(formation.capacity(), 5);
        assert_eq!(formation.formation_type, FormationType::Line);
    }

    #[test]
    fn test_circle_formation_creation() {
        let formation = Formation::create_circle_formation(10.0, 8);
        assert_eq!(formation.capacity(), 8);
        assert_eq!(formation.formation_type, FormationType::Circle);
    }

    #[test]
    fn test_column_formation_creation() {
        let formation = Formation::create_column_formation(2.0, 10);
        assert_eq!(formation.capacity(), 10);
        assert_eq!(formation.formation_type, FormationType::Column);
    }

    #[test]
    fn test_wedge_formation_creation() {
        let formation = Formation::create_wedge_formation(2.0, 4);
        assert!(formation.capacity() > 0);
        assert_eq!(formation.formation_type, FormationType::Wedge);
    }

    #[test]
    fn test_diamond_formation_creation() {
        let formation = Formation::create_diamond_formation(2.0, 5);
        assert!(formation.capacity() > 0);
        assert_eq!(formation.formation_type, FormationType::Diamond);
    }

    #[test]
    fn test_box_formation_creation() {
        let formation = Formation::create_box_formation(2.0, 5, 5);
        assert_eq!(formation.capacity(), 25);
        assert_eq!(formation.formation_type, FormationType::Box);
    }

    #[test]
    fn test_formation_add_member() {
        let mut formation = Formation::create_line_formation(2.0, 5);
        assert!(formation.add_member(1));
        assert_eq!(formation.member_count(), 1);
        assert!(formation.slots[0].is_occupied);
    }

    #[test]
    fn test_formation_multiple_members() {
        let mut formation = Formation::create_line_formation(2.0, 5);
        for i in 0..5 {
            assert!(formation.add_member(i));
        }
        assert_eq!(formation.member_count(), 5);
        assert!(formation.is_full());
    }

    #[test]
    fn test_formation_overflow() {
        let mut formation = Formation::create_line_formation(2.0, 2);
        assert!(formation.add_member(1));
        assert!(formation.add_member(2));
        assert!(!formation.add_member(3));
        assert_eq!(formation.member_count(), 2);
    }

    #[test]
    fn test_formation_remove_member() {
        let mut formation = Formation::create_line_formation(2.0, 5);
        formation.add_member(1);
        formation.add_member(2);

        assert!(formation.remove_member(1));
        assert_eq!(formation.member_count(), 1);
    }

    #[test]
    fn test_formation_set_anchor() {
        let mut formation = Formation::create_line_formation(2.0, 5);
        let anchor = Vec3::new(10.0, 0.0, 10.0);
        let direction = Vec3::new(1.0, 0.0, 0.0);

        formation.set_anchor(anchor, direction);
        assert_eq!(formation.anchor_point, anchor);
    }

    #[test]
    fn test_formation_get_slot_target() {
        let mut formation = Formation::create_line_formation(2.0, 5);
        formation.add_member(42);

        let target = formation.get_slot_target(42);
        assert!(target.is_some());
    }

    #[test]
    fn test_group_behavior_creation() {
        let behavior = GroupBehavior::new();
        assert_eq!(behavior.cohesion_strength, 1.0);
        assert_eq!(behavior.separation_strength, 1.0);
        assert_eq!(behavior.alignment_strength, 1.0);
    }

    #[test]
    fn test_group_behavior_builder() {
        let behavior = GroupBehavior::new()
            .with_cohesion(2.0)
            .with_separation(0.5)
            .with_alignment(1.5);

        assert_eq!(behavior.cohesion_strength, 2.0);
        assert_eq!(behavior.separation_strength, 0.5);
        assert_eq!(behavior.alignment_strength, 1.5);
    }

    #[test]
    fn test_group_behavior_desired_velocity() {
        let mut behavior = GroupBehavior::new();
        let velocity = Vec3::new(1.0, 0.0, 1.0);
        behavior.set_desired_velocity(velocity);
        assert_eq!(behavior.desired_velocity, velocity);
    }

    #[test]
    fn test_group_behavior_cohesion() {
        let behavior = GroupBehavior::new();
        let current = Vec3::ZERO;
        let members = vec![
            (1u32, Vec3::new(5.0, 0.0, 0.0)),
            (2u32, Vec3::new(-5.0, 0.0, 0.0)),
        ];

        let cohesion = behavior.calculate_cohesion(current, &members);
        assert_eq!(cohesion, Vec3::ZERO);
    }

    #[test]
    fn test_group_behavior_cohesion_no_members() {
        let behavior = GroupBehavior::new();
        let cohesion = behavior.calculate_cohesion(Vec3::ZERO, &[]);
        assert_eq!(cohesion, Vec3::ZERO);
    }

    #[test]
    fn test_group_behavior_separation() {
        let behavior = GroupBehavior::new();
        let current = Vec3::ZERO;
        let members = vec![(1u32, Vec3::new(1.0, 0.0, 0.0))];

        let separation = behavior.calculate_separation(current, &members, 5.0);
        assert!(separation.x < 0.0); // Should push away
    }

    #[test]
    fn test_formation_manager_creation() {
        let manager = FormationManager::new();
        assert_eq!(manager.formation_count(), 0);
    }

    #[test]
    fn test_formation_manager_create() {
        let mut manager = FormationManager::new();
        let id = manager.create_formation(FormationType::Line, 2.0, 5);

        assert_eq!(manager.formation_count(), 1);
        assert!(manager.get_formation(id).is_some());
    }

    #[test]
    fn test_formation_manager_multiple() {
        let mut manager = FormationManager::new();
        let id1 = manager.create_formation(FormationType::Line, 2.0, 5);
        let id2 = manager.create_formation(FormationType::Circle, 10.0, 8);
        let id3 = manager.create_formation(FormationType::Box, 2.0, 25);

        assert_eq!(manager.formation_count(), 3);
        assert!(manager.get_formation(id1).is_some());
        assert!(manager.get_formation(id2).is_some());
        assert!(manager.get_formation(id3).is_some());
    }

    #[test]
    fn test_formation_manager_remove() {
        let mut manager = FormationManager::new();
        let id = manager.create_formation(FormationType::Line, 2.0, 5);

        assert!(manager.remove_formation(id).is_some());
        assert_eq!(manager.formation_count(), 0);
        assert!(manager.get_formation(id).is_none());
    }
}
