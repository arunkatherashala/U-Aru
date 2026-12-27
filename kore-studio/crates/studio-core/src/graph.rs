//! Evaluation graph: change one input, recompute only dependent nodes with caching.
//!
//! Implements a directed acyclic graph (DAG) of dependencies where each node
//! tracks when it was last changed (`changed_at`) and when its value was last
//! verified (`verified_at`). Pull-based lazy evaluation ensures only dirty nodes
//! are recomputed. Early cutoff: if a recomputed value equals the old one,
//! dependents stay cached.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub type GraphNodeId = usize;

/// A single node in the evaluation graph.
struct GraphNode<T: Clone + PartialEq> {
    name: String,
    value: T,
    changed_at: u64,
    verified_at: u64,
    is_input: bool,
    dependents: Vec<GraphNodeId>,
    dependencies: Vec<String>,
}

/// A directed acyclic graph for lazy evaluation with caching.
pub struct Graph<T: Clone + PartialEq> {
    nodes: Vec<GraphNode<T>>,
    name_to_id: BTreeMap<String, GraphNodeId>,
    global_revision: u64,
    compute_funcs: Vec<Option<Box<dyn Fn(&[T]) -> Result<T, String>>>>,
    eval_order: Vec<GraphNodeId>,
}

impl<T: Clone + PartialEq + 'static> Graph<T> {
    pub fn new() -> Self {
        Graph {
            nodes: Vec::new(),
            name_to_id: BTreeMap::new(),
            global_revision: 0,
            compute_funcs: Vec::new(),
            eval_order: Vec::new(),
        }
    }

    pub fn input(&mut self, name: String, value: T) -> Result<GraphNodeId, String> {
        if self.name_to_id.contains_key(&name) {
            return Err(format!("node '{}' already exists", name));
        }
        let id = self.nodes.len();
        self.nodes.push(GraphNode {
            name: name.clone(),
            value,
            changed_at: 0,
            verified_at: 0,
            is_input: true,
            dependents: Vec::new(),
            dependencies: Vec::new(),
        });
        self.compute_funcs.push(None);
        self.name_to_id.insert(name, id);
        Ok(id)
    }

    pub fn computed(
        &mut self,
        name: String,
        deps: Vec<String>,
        f: Box<dyn Fn(&[T]) -> Result<T, String>>,
    ) -> Result<GraphNodeId, String> {
        if self.name_to_id.contains_key(&name) {
            return Err(format!("node '{}' already exists", name));
        }
        for dep in &deps {
            if !self.name_to_id.contains_key(dep) {
                return Err(format!("dependency '{}' does not exist", dep));
            }
        }
        let id = self.nodes.len();
        self.nodes.push(GraphNode {
            name: name.clone(),
            value: f(&[])?,
            changed_at: 0,
            verified_at: 0,
            is_input: false,
            dependents: Vec::new(),
            dependencies: deps,
        });
        self.compute_funcs.push(Some(f));
        self.name_to_id.insert(name, id);
        Ok(id)
    }

    pub fn finalize(&mut self) -> Result<(), String> {
        for node_id in 0..self.nodes.len() {
            let deps = self.nodes[node_id].dependencies.clone();
            for dep_name in deps {
                if let Some(&dep_id) = self.name_to_id.get(&dep_name) {
                    self.nodes[dep_id].dependents.push(node_id);
                }
            }
        }
        self.detect_cycles()?;
        self.eval_order.clear();
        let mut visited = vec![false; self.nodes.len()];
        for node_id in 0..self.nodes.len() {
            self.dfs_order(node_id, &mut visited)?;
        }
        Ok(())
    }

    fn detect_cycles(&self) -> Result<(), String> {
        let mut visited = vec![false; self.nodes.len()];
        let mut rec_stack = vec![false; self.nodes.len()];
        let mut path = Vec::new();
        for start in 0..self.nodes.len() {
            if !visited[start] {
                self.dfs_cycle(start, &mut visited, &mut rec_stack, &mut path)?;
            }
        }
        Ok(())
    }

    fn dfs_cycle(
        &self,
        node_id: GraphNodeId,
        visited: &mut [bool],
        rec_stack: &mut [bool],
        path: &mut Vec<String>,
    ) -> Result<(), String> {
        visited[node_id] = true;
        rec_stack[node_id] = true;
        path.push(self.nodes[node_id].name.clone());
        for &dep_name in &self.nodes[node_id].dependencies {
            if let Some(&dep_id) = self.name_to_id.get(dep_name) {
                if !visited[dep_id] {
                    self.dfs_cycle(dep_id, visited, rec_stack, path)?;
                } else if rec_stack[dep_id] {
                    path.push(self.nodes[dep_id].name.clone());
                    return Err(format!("dependency cycle: {}", path.join(" -> ")));
                }
            }
        }
        path.pop();
        rec_stack[node_id] = false;
        Ok(())
    }

    fn dfs_order(&self, node_id: GraphNodeId, visited: &mut [bool]) -> Result<(), String> {
        if visited[node_id] {
            return Ok(());
        }
        visited[node_id] = true;
        for dep_name in &self.nodes[node_id].dependencies {
            if let Some(&dep_id) = self.name_to_id.get(dep_name) {
                self.dfs_order(dep_id, visited)?;
            }
        }
        self.eval_order.push(node_id);
        Ok(())
    }

    pub fn set(&mut self, name: &str, value: T) -> Result<(), String> {
        let id = *self
            .name_to_id
            .get(name)
            .ok_or_else(|| format!("node '{}' not found", name))?;
        if self.nodes[id].value != value {
            self.global_revision += 1;
            self.nodes[id].value = value;
            self.nodes[id].changed_at = self.global_revision;
        }
        Ok(())
    }

    pub fn get(&mut self, name: &str) -> Result<T, String> {
        let id = *self
            .name_to_id
            .get(name)
            .ok_or_else(|| format!("node '{}' not found", name))?;
        self.evaluate_node(id)?;
        Ok(self.nodes[id].value.clone())
    }

    fn evaluate_node(&mut self, node_id: GraphNodeId) -> Result<(), String> {
        let node = &self.nodes[node_id];
        if node.is_input || node.verified_at >= self.global_revision {
            return Ok(());
        }
        for dep_name in node.dependencies.clone() {
            if let Some(&dep_id) = self.name_to_id.get(&dep_name) {
                self.evaluate_node(dep_id)?;
            }
        }
        let node = &self.nodes[node_id];
        if let Some(ref func) = self.compute_funcs[node_id] {
            let dep_values: Result<Vec<T>, String> = node
                .dependencies
                .iter()
                .map(|n| {
                    self.name_to_id
                        .get(n)
                        .map(|&id| self.nodes[id].value.clone())
                        .ok_or_else(|| format!("dependency '{}' not found", n))
                })
                .collect();
            let new_value = func(&dep_values?)?;
            if new_value != node.value {
                self.nodes[node_id].value = new_value;
                self.nodes[node_id].changed_at = self.global_revision;
            }
            self.nodes[node_id].verified_at = self.global_revision;
        }
        Ok(())
    }

    pub fn dirty_set(&self, name: &str) -> Result<Vec<GraphNodeId>, String> {
        let start_id = *self
            .name_to_id
            .get(name)
            .ok_or_else(|| format!("node '{}' not found", name))?;
        let mut dirty = Vec::new();
        let mut queue = VecDeque::new();
        let mut visited = BTreeSet::new();
        queue.push_back(start_id);
        visited.insert(start_id);
        while let Some(node_id) = queue.pop_front() {
            for &dep_id in &self.nodes[node_id].dependents {
                if !visited.contains(&dep_id) {
                    visited.insert(dep_id);
                    queue.push_back(dep_id);
                    dirty.push(dep_id);
                }
            }
        }
        dirty.sort_by(|a, b| self.nodes[*a].name.cmp(&self.nodes[*b].name));
        Ok(dirty)
    }

    pub fn evaluate_all(&mut self) -> Result<(), String> {
        for &node_id in &self.eval_order {
            self.evaluate_node(node_id)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_simple_chain() {
        let mut g: Graph<i32> = Graph::new();
        g.input("a".into(), 10).unwrap();
        g.computed("b".into(), vec!["a".into()], Box::new(|d| Ok(d[0] + 5))).unwrap();
        g.finalize().unwrap();
        assert_eq!(g.get("a").unwrap(), 10);
        assert_eq!(g.get("b").unwrap(), 15);
    }

    #[test]
    fn test_dirty_set() {
        let mut g: Graph<i32> = Graph::new();
        g.input("x".into(), 1).unwrap();
        g.computed("y".into(), vec!["x".into()], Box::new(|d| Ok(d[0] * 2))).unwrap();
        g.computed("z".into(), vec!["y".into()], Box::new(|d| Ok(d[0] + 10))).unwrap();
        g.finalize().unwrap();
        let dirty = g.dirty_set("x").unwrap();
        assert_eq!(dirty.len(), 2);
    }

    #[test]
    fn test_100_node_chain() {
        let mut g: Graph<i32> = Graph::new();
        g.input("n0".into(), 0).unwrap();
        for i in 1..100 {
            g.computed(
                format!("n{}", i),
                vec![format!("n{}", i - 1)],
                Box::new(|d| Ok(d[0] + 1)),
            )
            .unwrap();
        }
        g.finalize().unwrap();
        g.evaluate_all().unwrap();
        assert_eq!(g.get("n99").unwrap(), 99);
    }
}
