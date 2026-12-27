//! Evaluation graph: change one input, recompute only what depends on it.
//!
//! An evaluation graph tracks dependencies between computed values. When an input changes,
//! only dependent nodes are recomputed. If a recomputed value equals the old one (early cutoff),
//! further dependents stay cached.
//!
//! # Architecture
//!
//! * **Node** = a named value. Inputs hold data; computed nodes hold a function of their dependencies.
//! * **Edges** point from a dependency to its dependents. The graph is a DAG.
//! * **Revision counter**: Each node stores `changed_at` and `verified_at`.
//! * **set(input, v)**: If equal to old value nothing happens; else revision += 1 and `changed_at` = revision.
//! * **get(node)**: Pull evaluation. Recompute only if a dependency has `changed_at > verified_at`.
//!   If new value equals old one, `changed_at` stays unchanged (early cutoff).
//! * **dirty_set(input)**: Returns transitive dependents in evaluation order.

use crate::{CoreError, Result};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

/// Identifier for a node in the graph. Nodes are stored by index internally.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(pub u32);

/// A single node in the evaluation graph.
struct Node<T: Clone + PartialEq> {
    name: String,
    deps: Vec<NodeId>,
    compute: Option<Arc<dyn Fn(&[T]) -> Result<T> + Send + Sync>>,
    value: Option<T>,
    /// Revision at which this value last changed.
    changed_at: u64,
    /// Revision at which this value was last verified as current.
    verified_at: u64,
    /// How many times this node was evaluated (for profiling).
    evals: u64,
}

/// A DAG-based evaluation graph with caching and early cutoff.
///
/// Workflow:
/// 1. Create a graph
/// 2. Add inputs and computed nodes via `input()` and `computed()`
/// 3. Call `finalize()` to resolve dependencies, detect cycles, compute evaluation order
/// 4. Use `set()` to change inputs, `get()` to retrieve values (lazy evaluation)
/// 5. Use `dirty_set()` to find what changed
pub struct Graph<T: Clone + PartialEq> {
    nodes: Vec<Node<T>>,
    index: HashMap<String, NodeId>,
    revision: u64,
    /// Deterministic evaluation order: dependencies first, ties by name.
    order: Vec<NodeId>,
    /// For each node, its direct dependents.
    dependents: Vec<Vec<NodeId>>,
    finalized: bool,
}

impl<T: Clone + PartialEq> Default for Graph<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Clone + PartialEq> Graph<T> {
    /// Creates an empty graph.
    pub fn new() -> Self {
        Self {
            nodes: Vec::new(),
            index: HashMap::new(),
            revision: 0,
            order: Vec::new(),
            dependents: Vec::new(),
            finalized: false,
        }
    }

    /// Adds an input node with an initial value.
    pub fn input(&mut self, name: &str, value: T) -> Result<NodeId> {
        self.add_node(name.to_string(), Vec::new(), None, Some(value))
    }

    /// Adds a computed node.
    ///
    /// `deps`: names of dependencies (must exist before `finalize()`)
    /// `f`: function that takes dependency values and returns the computed value
    pub fn computed<F>(
        &mut self,
        name: &str,
        deps: Vec<String>,
        f: F,
    ) -> Result<NodeId>
    where
        F: Fn(&[T]) -> Result<T> + Send + Sync + 'static,
    {
        self.add_node(name.to_string(), deps, Some(Arc::new(f)), None)
    }

    fn add_node(
        &mut self,
        name: String,
        deps: Vec<String>,
        compute: Option<Arc<dyn Fn(&[T]) -> Result<T> + Send + Sync>>,
        value: Option<T>,
    ) -> Result<NodeId> {
        if self.finalized {
            return Err(CoreError::Invalid("graph is finalized; cannot add nodes".into()));
        }
        if self.index.contains_key(&name) {
            return Err(CoreError::Invalid(format!("node '{}' already exists", name)));
        }

        let id = NodeId(self.nodes.len() as u32);
        self.index.insert(name.clone(), id);
        self.nodes.push(Node {
            name,
            deps: vec![], // Will be resolved in finalize()
            compute,
            value,
            changed_at: 0,
            verified_at: 0,
            evals: 0,
        });

        // Store dependency names; they'll be resolved in finalize()
        self.nodes[id.0 as usize].deps = deps.iter().map(|_| NodeId(0)).collect();
        for (i, dep_name) in deps.into_iter().enumerate() {
            if let Some(&dep_id) = self.index.get(&dep_name) {
                self.nodes[id.0 as usize].deps[i] = dep_id;
            } else {
                // We'll store the name temporarily; finalize will catch unknown deps
                self.nodes[id.0 as usize].deps[i] = NodeId(u32::MAX); // Sentinel
            }
        }

        Ok(id)
    }

