//! Behavior tree system for crowd decision-making.

use crate::Agent;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BehaviorResult {
    Success,
    Running,
    Failure,
}

pub struct BehaviorContext<'a> {
    pub agent: &'a mut Agent,
    pub time: f32,
    pub dt: f32,
}

pub trait BehaviorNode: Send + Sync {
    fn tick(&mut self, context: &BehaviorContext) -> BehaviorResult;
    fn reset(&mut self) {}
    fn name(&self) -> &str {
        "Behavior"
    }
}

#[derive(Clone, Debug)]
pub struct Selector {
    pub children: Vec<Box<dyn BehaviorNode>>,
    pub current_child: usize,
}

#[derive(Clone, Debug)]
pub struct Sequence {
    pub children: Vec<Box<dyn BehaviorNode>>,
    pub current_child: usize,
}

#[derive(Clone, Debug)]
pub struct Behavior {
    pub name: String,
    pub behavior_type: BehaviorType,
    pub running_time: f32,
}

#[derive(Clone, Debug)]
pub enum BehaviorType {
    MoveToTarget { speed: f32 },
    Wait { duration: f32 },
    HasTarget,
    ReachedTarget { epsilon: f32 },
    Custom(String),
}

#[derive(Clone, Debug)]
pub struct BehaviorTree {
    pub root: Box<dyn BehaviorNode>,
    pub name: String,
}

impl BehaviorTree {
    pub fn new(name: impl Into<String>, root: Box<dyn BehaviorNode>) -> Self {
        Self { root, name: name.into() }
    }

    pub fn tick(&mut self, agent: &mut Agent, time: f32, dt: f32) -> BehaviorResult {
        let context = BehaviorContext { agent, time, dt };
        self.root.tick(&context)
    }

    pub fn reset(&mut self) {
        self.root.reset();
    }
}

#[derive(Clone, Debug)]
pub struct IdleBehavior;

impl BehaviorNode for IdleBehavior {
    fn tick(&mut self, _context: &BehaviorContext) -> BehaviorResult {
        BehaviorResult::Success
    }

    fn name(&self) -> &str {
        "Idle"
    }
}
