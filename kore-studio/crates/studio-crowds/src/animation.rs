//! Animation blending and locomotion cycle system.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LocomotionState {
    Idle,
    IdleFidget,
    Walk,
    Run,
    Sprint,
    Custom(String),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AnimationClip {
    pub name: String,
    pub duration: f32,
    pub loop_enabled: bool,
    pub speed_multiplier: f32,
}

#[derive(Clone, Debug)]
pub struct AnimationBlend {
    pub from_state: LocomotionState,
    pub to_state: LocomotionState,
    pub blend_factor: f32,
    pub blend_duration: f32,
    pub elapsed_time: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LocomotionCycle {
    pub creature_type: String,
    pub idle_clip: AnimationClip,
    pub idle_fidget_clips: Vec<AnimationClip>,
    pub walk_clip: AnimationClip,
    pub run_clip: AnimationClip,
    pub sprint_clip: Option<AnimationClip>,
}

#[derive(Clone, Debug)]
pub struct AnimationManager {
    pub current_state: LocomotionState,
    pub current_blend: Option<AnimationBlend>,
    pub locomotion_cycles: HashMap<String, LocomotionCycle>,
    pub current_time: f32,
}

impl AnimationClip {
    pub fn new(name: impl Into<String>, duration: f32) -> Self {
        Self { name: name.into(), duration, loop_enabled: false, speed_multiplier: 1.0 }
    }

    pub fn looping(mut self) -> Self {
        self.loop_enabled = true;
        self
    }
}

impl LocomotionCycle {
    pub fn new(creature_type: impl Into<String>) -> Self {
        Self {
            creature_type: creature_type.into(),
            idle_clip: AnimationClip::new("idle", 2.0).looping(),
            idle_fidget_clips: vec![AnimationClip::new("idle_fidget", 1.5).looping()],
            walk_clip: AnimationClip::new("walk", 1.0).looping(),
            run_clip: AnimationClip::new("run", 0.6).looping(),
            sprint_clip: Some(AnimationClip::new("sprint", 0.4).looping()),
        }
    }
}

impl AnimationManager {
    pub fn new() -> Self {
        let mut manager = Self {
            current_state: LocomotionState::Idle,
            current_blend: None,
            locomotion_cycles: HashMap::new(),
            current_time: 0.0,
        };
        manager.locomotion_cycles.insert("default".to_string(), LocomotionCycle::new("default"));
        manager
    }

    pub fn register_cycle(&mut self, cycle: LocomotionCycle) {
        self.locomotion_cycles.insert(cycle.creature_type.clone(), cycle);
    }

    pub fn transition_to(&mut self, new_state: LocomotionState, duration: f32) {
        if new_state == self.current_state {
            return;
        }
        self.current_blend = Some(AnimationBlend {
            from_state: self.current_state.clone(),
            to_state: new_state.clone(),
            blend_factor: 0.0,
            blend_duration: duration,
            elapsed_time: 0.0,
        });
    }

    pub fn update(&mut self, dt: f32) {
        self.current_time += dt;
        if let Some(blend) = &mut self.current_blend {
            blend.elapsed_time += dt;
            blend.blend_factor = (blend.elapsed_time / blend.blend_duration).min(1.0);
            if blend.elapsed_time >= blend.blend_duration {
                self.current_state = blend.to_state.clone();
                self.current_blend = None;
            }
        }
    }

    pub fn blend_factor(&self) -> f32 {
        self.current_blend.as_ref().map(|b| b.blend_factor).unwrap_or(0.0)
    }

    pub fn is_blending(&self) -> bool {
        self.current_blend.is_some()
    }
}

impl Default for AnimationManager {
    fn default() -> Self {
        Self::new()
    }
}

impl Clone for LocomotionState {
    fn clone(&self) -> Self {
        match self {
            LocomotionState::Idle => LocomotionState::Idle,
            LocomotionState::IdleFidget => LocomotionState::IdleFidget,
            LocomotionState::Walk => LocomotionState::Walk,
            LocomotionState::Run => LocomotionState::Run,
            LocomotionState::Sprint => LocomotionState::Sprint,
            LocomotionState::Custom(s) => LocomotionState::Custom(s.clone()),
        }
    }
}
