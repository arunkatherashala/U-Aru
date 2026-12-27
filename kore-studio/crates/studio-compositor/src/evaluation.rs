//! Compositor evaluation engine

use crate::nodes::NodeId;
use std::collections::HashMap;

/// Evaluates compositor graphs
pub struct CompositorEvaluator {
    cache: HashMap<NodeId, Vec<f32>>,
}

impl CompositorEvaluator {
    /// Create a new evaluator
    pub fn new() -> Self {
        Self {
            cache: HashMap::new(),
        }
    }

    /// Clear cache
    pub fn clear_cache(&mut self) {
        self.cache.clear();
    }

    /// Evaluate a node
    pub fn evaluate(&mut self, _node_id: NodeId) -> crate::Result<Vec<f32>> {
        // Placeholder: Return dummy data
        Ok(vec![0.5; 100])
    }
}

impl Default for CompositorEvaluator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_evaluator_creation() {
        let evaluator = CompositorEvaluator::new();
        assert_eq!(evaluator.cache.len(), 0);
    }
}
