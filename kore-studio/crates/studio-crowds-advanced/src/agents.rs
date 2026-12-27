use glam::Vec3;
use std::collections::HashMap;

/// Unique identifier for agents
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct AgentId(pub u32);

/// Agent state enumeration
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgentState {
    Idle,
    Walking,
    Running,
    Jumping,
    Falling,
    Custom(u8),
}

/// Agent goal types
#[derive(Clone, Debug)]
pub enum Goal {
    Wander { radius: f32, duration: f32 },
    Seek { target: Vec3, stop_distance: f32 },
    Flee { target: Vec3, min_distance: f32 },
    Follow { target_id: AgentId, distance: f32 },
    Patrol { waypoints: Vec<Vec3>, loop_waypoints: bool },
}

/// AI perception system
#[derive(Clone, Debug)]
pub struct Perception {
    pub sight_range: f32,
    pub hearing_range: f32,
    pub visible_agents: Vec<AgentId>,
    pub audible_positions: HashMap<AgentId, Vec3>,
}

impl Perception {
    pub fn new(sight_range: f32, hearing_range: f32) -> Self {
        Self {
            sight_range,
            hearing_range,
            visible_agents: Vec::new(),
            audible_positions: HashMap::new(),
        }
    }

    pub fn can_see(&self, distance: f32) -> bool {
        distance <= self.sight_range
    }

    pub fn can_hear(&self, distance: f32) -> bool {
        distance <= self.hearing_range
    }

    pub fn update(&mut self, agent_id: AgentId, pos: Vec3, agents: &[Agent]) {
        self.visible_agents.clear();
        self.audible_positions.clear();

        for agent in agents {
            if agent.id == agent_id {
                continue;
            }

            let dist = pos.distance(agent.position);

            if self.can_see(dist) {
                self.visible_agents.push(agent.id);
            }

            if self.can_hear(dist) {
                self.audible_positions.insert(agent.id, agent.position);
            }
        }
    }
}

/// Core agent entity
#[derive(Clone, Debug)]
pub struct Agent {
    pub id: AgentId,
    pub position: Vec3,
    pub velocity: Vec3,
    pub state: AgentState,
    pub max_speed: f32,
    pub radius: f32,
    pub mass: f32,
    pub goal: Option<Goal>,
    pub perception: Perception,
    pub energy: f32,
    pub max_energy: f32,
    pub metadata: HashMap<String, f32>,
}

impl Agent {
    pub fn new(id: AgentId, position: Vec3) -> Self {
        Self {
            id,
            position,
            velocity: Vec3::ZERO,
            state: AgentState::Idle,
            max_speed: 5.0,
            radius: 0.4,
            mass: 1.0,
            goal: None,
            perception: Perception::new(50.0, 100.0),
            energy: 100.0,
            max_energy: 100.0,
            metadata: HashMap::new(),
        }
    }

    pub fn with_speed(mut self, speed: f32) -> Self {
        self.max_speed = speed;
        self
    }

    pub fn with_radius(mut self, radius: f32) -> Self {
        self.radius = radius;
        self
    }

    pub fn with_mass(mut self, mass: f32) -> Self {
        self.mass = mass;
        self
    }

    pub fn with_perception(mut self, sight: f32, hearing: f32) -> Self {
        self.perception = Perception::new(sight, hearing);
        self
    }

    pub fn set_goal(&mut self, goal: Goal) {
        self.goal = Some(goal);
    }

    pub fn clear_goal(&mut self) {
        self.goal = None;
    }

    pub fn update_position(&mut self, delta_time: f32) {
        self.position += self.velocity * delta_time;

        // Energy consumption based on movement
        let speed = self.velocity.length();
        let energy_drain = speed * delta_time * 0.1;
        self.energy = (self.energy - energy_drain).max(0.0);
    }

    pub fn clamp_velocity(&mut self) {
        let speed = self.velocity.length();
        if speed > self.max_speed {
            self.velocity = (self.velocity / speed) * self.max_speed;
        }
    }

    pub fn distance_to(&self, pos: Vec3) -> f32 {
        self.position.distance(pos)
    }

    pub fn distance_to_agent(&self, other: &Agent) -> f32 {
        self.distance_to(other.position)
    }

    pub fn get_metadata(&self, key: &str) -> Option<f32> {
        self.metadata.get(key).copied()
    }

    pub fn set_metadata(&mut self, key: String, value: f32) {
        self.metadata.insert(key, value);
    }
}

/// Agent manager for handling large-scale agent collections
pub struct AgentManager {
    agents: Vec<Agent>,
    id_map: HashMap<AgentId, usize>,
    next_id: u32,
}

impl AgentManager {
    pub fn new() -> Self {
        Self {
            agents: Vec::new(),
            id_map: HashMap::new(),
            next_id: 0,
        }
    }

