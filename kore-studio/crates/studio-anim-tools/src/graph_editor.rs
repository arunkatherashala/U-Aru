//! Animation graph editor: Node-based state machine for animations.
//!
//! Features:
//! - Node-based animation state machine
//! - Transition rules and conditions
//! - Blend trees for locomotion
//! - Animation parameter system
//! - Deterministic animation evaluation

use std::collections::{HashMap, VecDeque};
use glam::{Vec3, Quat};

/// Animation parameter types
#[derive(Clone, Debug, PartialEq)]
pub enum ParamValue {
    Float(f32),
    Int(i32),
    Bool(bool),
}

/// Animation state node
#[derive(Clone, Debug)]
pub struct AnimState {
    pub id: usize,
    pub name: String,
    pub clip_duration: f32,
    pub speed_multiplier: f32,
}

/// Transition condition
#[derive(Clone, Debug)]
pub struct TransitionCondition {
    pub param_name: String,
    pub op: ComparisonOp,
    pub value: ParamValue,
}

/// Comparison operators for transitions
#[derive(Clone, Debug, PartialEq)]
pub enum ComparisonOp {
    Equals,
    NotEquals,
    Greater,
    Less,
    GreaterEqual,
    LessEqual,
}

impl ComparisonOp {
    fn compare(&self, left: &ParamValue, right: &ParamValue) -> bool {
        match (left, right) {
            (ParamValue::Float(a), ParamValue::Float(b)) => match self {
                ComparisonOp::Equals => (a - b).abs() < 1e-6,
                ComparisonOp::NotEquals => (a - b).abs() >= 1e-6,
                ComparisonOp::Greater => a > b,
                ComparisonOp::Less => a < b,
                ComparisonOp::GreaterEqual => a >= b,
                ComparisonOp::LessEqual => a <= b,
            },
            (ParamValue::Int(a), ParamValue::Int(b)) => match self {
                ComparisonOp::Equals => a == b,
                ComparisonOp::NotEquals => a != b,
                ComparisonOp::Greater => a > b,
                ComparisonOp::Less => a < b,
                ComparisonOp::GreaterEqual => a >= b,
                ComparisonOp::LessEqual => a <= b,
            },
            (ParamValue::Bool(a), ParamValue::Bool(b)) => match self {
                ComparisonOp::Equals => a == b,
                ComparisonOp::NotEquals => a != b,
                _ => false,
            },
            _ => false,
        }
    }
}

/// Animation state transition
#[derive(Clone, Debug)]
pub struct StateTransition {
    pub from: usize,
    pub to: usize,
    pub conditions: Vec<TransitionCondition>,
    pub duration: f32,
}

/// Blend tree node for smooth locomotion blending
#[derive(Clone, Debug)]
pub struct BlendTreeNode {
    pub id: usize,
    pub blend_param: String,
    pub clips: Vec<(f32, usize)>, // (blend value, state_id)
}

impl BlendTreeNode {
    fn get_blended_state(&self, param_val: f32) -> Option<(usize, usize, f32)> {
        if self.clips.is_empty() {
            return None;
        }

        let mut sorted = self.clips.clone();
        sorted.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));

        if param_val <= sorted[0].0 {
            return Some((sorted[0].1, sorted[0].1, 0.0));
        }

        for i in 0..sorted.len() - 1 {
            if param_val >= sorted[i].0 && param_val <= sorted[i + 1].0 {
                let range = sorted[i + 1].0 - sorted[i].0;
                let blend = if range > 1e-6 {
                    (param_val - sorted[i].0) / range
                } else {
                    0.0
                };
                return Some((sorted[i].1, sorted[i + 1].1, blend));
            }
        }

        Some((sorted[sorted.len() - 1].1, sorted[sorted.len() - 1].1, 0.0))
    }
}

/// Animation graph state machine
pub struct AnimGraph {
    states: HashMap<usize, AnimState>,
    transitions: Vec<StateTransition>,
    blend_trees: HashMap<usize, BlendTreeNode>,
    parameters: HashMap<String, ParamValue>,
    current_state: usize,
    state_time: f32,
    next_state_id: usize,
}