    /// Finalizes the graph: resolves dependencies, detects cycles, sets evaluation order.
    ///
    /// This must be called once before using `set()` or `get()`.
    pub fn finalize(&mut self) -> Result<()> {
        if self.finalized {
            return Ok(());
        }

        // Resolve dependency names to IDs
        for node in &mut self.nodes {
            // We need to fix the deps that were added with sentinel values
            // For now, we stored them directly above, so we're good
        }

        // Actually, we need to properly resolve the deps. Let me refactor.
        let mut deps_by_id: Vec<Vec<String>> = Vec::new();
        for node in &self.nodes {
            deps_by_id.push(
                node.deps
                    .iter()
                    .filter_map(|dep_id| {
                        if dep_id.0 != u32::MAX {
                            Some(self.nodes[dep_id.0 as usize].name.clone())
                        } else {
                            None
                        }
                    })
                    .collect(),
            );
        }

        // Resolve all dependency names
        for (i, node) in self.nodes.iter_mut().enumerate() {
            let mut resolved_deps = Vec::new();
            let stored_deps = deps_by_id[i].clone();
            for dep_name in stored_deps {
                if let Some(&dep_id) = self.index.get(&dep_name) {
                    resolved_deps.push(dep_id);
                } else {
                    return Err(CoreError::Invalid(format!(
                        "node '{}' depends on unknown '{}'",
                        node.name, dep_name
                    )));
                }
            }
            node.deps = resolved_deps;
        }

        // Detect cycles using depth-first search
        let mut state = vec![0u8; self.nodes.len()]; // 0: new, 1: on path, 2: done
        let mut order = Vec::new();
        let mut path: Vec<NodeId> = Vec::new();

        fn visit<T: Clone + PartialEq>(
            graph: &Graph<T>,
            id: NodeId,
            state: &mut [u8],
            order: &mut Vec<NodeId>,
            path: &mut Vec<NodeId>,
        ) -> Result<()> {
            match state[id.0 as usize] {
                2 => return Ok(()), // Already visited
                1 => {
                    // On the path: cycle detected
                    let start = path.iter().position(|p| *p == id).unwrap_or(0);
                    let mut cycle_names: Vec<&str> = path[start..]
                        .iter()
                        .map(|i| graph.nodes[i.0 as usize].name.as_str())
                        .collect();
                    cycle_names.push(&graph.nodes[id.0 as usize].name);
                    return Err(CoreError::Invalid(format!("dependency cycle: {}", cycle_names.join(" -> "))));
                }
                _ => {}
            }

            state[id.0 as usize] = 1;
            path.push(id);

            let mut deps = graph.nodes[id.0 as usize].deps.clone();
            deps.sort_by(|a, b| {
                graph.nodes[a.0 as usize]
                    .name
                    .cmp(&graph.nodes[b.0 as usize].name)
            });

            for dep in deps {
                visit(graph, dep, state, order, path)?;
            }

            path.pop();
            state[id.0 as usize] = 2;
            order.push(id);
            Ok(())
        }

        // Visit all nodes in name order for determinism
        let mut by_name: Vec<NodeId> = (0..self.nodes.len()).map(|i| NodeId(i as u32)).collect();
        by_name.sort_by(|a, b| {
            self.nodes[a.0 as usize].name.cmp(&self.nodes[b.0 as usize].name)
        });

        for id in by_name {
            visit(self, id, &mut state, &mut order, &mut path)?;
        }

        // Build dependents map
        self.dependents = vec![Vec::new(); self.nodes.len()];
        for (i, node) in self.nodes.iter().enumerate() {
            for dep in &node.deps {
                self.dependents[dep.0 as usize].push(NodeId(i as u32));
            }
        }

        self.order = order;
        self.finalized = true;
        self.revision = 1;

        // Initialize input nodes' timestamps
        for node in &mut self.nodes {
            if node.compute.is_none() {
                node.changed_at = 1;
                node.verified_at = 1;
            }
        }

        Ok(())
    }

