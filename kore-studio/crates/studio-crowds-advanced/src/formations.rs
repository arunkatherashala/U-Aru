use glam::Vec3;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormationType { Line, Circle, Column, Diamond, Wedge, Box }

#[derive(Clone, Debug)]
pub struct FormationSlot { pub id: u32, pub local_offset: Vec3, pub target_position: Vec3, pub is_occupied: bool, pub occupant_id: Option<u32> }
impl FormationSlot {
    pub fn new(id: u32, local_offset: Vec3) -> Self { Self { id, local_offset, target_position: Vec3::ZERO, is_occupied: false, occupant_id: None } }
    pub fn occupy(&mut self, agent_id: u32) { self.is_occupied = true; self.occupant_id = Some(agent_id); }
}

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
        Self { id, formation_type, anchor_point: Vec3::ZERO, anchor_direction: Vec3::Z, slots: Vec::new(), members: Vec::new(), spacing }
    }

    pub fn create_line_formation(spacing: f32, count: usize) -> Self {
        let mut form = Self::new(0, FormationType::Line, spacing);
        for i in 0..count {
            let offset = Vec3::new(0.0, 0.0, i as f32 * spacing);
            form.slots.push(FormationSlot::new(i as u32, offset));
        }
        form
    }

    pub fn create_circle_formation(radius: f32, count: usize) -> Self {
        let mut form = Self::new(0, FormationType::Circle, radius);
        let angle_step = std::f32::consts::TAU / count as f32;
        for i in 0..count {
            let angle = angle_step * i as f32;
            let offset = Vec3::new(radius * angle.cos(), 0.0, radius * angle.sin());
            form.slots.push(FormationSlot::new(i as u32, offset));
        }
        form
    }

    pub fn create_column_formation(spacing: f32, count: usize) -> Self {
        let mut form = Self::new(0, FormationType::Column, spacing);
        for i in 0..count {
            form.slots.push(FormationSlot::new(i as u32, Vec3::new(i as f32 * spacing, 0.0, 0.0)));
        }
        form
    }

    pub fn create_wedge_formation(spacing: f32, width: usize) -> Self {
        let mut form = Self::new(0, FormationType::Wedge, spacing);
        let mut slot_id = 0;
        for row in 0..width {
            for col in 0..row + 1 {
                let offset = Vec3::new((col as f32 - row as f32 / 2.0) * spacing, 0.0, row as f32 * spacing);
                form.slots.push(FormationSlot::new(slot_id, offset));
                slot_id += 1;
            }
        }
        form
    }

    pub fn create_diamond_formation(spacing: f32, size: usize) -> Self {
        let mut form = Self::new(0, FormationType::Diamond, spacing);
        let mut slot_id = 0;
        for row in 0..size {
            let distance = (size as i32 - 1 - row as i32).abs() as f32;
            let cols = size as i32 - distance as i32;
            for col in 0..cols {
                let offset = Vec3::new((col as f32 - cols as f32 / 2.0) * spacing, 0.0, row as f32 * spacing);
                form.slots.push(FormationSlot::new(slot_id, offset));
                slot_id += 1;
            }
        }
        form
    }

    pub fn create_box_formation(spacing: f32, width: usize, depth: usize) -> Self {
        let mut form = Self::new(0, FormationType::Box, spacing);
        let mut slot_id = 0;
        for z in 0..depth {
            for x in 0..width {
                let offset = Vec3::new(x as f32 * spacing - (width as f32 / 2.0) * spacing, 0.0, z as f32 * spacing);
                form.slots.push(FormationSlot::new(slot_id, offset));
                slot_id += 1;
            }
        }
        form
    }

    pub fn add_member(&mut self, agent_id: u32) -> bool {
        if self.members.len() < self.slots.len() {
            self.slots[self.members.len()].occupy(agent_id);
            self.members.push(agent_id);
            true
        } else { false }
    }

    pub fn member_count(&self) -> usize { self.members.len() }
    pub fn capacity(&self) -> usize { self.slots.len() }
    pub fn is_full(&self) -> bool { self.members.len() >= self.slots.len() }
}

pub struct GroupBehavior { pub cohesion_strength: f32, pub separation_strength: f32, pub alignment_strength: f32 }
impl GroupBehavior {
    pub fn new() -> Self { Self { cohesion_strength: 1.0, separation_strength: 1.0, alignment_strength: 1.0 } }
    pub fn with_cohesion(mut self, strength: f32) -> Self { self.cohesion_strength = strength; self }
}
impl Default for GroupBehavior { fn default() -> Self { Self::new() } }

pub struct FormationManager { formations: HashMap<u32, Formation>, next_id: u32 }
impl FormationManager {
    pub fn new() -> Self { Self { formations: HashMap::new(), next_id: 0 } }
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
    pub fn get_formation(&self, id: u32) -> Option<&Formation> { self.formations.get(&id) }
    pub fn get_formation_mut(&mut self, id: u32) -> Option<&mut Formation> { self.formations.get_mut(&id) }
    pub fn formation_count(&self) -> usize { self.formations.len() }
}
impl Default for FormationManager { fn default() -> Self { Self::new() } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_slot() { let slot = FormationSlot::new(0, Vec3::ZERO); assert!(!slot.is_occupied); }
    #[test]
    fn test_line_formation() { let form = Formation::create_line_formation(2.0, 5); assert_eq!(form.capacity(), 5); }
    #[test]
    fn test_add_member() { let mut form = Formation::create_line_formation(2.0, 5); assert!(form.add_member(1)); }
    #[test]
    fn test_formation_manager() { let mut mgr = FormationManager::new(); let id = mgr.create_formation(FormationType::Line, 2.0, 5); assert_eq!(mgr.formation_count(), 1); }
}
