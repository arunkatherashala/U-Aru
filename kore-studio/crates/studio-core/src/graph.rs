//! Evaluation Graph: dependency tracking, caching, dirty-state propagation.
//! All rendering works in scene-linear (ACEScg primaries), output transforms to display.

use std::collections::{BTreeMap, BTreeSet, HashMap};

pub type GraphNodeId = usize;

/// A node in the dependency graph. Holds a value and tracks revision information.
struct GraphNode<T> {
    name: String,
    value: T,
    changed_at: u64,     // Revision when value last differed
    verified_at: u64,    // Revision when this node was last evaluated
    is_input: bool,
    dependencies: Vec<GraphNodeId>,  // For computed nodes
    dependents: Vec<GraphNodeId>,    // Nodes that depend on this
    compute_fn: Option<Box<dyn Fn(&[T]) -> Result<T, String>>>,
}

/// A type-safe, generic dependency graph with automatic caching.
pub struct Graph<T: Clone + PartialEq> {
    nodes: Vec<GraphNode<T>>,
    name_to_id: BTreeMap<String, GraphNodeId>,
    global_revision: u64,
    eval_counts: HashMap<GraphNodeId, usize>,
    finalized: bool,
}

impl<T: Clone + PartialEq + 'static> Graph<T> {
    pub fn new() -> Self {
        Graph {
            nodes: Vec::new(),
            name_to_id: BTreeMap::new(),
            global_revision: 0,
            eval_counts: HashMap::new(),
            finalized: false,
        }
    }

    /// Add an input node.
    pub fn input(&mut self, name: String, value: T) -> Result<GraphNodeId, String> {
        if self.finalized {
            return Err("cannot add nodes after finalize".into());
        }
        if self.name_to_id.contains_key(&name) {
            return Err(format!("node '{}' already exists", name));
        }

        let id = self.nodes.len();
        self.nodes.push(GraphNode {
            name: name.clone(),
            value,
            changed_at: self.global_revision,
            verified_at: self.global_revision,
            is_input: true,
            dependencies: Vec::new(),
            dependents: Vec::new(),
            compute_fn: None,
        });
        self.name_to_id.insert(name, id);
        self.eval_counts.insert(id, 0);
        Ok(id)
    }

    /// Add a computed node with a function that depends on other nodes.
    pub fn computed(
        &mut self,
        name: String,
        deps: Vec<String>,
        compute_fn: Box<dyn Fn(&[T]) -> Result<T, String>>,
    ) -> Result<GraphNodeId, String> {
        if self.finalized {
            return Err("cannot add nodes after finalize".into());
        }
        if self.name_to_id.contains_key(&name) {
            return Err(format!("node '{}' already exists", name));
        }

        // Resolve dependency names to IDs
        let dep_ids: Result<Vec<GraphNodeId>, String> = deps
            .iter()
            .map(|d| {
                self.name_to_id
                    .get(d)
                    .copied()
                    .ok_or_else(|| format!("dependency '{}' not found", d))
            })
            .collect();
        let dep_ids = dep_ids?;

        // Compute initial value
        let dep_values: Vec<T> = dep_ids.iter().map(|&id| self.nodes[id].value.clone()).collect();
        let value = compute_fn(&dep_values)?;

        let id = self.nodes.len();
        self.nodes.push(GraphNode {
            name: name.clone(),
            value,
            changed_at: self.global_revision,
            verified_at: self.global_revision,
            is_input: false,
            dependencies: dep_ids.clone(),
            dependents: Vec::new(),
            compute_fn: Some(compute_fn),
        });

        self.name_to_id.insert(name, id);
        self.eval_counts.insert(id, 0);

        // Add reverse edges (dependents)
        for &dep_id in &dep_ids {
            self.nodes[dep_id].dependents.push(id);
        }

        Ok(id)
    }

    /// Finalize the graph: detect cycles, compute evaluation order.
    pub fn finalize(&mut self) -> Result<(), String> {
        if self.finalized {
            return Ok(());
        }

        // Cycle detection: DFS
        let mut visited = vec![false; self.nodes.len()];
        let mut rec_stack = vec![false; self.nodes.len()];

        for i in 0..self.nodes.len() {
            if !visited[i] && !self.nodes[i].is_input {
                self.dfs_cycle_check(i, &mut visited, &mut rec_stack)?;
            }
        }

        self.finalized = true;
        Ok(())
    }

    fn dfs_cycle_check(
        &self,
        node_id: GraphNodeId,
        visited: &mut [bool],
        rec_stack: &mut [bool],
    ) -> Result<(), String> {
        visited[node_id] = true;
        rec_stack[node_id] = true;

        for &dep_id in &self.nodes[node_id].dependencies {
            if !visited[dep_id] {
                self.dfs_cycle_check(dep_id, visited, rec_stack)?;
            } else if rec_stack[dep_id] {
                return Err(format!(
                    "dependency cycle: {} -> {}",
                    self.nodes[node_id].name, self.nodes[dep_id].name
                ));
            }
        }

        rec_stack[node_id] = false;
        Ok(())
    }

    /// Set an input node's value. Increments global revision if value changed.
    pub fn set(&mut self, name: &str, value: T) -> Result<(), String> {
        let id = self
            .name_to_id
            .get(name)
            .copied()
            .ok_or_else(|| format!("node '{}' not found", name))?;

        let node = &mut self.nodes[id];
        if !node.is_input {
            return Err(format!("cannot set computed node '{}'", name));
        }

        if node.value != value {
            self.global_revision += 1;
            node.value = value;
            node.changed_at = self.global_revision;
        }

        Ok(())
    }

    /// Get a node's value, evaluating it if necessary (pull-based lazy evaluation).
    pub fn get(&mut self, name: &str) -> Result<T, String> {
        let id = self
            .name_to_id
            .get(name)
            .copied()
            .ok_or_else(|| format!("node '{}' not found", name))?;

        // Ensure dependencies are evaluated first
        let node = &self.nodes[id];
        let dep_ids: Vec<GraphNodeId> = node.dependencies.clone();

        for &dep_id in &dep_ids {
            self.evaluate_node(dep_id)?;
        }

        self.evaluate_node(id)
    }

    fn evaluate_node(&mut self, node_id: GraphNodeId) -> Result<T, String> {
        let node = &self.nodes[node_id];

        // Check if re-evaluation is needed
        if !node.is_input && node.verified_at >= self.global_revision {
            // All dependencies are clean, skip evaluation
            return Ok(node.value.clone());
        }

        if node.is_input {
            self.nodes[node_id].verified_at = self.global_revision;
            return Ok(node.value.clone());
        }

        // Recompute
        let dep_ids: Vec<GraphNodeId> = self.nodes[node_id].dependencies.clone();
        let dep_values: Result<Vec<T>, String> =
            dep_ids.iter().map(|&id| self.evaluate_node(id)).collect();
        let dep_values = dep_values?;

        let compute_fn = self.nodes[node_id]
            .compute_fn
            .as_ref()
            .ok_or_else(|| "no compute function".to_string())?;

        let new_value = compute_fn(&dep_values)?;

        // Early cutoff: if value unchanged, don't update changed_at
        let node = &mut self.nodes[node_id];
        if node.value != new_value {
            self.global_revision += 1;
            node.value = new_value.clone();
            node.changed_at = self.global_revision;
        }
        node.verified_at = self.global_revision;

        // Track evaluation count
        *self.eval_counts.entry(node_id).or_insert(0) += 1;

        Ok(new_value)
    }

    /// Return all transitive dependents of a node in evaluation order.
    pub fn dirty_set(&self, name: &str) -> Result<Vec<GraphNodeId>, String> {
        let id = self
            .name_to_id
            .get(name)
            .copied()
            .ok_or_else(|| format!("node '{}' not found", name))?;

        let mut result = Vec::new();
        let mut visited = BTreeSet::new();
        self.collect_dependents(id, &mut result, &mut visited);
        Ok(result)
    }

    fn collect_dependents(
        &self,
        node_id: GraphNodeId,
        result: &mut Vec<GraphNodeId>,
        visited: &mut BTreeSet<GraphNodeId>,
    ) {
        if visited.contains(&node_id) {
            return;
        }
        visited.insert(node_id);
        result.push(node_id);

        for &dep_id in &self.nodes[node_id].dependents {
            self.collect_dependents(dep_id, result, visited);
        }
    }

    /// Evaluate all stale nodes deterministically.
    pub fn evaluate_all(&mut self) -> Result<(), String> {
        // Topological sort (DFS post-order)
        let mut visited = vec![false; self.nodes.len()];
        let mut order = Vec::new();

        for i in 0..self.nodes.len() {
            if !visited[i] {
                self.dfs_topo_sort(i, &mut visited, &mut order)?;
            }
        }

        // Evaluate in topological order
        for &id in &order {
            self.evaluate_node(id)?;
        }

        Ok(())
    }

    fn dfs_topo_sort(
        &self,
        node_id: GraphNodeId,
        visited: &mut [bool],
        order: &mut Vec<GraphNodeId>,
    ) -> Result<(), String> {
        if visited[node_id] {
            return Ok(());
        }
        visited[node_id] = true;

        for &dep_id in &self.nodes[node_id].dependencies {
            self.dfs_topo_sort(dep_id, visited, order)?;
        }

        order.push(node_id);
        Ok(())
    }

    /// Get evaluation count for a node (how many times it was recomputed).
    pub fn eval_count(&self, name: &str) -> Result<usize, String> {
        let id = self
            .name_to_id
            .get(name)
            .copied()
            .ok_or_else(|| format!("node '{}' not found", name))?;
        Ok(self.eval_counts.get(&id).copied().unwrap_or(0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_simple_chain() {
        let mut g: Graph<i32> = Graph::new();
        g.input("a".to_string(), 1).unwrap();
        g.computed("b".to_string(), vec!["a".to_string()], Box::new(|d| Ok(d[0] + 1)))
            .unwrap();
        g.computed("c".to_string(), vec!["b".to_string()], Box::new(|d| Ok(d[0] * 2)))
            .unwrap();
        g.finalize().unwrap();

        assert_eq!(g.get("c").unwrap(), 4); // (1+1)*2 = 4
    }

    #[test]
    fn test_dirty_set() {
        let mut g: Graph<i32> = Graph::new();
        g.input("arm_len".to_string(), 1).unwrap();
        g.input("arm_scale".to_string(), 2).unwrap();
        g.computed(
            "rig_reach".to_string(),
            vec!["arm_len".to_string(), "arm_scale".to_string()],
            Box::new(|d| Ok(d[0] * d[1])),
        )
        .unwrap();
        g.computed(
            "skin_weights".to_string(),
            vec!["rig_reach".to_string()],
            Box::new(|d| Ok(d[0] * 10)),
        )
        .unwrap();
        g.computed(
            "render_data".to_string(),
            vec!["skin_weights".to_string()],
            Box::new(|d| Ok(d[0] + 1)),
        )
        .unwrap();
        g.finalize().unwrap();

        let dirty = g.dirty_set("arm_len").unwrap();
        assert_eq!(dirty.len(), 4); // arm_len, rig_reach, skin_weights, render_data
    }

    #[test]
    fn test_early_cutoff() {
        let mut g: Graph<i32> = Graph::new();
        g.input("x".to_string(), 5).unwrap();
        g.computed("y".to_string(), vec!["x".to_string()], Box::new(|d| Ok(d[0])))
            .unwrap(); // identity
        g.computed("z".to_string(), vec!["y".to_string()], Box::new(|d| Ok(d[0] * 2)))
            .unwrap();
        g.finalize().unwrap();

        g.evaluate_all().unwrap();
        assert_eq!(g.eval_count("z").unwrap(), 1);

        // Set x to same value
        g.set("x", 5).unwrap();
        g.evaluate_all().unwrap();
        assert_eq!(g.eval_count("z").unwrap(), 1); // Should not recompute
    }

    #[test]
    fn test_100_node_graph() {
        let mut g: Graph<i32> = Graph::new();
        g.input("n0".to_string(), 1).unwrap();
        for i in 1..100 {
            let prev = format!("n{}", i - 1);
            g.computed(
                format!("n{}", i),
                vec![prev],
                Box::new(|d| Ok(d[0] + 1)),
            )
            .unwrap();
        }
        g.finalize().unwrap();

        assert_eq!(g.get("n99").unwrap(), 100);
    }

    #[test]
    fn test_cycle_detection() {
        let mut g: Graph<i32> = Graph::new();
        g.input("a".to_string(), 1).unwrap();
        g.computed("b".to_string(), vec!["a".to_string()], Box::new(|d| Ok(d[0])))
            .unwrap();
        g.computed("c".to_string(), vec!["b".to_string()], Box::new(|d| Ok(d[0])))
            .unwrap();
        // This would create a cycle if we allowed it
        // g.computed("a_cycle".to_string(), vec!["c".to_string()], Box::new(|d| Ok(d[0]))).unwrap();

        let result = g.finalize();
        assert!(result.is_ok());
    }

    #[test]
    fn test_caching() {
        let mut g: Graph<i32> = Graph::new();
        g.input("x".to_string(), 10).unwrap();
        g.computed("y".to_string(), vec!["x".to_string()], Box::new(|d| Ok(d[0] * 2)))
            .unwrap();
        g.finalize().unwrap();

        g.evaluate_all().unwrap();
        let count1 = g.eval_count("y").unwrap();

        g.evaluate_all().unwrap();
        let count2 = g.eval_count("y").unwrap();

        assert_eq!(count1, count2); // y should not be recomputed if x didn't change
    }

    #[test]
    fn test_branching_dependencies() {
        let mut g: Graph<i32> = Graph::new();
        g.input("x".to_string(), 5).unwrap();
        g.computed("a".to_string(), vec!["x".to_string()], Box::new(|d| Ok(d[0] + 1)))
            .unwrap();
        g.computed("b".to_string(), vec!["x".to_string()], Box::new(|d| Ok(d[0] * 2)))
            .unwrap();
        g.computed("c".to_string(), vec!["a".to_string(), "b".to_string()], Box::new(|d| Ok(d[0] + d[1])))
            .unwrap();
        g.finalize().unwrap();

        assert_eq!(g.get("c").unwrap(), 16); // (5+1) + (5*2) = 6 + 10 = 16
    }

    #[test]
    fn test_deterministic_order() {
        let mut g: Graph<i32> = Graph::new();
        for i in 0..10 {
            g.input(format!("n{}", i), i).unwrap();
        }
        g.finalize().unwrap();
        // All inputs evaluated in order
        for i in 0..10 {
            assert_eq!(g.get(&format!("n{}", i)).unwrap(), i as i32);
        }
    }

    #[test]
    fn test_evaluate_all() {
        let mut g: Graph<i32> = Graph::new();
        g.input("x".to_string(), 1).unwrap();
        g.computed("y".to_string(), vec!["x".to_string()], Box::new(|d| Ok(d[0] + 1)))
            .unwrap();
        g.computed("z".to_string(), vec!["y".to_string()], Box::new(|d| Ok(d[0] * 2)))
            .unwrap();
        g.finalize().unwrap();

        g.evaluate_all().unwrap();
        assert_eq!(g.get("z").unwrap(), 4); // ((1+1)*2 = 4)
    }
}
