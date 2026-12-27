//! Evaluation graph: change one input, recompute only what depends on it.

use crate::{CoreError, Result};
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

/// Identifier for a node in the graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GraphNodeId(pub u32);

/// A single node in the evaluation graph.
struct Node<T: Clone + PartialEq> {
    name: String,
    deps: Vec<GraphNodeId>,
    compute: Option<Arc<dyn Fn(&[T]) -> Result<T> + Send + Sync>>,
    value: Option<T>,
    changed_at: u64,
    verified_at: u64,
    evals: u64,
}

/// A DAG-based evaluation graph with caching.
pub struct Graph<T: Clone + PartialEq> {
    nodes: Vec<Node<T>>,
    index: HashMap<String, GraphNodeId>,
    revision: u64,
    order: Vec<GraphNodeId>,
    dependents: Vec<Vec<GraphNodeId>>,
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
    pub fn input(&mut self, name: &str, value: T) -> Result<GraphNodeId> {
        self.add_node(name.to_string(), Vec::new(), None, Some(value))
    }

    /// Adds a computed node.
    pub fn computed<F>(
        &mut self,
        name: &str,
        deps: Vec<String>,
        f: F,
    ) -> Result<GraphNodeId>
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
    ) -> Result<GraphNodeId> {
        if self.finalized {
            return Err(CoreError::Invalid("graph is finalized; cannot add nodes".into()));
        }
        if self.index.contains_key(&name) {
            return Err(CoreError::Invalid(format!("node '{}' already exists", name)));
        }

        let id = GraphNodeId(self.nodes.len() as u32);
        self.index.insert(name.clone(), id);
        self.nodes.push(Node {
            name,
            deps: vec![],
            compute,
            value,
            changed_at: 0,
            verified_at: 0,
            evals: 0,
        });

        self.nodes[id.0 as usize].deps = deps.iter().map(|_| GraphNodeId(0)).collect();
        for (i, dep_name) in deps.into_iter().enumerate() {
            if let Some(&dep_id) = self.index.get(&dep_name) {
                self.nodes[id.0 as usize].deps[i] = dep_id;
            } else {
                self.nodes[id.0 as usize].deps[i] = GraphNodeId(u32::MAX);
            }
        }

        Ok(id)
    }

    /// Finalizes the graph.
    pub fn finalize(&mut self) -> Result<()> {
        if self.finalized {
            return Ok(());
        }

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

        let mut state = vec![0u8; self.nodes.len()];
        let mut order = Vec::new();
        let mut path: Vec<GraphNodeId> = Vec::new();

        fn visit<T: Clone + PartialEq>(
            graph: &Graph<T>,
            id: GraphNodeId,
            state: &mut [u8],
            order: &mut Vec<GraphNodeId>,
            path: &mut Vec<GraphNodeId>,
        ) -> Result<()> {
            match state[id.0 as usize] {
                2 => return Ok(()),
                1 => {
                    let start = path.iter().position(|p| *p == id).unwrap_or(0);
                    let mut cycle_names: Vec<&str> = path[start..]
                        .iter()
                        .map(|i| graph.nodes[i.0 as usize].name.as_str())
                        .collect();
                    cycle_names.push(&graph.nodes[id.0 as usize].name);
                    return Err(CoreError::Cycle(cycle_names.join(" -> ")));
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

        let mut by_name: Vec<GraphNodeId> = (0..self.nodes.len()).map(|i| GraphNodeId(i as u32)).collect();
        by_name.sort_by(|a, b| {
            self.nodes[a.0 as usize].name.cmp(&self.nodes[b.0 as usize].name)
        });

        for id in by_name {
            visit(self, id, &mut state, &mut order, &mut path)?;
        }

        self.dependents = vec![Vec::new(); self.nodes.len()];
        for (i, node) in self.nodes.iter().enumerate() {
            for dep in &node.deps {
                self.dependents[dep.0 as usize].push(GraphNodeId(i as u32));
            }
        }

        self.order = order;
        self.finalized = true;
        self.revision = 1;

        for node in &mut self.nodes {
            if node.compute.is_none() {
                node.changed_at = 1;
                node.verified_at = 1;
            }
        }

        Ok(())
    }

    /// Sets an input value.
    pub fn set(&mut self, name: &str, value: T) -> Result<()> {
        if !self.finalized {
            return Err(CoreError::Invalid("graph not finalized".into()));
        }

        let id = *self
            .index
            .get(name)
            .ok_or_else(|| CoreError::NotFound(name.to_string()))?;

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

    /// Gets the value of a node.
    pub fn get(&mut self, name: &str) -> Result<T> {
        if !self.finalized {
            return Err(CoreError::Invalid("graph not finalized".into()));
        }

        let id = *self
            .index
            .get(name)
            .ok_or_else(|| CoreError::NotFound(name.to_string()))?;

        self.ensure(id)?;
        Ok(self.nodes[id.0 as usize]
            .value
            .clone()
            .ok_or_else(|| CoreError::NotFound(name.to_string()))?)
    }

    fn ensure(&mut self, id: GraphNodeId) -> Result<()> {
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

    /// Everything that depends on `name`.
    pub fn dirty_set(&self, name: &str) -> Result<Vec<String>> {
        if !self.finalized {
            return Err(CoreError::Invalid("graph not finalized".into()));
        }

        let id = *self
            .index
            .get(name)
            .ok_or_else(|| CoreError::NotFound(name.to_string()))?;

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

    /// Evaluates all stale nodes.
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

    /// How many times a node was evaluated.
    pub fn eval_count(&self, name: &str) -> Result<u64> {
        let id = *self
            .index
            .get(name)
            .ok_or_else(|| CoreError::NotFound(name.to_string()))?;
        Ok(self.nodes[id.0 as usize].evals)
    }

    /// Returns the evaluation order.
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
        g.computed("b", vec!["a".to_string()], |vals| Ok(vals[0] * 2.0)).unwrap();
        g.computed("c", vec!["b".to_string()], |vals| Ok(vals[0] + 1.0)).unwrap();
        g.finalize().unwrap();
        assert_eq!(g.get("c").unwrap(), 3.0);
    }

    #[test]
    fn test_caching() {
        let mut g: Graph<i32> = Graph::new();
        g.input("x", 5).unwrap();
        g.computed("y", vec!["x".to_string()], |vals| Ok(vals[0] * 2)).unwrap();
        g.finalize().unwrap();
        g.get("y").unwrap();
        assert_eq!(g.eval_count("y").unwrap(), 1);
        g.get("y").unwrap();
        assert_eq!(g.eval_count("y").unwrap(), 1);
    }

    #[test]
    fn test_dirty_set() {
        let mut g: Graph<i32> = Graph::new();
        g.input("root", 1).unwrap();
        g.computed("a", vec!["root".to_string()], |vals| Ok(vals[0])).unwrap();
        g.computed("b", vec!["root".to_string()], |vals| Ok(vals[0])).unwrap();
        g.finalize().unwrap();
        let dirty = g.dirty_set("root").unwrap();
        assert!(dirty.contains(&"a".to_string()));
        assert!(dirty.contains(&"b".to_string()));
    }

    #[test]
    fn test_1000_nodes() {
        let mut g: Graph<i32> = Graph::new();
        g.input("n0", 1).unwrap();
        for i in 1..1000 {
            let prev = format!("n{}", i - 1);
            let curr = format!("n{}", i);
            g.computed(&curr, vec![prev], |vals| Ok(vals[0] + 1)).unwrap();
        }
        g.finalize().unwrap();
        let start = std::time::Instant::now();
        let val = g.get("n999").unwrap();
        let elapsed = start.elapsed();
        assert_eq!(val, 1000);
        println!("1000-node evaluation: {:?}", elapsed);
        assert!(elapsed.as_millis() < 100);
    }
}
