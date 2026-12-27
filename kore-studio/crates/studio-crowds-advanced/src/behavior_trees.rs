use glam::Vec3;
use std::collections::HashMap;

/// Result of behavior tree node execution
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BTreeStatus {
    Success,
    Failure,
    Running,
}

/// Blackboard for sharing data between behavior tree nodes
#[derive(Clone, Debug)]
pub struct Blackboard {
    data: HashMap<String, f32>,
    vectors: HashMap<String, Vec3>,
    booleans: HashMap<String, bool>,
}

impl Blackboard {
    pub fn new() -> Self {
        Self {
            data: HashMap::new(),
            vectors: HashMap::new(),
            booleans: HashMap::new(),
        }
    }

    pub fn set_float(&mut self, key: String, value: f32) {
        self.data.insert(key, value);
    }

    pub fn get_float(&self, key: &str) -> Option<f32> {
        self.data.get(key).copied()
    }

    pub fn set_vector(&mut self, key: String, value: Vec3) {
        self.vectors.insert(key, value);
    }

    pub fn get_vector(&self, key: &str) -> Option<Vec3> {
        self.vectors.get(key).copied()
    }

    pub fn set_bool(&mut self, key: String, value: bool) {
        self.booleans.insert(key, value);
    }

    pub fn get_bool(&self, key: &str) -> Option<bool> {
        self.booleans.get(key).copied()
    }

    pub fn has(&self, key: &str) -> bool {
        self.data.contains_key(key)
            || self.vectors.contains_key(key)
            || self.booleans.contains_key(key)
    }

    pub fn clear(&mut self) {
        self.data.clear();
        self.vectors.clear();
        self.booleans.clear();
    }
}

impl Default for Blackboard {
    fn default() -> Self {
        Self::new()
    }
}

/// Trait for behavior tree nodes
pub trait BTreeNode: Send + Sync {
    fn execute(&mut self, blackboard: &mut Blackboard) -> BTreeStatus;
    fn reset(&mut self);
}

/// Selector node: returns success on first successful child
pub struct Selector {
    children: Vec<Box<dyn BTreeNode>>,
    current_child: usize,
}

impl Selector {
    pub fn new() -> Self {
        Self {
            children: Vec::new(),
            current_child: 0,
        }
    }

    pub fn add_child(mut self, child: Box<dyn BTreeNode>) -> Self {
        self.children.push(child);
        self
    }

    pub fn child_count(&self) -> usize {
        self.children.len()
    }
}

impl Default for Selector {
    fn default() -> Self {
        Self::new()
    }
}

impl BTreeNode for Selector {
    fn execute(&mut self, blackboard: &mut Blackboard) -> BTreeStatus {
        while self.current_child < self.children.len() {
            match self.children[self.current_child].execute(blackboard) {
                BTreeStatus::Success => {
                    self.current_child = 0;
                    return BTreeStatus::Success;
                }
                BTreeStatus::Running => return BTreeStatus::Running,
                BTreeStatus::Failure => self.current_child += 1,
            }
        }
        self.current_child = 0;
        BTreeStatus::Failure
    }

    fn reset(&mut self) {
        self.current_child = 0;
        for child in &mut self.children {
            child.reset();
        }
    }
}

/// Sequence node: returns failure on first failed child
pub struct Sequence {
    children: Vec<Box<dyn BTreeNode>>,
    current_child: usize,
}

impl Sequence {
    pub fn new() -> Self {
        Self {
            children: Vec::new(),
            current_child: 0,
        }
    }

    pub fn add_child(mut self, child: Box<dyn BTreeNode>) -> Self {
        self.children.push(child);
        self
    }

    pub fn child_count(&self) -> usize {
        self.children.len()
    }
}

impl Default for Sequence {
    fn default() -> Self {
        Self::new()
    }
}