    pub fn create_agent(&mut self, position: Vec3) -> AgentId {
        let id = AgentId(self.next_id);
        self.next_id += 1;

        let agent = Agent::new(id, position);
        let idx = self.agents.len();
        self.agents.push(agent);
        self.id_map.insert(id, idx);

        id
    }

    pub fn get_agent(&self, id: AgentId) -> Option<&Agent> {
        self.id_map.get(&id).map(|&idx| &self.agents[idx])
    }

    pub fn get_agent_mut(&mut self, id: AgentId) -> Option<&mut Agent> {
        if let Some(&idx) = self.id_map.get(&id) {
            Some(&mut self.agents[idx])
        } else {
            None
        }
    }

    pub fn get_all_agents(&self) -> &[Agent] {
        &self.agents
    }

    pub fn agent_count(&self) -> usize {
        self.agents.len()
    }

    pub fn remove_agent(&mut self, id: AgentId) -> Option<Agent> {
        if let Some(idx) = self.id_map.remove(&id) {
            let agent = self.agents.swap_remove(idx);
            if idx < self.agents.len() {
                let swapped_agent = &self.agents[idx];
                self.id_map.insert(swapped_agent.id, idx);
            }
            Some(agent)
        } else {
            None
        }
    }

    pub fn update_perception(&mut self) {
        for i in 0..self.agents.len() {
            let agent_pos = self.agents[i].position;
            let agent_id = self.agents[i].id;
            let agents_snapshot = self.agents.clone();
            self.agents[i].perception.update(agent_id, agent_pos, &agents_snapshot);
        }
    }

    pub fn update_positions(&mut self, delta_time: f32) {
        for agent in &mut self.agents {
            agent.clamp_velocity();
            agent.update_position(delta_time);
        }
    }
}

impl Default for AgentManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_agent_creation() {
        let id = AgentId(0);
        let pos = Vec3::new(1.0, 2.0, 3.0);
        let agent = Agent::new(id, pos);

