//! Studio Crowds Advanced - Production-grade crowd simulation system
//!
//! This crate provides comprehensive crowd simulation systems for large-scale agent management,
//! supporting 1000+ agents with advanced behaviors, steering, formations, and animation blending.
//!
//! # Features
//!
//! - **Agent Management**: Handle up to 1000+ agents with efficient state tracking
//! - **Behavior Trees**: Decision-making system with selectors, sequences, and parallel nodes
//! - **Steering Behaviors**: Seek, flee, pursuit, evade, wander, obstacle avoidance, and more
//! - **Formations**: Multiple formation types (line, circle, column, wedge, diamond, box)
//! - **Locomotion Blending**: Smooth animation transitions based on movement speed
//!
//! # Quick Start
//!
//! ```ignore
//! use studio_crowds_advanced::*;
//!
//! let mut manager = AgentManager::new();
//! let agent_id = manager.create_agent(Vec3::ZERO);
//! ```

pub mod agents;
pub mod animation;
pub mod behavior_trees;
pub mod formations;
pub mod steering;

// Re-export commonly used types
pub use agents::{Agent, AgentId, AgentManager, AgentState, Goal, Perception};
pub use animation::{
    AnimationClip, AnimationController, AnimationState, LocomotionBlend, LocomotionSystem,
};
pub use behavior_trees::{
    Blackboard, BTreeNode, BTreeStatus, BehaviorTree, Condition, Parallel, Selector, Sequence,
    Wait,
};
pub use formations::{
    Formation, FormationManager, FormationSlot, FormationType, GroupBehavior,
};
pub use steering::{
    alignment, arrive, cohesion, evade, flee, pursuit, seek, separation, ObstacleAvoidance,
    SteeringForce, SteeringMixer, WanderBehavior,
};

#[cfg(test)]
mod integration_tests {
    use super::*;
    use glam::Vec3;

    #[test]
    fn test_basic_agent_and_behavior_tree() {
        let mut manager = AgentManager::new();
        let id = manager.create_agent(Vec3::ZERO);

        let mut tree = BehaviorTree::new();
        tree.set_root(Box::new(Wait::new(0.1)));

        let status = tree.tick();
        assert!(status != BTreeStatus::Failure);
    }

    #[test]
    fn test_steering_and_agent_integration() {
        let agent = Agent::new(AgentId(0), Vec3::ZERO).with_speed(5.0);
        let target = Vec3::new(10.0, 0.0, 0.0);

        let steering = seek(agent.position, target, agent.max_speed);
        assert!(steering.magnitude > 0.0);
    }

    #[test]
    fn test_formation_with_agents() {
        let mut formation = Formation::create_line_formation(2.0, 5);
        for i in 0..5 {
            assert!(formation.add_member(i));
        }

        assert!(formation.is_full());
        assert_eq!(formation.member_count(), 5);
    }

    #[test]
    fn test_animation_blending() {
        let mut controller = AnimationController::new();
        controller.add_clip(AnimationClip::new("walk".to_string(), 1.0, true));
        controller.add_clip(AnimationClip::new("run".to_string(), 1.0, true));

        controller.blend_clips("walk", "run", 0.5);
        assert!(controller.is_transitioning);

        for _ in 0..10 {
            controller.update(0.1);
        }
    }

    #[test]
    fn test_large_scale_agent_management() {
        let mut manager = AgentManager::new();
        const AGENT_COUNT: usize = 1000;

        // Create agents
        for i in 0..AGENT_COUNT {
            let x = (i % 32) as f32 * 2.0;
            let z = (i / 32) as f32 * 2.0;
            manager.create_agent(Vec3::new(x, 0.0, z));
        }

        assert_eq!(manager.agent_count(), AGENT_COUNT);

        // Update positions
        manager.update_positions(0.016);
        assert_eq!(manager.agent_count(), AGENT_COUNT);

        // Update perception
        manager.update_perception();
        assert_eq!(manager.agent_count(), AGENT_COUNT);
    }

    #[test]
    fn test_behavior_tree_with_blackboard() {
        let mut tree = BehaviorTree::new();

        {
            let blackboard = tree.get_blackboard_mut();
            blackboard.set_bool("ready".to_string(), true);
            blackboard.set_float("energy".to_string(), 100.0);
        }

        assert!(tree.get_blackboard().get_bool("ready").is_some());
        assert_eq!(tree.get_blackboard().get_float("energy"), Some(100.0));
    }

    #[test]
    fn test_steering_mixer_with_multiple_behaviors() {
        let mut mixer = SteeringMixer::new();
        mixer.add_behavior("seek".to_string(), 1.0);
        mixer.add_behavior("separate".to_string(), 0.5);
        mixer.add_behavior("align".to_string(), 0.3);

        let forces = vec![
            seek(Vec3::ZERO, Vec3::new(10.0, 0.0, 0.0), 5.0),
            separation(Vec3::ZERO, &[(Vec3::new(1.0, 0.0, 0.0), 0.0)], 5.0, 5.0),
            alignment(
                &[(Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0))],
                5.0,
            ),
        ];