impl BTreeNode for Sequence {
    fn execute(&mut self, blackboard: &mut Blackboard) -> BTreeStatus {
        while self.current_child < self.children.len() {
            match self.children[self.current_child].execute(blackboard) {
                BTreeStatus::Success => self.current_child += 1,
                BTreeStatus::Running => return BTreeStatus::Running,
                BTreeStatus::Failure => {
                    self.current_child = 0;
                    return BTreeStatus::Failure;
                }
            }
        }
        self.current_child = 0;
        BTreeStatus::Success
    }

    fn reset(&mut self) {
        self.current_child = 0;
        for child in &mut self.children {
            child.reset();
        }
    }
}

/// Parallel node: executes all children, returns success if all succeed
pub struct Parallel {
    children: Vec<Box<dyn BTreeNode>>,
}

impl Parallel {
    pub fn new() -> Self {
        Self {
            children: Vec::new(),
        }
    }

    pub fn add_child(mut self, child: Box<dyn BTreeNode>) -> Self {
        self.children.push(child);
        self
    }

    pub fn child_count(&self) -> usize {
        self.children.len()
    }
}

impl Default for Parallel {
    fn default() -> Self {
        Self::new()
    }
}

impl BTreeNode for Parallel {
    fn execute(&mut self, blackboard: &mut Blackboard) -> BTreeStatus {
        let mut all_success = true;
        let mut any_running = false;

        for child in &mut self.children {
            match child.execute(blackboard) {
                BTreeStatus::Success => {}
                BTreeStatus::Running => any_running = true,
                BTreeStatus::Failure => all_success = false,
            }
        }

        if all_success {
            BTreeStatus::Success
        } else if any_running {
            BTreeStatus::Running
        } else {
            BTreeStatus::Failure
        }
    }

    fn reset(&mut self) {
        for child in &mut self.children {
            child.reset();
        }
    }
}

/// Action node trait for leaf nodes
pub trait BTreeAction: Send + Sync {
    fn execute(&mut self, blackboard: &mut Blackboard) -> BTreeStatus;
    fn reset(&mut self);
}

/// Condition node for simple boolean checks
pub struct Condition {
    key: String,
    expected: bool,
}

impl Condition {
    pub fn new(key: String, expected: bool) -> Self {
        Self { key, expected }
    }
}

impl BTreeNode for Condition {
    fn execute(&mut self, blackboard: &mut Blackboard) -> BTreeStatus {
        match blackboard.get_bool(&self.key) {
            Some(value) if value == self.expected => BTreeStatus::Success,
            _ => BTreeStatus::Failure,
        }
    }

    fn reset(&mut self) {}
}

/// Wait action
pub struct Wait {
    duration: f32,
    elapsed: f32,
}

impl Wait {
    pub fn new(duration: f32) -> Self {
        Self {
            duration,
            elapsed: 0.0,
        }
    }

    pub fn tick(&mut self, delta_time: f32) -> BTreeStatus {
        self.elapsed += delta_time;
        if self.elapsed >= self.duration {
            BTreeStatus::Success
        } else {
            BTreeStatus::Running
        }
    }
}

impl BTreeNode for Wait {
    fn execute(&mut self, _blackboard: &mut Blackboard) -> BTreeStatus {
        // This is a simplified version - actual implementation would use delta_time
        if self.elapsed >= self.duration {
            BTreeStatus::Success
        } else {
            BTreeStatus::Running
        }
    }

    fn reset(&mut self) {
        self.elapsed = 0.0;
    }
}

/// Behavior tree state machine
pub struct BehaviorTree {
    root: Option<Box<dyn BTreeNode>>,
    blackboard: Blackboard,
    tick_count: u64,
}

impl BehaviorTree {
    pub fn new() -> Self {
        Self {
            root: None,
            blackboard: Blackboard::new(),
            tick_count: 0,
        }
    }

    pub fn set_root(&mut self, node: Box<dyn BTreeNode>) {
        self.root = Some(node);
    }