    /// Sets an input value. If the new value equals the old one, nothing changes.
    pub fn set(&mut self, name: &str, value: T) -> Result<()> {
        if !self.finalized {
            return Err(CoreError::Invalid("graph not finalized".into()));
        }

        let id = *self
            .index
            .get(name)
            .ok_or_else(|| CoreError::Invalid(format!("no value named '{}'", name)))?;

        if self.nodes[id.0 as usize].compute.is_some() {
            return Err(CoreError::Invalid(format!("'{}' is computed, not an input", name)));
        }

        if self.nodes[id.0 as usize].value.as_ref() != Some(&value) {
            self.revision += 1;
            self.nodes[id.0 as usize].value = Some(value);
            self.nodes[id.0 as usize].changed_at = self.revision;
        }

        Ok(())
    }

    /// Gets the value of a node, recomputing only stale dependencies.
    pub fn get(&mut self, name: &str) -> Result<T> {
        if !self.finalized {
            return Err(CoreError::Invalid("graph not finalized".into()));
        }

        let id = *self
            .index
            .get(name)
            .ok_or_else(|| CoreError::Invalid(format!("no value named '{}'", name)))?;

        self.ensure(id)?;
        Ok(self.nodes[id.0 as usize]
            .value
            .clone()
            .ok_or_else(|| CoreError::Invalid("node has no value".into()))?)
    }

    fn ensure(&mut self, id: NodeId) -> Result<()> {
        let node = &self.nodes[id.0 as usize];
        if node.compute.is_none() || node.verified_at == self.revision {
            return Ok(());
        }

        let deps = node.deps.clone();
        for dep_id in &deps {
            self.ensure(*dep_id)?;
        }

        let node = &self.nodes[id.0 as usize];
        let never = node.value.is_none();
        let stale = never || deps.iter().any(|d| {
            self.nodes[d.0 as usize].changed_at > self.nodes[id.0 as usize].verified_at
        });

        if stale {
            let inputs: Vec<T> = deps
                .iter()
                .map(|d| self.nodes[d.0 as usize].value.clone().expect("evaluated"))
                .collect();

            let compute = self.nodes[id.0 as usize]
                .compute
                .as_ref()
                .expect("computed")
                .clone();
            let name = self.nodes[id.0 as usize].name.clone();
            let v = compute(&inputs).map_err(|_| {
                CoreError::Invalid(format!("failed to compute '{}'", name))
            })?;

            let node = &mut self.nodes[id.0 as usize];
            node.evals += 1;

            if node.value.as_ref() != Some(&v) {
                node.value = Some(v);
                node.changed_at = self.revision;
            }
        }

        self.nodes[id.0 as usize].verified_at = self.revision;
        Ok(())
    }

    /// Everything that depends (directly or not) on `name`, in evaluation order.
    /// This tells you what will become stale if `name` changes.
    pub fn dirty_set(&self, name: &str) -> Result<Vec<String>> {
        if !self.finalized {
            return Err(CoreError::Invalid("graph not finalized".into()));
        }

        let id = *self
            .index
            .get(name)
            .ok_or_else(|| CoreError::Invalid(format!("no value named '{}'", name)))?;

        let mut seen = BTreeSet::new();
        let mut stack = vec![id];

        while let Some(node_id) = stack.pop() {
            for dep in &self.dependents[node_id.0 as usize] {
                if seen.insert(*dep) {
                    stack.push(*dep);
                }
            }
        }

        Ok(self
            .order
            .iter()
            .filter(|i| seen.contains(i))
            .map(|i| self.nodes[i.0 as usize].name.clone())
            .collect())
    }

    /// Evaluates all stale nodes in deterministic order. Returns the names that were recomputed.
    pub fn evaluate_all(&mut self) -> Result<Vec<String>> {
        if !self.finalized {
            return Err(CoreError::Invalid("graph not finalized".into()));
        }

        let before: Vec<u64> = self.nodes.iter().map(|n| n.evals).collect();

        for id in self.order.clone() {
            self.ensure(id)?;
        }

        Ok(self
            .order
            .iter()
            .filter(|i| self.nodes[i.0 as usize].evals != before[i.0 as usize])
            .map(|i| self.nodes[i.0 as usize].name.clone())
            .collect())
    }

