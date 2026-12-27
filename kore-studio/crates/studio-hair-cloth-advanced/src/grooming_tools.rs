use glam::Vec3;
use std::collections::HashMap;

/// Brush type for grooming
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BrushType {
    Smooth,
    Roughen,
    Curl,
    Straighten,
    Volumize,
    Flatten,
    Twist,
    Clip,
}

impl BrushType {
    pub fn get_name(&self) -> &str {
        match self {
            BrushType::Smooth => "Smooth",
            BrushType::Roughen => "Roughen",
            BrushType::Curl => "Curl",
            BrushType::Straighten => "Straighten",
            BrushType::Volumize => "Volumize",
            BrushType::Flatten => "Flatten",
            BrushType::Twist => "Twist",
            BrushType::Clip => "Clip",
        }
    }

    pub fn get_base_strength(&self) -> f32 {
        match self {
            BrushType::Smooth => 0.5,
            BrushType::Roughen => 0.6,
            BrushType::Curl => 0.7,
            BrushType::Straighten => 0.8,
            BrushType::Volumize => 0.6,
            BrushType::Flatten => 0.7,
            BrushType::Twist => 0.65,
            BrushType::Clip => 0.9,
        }
    }
}

/// Hair brush with customizable properties
#[derive(Clone, Debug)]
pub struct HairBrush {
    pub id: usize,
    pub brush_type: BrushType,
    pub radius: f32,
    pub strength: f32,
    pub falloff: f32,
    pub density: f32,
    pub angle: f32,
}

impl HairBrush {
    pub fn new(id: usize, brush_type: BrushType) -> Self {
        Self {
            id,
            brush_type,
            radius: 0.1,
            strength: brush_type.get_base_strength(),
            falloff: 1.0,
            density: 1.0,
            angle: 0.0,
        }
    }

    pub fn set_radius(&mut self, radius: f32) {
        self.radius = radius.clamp(0.01, 1.0);
    }

    pub fn set_strength(&mut self, strength: f32) {
        self.strength = strength.clamp(0.0, 1.0);
    }

    pub fn set_falloff(&mut self, falloff: f32) {
        self.falloff = falloff.clamp(0.1, 2.0);
    }

    pub fn set_density(&mut self, density: f32) {
        self.density = density.clamp(0.1, 2.0);
    }

    pub fn set_angle(&mut self, angle: f32) {
        self.angle = angle % (std::f32::consts::PI * 2.0);
    }

    pub fn get_influence_at_distance(&self, distance: f32) -> f32 {
        if distance > self.radius {
            return 0.0;
        }
        let normalized = distance / self.radius;
        (1.0 - normalized.powf(self.falloff)).clamp(0.0, 1.0)
    }

    pub fn apply_to_hair(
        &self,
        hair_positions: &mut [Vec3],
        brush_position: Vec3,
        brush_direction: Vec3,
    ) {
        for position in hair_positions.iter_mut() {
            let distance = (*position - brush_position).length();
            let influence = self.get_influence_at_distance(distance);

            if influence > 0.0 {
                let effect = self.apply_brush_effect(*position, brush_position, brush_direction, influence);
                *position += effect;
            }
        }
    }

    fn apply_brush_effect(
        &self,
        position: Vec3,
        brush_center: Vec3,
        brush_direction: Vec3,
        influence: f32,
    ) -> Vec3 {
        let effect_strength = self.strength * influence * self.density;

        match self.brush_type {
            BrushType::Smooth => {
                let direction_to_center = (brush_center - position).normalize();
                direction_to_center * effect_strength * 0.1
            }
            BrushType::Roughen => {
                let perpendicular = Vec3::new(-brush_direction.y, brush_direction.x, 0.0).normalize();
                perpendicular * effect_strength * 0.1
            }
            BrushType::Curl => {
                let local_offset = position - brush_center;
                let perpendicular = brush_direction.cross(local_offset).normalize();
                perpendicular * effect_strength * 0.15
            }
            BrushType::Straighten => {
                brush_direction * effect_strength * 0.1
            }
            BrushType::Volumize => {
                let direction_away = (position - brush_center).normalize();
                direction_away * effect_strength * 0.12
            }
            BrushType::Flatten => {
                let direction_to_center = (brush_center - position).normalize();
                direction_to_center * effect_strength * 0.15
            }
            BrushType::Twist => {
                let local_offset = position - brush_center;
                let perpendicular = brush_direction.cross(local_offset).normalize();
                perpendicular * effect_strength * (self.angle.cos() - 1.0).abs() * 0.1
            }
            BrushType::Clip => {
                if (position - brush_center).length() < self.radius * 0.5 {
                    brush_direction * effect_strength * 0.2
                } else {
                    Vec3::ZERO
                }
            }
        }
    }
}