    pub fn tick(&mut self) -> BTreeStatus {
        self.tick_count += 1;
        if let Some(ref mut root) = self.root {
            root.execute(&mut self.blackboard)
        } else {
            BTreeStatus::Failure
        }
    }

    pub fn reset(&mut self) {
        if let Some(ref mut root) = self.root {
            root.reset();
        }
        self.blackboard.clear();
        self.tick_count = 0;
    }

    pub fn get_blackboard(&self) -> &Blackboard {
        &self.blackboard
    }

    pub fn get_blackboard_mut(&mut self) -> &mut Blackboard {
        &mut self.blackboard
    }

    pub fn tick_count(&self) -> u64 {
        self.tick_count
    }
}

impl Default for BehaviorTree {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_blackboard_float() {
        let mut blackboard = Blackboard::new();
        blackboard.set_float("key".to_string(), 42.0);
        assert_eq!(blackboard.get_float("key"), Some(42.0));
        assert_eq!(blackboard.get_float("missing"), None);
    }

    #[test]
    fn test_blackboard_vector() {
        let mut blackboard = Blackboard::new();
        let vec = Vec3::new(1.0, 2.0, 3.0);
        blackboard.set_vector("pos".to_string(), vec);
        assert_eq!(blackboard.get_vector("pos"), Some(vec));
    }

    #[test]
    fn test_blackboard_bool() {
        let mut blackboard = Blackboard::new();
        blackboard.set_bool("flag".to_string(), true);
        assert_eq!(blackboard.get_bool("flag"), Some(true));
    }

    #[test]
    fn test_blackboard_has() {
        let mut blackboard = Blackboard::new();
        blackboard.set_float("num".to_string(), 10.0);
        assert!(blackboard.has("num"));
        assert!(!blackboard.has("missing"));
    }

    #[test]
    fn test_blackboard_clear() {
        let mut blackboard = Blackboard::new();
        blackboard.set_float("key".to_string(), 42.0);
        blackboard.clear();
        assert!(!blackboard.has("key"));
    }

    #[test]
    fn test_condition_success() {
        let mut blackboard = Blackboard::new();
        blackboard.set_bool("ready".to_string(), true);

        let mut condition = Condition::new("ready".to_string(), true);
        assert_eq!(condition.execute(&mut blackboard), BTreeStatus::Success);
    }

    #[test]
    fn test_condition_failure() {
        let mut blackboard = Blackboard::new();
        blackboard.set_bool("ready".to_string(), false);

        let mut condition = Condition::new("ready".to_string(), true);
        assert_eq!(condition.execute(&mut blackboard), BTreeStatus::Failure);
    }

    #[test]
    fn test_wait_node() {
        let mut wait = Wait::new(1.0);
        assert_eq!(wait.execute(&mut Blackboard::new()), BTreeStatus::Running);

        wait.elapsed = 1.0;
        assert_eq!(wait.execute(&mut Blackboard::new()), BTreeStatus::Success);
    }

    #[test]
    fn test_wait_reset() {
        let mut wait = Wait::new(1.0);
        wait.elapsed = 1.0;
        wait.reset();
        assert_eq!(wait.elapsed, 0.0);
    }

    #[test]
    fn test_selector_first_success() {
        let mut selector = Selector::new();

        let cond1 = Box::new(Condition::new("a".to_string(), false));
        let cond2 = Box::new(Condition::new("b".to_string(), true));

        selector = selector.add_child(cond1).add_child(cond2);

        let mut blackboard = Blackboard::new();
        blackboard.set_bool("b".to_string(), true);

        assert_eq!(selector.execute(&mut blackboard), BTreeStatus::Success);
    }

    #[test]
    fn test_selector_all_fail() {
        let mut selector = Selector::new();

        let cond1 = Box::new(Condition::new("a".to_string(), true));
        let cond2 = Box::new(Condition::new("b".to_string(), true));

        selector = selector.add_child(cond1).add_child(cond2);

        let mut blackboard = Blackboard::new();
        blackboard.set_bool("a".to_string(), false);
        blackboard.set_bool("b".to_string(), false);

        assert_eq!(selector.execute(&mut blackboard), BTreeStatus::Failure);
    }

