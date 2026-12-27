use glam::Vec3;
use std::collections::HashMap;

/// Animation state for agents
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnimationState {
    Idle,
    Walk,
    Run,
    Sprint,
    Jump,
    Fall,
    Land,
    Turn,
    Custom(u8),
}

/// Locomotion blend parameters
#[derive(Clone, Debug)]
pub struct LocomotionBlend {
    pub idle_weight: f32,
    pub walk_weight: f32,
    pub run_weight: f32,
    pub sprint_weight: f32,
}

impl LocomotionBlend {
    pub fn new() -> Self {
        Self {
            idle_weight: 1.0,
            walk_weight: 0.0,
            run_weight: 0.0,
            sprint_weight: 0.0,
        }
    }

    /// Update blend based on movement speed
    pub fn update_from_speed(&mut self, speed: f32, max_speed: f32) {
        let speed_ratio = (speed / max_speed.max(0.01)).clamp(0.0, 1.0);

        // Define speed thresholds
        let idle_threshold = 0.1;
        let walk_threshold = 0.3;
        let run_threshold = 0.7;

        if speed_ratio < idle_threshold {
            self.idle_weight = 1.0;
            self.walk_weight = 0.0;
            self.run_weight = 0.0;
            self.sprint_weight = 0.0;
        } else if speed_ratio < walk_threshold {
            let t = (speed_ratio - idle_threshold) / (walk_threshold - idle_threshold);
            self.idle_weight = 1.0 - t;
            self.walk_weight = t;
            self.run_weight = 0.0;
            self.sprint_weight = 0.0;
        } else if speed_ratio < run_threshold {
            let t = (speed_ratio - walk_threshold) / (run_threshold - walk_threshold);
            self.idle_weight = 0.0;
            self.walk_weight = 1.0 - t;
            self.run_weight = t;
            self.sprint_weight = 0.0;
        } else {
            let t = (speed_ratio - run_threshold) / (1.0 - run_threshold);
            self.idle_weight = 0.0;
            self.walk_weight = 0.0;
            self.run_weight = 1.0 - t;
            self.sprint_weight = t;
        }
    }

    pub fn get_dominant_state(&self) -> AnimationState {
        let weights = [
            (self.idle_weight, AnimationState::Idle),
            (self.walk_weight, AnimationState::Walk),
            (self.run_weight, AnimationState::Run),
            (self.sprint_weight, AnimationState::Sprint),
        ];

        weights
            .iter()
            .max_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal))
            .map(|(_, state)| *state)
            .unwrap_or(AnimationState::Idle)
    }

    pub fn normalize(&mut self) {
        let total = self.idle_weight + self.walk_weight + self.run_weight + self.sprint_weight;
        if total > 0.0 {
            self.idle_weight /= total;
            self.walk_weight /= total;
            self.run_weight /= total;
            self.sprint_weight /= total;
        }
    }
}

impl Default for LocomotionBlend {
    fn default() -> Self {
        Self::new()
    }
}

/// Animation clip representation
#[derive(Clone, Debug)]
pub struct AnimationClip {
    pub name: String,
    pub duration: f32,
    pub playback_speed: f32,
    pub current_time: f32,
    pub is_looping: bool,
}

impl AnimationClip {
    pub fn new(name: String, duration: f32, is_looping: bool) -> Self {
        Self {
            name,
            duration,
            playback_speed: 1.0,
            current_time: 0.0,
            is_looping,
        }
    }

    pub fn update(&mut self, delta_time: f32) {
        self.current_time += delta_time * self.playback_speed;

        if self.is_looping {
            if self.current_time >= self.duration {
                self.current_time = self.current_time % self.duration;
            }
        } else {
            self.current_time = self.current_time.min(self.duration);
        }
    }