        assert_eq!(agent.id, id);
        assert_eq!(agent.position, pos);
        assert_eq!(agent.state, AgentState::Idle);
        assert_eq!(agent.max_speed, 5.0);
        assert_eq!(agent.radius, 0.4);
        assert_eq!(agent.mass, 1.0);
    }

    #[test]
    fn test_agent_builder() {
        let agent = Agent::new(AgentId(0), Vec3::ZERO)
            .with_speed(10.0)
            .with_radius(0.5)
            .with_mass(2.0);

        assert_eq!(agent.max_speed, 10.0);
        assert_eq!(agent.radius, 0.5);
        assert_eq!(agent.mass, 2.0);
    }

    #[test]
    fn test_perception_creation() {
        let perception = Perception::new(50.0, 100.0);
        assert_eq!(perception.sight_range, 50.0);
        assert_eq!(perception.hearing_range, 100.0);
        assert!(perception.visible_agents.is_empty());
    }

    #[test]
    fn test_perception_sight() {
        let perception = Perception::new(50.0, 100.0);
        assert!(perception.can_see(25.0));
        assert!(perception.can_see(50.0));
        assert!(!perception.can_see(51.0));
    }

    #[test]
    fn test_perception_hearing() {
        let perception = Perception::new(50.0, 100.0);
        assert!(perception.can_hear(50.0));
        assert!(perception.can_hear(100.0));
        assert!(!perception.can_hear(101.0));
    }

    #[test]
    fn test_agent_velocity_clamping() {
        let mut agent = Agent::new(AgentId(0), Vec3::ZERO).with_speed(5.0);
        agent.velocity = Vec3::new(10.0, 0.0, 0.0);
        agent.clamp_velocity();

        assert_eq!(agent.velocity.length(), 5.0);
    }

    #[test]
    fn test_agent_position_update() {
        let mut agent = Agent::new(AgentId(0), Vec3::ZERO).with_speed(5.0);
        agent.velocity = Vec3::new(1.0, 0.0, 0.0);

        agent.update_position(1.0);
        assert_eq!(agent.position, Vec3::new(1.0, 0.0, 0.0));

        agent.update_position(1.0);
        assert_eq!(agent.position, Vec3::new(2.0, 0.0, 0.0));
    }

    #[test]
    fn test_agent_distance() {
        let agent1 = Agent::new(AgentId(0), Vec3::new(0.0, 0.0, 0.0));
        let agent2 = Agent::new(AgentId(1), Vec3::new(3.0, 4.0, 0.0));

        assert_eq!(agent1.distance_to_agent(&agent2), 5.0);
    }

    #[test]
    fn test_agent_metadata() {
        let mut agent = Agent::new(AgentId(0), Vec3::ZERO);

        agent.set_metadata("health".to_string(), 100.0);
        assert_eq!(agent.get_metadata("health"), Some(100.0));
        assert_eq!(agent.get_metadata("nonexistent"), None);
    }

    #[test]
    fn test_agent_energy_drain() {
        let mut agent = Agent::new(AgentId(0), Vec3::ZERO).with_speed(10.0);
        let initial_energy = agent.energy;

        agent.velocity = Vec3::new(5.0, 0.0, 0.0);
        agent.update_position(1.0);

        assert!(agent.energy < initial_energy);
    }

    #[test]
    fn test_agent_manager_creation() {
        let manager = AgentManager::new();
        assert_eq!(manager.agent_count(), 0);
    }

    #[test]
    fn test_agent_manager_create_agent() {
        let mut manager = AgentManager::new();
        let id = manager.create_agent(Vec3::ZERO);

        assert_eq!(manager.agent_count(), 1);
        assert!(manager.get_agent(id).is_some());
    }

    #[test]
    fn test_agent_manager_multiple_agents() {
        let mut manager = AgentManager::new();
        let id1 = manager.create_agent(Vec3::new(0.0, 0.0, 0.0));
        let id2 = manager.create_agent(Vec3::new(1.0, 0.0, 0.0));
        let id3 = manager.create_agent(Vec3::new(2.0, 0.0, 0.0));

        assert_eq!(manager.agent_count(), 3);
        assert!(manager.get_agent(id1).is_some());
        assert!(manager.get_agent(id2).is_some());
        assert!(manager.get_agent(id3).is_some());
    }

    #[test]
    fn test_agent_manager_remove_agent() {
        let mut manager = AgentManager::new();
        let id1 = manager.create_agent(Vec3::ZERO);
        let id2 = manager.create_agent(Vec3::new(1.0, 0.0, 0.0));

        assert_eq!(manager.agent_count(), 2);
        manager.remove_agent(id1);
        assert_eq!(manager.agent_count(), 1);
        assert!(manager.get_agent(id1).is_none());
        assert!(manager.get_agent(id2).is_some());
    }

    #[test]
    fn test_agent_manager_update_positions() {
        let mut manager = AgentManager::new();
        let id = manager.create_agent(Vec3::ZERO);

        {
            let agent = manager.get_agent_mut(id).unwrap();
            agent.velocity = Vec3::new(1.0, 0.0, 0.0);
        }

        manager.update_positions(1.0);
        let agent = manager.get_agent(id).unwrap();
        assert_eq!(agent.position, Vec3::new(1.0, 0.0, 0.0));
    }

    #[test]
    fn test_agent_goal_seek() {
        let goal = Goal::Seek {
            target: Vec3::new(10.0, 0.0, 0.0),
            stop_distance: 1.0,
        };

        let mut agent = Agent::new(AgentId(0), Vec3::ZERO);
        agent.set_goal(goal);
        assert!(agent.goal.is_some());
    }

    #[test]
    fn test_agent_goal_wander() {
        let goal = Goal::Wander {
            radius: 10.0,
            duration: 5.0,
        };

        let mut agent = Agent::new(AgentId(0), Vec3::ZERO);
        agent.set_goal(goal);
        agent.clear_goal();
        assert!(agent.goal.is_none());
    }

    #[test]
    fn test_perception_update() {
        let mut manager = AgentManager::new();
        let id1 = manager.create_agent(Vec3::ZERO);
        let id2 = manager.create_agent(Vec3::new(25.0, 0.0, 0.0));
        let id3 = manager.create_agent(Vec3::new(100.0, 0.0, 0.0));

        manager.update_perception();

        let agent1 = manager.get_agent(id1).unwrap();
        assert!(agent1.perception.visible_agents.contains(&id2));
        assert!(!agent1.perception.visible_agents.contains(&id3));
    }

    #[test]
    fn test_large_scale_agents() {
        let mut manager = AgentManager::new();

        for i in 0..1000 {
            manager.create_agent(Vec3::new(i as f32, 0.0, 0.0));
        }

        assert_eq!(manager.agent_count(), 1000);
    }

    #[test]
    fn test_agent_state_transitions() {
        let mut agent = Agent::new(AgentId(0), Vec3::ZERO);
        assert_eq!(agent.state, AgentState::Idle);

        agent.state = AgentState::Walking;
        assert_eq!(agent.state, AgentState::Walking);

        agent.state = AgentState::Running;
        assert_eq!(agent.state, AgentState::Running);
    }

    #[test]
    fn test_agent_perception_audible() {
        let mut manager = AgentManager::new();
        let id1 = manager.create_agent(Vec3::ZERO);
        let id2 = manager.create_agent(Vec3::new(75.0, 0.0, 0.0));

        manager.update_perception();

        let agent1 = manager.get_agent(id1).unwrap();
        assert!(agent1.perception.audible_positions.contains_key(&id2));
    }
}
