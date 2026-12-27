//! Individual crowd agents with state, goals, and dynamics.

use glam::Vec3;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Unique identifier for an agent.
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct AgentId(pub u64);

/// Current state of an agent in the behavior tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AgentState {
    Idle,
    Moving,
    Engaged,
    Fleeing,
    Waiting,
    Dead,
}

impl Default for AgentState {
    fn default() -> Self {
        Self::Idle
    }
}

/// Individual crowd agent with physical and behavioral properties.
#[derive(Clone, Debug)]
pub struct Agent {
    pub id: AgentId,
    pub position: Vec3,
    pub velocity: Vec3,
    pub radius: f32,
    pub max_speed: f32,
    pub max_acceleration: f32,
    pub state: AgentState,
    pub target: Option<Vec3>,
    pub target_agent: Option<AgentId>,
    pub goal: Option<String>,
    pub animation_state: String,
    pub animation_blend: f32,
    pub time: f32,
    pub desired_velocity: Vec3,
    pub steering_force: Vec3,
    pub properties: HashMap<String, f32>,
}

impl Agent {
    /// Create a new agent at the given position.
    pub fn new(id: AgentId, position: Vec3, radius: f32) -> Self {
        Self {
            id,
            position,
            velocity: Vec3::ZERO,
            radius,
            max_speed: 5.0,
            max_acceleration: 2.0,
            state: AgentState::Idle,
            target: None,
            target_agent: None,
            goal: None,
            animation_state: "idle".to_string(),
            animation_blend: 0.0,
            time: 0.0,
            desired_velocity: Vec3::ZERO,
            steering_force: Vec3::ZERO,
            properties: HashMap::new(),
        }
    }

    pub fn set_target(&mut self, target: Vec3) {
        self.target = Some(target);
        self.state = AgentState::Moving;
    }

    pub fn set_target_agent(&mut self, target: AgentId) {
        self.target_agent = Some(target);
    }

    pub fn set_goal(&mut self, goal: impl Into<String>) {
        self.goal = Some(goal.into());
    }

    pub fn clear_goal(&mut self) {
        self.goal = None;
        if self.target.is_none() {
            self.state = AgentState::Idle;
        }
    }

    pub fn has_reached_target(&self, epsilon: f32) -> bool {
        if let Some(target) = self.target {
            self.position.distance(target) <= epsilon
        } else {
            false
        }
    }

    pub fn update_animation_state(&mut self) {
        let speed = self.velocity.length();
        let new_state = if speed < 0.1 {
            if self.time % 2.0 < 1.0 {
                "idle"
            } else {
                "idle_fidget"
            }
        } else if speed < 2.0 {
            "walk"
        } else {
            "run"
        };

        if new_state != self.animation_state {
            self.animation_state = new_state.to_string();
            self.animation_blend = 0.0;
        } else {
            self.animation_blend = (self.animation_blend + 0.1).min(1.0);
        }
    }

    pub fn set_property(&mut self, name: impl Into<String>, value: f32) {
        self.properties.insert(name.into(), value);
    }

    pub fn get_property(&self, name: &str) -> Option<f32> {
        self.properties.get(name).cloned()
    }

    pub fn reset_steering(&mut self) {
        self.steering_force = Vec3::ZERO;
        self.desired_velocity = Vec3::ZERO;
    }

    pub fn apply_steering(&mut self, dt: f32) {
        if self.steering_force.length() > 0.0 {
            let accel = self.steering_force.min_element().min(self.max_acceleration);
            self.velocity += self.steering_force.normalize() * accel * dt;
        }

        if self.velocity.length() > self.max_speed {
            self.velocity = self.velocity.normalize() * self.max_speed;
        }

        self.position += self.velocity * dt;
        self.time += dt;
    }

    pub fn distance_to_target(&self) -> f32 {
        self.target.map(|t| self.position.distance(t)).unwrap_or(f32::INFINITY)
    }