    pub fn get_progress(&self) -> f32 {
        if self.duration > 0.0 {
            (self.current_time / self.duration).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    pub fn is_finished(&self) -> bool {
        !self.is_looping && self.current_time >= self.duration
    }

    pub fn reset(&mut self) {
        self.current_time = 0.0;
    }
}

/// Animation controller for managing clips and blending
pub struct AnimationController {
    pub current_state: AnimationState,
    pub clips: HashMap<String, AnimationClip>,
    pub active_clips: Vec<String>,
    pub locomotion_blend: LocomotionBlend,
    pub transition_duration: f32,
    pub transition_progress: f32,
    pub is_transitioning: bool,
}

impl AnimationController {
    pub fn new() -> Self {
        Self {
            current_state: AnimationState::Idle,
            clips: HashMap::new(),
            active_clips: Vec::new(),
            locomotion_blend: LocomotionBlend::new(),
            transition_duration: 0.3,
            transition_progress: 0.0,
            is_transitioning: false,
        }
    }

    pub fn add_clip(&mut self, clip: AnimationClip) {
        self.clips.insert(clip.name.clone(), clip);
    }

    pub fn play(&mut self, clip_name: &str) {
        if let Some(clip) = self.clips.get_mut(clip_name) {
            clip.reset();
            self.active_clips.clear();
            self.active_clips.push(clip_name.to_string());
        }
    }

    pub fn blend_clips(&mut self, clip1: &str, clip2: &str, blend_time: f32) {
        self.active_clips.clear();
        self.active_clips.push(clip1.to_string());
        self.active_clips.push(clip2.to_string());
        self.transition_duration = blend_time;
        self.transition_progress = 0.0;
        self.is_transitioning = true;
    }

    pub fn update(&mut self, delta_time: f32) {
        // Update all clips
        for clip_name in &self.active_clips.clone() {
            if let Some(clip) = self.clips.get_mut(clip_name) {
                clip.update(delta_time);
            }
        }

        // Update transition
        if self.is_transitioning {
            self.transition_progress += delta_time / self.transition_duration.max(0.01);
            if self.transition_progress >= 1.0 {
                self.transition_progress = 1.0;
                self.is_transitioning = false;
            }
        }

        // Clean up finished non-looping clips
        self.active_clips.retain(|name| {
            if let Some(clip) = self.clips.get(name) {
                !clip.is_finished()
            } else {
                false
            }
        });
    }

    pub fn set_state(&mut self, state: AnimationState) {
        self.current_state = state;
    }

    pub fn get_blend_weight(&self, index: usize) -> f32 {
        if self.is_transitioning && self.active_clips.len() > 1 {
            match index {
                0 => 1.0 - self.transition_progress,
                1 => self.transition_progress,
                _ => 0.0,
            }
        } else if index == 0 && !self.active_clips.is_empty() {
            1.0
        } else {
            0.0
        }
    }

    pub fn active_clip_count(&self) -> usize {
        self.active_clips.len()
    }
}

impl Default for AnimationController {
    fn default() -> Self {
        Self::new()
    }
}

/// Locomotion system for smooth movement transitions
pub struct LocomotionSystem {
    pub agents: HashMap<u32, AnimationController>,
    pub gravity: Vec3,
    pub ground_check_distance: f32,
}

impl LocomotionSystem {
    pub fn new() -> Self {
        Self {
            agents: HashMap::new(),
            gravity: Vec3::new(0.0, -9.81, 0.0),
            ground_check_distance: 0.5,
        }
    }

    pub fn register_agent(&mut self, agent_id: u32) -> &mut AnimationController {
        let controller = AnimationController::new();
        self.agents.insert(agent_id, controller);
        self.agents.get_mut(&agent_id).unwrap()
    }

    pub fn get_controller(&self, agent_id: u32) -> Option<&AnimationController> {
        self.agents.get(&agent_id)
    }

    pub fn get_controller_mut(&mut self, agent_id: u32) -> Option<&mut AnimationController> {
        self.agents.get_mut(&agent_id)
    }

    pub fn update_agent(
        &mut self,
        agent_id: u32,
        velocity: Vec3,
        max_speed: f32,
        delta_time: f32,
    ) {
        if let Some(controller) = self.agents.get_mut(&agent_id) {
            let speed = velocity.length();
            controller.locomotion_blend.update_from_speed(speed, max_speed);

            controller.update(delta_time);
        }
    }

    pub fn agent_count(&self) -> usize {
        self.agents.len()
    }

    pub fn unregister_agent(&mut self, agent_id: u32) -> Option<AnimationController> {
        self.agents.remove(&agent_id)
    }

    pub fn get_animation_state(&self, agent_id: u32) -> Option<AnimationState> {
        self.agents
            .get(&agent_id)
            .map(|controller| controller.current_state)
    }
}

impl Default for LocomotionSystem {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_locomotion_blend_creation() {
        let blend = LocomotionBlend::new();
        assert_eq!(blend.idle_weight, 1.0);
        assert_eq!(blend.walk_weight, 0.0);
        assert_eq!(blend.run_weight, 0.0);
        assert_eq!(blend.sprint_weight, 0.0);
    }

    #[test]
    fn test_locomotion_blend_idle() {
        let mut blend = LocomotionBlend::new();
        blend.update_from_speed(0.0, 10.0);

        assert_eq!(blend.idle_weight, 1.0);
        assert_eq!(blend.walk_weight, 0.0);
    }

    #[test]
    fn test_locomotion_blend_walk() {
        let mut blend = LocomotionBlend::new();
        blend.update_from_speed(2.0, 10.0);

        assert!(blend.walk_weight > 0.0);
        assert!(blend.idle_weight > 0.0);
    }

    #[test]
    fn test_locomotion_blend_run() {
        let mut blend = LocomotionBlend::new();
        blend.update_from_speed(5.0, 10.0);

        assert!(blend.run_weight > 0.0);
    }

    #[test]
    fn test_locomotion_blend_sprint() {
        let mut blend = LocomotionBlend::new();
        blend.update_from_speed(8.0, 10.0);

        assert!(blend.sprint_weight > 0.0);
    }

    #[test]
    fn test_locomotion_blend_normalize() {
        let mut blend = LocomotionBlend {
            idle_weight: 2.0,
            walk_weight: 2.0,
            run_weight: 2.0,
            sprint_weight: 2.0,
        };

        blend.normalize();
        let total = blend.idle_weight + blend.walk_weight + blend.run_weight + blend.sprint_weight;
        assert!((total - 1.0).abs() < 0.001);
    }

    #[test]
    fn test_locomotion_blend_dominant_state() {
        let blend = LocomotionBlend {
            idle_weight: 0.1,
            walk_weight: 0.9,
            run_weight: 0.0,
            sprint_weight: 0.0,
        };

        assert_eq!(blend.get_dominant_state(), AnimationState::Walk);
    }

    #[test]
    fn test_animation_clip_creation() {
        let clip = AnimationClip::new("walk".to_string(), 1.0, true);
        assert_eq!(clip.name, "walk");
        assert_eq!(clip.duration, 1.0);
        assert!(clip.is_looping);
    }

    #[test]
    fn test_animation_clip_update() {
        let mut clip = AnimationClip::new("walk".to_string(), 1.0, true);
        clip.update(0.5);

        assert_eq!(clip.current_time, 0.5);
    }

    #[test]
    fn test_animation_clip_progress() {
        let mut clip = AnimationClip::new("walk".to_string(), 1.0, false);
        clip.update(0.5);

        assert_eq!(clip.get_progress(), 0.5);
    }

    #[test]
    fn test_animation_clip_looping() {
        let mut clip = AnimationClip::new("walk".to_string(), 1.0, true);
        clip.update(1.5);

        assert!(clip.current_time < 1.0);
    }

    #[test]
    fn test_animation_clip_non_looping() {
        let mut clip = AnimationClip::new("jump".to_string(), 1.0, false);
        clip.update(1.5);

        assert!(clip.is_finished());
    }

    #[test]
    fn test_animation_clip_reset() {
        let mut clip = AnimationClip::new("walk".to_string(), 1.0, true);
        clip.update(0.5);
        clip.reset();

        assert_eq!(clip.current_time, 0.0);
    }

    #[test]
    fn test_animation_controller_creation() {
        let controller = AnimationController::new();
        assert_eq!(controller.current_state, AnimationState::Idle);
        assert!(!controller.is_transitioning);
    }

    #[test]
    fn test_animation_controller_add_clip() {
        let mut controller = AnimationController::new();
        let clip = AnimationClip::new("walk".to_string(), 1.0, true);
        controller.add_clip(clip);

        assert!(controller.clips.contains_key("walk"));
    }

    #[test]
    fn test_animation_controller_play() {
        let mut controller = AnimationController::new();
        let clip = AnimationClip::new("walk".to_string(), 1.0, true);
        controller.add_clip(clip);
        controller.play("walk");

        assert_eq!(controller.active_clips.len(), 1);
        assert!(controller.clips.get("walk").unwrap().current_time == 0.0);
    }

    #[test]
    fn test_animation_controller_update() {
        let mut controller = AnimationController::new();
        let clip = AnimationClip::new("walk".to_string(), 1.0, true);
        controller.add_clip(clip);
        controller.play("walk");

        controller.update(0.5);
        assert_eq!(controller.clips.get("walk").unwrap().current_time, 0.5);
    }

    #[test]
    fn test_animation_controller_blend() {
        let mut controller = AnimationController::new();
        controller.add_clip(AnimationClip::new("walk".to_string(), 1.0, true));
        controller.add_clip(AnimationClip::new("run".to_string(), 1.0, true));

        controller.blend_clips("walk", "run", 0.5);

        assert!(controller.is_transitioning);
        assert_eq!(controller.active_clips.len(), 2);
    }

    #[test]
    fn test_animation_controller_blend_weight() {
        let mut controller = AnimationController::new();
        controller.add_clip(AnimationClip::new("walk".to_string(), 1.0, true));
        controller.add_clip(AnimationClip::new("run".to_string(), 1.0, true));

        controller.blend_clips("walk", "run", 1.0);
        controller.update(0.5);

        let weight0 = controller.get_blend_weight(0);
        let weight1 = controller.get_blend_weight(1);

        assert!(weight0 > 0.0);
        assert!(weight1 > 0.0);
        assert!((weight0 + weight1 - 1.0).abs() < 0.001);
    }

    #[test]
    fn test_locomotion_system_creation() {
        let system = LocomotionSystem::new();
        assert_eq!(system.agent_count(), 0);
    }

    #[test]
    fn test_locomotion_system_register_agent() {
        let mut system = LocomotionSystem::new();
        system.register_agent(1);

        assert_eq!(system.agent_count(), 1);
        assert!(system.get_controller(1).is_some());
    }

    #[test]
    fn test_locomotion_system_multiple_agents() {
        let mut system = LocomotionSystem::new();
        for i in 0..1000 {
            system.register_agent(i);
        }

        assert_eq!(system.agent_count(), 1000);
    }

    #[test]
    fn test_locomotion_system_unregister_agent() {
        let mut system = LocomotionSystem::new();
        system.register_agent(1);

        let removed = system.unregister_agent(1);
        assert!(removed.is_some());
        assert_eq!(system.agent_count(), 0);
    }

    #[test]
    fn test_locomotion_system_update_agent() {
        let mut system = LocomotionSystem::new();
        system.register_agent(1);

        let velocity = Vec3::new(2.0, 0.0, 0.0);
        system.update_agent(1, velocity, 10.0, 0.016);

        let controller = system.get_controller(1).unwrap();
        assert!(controller.locomotion_blend.walk_weight > 0.0);
    }

    #[test]
    fn test_animation_clip_playback_speed() {
        let mut clip = AnimationClip::new("walk".to_string(), 1.0, true);
        clip.playback_speed = 2.0;
        clip.update(0.5);

        assert_eq!(clip.current_time, 1.0);
    }

    #[test]
    fn test_animation_controller_set_state() {
        let mut controller = AnimationController::new();
        controller.set_state(AnimationState::Run);

        assert_eq!(controller.current_state, AnimationState::Run);
    }

    #[test]
    fn test_animation_controller_active_clip_count() {
        let mut controller = AnimationController::new();
        controller.add_clip(AnimationClip::new("walk".to_string(), 1.0, true));
        controller.play("walk");

        assert_eq!(controller.active_clip_count(), 1);
    }
}