/// Grooming action record
#[derive(Clone, Debug)]
pub struct GroomingAction {
    pub id: usize,
    pub brush_id: usize,
    pub position: Vec3,
    pub direction: Vec3,
    pub timestamp: f32,
    pub hair_indices_affected: Vec<usize>,
}

impl GroomingAction {
    pub fn new(
        id: usize,
        brush_id: usize,
        position: Vec3,
        direction: Vec3,
        timestamp: f32,
    ) -> Self {
        Self {
            id,
            brush_id,
            position,
            direction,
            timestamp,
            hair_indices_affected: Vec::new(),
        }
    }

    pub fn add_affected_hair(&mut self, hair_index: usize) {
        self.hair_indices_affected.push(hair_index);
    }
}

/// Complete grooming system
pub struct GroomingSystem {
    pub brushes: HashMap<usize, HairBrush>,
    pub actions: Vec<GroomingAction>,
    pub next_brush_id: usize,
    pub next_action_id: usize,
    pub undo_stack: Vec<Vec<Vec3>>,
    pub redo_stack: Vec<Vec<Vec3>>,
}

impl GroomingSystem {
    pub fn new() -> Self {
        Self {
            brushes: HashMap::new(),
            actions: Vec::new(),
            next_brush_id: 0,
            next_action_id: 0,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        }
    }

    pub fn create_brush(&mut self, brush_type: BrushType) -> usize {
        let id = self.next_brush_id;
        self.next_brush_id += 1;
        self.brushes.insert(id, HairBrush::new(id, brush_type));
        id
    }

    pub fn get_brush(&self, id: usize) -> Option<&HairBrush> {
        self.brushes.get(&id)
    }

    pub fn get_brush_mut(&mut self, id: usize) -> Option<&mut HairBrush> {
        self.brushes.get_mut(&id)
    }

    pub fn remove_brush(&mut self, id: usize) -> bool {
        self.brushes.remove(&id).is_some()
    }

    pub fn brush_count(&self) -> usize {
        self.brushes.len()
    }

    pub fn paint_stroke(
        &mut self,
        brush_id: usize,
        positions: &[(Vec3, Vec3)],
        hair_positions: &mut [Vec3],
        time: f32,
    ) {
        if let Some(brush) = self.get_brush(brush_id).cloned() {
            for (pos, dir) in positions {
                let mut action = GroomingAction::new(
                    self.next_action_id,
                    brush_id,
                    *pos,
                    *dir,
                    time,
                );
                self.next_action_id += 1;

                for (i, hair_pos) in hair_positions.iter_mut().enumerate() {
                    let distance = (*hair_pos - pos).length();
                    if distance < brush.radius {
                        action.add_affected_hair(i);
                        brush.apply_to_hair(&mut [*hair_pos], *pos, *dir);
                    }
                }

                self.actions.push(action);
            }
        }
    }

    pub fn save_state(&mut self, state: Vec<Vec3>) {
        self.undo_stack.push(state);
        self.redo_stack.clear();
    }

    pub fn undo(&mut self) -> Option<Vec<Vec3>> {
        if let Some(state) = self.undo_stack.pop() {
            self.redo_stack.push(state.clone());
            Some(state)
        } else {
            None
        }
    }