    #[test]
    fn test_sequence_all_success() {
        let mut sequence = Sequence::new();

        let cond1 = Box::new(Condition::new("a".to_string(), true));
        let cond2 = Box::new(Condition::new("b".to_string(), true));

        sequence = sequence.add_child(cond1).add_child(cond2);

        let mut blackboard = Blackboard::new();
        blackboard.set_bool("a".to_string(), true);
        blackboard.set_bool("b".to_string(), true);

        assert_eq!(sequence.execute(&mut blackboard), BTreeStatus::Success);
    }

    #[test]
    fn test_sequence_one_fails() {
        let mut sequence = Sequence::new();

        let cond1 = Box::new(Condition::new("a".to_string(), true));
        let cond2 = Box::new(Condition::new("b".to_string(), true));

        sequence = sequence.add_child(cond1).add_child(cond2);

        let mut blackboard = Blackboard::new();
        blackboard.set_bool("a".to_string(), true);
        blackboard.set_bool("b".to_string(), false);

        assert_eq!(sequence.execute(&mut blackboard), BTreeStatus::Failure);
    }

    #[test]
    fn test_parallel_all_success() {
        let mut parallel = Parallel::new();

        let cond1 = Box::new(Condition::new("a".to_string(), true));
        let cond2 = Box::new(Condition::new("b".to_string(), true));

        parallel = parallel.add_child(cond1).add_child(cond2);

        let mut blackboard = Blackboard::new();
        blackboard.set_bool("a".to_string(), true);
        blackboard.set_bool("b".to_string(), true);

        assert_eq!(parallel.execute(&mut blackboard), BTreeStatus::Success);
    }

    #[test]
    fn test_behavior_tree_creation() {
        let tree = BehaviorTree::new();
        assert_eq!(tree.tick_count(), 0);
    }

    #[test]
    fn test_behavior_tree_tick() {
        let mut tree = BehaviorTree::new();
        tree.set_root(Box::new(Wait::new(0.0)));

        let status = tree.tick();
        assert_eq!(tree.tick_count(), 1);
    }

    #[test]
    fn test_behavior_tree_reset() {
        let mut tree = BehaviorTree::new();
        tree.set_root(Box::new(Wait::new(1.0)));
        tree.tick();

        tree.reset();
        assert_eq!(tree.tick_count(), 0);
    }

    #[test]
    fn test_selector_child_count() {
        let selector = Selector::new()
            .add_child(Box::new(Wait::new(1.0)))
            .add_child(Box::new(Wait::new(2.0)));

        assert_eq!(selector.child_count(), 2);
    }

    #[test]
    fn test_sequence_child_count() {
        let sequence = Sequence::new()
            .add_child(Box::new(Wait::new(1.0)))
            .add_child(Box::new(Wait::new(2.0)));

        assert_eq!(sequence.child_count(), 2);
    }

    #[test]
    fn test_parallel_child_count() {
        let parallel = Parallel::new()
            .add_child(Box::new(Wait::new(1.0)))
            .add_child(Box::new(Wait::new(2.0)));

        assert_eq!(parallel.child_count(), 2);
    }

    #[test]
    fn test_blackboard_multiple_types() {
        let mut blackboard = Blackboard::new();

        blackboard.set_float("energy".to_string(), 75.5);
        blackboard.set_vector("target".to_string(), Vec3::new(10.0, 20.0, 30.0));
        blackboard.set_bool("alert".to_string(), true);

        assert_eq!(blackboard.get_float("energy"), Some(75.5));
        assert_eq!(blackboard.get_vector("target"), Some(Vec3::new(10.0, 20.0, 30.0)));
        assert_eq!(blackboard.get_bool("alert"), Some(true));
    }
}