    pub fn kill(&mut self) {
        self.state = AgentState::Dead;
        self.velocity = Vec3::ZERO;
        self.target = None;
        self.target_agent = None;
    }

    pub fn is_alive(&self) -> bool {
        self.state != AgentState::Dead
    }
}

/// Configuration for an agent type (template).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AgentConfig {
    pub name: String,
    pub radius: f32,
    pub max_speed: f32,
    pub max_acceleration: f32,
    pub vision_range: f32,
    pub separation_distance: f32,
}

impl Default for AgentConfig {
    fn default() -> Self {
        Self {
            name: "default".to_string(),
            radius: 0.5,
            max_speed: 5.0,
            max_acceleration: 2.0,
            vision_range: 10.0,
            separation_distance: 1.5,
        }
    }
}

impl AgentConfig {
    pub fn apply(&self, agent: &mut Agent) {
        agent.radius = self.radius;
        agent.max_speed = self.max_speed;
        agent.max_acceleration = self.max_acceleration;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_agent_creation() {
        let id = AgentId(1);
        let agent = Agent::new(id, Vec3::new(0.0, 0.0, 0.0), 0.5);
        assert_eq!(agent.id, id);
        assert_eq!(agent.position, Vec3::ZERO);
        assert_eq!(agent.state, AgentState::Idle);
        assert_eq!(agent.velocity, Vec3::ZERO);
    }

    #[test]
    fn test_agent_set_target() {
        let mut agent = Agent::new(AgentId(1), Vec3::ZERO, 0.5);
        let target = Vec3::new(10.0, 0.0, 0.0);
        agent.set_target(target);
        assert_eq!(agent.target, Some(target));
        assert_eq!(agent.state, AgentState::Moving);
    }

    #[test]
    fn test_agent_has_reached_target() {
        let mut agent = Agent::new(AgentId(1), Vec3::ZERO, 0.5);
        agent.set_target(Vec3::new(1.0, 0.0, 0.0));
        assert!(!agent.has_reached_target(0.1));

        agent.position = Vec3::new(1.0, 0.0, 0.0);
        assert!(agent.has_reached_target(0.1));
    }

    #[test]
    fn test_agent_animation_state() {
        let mut agent = Agent::new(AgentId(1), Vec3::ZERO, 0.5);
        agent.velocity = Vec3::ZERO;
        agent.update_animation_state();
        assert_eq!(agent.animation_state, "idle");

        agent.velocity = Vec3::new(1.0, 0.0, 0.0);
        agent.update_animation_state();
        assert_eq!(agent.animation_state, "walk");

        agent.velocity = Vec3::new(3.0, 0.0, 0.0);
        agent.update_animation_state();
        assert_eq!(agent.animation_state, "run");
    }

    #[test]
    fn test_agent_steering() {
        let mut agent = Agent::new(AgentId(1), Vec3::ZERO, 0.5);
        agent.steering_force = Vec3::new(1.0, 0.0, 0.0);
        agent.apply_steering(1.0 / 60.0);
        assert!(agent.position.x > 0.0);
        assert!(agent.time > 0.0);
    }

    #[test]
    fn test_agent_kill() {
        let mut agent = Agent::new(AgentId(1), Vec3::ZERO, 0.5);
        agent.set_target(Vec3::new(10.0, 0.0, 0.0));
        agent.kill();
        assert_eq!(agent.state, AgentState::Dead);
        assert!(!agent.is_alive());
    }

    #[test]
    fn test_agent_properties() {
        let mut agent = Agent::new(AgentId(1), Vec3::ZERO, 0.5);
        agent.set_property("morale", 0.8);
        agent.set_property("stamina", 1.0);
        assert_eq!(agent.get_property("morale"), Some(0.8));
        assert_eq!(agent.get_property("stamina"), Some(1.0));
        assert_eq!(agent.get_property("nonexistent"), None);
    }
}