        let blended = mixer.blend(&forces);
        assert!(blended.magnitude >= 0.0);
    }

    #[test]
    fn test_locomotion_system_with_animations() {
        let mut system = LocomotionSystem::new();

        for i in 0..100 {
            system.register_agent(i);
        }

        for i in 0..100 {
            let velocity = Vec3::new((i as f32).sin(), 0.0, (i as f32).cos()) * 3.0;
            system.update_agent(i, velocity, 10.0, 0.016);
        }

        assert_eq!(system.agent_count(), 100);
    }

    #[test]
    fn test_formation_manager_multiple_types() {
        let mut manager = FormationManager::new();

        let line_id = manager.create_formation(FormationType::Line, 2.0, 10);
        let circle_id = manager.create_formation(FormationType::Circle, 10.0, 8);
        let box_id = manager.create_formation(FormationType::Box, 2.0, 25);

        assert_eq!(manager.formation_count(), 3);

        if let Some(line) = manager.get_formation_mut(line_id) {
            for i in 0..5 {
                line.add_member(i);
            }
        }

        if let Some(circle) = manager.get_formation_mut(circle_id) {
            for i in 0..8 {
                circle.add_member(i + 100);
            }
        }

        assert_eq!(manager.get_formation(line_id).unwrap().member_count(), 5);
        assert_eq!(manager.get_formation(circle_id).unwrap().member_count(), 8);
    }

    #[test]
    fn test_complete_crowd_simulation_pipeline() {
        // Setup
        let mut agent_manager = AgentManager::new();
        let mut formation_manager = FormationManager::new();
        let mut locomotion_system = LocomotionSystem::new();

        // Create agents
        const AGENT_COUNT: usize = 100;
        let mut agent_ids = Vec::new();

        for i in 0..AGENT_COUNT {
            let x = (i % 10) as f32 * 2.0;
            let z = (i / 10) as f32 * 2.0;
            let id = agent_manager.create_agent(Vec3::new(x, 0.0, z));
            agent_ids.push(id);
            locomotion_system.register_agent(id.0);
        }

        // Create formation
        let formation_id = formation_manager.create_formation(FormationType::Box, 2.0, 100);

        // Add agents to formation
        if let Some(formation) = formation_manager.get_formation_mut(formation_id) {
            for (i, agent_id) in agent_ids.iter().enumerate() {
                if i < formation.capacity() {
                    formation.add_member(agent_id.0);
                }
            }
        }

        // Simulate a few frames
        for _ in 0..10 {
            // Update agent positions
            for agent_id in &agent_ids {
                if let Some(agent) = agent_manager.get_agent_mut(*agent_id) {
                    agent.velocity = Vec3::new(1.0, 0.0, 0.0);
                }
            }

            agent_manager.update_positions(0.016);
            agent_manager.update_perception();

            // Update animation
            for agent_id in &agent_ids {
                if let Some(agent) = agent_manager.get_agent(*agent_id) {
                    locomotion_system.update_agent(agent_id.0, agent.velocity, 5.0, 0.016);
                }
            }
        }

        // Verify state
        assert_eq!(agent_manager.agent_count(), AGENT_COUNT);
        assert_eq!(locomotion_system.agent_count(), AGENT_COUNT);
        assert_eq!(
            formation_manager.get_formation(formation_id).unwrap().member_count(),
            AGENT_COUNT
        );
    }

    #[test]
    fn test_steering_behaviors_library() {
        let agent_pos = Vec3::ZERO;
        let max_speed = 5.0;

        // Test seek
        let seek_force = seek(agent_pos, Vec3::new(10.0, 0.0, 0.0), max_speed);
        assert!(seek_force.magnitude > 0.0);

        // Test flee
        let flee_force = flee(agent_pos, Vec3::new(10.0, 0.0, 0.0), max_speed);
        assert!(flee_force.magnitude > 0.0);

        // Test arrive
        let arrive_force = arrive(agent_pos, Vec3::new(100.0, 0.0, 0.0), max_speed, 10.0);
        assert!(arrive_force.magnitude > 0.0);

        // Test separation
        let neighbors = vec![(Vec3::new(1.0, 0.0, 0.0), 0.0)];
        let sep_force = separation(agent_pos, &neighbors, 5.0, max_speed);
        assert!(sep_force.magnitude >= 0.0);

        // Test alignment
        let neighbors = vec![(Vec3::new(1.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0))];
        let align_force = alignment(&neighbors, max_speed);
        assert!(align_force.magnitude >= 0.0);

        // Test cohesion
        let cohesion_force = cohesion(agent_pos, &neighbors, max_speed);
        assert!(cohesion_force.magnitude >= 0.0);
    }

    #[test]
    fn test_behavior_tree_decision_making() {
        let mut selector = Selector::new()
            .add_child(Box::new(Condition::new("attack".to_string(), true)))
            .add_child(Box::new(Condition::new("flee".to_string(), true)));

        let mut blackboard = Blackboard::new();
        blackboard.set_bool("attack".to_string(), false);
        blackboard.set_bool("flee".to_string(), true);

        assert_eq!(selector.execute(&mut blackboard), BTreeStatus::Success);
    }
}
