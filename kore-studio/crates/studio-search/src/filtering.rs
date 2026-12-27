//! Filtering and faceting for search results.

use crate::indexing::{DocId, DocumentStore};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// A filter constraint for search results.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum FilterConstraint {
    /// Filter by exact category match
    Category(String),
    /// Filter by time range (min_timestamp, max_timestamp)
    TimeRange(u64, u64),
    /// Filter by minimum score
    MinScore(f32),
    /// Filter by document ID inclusion
    DocumentIds(Vec<DocId>),
    /// Custom predicate filter
    Custom(String),
}

/// A filter condition that can include multiple constraints.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FilterCondition {
    pub constraints: Vec<FilterConstraint>,
}

impl FilterCondition {
    /// Creates a new empty filter condition.
    pub fn new() -> Self {
        FilterCondition {
            constraints: Vec::new(),
        }
    }

    /// Adds a constraint to the filter.
    pub fn add_constraint(mut self, constraint: FilterConstraint) -> Self {
        self.constraints.push(constraint);
        self
    }

    /// Checks if a document satisfies all constraints.
    pub fn matches(&self, doc_id: DocId, store: &DocumentStore) -> bool {
        for constraint in &self.constraints {
            if !self.check_constraint(doc_id, constraint, store) {
                return false;
            }
        }
        true
    }

    fn check_constraint(&self, doc_id: DocId, constraint: &FilterConstraint, store: &DocumentStore) -> bool {
        match constraint {
            FilterConstraint::Category(cat) => {
                store
                    .get(doc_id)
                    .map(|doc| &doc.category == cat)
                    .unwrap_or(false)
            }
            FilterConstraint::TimeRange(min, max) => {
                store
                    .get(doc_id)
                    .map(|doc| doc.timestamp >= *min && doc.timestamp <= *max)
                    .unwrap_or(false)
            }
            FilterConstraint::MinScore(_) => true, // Applied elsewhere
            FilterConstraint::DocumentIds(ids) => ids.contains(&doc_id),
            FilterConstraint::Custom(_) => true, // Custom filters handled by application
        }
    }
}

impl Default for FilterCondition {
    fn default() -> Self {
        Self::new()
    }
}

/// Facet information for aggregating results.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Facet {
    pub name: String,
    pub values: HashMap<String, usize>,
}

impl Facet {
    /// Creates a new facet with the given name.
    pub fn new(name: String) -> Self {
        Facet {
            name,
            values: HashMap::new(),
        }
    }

    /// Adds a value to the facet.
    pub fn add_value(&mut self, value: String, count: usize) {
        *self.values.entry(value).or_insert(0) += count;
    }

    /// Gets the top N values for this facet.
    pub fn top_values(&self, n: usize) -> Vec<(String, usize)> {
        let mut values: Vec<_> = self.values.iter().collect();
        values.sort_by(|a, b| b.1.cmp(a.1));
        values
            .into_iter()
            .take(n)
            .map(|(k, v)| (k.clone(), *v))
            .collect()
    }
}

/// Filter and faceting engine.
pub struct FilterEngine {
    filter: FilterCondition,
}

impl FilterEngine {
    /// Creates a new filter engine.
    pub fn new() -> Self {
        FilterEngine {
            filter: FilterCondition::new(),
        }
    }

    /// Sets the filter condition.
    pub fn set_filter(mut self, filter: FilterCondition) -> Self {
        self.filter = filter;
        self
    }

    /// Applies the filter to a list of document IDs.
    pub fn apply_filter(&self, doc_ids: &[DocId], store: &DocumentStore) -> Vec<DocId> {
        doc_ids
            .iter()
            .filter(|&&doc_id| self.filter.matches(doc_id, store))
            .copied()
            .collect()
    }

    /// Generates a facet for a specific field.
    pub fn generate_facet(&self, field: &str, doc_ids: &[DocId], store: &DocumentStore) -> Facet {
        let mut facet = Facet::new(field.to_string());

        for &doc_id in doc_ids {
            if let Some(doc) = store.get(doc_id) {
                let value = match field {
                    "category" => doc.category.clone(),
                    "title" => doc.title.clone(),
                    _ => continue,
                };
                facet.add_value(value, 1);
            }
        }

        facet
    }

    /// Generates multiple facets at once.
    pub fn generate_facets(&self, fields: &[&str], doc_ids: &[DocId], store: &DocumentStore) -> Vec<Facet> {
        fields
            .iter()
            .map(|field| self.generate_facet(field, doc_ids, store))
            .collect()
    }
}

impl Default for FilterEngine {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::indexing::{DocMetadata, SearchIndex};

    fn create_test_store() -> DocumentStore {
        let mut store = DocumentStore::new();
        store.add(DocMetadata {
            id: DocId(1),
            title: "Rust Guide".to_string(),
            content: "content".to_string(),
            category: "tutorial".to_string(),
            timestamp: 100,
        });
        store.add(DocMetadata {
            id: DocId(2),
            title: "Python Guide".to_string(),
            content: "content".to_string(),
            category: "tutorial".to_string(),
            timestamp: 200,
        });
        store.add(DocMetadata {
            id: DocId(3),
            title: "Advanced Rust".to_string(),
            content: "content".to_string(),
            category: "advanced".to_string(),
            timestamp: 300,
        });
        store
    }

    #[test]
    fn test_filter_condition_new() {
        let filter = FilterCondition::new();
        assert_eq!(filter.constraints.len(), 0);
    }

    #[test]
    fn test_filter_condition_add_constraint() {
        let filter = FilterCondition::new()
            .add_constraint(FilterConstraint::Category("tutorial".to_string()));
        assert_eq!(filter.constraints.len(), 1);
    }

