//! Steering behaviors: separation, alignment, cohesion, pursuit, evasion.

use crate::AgentId;
use glam::Vec3;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SteeringBehavior {
    pub behavior_type: SteeringType,
    pub weight: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum SteeringType {
    Separation { distance: f32, weight: f32 },
    Alignment { distance: f32, weight: f32 },
    Cohesion { distance: f32, weight: f32 },
    Pursuit { target: AgentId },
    Evasion { target: AgentId, distance: f32 },
    Seek { target: Vec3 },
    Arrive { target: Vec3, deceleration_distance: f32 },
}

impl SteeringBehavior {
    pub fn separation(distance: f32, weight: f32) -> Self {
        Self { behavior_type: SteeringType::Separation { distance, weight }, weight }
    }
}
