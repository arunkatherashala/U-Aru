//! Animation graph editor: Node-based state machine for animations.
use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq)]
pub enum ParamValue {
    Float(f32),
    Int(i32),
    Bool(bool),
}

#[derive(Clone, Debug)]
pub struct AnimState {
    pub id: usize,
    pub name: String,
    pub clip_duration: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ComparisonOp {
    Equals, NotEquals, Greater, Less, GreaterEqual, LessEqual,
}

impl ComparisonOp {
    pub fn compare(&self, left: &ParamValue, right: &ParamValue) -> bool {
        match (left, right) {
            (ParamValue::Float(a), ParamValue::Float(b)) => match self {
                ComparisonOp::Equals => (a - b).abs() < 1e-6,
                ComparisonOp::Greater => a > b,
                ComparisonOp::Less => a < b,
                ComparisonOp::GreaterEqual => a >= b,
                ComparisonOp::LessEqual => a <= b,
                _ => false,
            },
            (ParamValue::Int(a), ParamValue::Int(b)) => match self {
                ComparisonOp::Equals => a == b,
                ComparisonOp::Greater => a > b,
                ComparisonOp::Less => a < b,
                ComparisonOp::GreaterEqual => a >= b,
                ComparisonOp::LessEqual => a <= b,
                _ => false,
            },
            (ParamValue::Bool(a), ParamValue::Bool(b)) => match self {
                ComparisonOp::Equals => a == b,
                _ => false,
            },
            _ => false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct TransitionCondition {
    pub param_name: String,
    pub op: ComparisonOp,
    pub value: ParamValue,
}

#[derive(Clone, Debug)]
pub struct StateTransition {
    pub from: usize,
    pub to: usize,
    pub conditions: Vec<TransitionCondition>,
}

pub struct AnimGraph {
    states: HashMap<usize, AnimState>,
    transitions: Vec<StateTransition>,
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
            parameters: HashMap::new(),
            current_state: 0,
            state_time: 0.0,
            next_state_id: 1,
        }
    }
    
    pub fn add_state(&mut self, name: String, clip_duration: f32) -> usize {
        let id = self.next_state_id;
        self.next_state_id += 1;
        self.states.insert(id, AnimState { id, name, clip_duration });
        id
    }
    
    pub fn set_parameter(&mut self, name: String, value: ParamValue) {
        self.parameters.insert(name, value);
    }
    
    pub fn get_parameter(&self, name: &str) -> Option<ParamValue> {
        self.parameters.get(name).cloned()
    }
    
    pub fn add_transition(&mut self, from: usize, to: usize, conditions: Vec<TransitionCondition>) {
        self.transitions.push(StateTransition { from, to, conditions });
    }
    
    pub fn update(&mut self, delta_time: f32) {
        self.state_time += delta_time;
        for transition in self.transitions.clone() {
            if transition.from != self.current_state { continue; }
            if transition.conditions.iter().all(|c| {
                self.parameters.get(&c.param_name).map_or(false, |v| c.op.compare(v, &c.value))
            }) {
                self.current_state = transition.to;
                self.state_time = 0.0;
                break;
            }
        }
    }
    
    pub fn get_current_state(&self) -> usize { self.current_state }
    pub fn get_state_time(&self) -> f32 { self.state_time }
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
    fn test_create_graph() {
        let g = AnimGraph::new();
        assert_eq!(g.get_current_state(), 0);
    }

    #[test]
    fn test_add_state() {
        let mut g = AnimGraph::new();
        let s = g.add_state("idle".to_string(), 1.5);
        assert_eq!(s, 1);
    }

    #[test]
    fn test_parameters() {
        let mut g = AnimGraph::new();
        g.set_parameter("speed".to_string(), ParamValue::Float(1.5));
        assert_eq!(g.get_parameter("speed"), Some(ParamValue::Float(1.5)));
    }

    #[test]
    fn test_transition() {
        let mut g = AnimGraph::new();
        let idle = g.add_state("idle".to_string(), 1.5);
        let walk = g.add_state("walk".to_string(), 0.8);
        g.set_current_state(idle);
        g.add_transition(idle, walk, vec![TransitionCondition {
            param_name: "speed".to_string(),
            op: ComparisonOp::Greater,
            value: ParamValue::Float(0.1),
        }]);
        g.set_parameter("speed".to_string(), ParamValue::Float(0.5));
        g.update(0.016);
        assert_eq!(g.get_current_state(), walk);
    }

    #[test]
    fn test_state_time() {
        let mut g = AnimGraph::new();
        let s = g.add_state("idle".to_string(), 1.5);
        g.set_current_state(s);
        g.update(0.016);
        assert!((g.get_state_time() - 0.016).abs() < 1e-6);
    }

    #[test]
    fn test_deterministic() {
        let mut g = AnimGraph::new();
        let s = g.add_state("idle".to_string(), 1.5);
        g.set_current_state(s);
        for _ in 0..10 { g.update(0.016); }
        assert!((g.get_state_time() - 0.16).abs() < 1e-5);
    }

    #[test]
    fn test_no_transition() {
        let mut g = AnimGraph::new();
        let idle = g.add_state("idle".to_string(), 1.5);
        let walk = g.add_state("walk".to_string(), 0.8);
        g.set_current_state(idle);
        g.add_transition(idle, walk, vec![TransitionCondition {
            param_name: "speed".to_string(),
            op: ComparisonOp::Greater,
            value: ParamValue::Float(0.1),
        }]);
        g.set_parameter("speed".to_string(), ParamValue::Float(0.0));
        g.update(0.016);
        assert_eq!(g.get_current_state(), idle);
    }

    #[test]
    fn test_multiple_states() {
        let mut g = AnimGraph::new();
        let _idle = g.add_state("idle".to_string(), 1.5);
        let _walk = g.add_state("walk".to_string(), 0.8);
        let _run = g.add_state("run".to_string(), 0.5);
    }

    #[test]
    fn test_state_time_reset() {
        let mut g = AnimGraph::new();
        let idle = g.add_state("idle".to_string(), 1.5);
        let walk = g.add_state("walk".to_string(), 0.8);
        g.set_current_state(idle);
        g.update(0.1);
        g.set_current_state(walk);
        assert_eq!(g.get_state_time(), 0.0);
    }

    #[test]
    fn test_bool_param() {
        let mut g = AnimGraph::new();
        g.set_parameter("jumping".to_string(), ParamValue::Bool(true));
        assert_eq!(g.get_parameter("jumping"), Some(ParamValue::Bool(true)));
    }

    #[test]
    fn test_int_param() {
        let mut g = AnimGraph::new();
        g.set_parameter("combo".to_string(), ParamValue::Int(5));
        assert_eq!(g.get_parameter("combo"), Some(ParamValue::Int(5)));
    }

    #[test]
    fn test_comparison_equals() {
        let op = ComparisonOp::Equals;
        assert!(op.compare(&ParamValue::Float(1.0), &ParamValue::Float(1.0)));
        assert!(!op.compare(&ParamValue::Float(1.0), &ParamValue::Float(2.0)));
    }

    #[test]
    fn test_comparison_greater() {
        let op = ComparisonOp::Greater;
        assert!(op.compare(&ParamValue::Float(2.0), &ParamValue::Float(1.0)));
        assert!(!op.compare(&ParamValue::Float(1.0), &ParamValue::Float(2.0)));
    }

    #[test]
    fn test_comparison_less() {
        let op = ComparisonOp::Less;
        assert!(op.compare(&ParamValue::Float(1.0), &ParamValue::Float(2.0)));
        assert!(!op.compare(&ParamValue::Float(2.0), &ParamValue::Float(1.0)));
    }

    #[test]
    fn test_comparison_greater_equal() {
        let op = ComparisonOp::GreaterEqual;
        assert!(op.compare(&ParamValue::Float(2.0), &ParamValue::Float(1.0)));
        assert!(op.compare(&ParamValue::Float(1.0), &ParamValue::Float(1.0)));
        assert!(!op.compare(&ParamValue::Float(0.5), &ParamValue::Float(1.0)));
    }

    #[test]
    fn test_comparison_less_equal() {
        let op = ComparisonOp::LessEqual;
        assert!(op.compare(&ParamValue::Float(1.0), &ParamValue::Float(2.0)));
        assert!(op.compare(&ParamValue::Float(1.0), &ParamValue::Float(1.0)));
        assert!(!op.compare(&ParamValue::Float(2.0), &ParamValue::Float(1.0)));
    }

    #[test]
    fn test_multiple_transitions() {
        let mut g = AnimGraph::new();
        let idle = g.add_state("idle".to_string(), 1.5);
        let walk = g.add_state("walk".to_string(), 0.8);
        let run = g.add_state("run".to_string(), 0.5);

        g.set_current_state(idle);
        g.add_transition(idle, walk, vec![TransitionCondition {
            param_name: "speed".to_string(),
            op: ComparisonOp::Greater,
            value: ParamValue::Float(0.1),
        }]);
        g.add_transition(idle, run, vec![TransitionCondition {
            param_name: "speed".to_string(),
            op: ComparisonOp::Greater,
            value: ParamValue::Float(0.5),
        }]);

        // First transition checks before second
        g.set_parameter("speed".to_string(), ParamValue::Float(0.3));
        g.update(0.016);
        assert_eq!(g.get_current_state(), walk);
    }

    #[test]
    fn test_state_duration() {
        let mut g = AnimGraph::new();
        let s = g.add_state("test".to_string(), 2.5);
        let state = &g.states[&s];
        assert_eq!(state.clip_duration, 2.5);
    }

    #[test]
    fn test_accumulated_time() {
        let mut g = AnimGraph::new();
        let s = g.add_state("idle".to_string(), 1.5);
        g.set_current_state(s);

        for _ in 0..100 {
            g.update(0.001);
        }
        assert!((g.get_state_time() - 0.1).abs() < 1e-5);
    }

    #[test]
    fn test_transition_chain() {
        let mut g = AnimGraph::new();
        let s1 = g.add_state("s1".to_string(), 1.0);
        let s2 = g.add_state("s2".to_string(), 1.0);
        let s3 = g.add_state("s3".to_string(), 1.0);

        g.set_current_state(s1);
        g.add_transition(s1, s2, vec![TransitionCondition {
            param_name: "go".to_string(),
            op: ComparisonOp::Equals,
            value: ParamValue::Int(1),
        }]);
        g.add_transition(s2, s3, vec![TransitionCondition {
            param_name: "go".to_string(),
            op: ComparisonOp::Equals,
            value: ParamValue::Int(2),
        }]);

        g.set_parameter("go".to_string(), ParamValue::Int(1));
        g.update(0.016);
        assert_eq!(g.get_current_state(), s2);

        g.set_parameter("go".to_string(), ParamValue::Int(2));
        g.update(0.016);
        assert_eq!(g.get_current_state(), s3);
    }

    #[test]
    fn test_parameter_overwrite() {
        let mut g = AnimGraph::new();
        g.set_parameter("val".to_string(), ParamValue::Float(1.0));
        g.set_parameter("val".to_string(), ParamValue::Float(2.0));
        assert_eq!(g.get_parameter("val"), Some(ParamValue::Float(2.0)));
    }

    #[test]
    fn test_nonexistent_parameter() {
        let g = AnimGraph::new();
        assert_eq!(g.get_parameter("nonexistent"), None);
    }

    #[test]
    fn test_state_id_increments() {
        let mut g = AnimGraph::new();
        let ids: Vec<usize> = (0..10)
            .map(|i| g.add_state(format!("state{}", i), 1.0))
            .collect();

        for i in 0..10 {
            assert_eq!(ids[i], i + 1);
        }
    }
}