    pub fn redo(&mut self) -> Option<Vec<Vec3>> {
        if let Some(state) = self.redo_stack.pop() {
            self.undo_stack.push(state.clone());
            Some(state)
        } else {
            None
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn get_action_count(&self) -> usize {
        self.actions.len()
    }

    pub fn get_actions_by_brush(&self, brush_id: usize) -> Vec<&GroomingAction> {
        self.actions
            .iter()
            .filter(|a| a.brush_id == brush_id)
            .collect()
    }

    pub fn get_actions_in_time_range(&self, start: f32, end: f32) -> Vec<&GroomingAction> {
        self.actions
            .iter()
            .filter(|a| a.timestamp >= start && a.timestamp <= end)
            .collect()
    }

    pub fn clear_actions(&mut self) {
        self.actions.clear();
    }

    pub fn get_affected_hair_count(&self) -> usize {
        let mut affected = std::collections::HashSet::new();
        for action in &self.actions {
            for hair_idx in &action.hair_indices_affected {
                affected.insert(*hair_idx);
            }
        }
        affected.len()
    }
}

impl Default for GroomingSystem {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_brush_type_smooth() {
        assert_eq!(BrushType::Smooth.get_name(), "Smooth");
        assert_eq!(BrushType::Smooth.get_base_strength(), 0.5);
    }

    #[test]
    fn test_brush_type_all() {
        let types = vec![
            BrushType::Smooth,
            BrushType::Roughen,
            BrushType::Curl,
            BrushType::Straighten,
            BrushType::Volumize,
            BrushType::Flatten,
            BrushType::Twist,
            BrushType::Clip,
        ];

        for brush_type in types {
            assert!(!brush_type.get_name().is_empty());
            assert!(brush_type.get_base_strength() > 0.0);
        }
    }

    #[test]
    fn test_hair_brush_creation() {
        let brush = HairBrush::new(0, BrushType::Smooth);
        assert_eq!(brush.id, 0);
        assert_eq!(brush.brush_type, BrushType::Smooth);
        assert!(brush.radius > 0.0);
        assert!(brush.strength > 0.0);
    }

    #[test]
    fn test_hair_brush_set_radius() {
        let mut brush = HairBrush::new(0, BrushType::Smooth);
        brush.set_radius(0.2);
        assert_eq!(brush.radius, 0.2);
        brush.set_radius(2.0);
        assert_eq!(brush.radius, 1.0);
        brush.set_radius(0.0);
        assert_eq!(brush.radius, 0.01);
    }

    #[test]
    fn test_hair_brush_set_strength() {
        let mut brush = HairBrush::new(0, BrushType::Smooth);
        brush.set_strength(0.8);
        assert_eq!(brush.strength, 0.8);
        brush.set_strength(2.0);
        assert_eq!(brush.strength, 1.0);
    }

    #[test]
    fn test_hair_brush_set_falloff() {
        let mut brush = HairBrush::new(0, BrushType::Smooth);
        brush.set_falloff(1.5);
        assert_eq!(brush.falloff, 1.5);
        brush.set_falloff(0.0);
        assert_eq!(brush.falloff, 0.1);
    }

    #[test]
    fn test_hair_brush_set_density() {
        let mut brush = HairBrush::new(0, BrushType::Smooth);
        brush.set_density(0.5);
        assert_eq!(brush.density, 0.5);
    }

    #[test]
    fn test_hair_brush_set_angle() {
        let mut brush = HairBrush::new(0, BrushType::Twist);
        brush.set_angle(1.57);
        assert!((brush.angle - 1.57).abs() < 0.01);
    }

    #[test]
    fn test_hair_brush_influence_at_distance() {
        let brush = HairBrush::new(0, BrushType::Smooth);
        let influence_center = brush.get_influence_at_distance(0.0);
        let influence_half = brush.get_influence_at_distance(brush.radius / 2.0);
        let influence_edge = brush.get_influence_at_distance(brush.radius);
        let influence_beyond = brush.get_influence_at_distance(brush.radius + 0.1);

        assert!(influence_center > influence_half);
        assert!(influence_half > influence_edge);
        assert!(influence_edge > influence_beyond);
        assert_eq!(influence_beyond, 0.0);
    }

    #[test]
    fn test_hair_brush_apply_smooth() {
        let brush = HairBrush::new(0, BrushType::Smooth);
        let mut positions = vec![Vec3::new(0.5, 0.0, 0.0)];
        let original = positions[0];

        brush.apply_to_hair(&mut positions, Vec3::ZERO, Vec3::Y);
        assert_ne!(positions[0], original);
        assert!(positions[0].x < original.x);
    }

    #[test]
    fn test_hair_brush_apply_volumize() {
        let brush = HairBrush::new(0, BrushType::Volumize);
        let mut positions = vec![Vec3::new(0.05, 0.0, 0.0)];
        let original = positions[0];

        brush.apply_to_hair(&mut positions, Vec3::ZERO, Vec3::Y);
        assert!(positions[0].x > original.x);
    }

    #[test]
    fn test_hair_brush_apply_straighten() {
        let brush = HairBrush::new(0, BrushType::Straighten);
        let mut positions = vec![Vec3::new(0.05, 0.1, 0.0)];
        let original = positions[0];

        brush.apply_to_hair(&mut positions, Vec3::ZERO, Vec3::Y);
        assert!(positions[0].y > original.y);
    }

    #[test]
    fn test_grooming_action_creation() {
        let action = GroomingAction::new(0, 0, Vec3::ZERO, Vec3::Y, 0.5);
        assert_eq!(action.id, 0);
        assert_eq!(action.brush_id, 0);
        assert_eq!(action.timestamp, 0.5);
    }

    #[test]
    fn test_grooming_action_add_affected_hair() {
        let mut action = GroomingAction::new(0, 0, Vec3::ZERO, Vec3::Y, 0.5);
        action.add_affected_hair(0);
        action.add_affected_hair(1);
        assert_eq!(action.hair_indices_affected.len(), 2);
    }

    #[test]
    fn test_grooming_system_creation() {
        let system = GroomingSystem::new();
        assert_eq!(system.brush_count(), 0);
        assert_eq!(system.get_action_count(), 0);
    }

    #[test]
    fn test_grooming_system_create_brush() {
        let mut system = GroomingSystem::new();
        let id1 = system.create_brush(BrushType::Smooth);
        let id2 = system.create_brush(BrushType::Curl);
        assert_eq!(system.brush_count(), 2);
        assert_ne!(id1, id2);
    }

    #[test]
    fn test_grooming_system_get_brush() {
        let mut system = GroomingSystem::new();
        let id = system.create_brush(BrushType::Smooth);
        let brush = system.get_brush(id).unwrap();
        assert_eq!(brush.brush_type, BrushType::Smooth);
    }

    #[test]
    fn test_grooming_system_get_brush_mut() {
        let mut system = GroomingSystem::new();
        let id = system.create_brush(BrushType::Smooth);
        {
            let brush = system.get_brush_mut(id).unwrap();
            brush.set_strength(0.9);
        }
        let brush = system.get_brush(id).unwrap();
        assert_eq!(brush.strength, 0.9);
    }

    #[test]
    fn test_grooming_system_remove_brush() {
        let mut system = GroomingSystem::new();
        let id = system.create_brush(BrushType::Smooth);
        assert!(system.remove_brush(id));
        assert_eq!(system.brush_count(), 0);
        assert!(!system.remove_brush(id));
    }

    #[test]
    fn test_grooming_system_paint_stroke() {
        let mut system = GroomingSystem::new();
        let brush_id = system.create_brush(BrushType::Smooth);
        let mut hair_positions = vec![Vec3::new(0.05, 0.0, 0.0)];

        let stroke = vec![(Vec3::ZERO, Vec3::Y)];
        system.paint_stroke(brush_id, &stroke, &mut hair_positions, 0.0);

        assert!(system.get_action_count() > 0);
    }

    #[test]
    fn test_grooming_system_save_state() {
        let mut system = GroomingSystem::new();
        let state = vec![Vec3::ZERO, Vec3::ONE];
        system.save_state(state.clone());
        assert!(system.can_undo());
    }

    #[test]
    fn test_grooming_system_undo() {
        let mut system = GroomingSystem::new();
        let state = vec![Vec3::ZERO, Vec3::ONE];
        system.save_state(state.clone());
        let restored = system.undo().unwrap();
        assert_eq!(restored, state);
        assert!(system.can_redo());
    }

    #[test]
    fn test_grooming_system_redo() {
        let mut system = GroomingSystem::new();
        let state = vec![Vec3::ZERO, Vec3::ONE];
        system.save_state(state.clone());
        system.undo();
        let restored = system.redo().unwrap();
        assert_eq!(restored, state);
    }

    #[test]
    fn test_grooming_system_get_actions_by_brush() {
        let mut system = GroomingSystem::new();
        let brush_id = system.create_brush(BrushType::Smooth);
        let mut hair_positions = vec![Vec3::ZERO];

        let stroke = vec![(Vec3::ZERO, Vec3::Y)];
        system.paint_stroke(brush_id, &stroke, &mut hair_positions, 0.0);

        let actions = system.get_actions_by_brush(brush_id);
        assert!(actions.len() > 0);
    }

    #[test]
    fn test_grooming_system_get_actions_in_time_range() {
        let mut system = GroomingSystem::new();
        let brush_id = system.create_brush(BrushType::Smooth);
        let mut hair_positions = vec![Vec3::ZERO];

        let stroke = vec![(Vec3::ZERO, Vec3::Y)];
        system.paint_stroke(brush_id, &stroke, &mut hair_positions, 0.5);

        let actions = system.get_actions_in_time_range(0.0, 1.0);
        assert!(actions.len() > 0);

        let actions = system.get_actions_in_time_range(1.0, 2.0);
        assert_eq!(actions.len(), 0);
    }

    #[test]
    fn test_grooming_system_clear_actions() {
        let mut system = GroomingSystem::new();
        let brush_id = system.create_brush(BrushType::Smooth);
        let mut hair_positions = vec![Vec3::ZERO];

        let stroke = vec![(Vec3::ZERO, Vec3::Y)];
        system.paint_stroke(brush_id, &stroke, &mut hair_positions, 0.0);

        assert!(system.get_action_count() > 0);
        system.clear_actions();
        assert_eq!(system.get_action_count(), 0);
    }

    #[test]
    fn test_grooming_system_affected_hair_count() {
        let mut system = GroomingSystem::new();
        let brush_id = system.create_brush(BrushType::Smooth);
        let mut hair_positions = vec![Vec3::new(0.05, 0.0, 0.0); 10];

        let stroke = vec![(Vec3::ZERO, Vec3::Y)];
        system.paint_stroke(brush_id, &stroke, &mut hair_positions, 0.0);

        let count = system.get_affected_hair_count();
        assert!(count > 0);
    }

    #[test]
    fn test_grooming_system_default() {
        let system = GroomingSystem::default();
        assert_eq!(system.brush_count(), 0);
    }

    #[test]
    fn test_hair_brush_multiple_brush_types() {
        let types = vec![
            BrushType::Smooth,
            BrushType::Curl,
            BrushType::Straighten,
            BrushType::Volumize,
        ];

        for (i, brush_type) in types.iter().enumerate() {
            let brush = HairBrush::new(i, *brush_type);
            assert_eq!(brush.brush_type, *brush_type);
        }
    }

    #[test]
    fn test_grooming_system_multiple_strokes() {
        let mut system = GroomingSystem::new();
        let brush_id = system.create_brush(BrushType::Smooth);
        let mut hair_positions = vec![Vec3::new(0.05, 0.0, 0.0); 5];

        for i in 0..3 {
            let stroke = vec![(Vec3::ZERO, Vec3::Y)];
            system.paint_stroke(brush_id, &stroke, &mut hair_positions, i as f32);
        }

        assert!(system.get_action_count() >= 3);
    }
}