impl AnimGraph {
    pub fn new() -> Self {
        AnimGraph {
            states: HashMap::new(),
            transitions: Vec::new(),
            blend_trees: HashMap::new(),
            parameters: HashMap::new(),
            current_state: 0,
            state_time: 0.0,
            next_state_id: 1,
        }
    }

    pub fn add_state(&mut self, name: String, clip_duration: f32) -> usize {
        let id = self.next_state_id;
        self.next_state_id += 1;
        self.states.insert(id, AnimState {
            id,
            name,
            clip_duration,
            speed_multiplier: 1.0,
        });
        id
    }

    pub fn set_parameter(&mut self, name: String, value: ParamValue) {
        self.parameters.insert(name, value);
    }

    pub fn get_parameter(&self, name: &str) -> Option<ParamValue> {
        self.parameters.get(name).cloned()
    }

    pub fn add_transition(&mut self, from: usize, to: usize, conditions: Vec<TransitionCondition>, duration: f32) {
        self.transitions.push(StateTransition {
            from,
            to,
            conditions,
            duration,
        });
    }

    pub fn add_blend_tree(&mut self, blend_param: String, clips: Vec<(f32, usize)>) -> usize {
        let id = self.next_state_id;
        self.next_state_id += 1;
        self.blend_trees.insert(id, BlendTreeNode {
            id,
            blend_param,
            clips,
        });
        id
    }

    pub fn update(&mut self, delta_time: f32) {
        self.state_time += delta_time;

        // Check transitions
        for transition in self.transitions.clone() {
            if transition.from != self.current_state {
                continue;
            }

            let all_conditions_met = transition.conditions.iter().all(|cond| {
                if let Some(param_val) = self.parameters.get(&cond.param_name) {
                    cond.op.compare(param_val, &cond.value)
                } else {
                    false
                }
            });

            if all_conditions_met {
                self.current_state = transition.to;
                self.state_time = 0.0;
                break;
            }
        }
    }

    pub fn get_current_state(&self) -> usize {
        self.current_state
    }

    pub fn get_state_time(&self) -> f32 {
        self.state_time
    }

