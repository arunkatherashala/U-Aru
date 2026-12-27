//! Formation and army tactics system.

use glam::Vec3;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FormationType {
    Line,
    Wedge,
    Square,
    Circle,
    Column,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Formation {
    pub formation_type: FormationType,
    pub anchor: Vec3,
    pub facing: Vec3,
    pub spacing: f32,
    pub num_agents: usize,
}

#[derive(Clone, Debug)]
pub struct FormationManager {
    pub formations: Vec<Formation>,
}

impl FormationManager {
    pub fn new() -> Self {
        Self { formations: Vec::new() }
    }
}

impl Default for FormationManager {
    fn default() -> Self {
        Self::new()
    }
}

impl Formation {
    pub fn new(formation_type: FormationType, anchor: Vec3, spacing: f32) -> Self {
        Self { formation_type, anchor, facing: Vec3::Z, spacing, num_agents: 0 }
    }
}
