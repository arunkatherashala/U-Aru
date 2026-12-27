//! Node evaluation: Topological sort, memoization.
use crate::node_graph::{Node, NodeGraph, NodeId, SocketType};
use std::collections::{HashMap, VecDeque};

#[derive(Debug, Clone, PartialEq)]
pub struct EvalResult {
    pub node_id: NodeId,
    pub value: Vec<f32>,
}

#[derive(Debug, Clone)]
pub struct EvalCache {
    cache: HashMap<NodeId, Vec<f32>>,
}

pub struct GraphEvaluator {
    cache: EvalCache,
}

impl EvalResult {
    pub fn new(node_id: NodeId, value: Vec<f32>) -> Self {
        EvalResult { node_id, value }
    }
}

impl EvalCache {
    pub fn new() -> Self {
        EvalCache { cache: HashMap::new() }
    }

    pub fn get(&self, node_id: NodeId) -> Option<&Vec<f32>> {
        self.cache.get(&node_id)
    }

    pub fn insert(&mut self, node_id: NodeId, value: Vec<f32>) {
        self.cache.insert(node_id, value);
    }

    pub fn clear(&mut self) {
        self.cache.clear();
    }

    pub fn size(&self) -> usize {
        self.cache.len()
    }
}

impl Default for EvalCache {
    fn default() -> Self {
        Self::new()
    }
}

impl GraphEvaluator {
    pub fn new() -> Self {
        GraphEvaluator { cache: EvalCache::new() }
    }

    pub fn topological_sort(&self, graph: &NodeGraph) -> Result<Vec<NodeId>, String> {
        let mut in_degree: HashMap<NodeId, usize> = HashMap::new();
        let mut adjacency: HashMap<NodeId, Vec<NodeId>> = HashMap::new();

        for node in graph.nodes() {
            in_degree.insert(node.id, 0);
            adjacency.insert(node.id, Vec::new());
        }

        for edge in graph.edges() {
            if let Some(adj) = adjacency.get_mut(&edge.from.node) {
                adj.push(edge.to.node);
            }
            if let Some(d) = in_degree.get_mut(&edge.to.node) {
                *d += 1;
            }
        }

        let mut queue: VecDeque<_> = in_degree.iter().filter(|(_, &d)| d == 0).map(|(id, _)| *id).collect();
        let mut sorted = Vec::new();

        while let Some(node) = queue.pop_front() {
            sorted.push(node);
            if let Some(neighbors) = adjacency.get(&node) {
                for &n in neighbors {
                    if let Some(d) = in_degree.get_mut(&n) {
                        *d -= 1;
                        if *d == 0 { queue.push_back(n); }
                    }
                }
            }
        }

        if sorted.len() != graph.node_count() {
            Err("Cycle".to_string())
        } else {
            Ok(sorted)
        }
    }

    pub fn evaluate_node(&mut self, graph: &NodeGraph, node_id: NodeId) -> Result<Vec<f32>, String> {
        if let Some(c) = self.cache.get(node_id) {
            return Ok(c.clone());
        }

        let node = graph.get_node(node_id).ok_or("Not found")?;
        if !node.enabled {
            return Ok(vec![]);
        }

        let result = vec![1.0; 4];
        self.cache.insert(node_id, result.clone());
        Ok(result)
    }

    pub fn evaluate(&mut self, graph: &NodeGraph) -> Result<Vec<EvalResult>, String> {
        self.cache.clear();
        let sorted = self.topological_sort(graph)?;
        let mut results = Vec::new();
        for node_id in sorted {
            let value = self.evaluate_node(graph, node_id)?;
            results.push(EvalResult::new(node_id, value));
        }
        Ok(results)
    }

    pub fn clear_cache(&mut self) {
        self.cache.clear();
    }

    pub fn cache_size(&self) -> usize {
        self.cache.size()
    }
}

impl Default for GraphEvaluator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_topological_sort() {
        let mut g = NodeGraph::new();
        let n1 = g.add_node("A".to_string(), "X".to_string());
        let n2 = g.add_node("B".to_string(), "Y".to_string());
        let o = g.get_node_mut(n1).unwrap().add_output(SocketType::Float, "o".to_string());
        let i = g.get_node_mut(n2).unwrap().add_input(SocketType::Float, "i".to_string());
        g.connect(o, i).unwrap();
        let ev = GraphEvaluator::new();
        let s = ev.topological_sort(&g).unwrap();
        assert_eq!(s.len(), 2);
        assert_eq!(s[0], n1);
    }

    #[test]
    fn test_cache() {
        let mut c = EvalCache::new();
        c.insert(NodeId(1), vec![1.0]);
        assert_eq!(c.size(), 1);
        assert!(c.get(NodeId(1)).is_some());
        c.clear();
        assert_eq!(c.size(), 0);
    }

    #[test]
    fn test_eval() {
        let mut g = NodeGraph::new();
        let n = g.add_node("N".to_string(), "T".to_string());
        let mut ev = GraphEvaluator::new();
        let r = ev.evaluate_node(&g, n).unwrap();
        assert_eq!(r.len(), 4);
    }

    #[test]
    fn test_full_eval() {
        let mut g = NodeGraph::new();
        g.add_node("N".to_string(), "T".to_string());
        g.add_node("M".to_string(), "T".to_string());
        let mut ev = GraphEvaluator::new();
        let r = ev.evaluate(&g).unwrap();
        assert_eq!(r.len(), 2);
    }

    #[test]
    fn test_cycle() {
        let mut g = NodeGraph::new();
        let n1 = g.add_node("A".to_string(), "X".to_string());
        let n2 = g.add_node("B".to_string(), "Y".to_string());
        let o1 = g.get_node_mut(n1).unwrap().add_output(SocketType::Float, "o".to_string());
        let i1 = g.get_node_mut(n1).unwrap().add_input(SocketType::Float, "i".to_string());
        let o2 = g.get_node_mut(n2).unwrap().add_output(SocketType::Float, "o".to_string());
        let i2 = g.get_node_mut(n2).unwrap().add_input(SocketType::Float, "i".to_string());
        g.connect(o1, i2).unwrap();
        g.connect(o2, i1).unwrap();
        let ev = GraphEvaluator::new();
        assert!(ev.topological_sort(&g).is_err());
    }
}