    pub fn set_current_state(&mut self, state_id: usize) {
        if self.states.contains_key(&state_id) {
            self.current_state = state_id;
            self.state_time = 0.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create_anim_graph() {
        let graph = AnimGraph::new();
        assert_eq!(graph.get_current_state(), 0);
    }

    #[test]
    fn test_add_state() {
        let mut graph = AnimGraph::new();
        let state_id = graph.add_state("idle".to_string(), 1.5);
        assert_eq!(state_id, 1);
    }

    #[test]
    fn test_add_multiple_states() {
        let mut graph = AnimGraph::new();
        let idle = graph.add_state("idle".to_string(), 1.5);
        let walk = graph.add_state("walk".to_string(), 0.8);
        let run = graph.add_state("run".to_string(), 0.5);
        assert_eq!(idle, 1);
        assert_eq!(walk, 2);
        assert_eq!(run, 3);
    }

    #[test]
    fn test_set_get_parameter() {
        let mut graph = AnimGraph::new();
        graph.set_parameter("speed".to_string(), ParamValue::Float(1.5));
        let val = graph.get_parameter("speed");
        assert_eq!(val, Some(ParamValue::Float(1.5)));
    }

    #[test]
    fn test_set_bool_parameter() {
        let mut graph = AnimGraph::new();
        graph.set_parameter("is_jumping".to_string(), ParamValue::Bool(true));
        let val = graph.get_parameter("is_jumping");
        assert_eq!(val, Some(ParamValue::Bool(true)));
    }

    #[test]
    fn test_set_int_parameter() {
        let mut graph = AnimGraph::new();
        graph.set_parameter("combo_count".to_string(), ParamValue::Int(5));
        let val = graph.get_parameter("combo_count");
        assert_eq!(val, Some(ParamValue::Int(5)));
    }

    #[test]
    fn test_state_transition_condition() {
        let cond = TransitionCondition {
            param_name: "speed".to_string(),
            op: ComparisonOp::Greater,
            value: ParamValue::Float(0.5),
        };

        let param = ParamValue::Float(1.0);
        assert!(cond.op.compare(&param, &cond.value));
    }

    #[test]
    fn test_state_transition_equals() {
        let cond = TransitionCondition {
            param_name: "state".to_string(),
            op: ComparisonOp::Equals,
            value: ParamValue::Int(1),
        };

        let param1 = ParamValue::Int(1);
        let param2 = ParamValue::Int(2);
        assert!(cond.op.compare(&param1, &cond.value));
        assert!(!cond.op.compare(&param2, &cond.value));
    }

    #[test]
    fn test_add_transition() {
        let mut graph = AnimGraph::new();
        let idle = graph.add_state("idle".to_string(), 1.5);
        let walk = graph.add_state("walk".to_string(), 0.8);

        graph.add_transition(idle, walk, vec![
            TransitionCondition {
                param_name: "speed".to_string(),
                op: ComparisonOp::Greater,
                value: ParamValue::Float(0.1),
            }
        ], 0.2);

        assert_eq!(graph.transitions.len(), 1);
    }

    #[test]
    fn test_transition_evaluation() {
        let mut graph = AnimGraph::new();
        let idle = graph.add_state("idle".to_string(), 1.5);
        let walk = graph.add_state("walk".to_string(), 0.8);

        graph.set_current_state(idle);
        graph.add_transition(idle, walk, vec![
            TransitionCondition {
                param_name: "speed".to_string(),
                op: ComparisonOp::Greater,
                value: ParamValue::Float(0.1),
            }
        ], 0.2);

        graph.set_parameter("speed".to_string(), ParamValue::Float(0.5));
        graph.update(0.016);

        assert_eq!(graph.get_current_state(), walk);
    }

    #[test]
    fn test_no_transition_when_condition_false() {
        let mut graph = AnimGraph::new();
        let idle = graph.add_state("idle".to_string(), 1.5);
        let walk = graph.add_state("walk".to_string(), 0.8);

        graph.set_current_state(idle);
        graph.add_transition(idle, walk, vec![
            TransitionCondition {
                param_name: "speed".to_string(),
                op: ComparisonOp::Greater,
                value: ParamValue::Float(0.1),
            }
        ], 0.2);

        graph.set_parameter("speed".to_string(), ParamValue::Float(0.0));
        graph.update(0.016);

        assert_eq!(graph.get_current_state(), idle);
    }

    #[test]
    fn test_state_time_accumulation() {
        let mut graph = AnimGraph::new();
        let idle = graph.add_state("idle".to_string(), 1.5);
        graph.set_current_state(idle);

        graph.update(0.016);
        assert!((graph.get_state_time() - 0.016).abs() < 1e-6);

        graph.update(0.016);
        assert!((graph.get_state_time() - 0.032).abs() < 1e-6);
    }

    #[test]
    fn test_state_time_reset_on_transition() {
        let mut graph = AnimGraph::new();
        let idle = graph.add_state("idle".to_string(), 1.5);
        let walk = graph.add_state("walk".to_string(), 0.8);

        graph.set_current_state(idle);
        graph.update(0.1);

        graph.set_current_state(walk);
        assert_eq!(graph.get_state_time(), 0.0);
    }

    #[test]
    fn test_blend_tree_interpolation() {
        let mut blend_tree = BlendTreeNode {
            id: 1,
            blend_param: "speed".to_string(),
            clips: vec![(0.0, 1), (0.5, 2), (1.0, 3)],
        };

        // Test at exact values
        let (s1, s2, blend) = blend_tree.get_blended_state(0.0).unwrap();
        assert_eq!(s1, 1);
        assert_eq!(blend, 0.0);

        // Test midpoint
        let (s1, s2, blend) = blend_tree.get_blended_state(0.25).unwrap();
        assert_eq!(s1, 1);
        assert_eq!(s2, 2);
        assert!((blend - 0.5).abs() < 1e-6);
    }

    #[test]
    fn test_blend_tree_clamp_low() {
        let blend_tree = BlendTreeNode {
            id: 1,
            blend_param: "speed".to_string(),
            clips: vec![(0.5, 1), (1.0, 2)],
        };

        let (s1, s2, _blend) = blend_tree.get_blended_state(0.0).unwrap();
        assert_eq!(s1, 1); // Should clamp to lowest
    }

    #[test]
    fn test_blend_tree_clamp_high() {
        let blend_tree = BlendTreeNode {
            id: 1,
            blend_param: "speed".to_string(),
            clips: vec![(0.0, 1), (0.5, 2)],
        };

        let (s1, _s2, _blend) = blend_tree.get_blended_state(2.0).unwrap();
        assert_eq!(s1, 2); // Should clamp to highest
    }

    #[test]
    fn test_add_blend_tree() {
        let mut graph = AnimGraph::new();
        let _state1 = graph.add_state("idle".to_string(), 1.5);
        let _state2 = graph.add_state("walk".to_string(), 0.8);

        let blend_id = graph.add_blend_tree(
            "speed".to_string(),
            vec![(0.0, 1), (1.0, 2)]
        );

        assert!(graph.blend_trees.contains_key(&blend_id));
    }

    #[test]
    fn test_multiple_transition_conditions() {
        let mut graph = AnimGraph::new();
        let idle = graph.add_state("idle".to_string(), 1.5);
        let run = graph.add_state("run".to_string(), 0.5);

        graph.set_current_state(idle);
        graph.add_transition(idle, run, vec![
            TransitionCondition {
                param_name: "speed".to_string(),
                op: ComparisonOp::Greater,
                value: ParamValue::Float(0.5),
            },
            TransitionCondition {
                param_name: "is_grounded".to_string(),
                op: ComparisonOp::Equals,
                value: ParamValue::Bool(true),
            }
        ], 0.1);

        graph.set_parameter("speed".to_string(), ParamValue::Float(0.8));
        graph.set_parameter("is_grounded".to_string(), ParamValue::Bool(true));
        graph.update(0.016);

        assert_eq!(graph.get_current_state(), run);
    }

    #[test]
    fn test_multiple_conditions_one_fails() {
        let mut graph = AnimGraph::new();
        let idle = graph.add_state("idle".to_string(), 1.5);
        let run = graph.add_state("run".to_string(), 0.5);

        graph.set_current_state(idle);
        graph.add_transition(idle, run, vec![
            TransitionCondition {
                param_name: "speed".to_string(),
                op: ComparisonOp::Greater,
                value: ParamValue::Float(0.5),
            },
            TransitionCondition {
                param_name: "is_grounded".to_string(),
                op: ComparisonOp::Equals,
                value: ParamValue::Bool(true),
            }
        ], 0.1);

        graph.set_parameter("speed".to_string(), ParamValue::Float(0.8));
        graph.set_parameter("is_grounded".to_string(), ParamValue::Bool(false));
        graph.update(0.016);

        assert_eq!(graph.get_current_state(), idle);
    }

    #[test]
    fn test_comparison_operators_float() {
        assert!(ComparisonOp::Greater.compare(
            &ParamValue::Float(2.0),
            &ParamValue::Float(1.0)
        ));
        assert!(!ComparisonOp::Less.compare(
            &ParamValue::Float(2.0),
            &ParamValue::Float(1.0)
        ));
    }

    #[test]
    fn test_comparison_operators_int() {
        assert!(ComparisonOp::GreaterEqual.compare(
            &ParamValue::Int(5),
            &ParamValue::Int(5)
        ));
        assert!(!ComparisonOp::Less.compare(
            &ParamValue::Int(5),
            &ParamValue::Int(5)
        ));
    }

    #[test]
    fn test_deterministic_animation_update() {
        let mut graph = AnimGraph::new();
        let idle = graph.add_state("idle".to_string(), 1.5);
        graph.set_current_state(idle);

        let mut time = 0.0;
        for _ in 0..10 {
            graph.update(0.016);
            time += 0.016;
        }

        assert!((graph.get_state_time() - time).abs() < 1e-6);
    }

    #[test]
    fn test_set_state_directly() {
        let mut graph = AnimGraph::new();
        let state1 = graph.add_state("state1".to_string(), 1.0);
        let state2 = graph.add_state("state2".to_string(), 1.5);

        graph.set_current_state(state1);
        assert_eq!(graph.get_current_state(), state1);

        graph.set_current_state(state2);
        assert_eq!(graph.get_current_state(), state2);
    }
}