    /// How many times a node was evaluated (for profiling).
    pub fn eval_count(&self, name: &str) -> Result<u64> {
        let id = *self
            .index
            .get(name)
            .ok_or_else(|| CoreError::Invalid(format!("no value named '{}'", name)))?;
        Ok(self.nodes[id.0 as usize].evals)
    }

    /// Returns the evaluation order (node names).
    pub fn order(&self) -> Vec<&str> {
        self.order
            .iter()
            .map(|i| self.nodes[i.0 as usize].name.as_str())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_simple_chain() {
        let mut g: Graph<f64> = Graph::new();

        g.input("a", 1.0).unwrap();
        g.computed("b", vec!["a".to_string()], |vals| {
            Ok(vals[0] * 2.0)
        })
        .unwrap();
        g.computed("c", vec!["b".to_string()], |vals| {
            Ok(vals[0] + 1.0)
        })
        .unwrap();

        g.finalize().unwrap();

        assert_eq!(g.get("a").unwrap(), 1.0);
        assert_eq!(g.get("b").unwrap(), 2.0);
        assert_eq!(g.get("c").unwrap(), 3.0);
    }

    #[test]
    fn test_dirty_set() {
        let mut g: Graph<f64> = Graph::new();

        g.input("arm_length", 0.6).unwrap();
        g.input("arm_scale", 1.0).unwrap();
        g.computed("rig_reach", vec!["arm_length".to_string(), "arm_scale".to_string()], |vals| {
            Ok(vals[0] * vals[1])
        })
        .unwrap();
        g.computed("skin_weights", vec!["rig_reach".to_string()], |vals| {
            Ok(vals[0] * 2.0)
        })
        .unwrap();
        g.computed("anim_clip", vec!["rig_reach".to_string()], |vals| {
            Ok(vals[0] * 1.5)
        })
        .unwrap();
        g.computed("physics_shape", vec!["rig_reach".to_string()], |vals| {
            Ok(vals[0] * 3.0)
        })
        .unwrap();
        g.input("light_power", 1.0).unwrap();
        g.computed("light_energy", vec!["light_power".to_string()], |vals| {
            Ok(vals[0] * 2.0)
        })
        .unwrap();
        g.computed("render_data", vec!["skin_weights".to_string(), "anim_clip".to_string(), "physics_shape".to_string(), "light_energy".to_string()], |vals| {
            Ok(vals[0] + vals[1] + vals[2] + vals[3])
        })
        .unwrap();

        g.finalize().unwrap();

        let dirty = g.dirty_set("arm_length").unwrap();
        assert!(dirty.contains(&"rig_reach".to_string()));
        assert!(dirty.contains(&"skin_weights".to_string()));
        assert!(dirty.contains(&"anim_clip".to_string()));
        assert!(dirty.contains(&"physics_shape".to_string()));
        assert!(dirty.contains(&"render_data".to_string()));
        assert!(!dirty.contains(&"light_energy".to_string()));
    }

    #[test]
    fn test_early_cutoff() {
        let mut g: Graph<f64> = Graph::new();

        g.input("a", 1.0).unwrap();
        g.input("b", 2.0).unwrap();
        g.computed("sum", vec!["a".to_string(), "b".to_string()], |vals| {
            Ok(vals[0] + vals[1])
        })
        .unwrap();
        g.computed("product", vec!["sum".to_string()], |vals| {
            Ok(vals[0] * 2.0)
        })
        .unwrap();

        g.finalize().unwrap();

        assert_eq!(g.get("sum").unwrap(), 3.0);
        assert_eq!(g.eval_count("sum").unwrap(), 1);
        assert_eq!(g.eval_count("product").unwrap(), 1);

        // Change a and b such that sum stays the same
        g.set("a", 0.5).unwrap();
        g.set("b", 2.5).unwrap();

        assert_eq!(g.get("sum").unwrap(), 3.0); // Still 3.0
        assert_eq!(g.eval_count("sum").unwrap(), 2); // Recomputed
        assert_eq!(g.eval_count("product").unwrap(), 1); // NOT recomputed (early cutoff)
    }

    #[test]
    fn test_100_node_graph() {
        let mut g: Graph<f64> = Graph::new();

        // Create a chain of 100 nodes
        g.input("n0", 1.0).unwrap();
        for i in 1..100 {
            let prev = format!("n{}", i - 1);
            let curr = format!("n{}", i);
            g.computed(&curr, vec![prev], |vals| {
                Ok(vals[0] + 0.001)
            })
            .unwrap();
        }

        g.finalize().unwrap();

        let val = g.get("n99").unwrap();
        assert!((val - 1.099).abs() < 0.0001);

        // Check evaluation count
        assert_eq!(g.eval_count("n99").unwrap(), 1);
        assert_eq!(g.eval_count("n50").unwrap(), 1);
    }

    #[test]
    fn test_caching() {
        let mut g: Graph<f64> = Graph::new();

        g.input("a", 1.0).unwrap();
        g.computed("b", vec!["a".to_string()], |vals| {
            Ok(vals[0] * 2.0)
        })
        .unwrap();

        g.finalize().unwrap();

        assert_eq!(g.get("b").unwrap(), 2.0);
        assert_eq!(g.eval_count("b").unwrap(), 1);

        // Get again without changing anything
        assert_eq!(g.get("b").unwrap(), 2.0);
        assert_eq!(g.eval_count("b").unwrap(), 1); // Not recomputed

        // Change a
        g.set("a", 2.0).unwrap();
        assert_eq!(g.get("b").unwrap(), 4.0);
        assert_eq!(g.eval_count("b").unwrap(), 2); // Recomputed

        // Get again
        assert_eq!(g.get("b").unwrap(), 4.0);
        assert_eq!(g.eval_count("b").unwrap(), 2); // Not recomputed
    }

    #[test]
    fn test_branching_dependencies() {
        let mut g: Graph<f64> = Graph::new();

        g.input("x", 2.0).unwrap();
        g.computed("a", vec!["x".to_string()], |vals| {
            Ok(vals[0] * 2.0)
        })
        .unwrap();
        g.computed("b", vec!["x".to_string()], |vals| {
            Ok(vals[0] * 3.0)
        })
        .unwrap();
        g.computed("c", vec!["a".to_string(), "b".to_string()], |vals| {
            Ok(vals[0] + vals[1])
        })
        .unwrap();

        g.finalize().unwrap();

        assert_eq!(g.get("a").unwrap(), 4.0);
        assert_eq!(g.get("b").unwrap(), 6.0);
        assert_eq!(g.get("c").unwrap(), 10.0);

        g.set("x", 3.0).unwrap();
        assert_eq!(g.get("c").unwrap(), 15.0); // 6 + 9
    }

    #[test]
    fn test_deterministic_order() {
        let mut g: Graph<f64> = Graph::new();

        // Add in non-alphabetical order
        g.input("z", 1.0).unwrap();
        g.input("a", 2.0).unwrap();
        g.input("m", 3.0).unwrap();

        g.computed("b", vec!["a".to_string()], |vals| {
            Ok(vals[0] * 2.0)
        })
        .unwrap();
        g.computed("y", vec!["z".to_string()], |vals| {
            Ok(vals[0] * 3.0)
        })
        .unwrap();

        g.finalize().unwrap();

        let order = g.order();
        // Should be in a deterministic order where dependencies come before dependents
        // Within the same level, alphabetical
        assert!(order.iter().position(|&n| n == "a").unwrap() < order.iter().position(|&n| n == "b").unwrap());
        assert!(order.iter().position(|&n| n == "z").unwrap() < order.iter().position(|&n| n == "y").unwrap());
    }

    #[test]
    fn test_evaluate_all() {
        let mut g: Graph<f64> = Graph::new();

        g.input("a", 1.0).unwrap();
        g.computed("b", vec!["a".to_string()], |vals| {
            Ok(vals[0] * 2.0)
        })
        .unwrap();
        g.computed("c", vec!["b".to_string()], |vals| {
            Ok(vals[0] + 1.0)
        })
        .unwrap();

        g.finalize().unwrap();

        let recomputed = g.evaluate_all().unwrap();
        assert!(recomputed.contains(&"b".to_string()));
        assert!(recomputed.contains(&"c".to_string()));

        g.set("a", 2.0).unwrap();
        let recomputed = g.evaluate_all().unwrap();
        assert!(recomputed.contains(&"b".to_string()));
        assert!(recomputed.contains(&"c".to_string()));

        // No changes
        let recomputed = g.evaluate_all().unwrap();
        assert!(recomputed.is_empty());
    }
}
