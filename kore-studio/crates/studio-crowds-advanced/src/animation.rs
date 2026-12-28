use glam::Vec3;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnimationState { Idle, Walk, Run, Sprint, Jump, Fall, Land, Turn, Custom(u8) }

#[derive(Clone, Debug)]
pub struct LocomotionBlend { pub idle_weight: f32, pub walk_weight: f32, pub run_weight: f32, pub sprint_weight: f32 }

impl LocomotionBlend {
    pub fn new() -> Self { Self { idle_weight: 1.0, walk_weight: 0.0, run_weight: 0.0, sprint_weight: 0.0 } }
    pub fn update_from_speed(&mut self, speed: f32, max_speed: f32) {
        let ratio = (speed / max_speed.max(0.01)).clamp(0.0, 1.0);
        if ratio < 0.1 { self.idle_weight = 1.0; self.walk_weight = 0.0; self.run_weight = 0.0; self.sprint_weight = 0.0; }
        else if ratio < 0.3 { let t = (ratio - 0.1) / 0.2; self.idle_weight = 1.0 - t; self.walk_weight = t; }
        else if ratio < 0.7 { let t = (ratio - 0.3) / 0.4; self.walk_weight = 1.0 - t; self.run_weight = t; }
        else { let t = (ratio - 0.7) / 0.3; self.run_weight = 1.0 - t; self.sprint_weight = t; }
    }
    pub fn get_dominant_state(&self) -> AnimationState {
        let weights = [(self.idle_weight, AnimationState::Idle), (self.walk_weight, AnimationState::Walk), (self.run_weight, AnimationState::Run), (self.sprint_weight, AnimationState::Sprint)];
        weights.iter().max_by(|a, b| a.0.partial_cmp(&b.0).unwrap()).map(|(_, s)| *s).unwrap_or(AnimationState::Idle)
    }
}
impl Default for LocomotionBlend { fn default() -> Self { Self::new() } }

#[derive(Clone, Debug)]
pub struct AnimationClip { pub name: String, pub duration: f32, pub playback_speed: f32, pub current_time: f32, pub is_looping: bool }
impl AnimationClip {
    pub fn new(name: String, duration: f32, is_looping: bool) -> Self { Self { name, duration, playback_speed: 1.0, current_time: 0.0, is_looping } }
    pub fn update(&mut self, delta_time: f32) {
        self.current_time += delta_time * self.playback_speed;
        if self.is_looping && self.current_time >= self.duration { self.current_time %= self.duration; }
    }
    pub fn get_progress(&self) -> f32 { (self.current_time / self.duration.max(0.01)).clamp(0.0, 1.0) }
    pub fn is_finished(&self) -> bool { !self.is_looping && self.current_time >= self.duration }
    pub fn reset(&mut self) { self.current_time = 0.0; }
}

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
        Self { current_state: AnimationState::Idle, clips: HashMap::new(), active_clips: Vec::new(), locomotion_blend: LocomotionBlend::new(), transition_duration: 0.3, transition_progress: 0.0, is_transitioning: false }
    }
    pub fn add_clip(&mut self, clip: AnimationClip) { self.clips.insert(clip.name.clone(), clip); }
    pub fn play(&mut self, clip_name: &str) {
        if let Some(clip) = self.clips.get_mut(clip_name) { clip.reset(); self.active_clips.clear(); self.active_clips.push(clip_name.to_string()); }
    }
    pub fn update(&mut self, delta_time: f32) {
        for clip_name in &self.active_clips.clone() { if let Some(clip) = self.clips.get_mut(clip_name) { clip.update(delta_time); } }
    }
    pub fn set_state(&mut self, state: AnimationState) { self.current_state = state; }
    pub fn active_clip_count(&self) -> usize { self.active_clips.len() }
}
impl Default for AnimationController { fn default() -> Self { Self::new() } }

pub struct LocomotionSystem { pub agents: HashMap<u32, AnimationController> }
impl LocomotionSystem {
    pub fn new() -> Self { Self { agents: HashMap::new() } }
    pub fn register_agent(&mut self, agent_id: u32) -> &mut AnimationController { self.agents.insert(agent_id, AnimationController::new()); self.agents.get_mut(&agent_id).unwrap() }
    pub fn agent_count(&self) -> usize { self.agents.len() }
}
impl Default for LocomotionSystem { fn default() -> Self { Self::new() } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_blend() { let blend = LocomotionBlend::new(); assert_eq!(blend.idle_weight, 1.0); }
    #[test]
    fn test_clip() { let clip = AnimationClip::new("walk".to_string(), 1.0, true); assert_eq!(clip.name, "walk"); }
    #[test]
    fn test_1000_agents() { let mut sys = LocomotionSystem::new(); for i in 0..1000 { sys.register_agent(i); } assert_eq!(sys.agent_count(), 1000); }
}
