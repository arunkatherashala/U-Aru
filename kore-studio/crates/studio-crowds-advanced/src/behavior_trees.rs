use glam::Vec3;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BTreeStatus { Success, Failure, Running }

#[derive(Clone, Debug)]
pub struct Blackboard { data: HashMap<String, f32> }
impl Blackboard {
    pub fn new() -> Self { Self { data: HashMap::new() } }
    pub fn set_float(&mut self, key: String, value: f32) { self.data.insert(key, value); }
    pub fn get_float(&self, key: &str) -> Option<f32> { self.data.get(key).copied() }
    pub fn has(&self, key: &str) -> bool { self.data.contains_key(key) }
}
impl Default for Blackboard { fn default() -> Self { Self::new() } }

pub trait BTreeNode: Send + Sync {
    fn execute(&mut self, blackboard: &mut Blackboard) -> BTreeStatus;
    fn reset(&mut self);
}

pub struct Selector { children: Vec<Box<dyn BTreeNode>>, current_child: usize }
impl Selector {
    pub fn new() -> Self { Self { children: Vec::new(), current_child: 0 } }
    pub fn add_child(mut self, child: Box<dyn BTreeNode>) -> Self { self.children.push(child); self }
    pub fn child_count(&self) -> usize { self.children.len() }
}
impl Default for Selector { fn default() -> Self { Self::new() } }
impl BTreeNode for Selector {
    fn execute(&mut self, blackboard: &mut Blackboard) -> BTreeStatus {
        while self.current_child < self.children.len() {
            match self.children[self.current_child].execute(blackboard) {
                BTreeStatus::Success => { self.current_child = 0; return BTreeStatus::Success; }
                BTreeStatus::Running => return BTreeStatus::Running,
                BTreeStatus::Failure => self.current_child += 1,
            }
        }
        self.current_child = 0;
        BTreeStatus::Failure
    }
    fn reset(&mut self) { self.current_child = 0; for child in &mut self.children { child.reset(); } }
}

pub struct Sequence { children: Vec<Box<dyn BTreeNode>>, current_child: usize }
impl Sequence {
    pub fn new() -> Self { Self { children: Vec::new(), current_child: 0 } }
    pub fn add_child(mut self, child: Box<dyn BTreeNode>) -> Self { self.children.push(child); self }
    pub fn child_count(&self) -> usize { self.children.len() }
}
impl Default for Sequence { fn default() -> Self { Self::new() } }
impl BTreeNode for Sequence {
    fn execute(&mut self, blackboard: &mut Blackboard) -> BTreeStatus {
        while self.current_child < self.children.len() {
            match self.children[self.current_child].execute(blackboard) {
                BTreeStatus::Success => self.current_child += 1,
                BTreeStatus::Running => return BTreeStatus::Running,
                BTreeStatus::Failure => { self.current_child = 0; return BTreeStatus::Failure; }
            }
        }
        self.current_child = 0;
        BTreeStatus::Success
    }
    fn reset(&mut self) { self.current_child = 0; for child in &mut self.children { child.reset(); } }
}

pub struct Parallel { children: Vec<Box<dyn BTreeNode>> }
impl Parallel {
    pub fn new() -> Self { Self { children: Vec::new() } }
    pub fn add_child(mut self, child: Box<dyn BTreeNode>) -> Self { self.children.push(child); self }
}
impl Default for Parallel { fn default() -> Self { Self::new() } }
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
        if all_success { BTreeStatus::Success } else if any_running { BTreeStatus::Running } else { BTreeStatus::Failure }
    }
    fn reset(&mut self) { for child in &mut self.children { child.reset(); } }
}

pub struct Condition { key: String, expected: bool }
impl Condition { pub fn new(key: String, expected: bool) -> Self { Self { key, expected } } }
impl BTreeNode for Condition {
    fn execute(&mut self, blackboard: &mut Blackboard) -> BTreeStatus {
        if blackboard.get_float(&self.key).is_some() { BTreeStatus::Success } else { BTreeStatus::Failure }
    }
    fn reset(&mut self) {}
}

pub struct Wait { duration: f32, pub elapsed: f32 }
impl Wait { pub fn new(duration: f32) -> Self { Self { duration, elapsed: 0.0 } } }
impl BTreeNode for Wait {
    fn execute(&mut self, _blackboard: &mut Blackboard) -> BTreeStatus { if self.elapsed >= self.duration { BTreeStatus::Success } else { BTreeStatus::Running } }
    fn reset(&mut self) { self.elapsed = 0.0; }
}

pub struct BehaviorTree { root: Option<Box<dyn BTreeNode>>, blackboard: Blackboard, pub tick_count: u64 }
impl BehaviorTree {
    pub fn new() -> Self { Self { root: None, blackboard: Blackboard::new(), tick_count: 0 } }
    pub fn set_root(&mut self, node: Box<dyn BTreeNode>) { self.root = Some(node); }
    pub fn tick(&mut self) -> BTreeStatus { self.tick_count += 1; if let Some(ref mut root) = self.root { root.execute(&mut self.blackboard) } else { BTreeStatus::Failure } }
}
impl Default for BehaviorTree { fn default() -> Self { Self::new() } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_blackboard() { let mut b = Blackboard::new(); b.set_float("x".to_string(), 1.0); assert_eq!(b.get_float("x"), Some(1.0)); }
    #[test]
    fn test_selector() { let sel = Selector::new(); assert_eq!(sel.child_count(), 0); }
    #[test]
    fn test_tree() { let mut tree = BehaviorTree::new(); tree.set_root(Box::new(Wait::new(0.0))); assert_eq!(tree.tick_count, 0); tree.tick(); assert_eq!(tree.tick_count, 1); }
}