    #[test]
    fn test_filter_by_category() {
        let store = create_test_store();
        let filter = FilterCondition::new()
            .add_constraint(FilterConstraint::Category("tutorial".to_string()));

        assert!(filter.matches(DocId(1), &store));
        assert!(filter.matches(DocId(2), &store));
        assert!(!filter.matches(DocId(3), &store));
    }

    #[test]
    fn test_filter_by_time_range() {
        let store = create_test_store();
        let filter = FilterCondition::new()
            .add_constraint(FilterConstraint::TimeRange(100, 200));

        assert!(filter.matches(DocId(1), &store));
        assert!(filter.matches(DocId(2), &store));
        assert!(!filter.matches(DocId(3), &store));
    }

    #[test]
    fn test_filter_by_document_ids() {
        let store = create_test_store();
        let filter = FilterCondition::new()
            .add_constraint(FilterConstraint::DocumentIds(vec![DocId(1), DocId(3)]));

        assert!(filter.matches(DocId(1), &store));
        assert!(!filter.matches(DocId(2), &store));
        assert!(filter.matches(DocId(3), &store));
    }

    #[test]
    fn test_filter_multiple_constraints() {
        let store = create_test_store();
        let filter = FilterCondition::new()
            .add_constraint(FilterConstraint::Category("tutorial".to_string()))
            .add_constraint(FilterConstraint::TimeRange(100, 150));

        assert!(filter.matches(DocId(1), &store));
        assert!(!filter.matches(DocId(2), &store));
        assert!(!filter.matches(DocId(3), &store));
    }

    #[test]
    fn test_facet_new() {
        let facet = Facet::new("category".to_string());
        assert_eq!(facet.name, "category");
        assert_eq!(facet.values.len(), 0);
    }

    #[test]
    fn test_facet_add_value() {
        let mut facet = Facet::new("category".to_string());
        facet.add_value("tutorial".to_string(), 5);
        assert_eq!(facet.values.get("tutorial"), Some(&5));
    }

    #[test]
    fn test_facet_add_multiple_values() {
        let mut facet = Facet::new("category".to_string());
        facet.add_value("tutorial".to_string(), 3);
        facet.add_value("advanced".to_string(), 2);
        assert_eq!(facet.values.len(), 2);
    }

    #[test]
    fn test_facet_accumulation() {
        let mut facet = Facet::new("category".to_string());
        facet.add_value("tutorial".to_string(), 3);
        facet.add_value("tutorial".to_string(), 2);
        assert_eq!(facet.values.get("tutorial"), Some(&5));
    }

    #[test]
    fn test_facet_top_values() {
        let mut facet = Facet::new("category".to_string());
        facet.add_value("tutorial".to_string(), 10);
        facet.add_value("advanced".to_string(), 5);
        facet.add_value("basic".to_string(), 3);

        let top = facet.top_values(2);
        assert_eq!(top.len(), 2);
        assert_eq!(top[0].1, 10);
        assert_eq!(top[1].1, 5);
    }

    #[test]
    fn test_filter_engine_new() {
        let engine = FilterEngine::new();
        assert_eq!(engine.filter.constraints.len(), 0);
    }

    #[test]
    fn test_filter_engine_set_filter() {
        let filter = FilterCondition::new()
            .add_constraint(FilterConstraint::Category("tutorial".to_string()));
        let engine = FilterEngine::new().set_filter(filter);
        assert_eq!(engine.filter.constraints.len(), 1);
    }

    #[test]
    fn test_filter_engine_apply_filter() {
        let store = create_test_store();
        let filter = FilterCondition::new()
            .add_constraint(FilterConstraint::Category("tutorial".to_string()));
        let engine = FilterEngine::new().set_filter(filter);

        let all_docs = vec![DocId(1), DocId(2), DocId(3)];
        let filtered = engine.apply_filter(&all_docs, &store);

        assert_eq!(filtered.len(), 2);
        assert!(filtered.contains(&DocId(1)));
        assert!(filtered.contains(&DocId(2)));
    }

    #[test]
    fn test_filter_engine_generate_facet() {
        let store = create_test_store();
        let engine = FilterEngine::new();
        let doc_ids = vec![DocId(1), DocId(2), DocId(3)];

        let facet = engine.generate_facet("category", &doc_ids, &store);
        assert_eq!(facet.name, "category");
        assert_eq!(facet.values.len(), 2);
    }

    #[test]
    fn test_filter_engine_generate_facet_title() {
        let store = create_test_store();
        let engine = FilterEngine::new();
        let doc_ids = vec![DocId(1), DocId(2)];

        let facet = engine.generate_facet("title", &doc_ids, &store);
        assert_eq!(facet.name, "title");
        assert_eq!(facet.values.len(), 2);
    }

    #[test]
    fn test_filter_engine_generate_multiple_facets() {
        let store = create_test_store();
        let engine = FilterEngine::new();
        let doc_ids = vec![DocId(1), DocId(2), DocId(3)];

        let facets = engine.generate_facets(&["category", "title"], &doc_ids, &store);
        assert_eq!(facets.len(), 2);
    }

    #[test]
    fn test_filter_nonexistent_document() {
        let store = create_test_store();
        let filter = FilterCondition::new()
            .add_constraint(FilterConstraint::Category("tutorial".to_string()));

        assert!(!filter.matches(DocId(999), &store));
    }

    #[test]
    fn test_facet_top_values_empty() {
        let facet = Facet::new("category".to_string());
        let top = facet.top_values(5);
        assert_eq!(top.len(), 0);
    }

    #[test]
    fn test_filter_time_range_boundaries() {
        let store = create_test_store();
        let filter = FilterCondition::new()
            .add_constraint(FilterConstraint::TimeRange(100, 100));

        assert!(filter.matches(DocId(1), &store));
        assert!(!filter.matches(DocId(2), &store));
    }
}
