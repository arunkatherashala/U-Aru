//! Query operations for database
use serde_json::Value;
use std::collections::HashMap;

/// Query builder for constructing database queries
pub struct Query {
    collection: String,
    filters: HashMap<String, Value>,
    limit: Option<usize>,
    offset: Option<usize>,
    order_by: Option<(String, SortOrder)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortOrder {
    Ascending,
    Descending,
}

impl Query {
    pub fn new(collection: impl Into<String>) -> Self {
        Query {
            collection: collection.into(),
            filters: HashMap::new(),
            limit: None,
            offset: None,
            order_by: None,
        }
    }

    pub fn with_filter(mut self, field: impl Into<String>, value: Value) -> Self {
        self.filters.insert(field.into(), value);
        self
    }

    pub fn with_limit(mut self, limit: usize) -> Self {
        self.limit = Some(limit);
        self
    }

    pub fn with_offset(mut self, offset: usize) -> Self {
        self.offset = Some(offset);
        self
    }

    pub fn order_by(mut self, field: impl Into<String>, order: SortOrder) -> Self {
        self.order_by = Some((field.into(), order));
        self
    }

    pub fn collection(&self) -> &str {
        &self.collection
    }

    pub fn filters(&self) -> &HashMap<String, Value> {
        &self.filters
    }

    pub fn limit(&self) -> Option<usize> {
        self.limit
    }

    pub fn offset(&self) -> Option<usize> {
        self.offset
    }

    pub fn order_by(&self) -> Option<&(String, SortOrder)> {
        self.order_by.as_ref()
    }

    pub fn filter_count(&self) -> usize {
        self.filters.len()
    }

    pub fn has_filter(&self, field: &str) -> bool {
        self.filters.contains_key(field)
    }

    pub fn clear_filters(mut self) -> Self {
        self.filters.clear();
        self
    }
}

/// Query executor
pub struct QueryExecutor;

impl QueryExecutor {
    pub fn execute(query: &Query, documents: Vec<Value>) -> Vec<Value> {
        let mut results = documents;

        // Apply filters
        results = results
            .into_iter()
            .filter(|doc| Self::matches_filters(doc, query.filters()))
            .collect();

        // Apply offset
        if let Some(offset) = query.offset() {
            results = results.into_iter().skip(offset).collect();
        }

        // Apply limit
        if let Some(limit) = query.limit() {
            results.truncate(limit);
        }

        results
    }

    pub fn matches_filters(doc: &Value, filters: &HashMap<String, Value>) -> bool {
        for (field, expected_value) in filters {
            match (doc.get(field), expected_value) {
                (Some(actual), expected) => {
                    if actual != expected {
                        return false;
                    }
                }
                (None, _) => return false,
            }
        }
        true
    }

    pub fn count(query: &Query, documents: Vec<Value>) -> usize {
        documents
            .iter()
            .filter(|doc| Self::matches_filters(doc, query.filters()))
            .count()
    }

    pub fn exists(query: &Query, documents: Vec<Value>) -> bool {
        documents
            .iter()
            .any(|doc| Self::matches_filters(doc, query.filters()))
    }
}

/// Query result wrapper
pub struct QueryResult {
    pub data: Vec<Value>,
    pub total: usize,
    pub limit: Option<usize>,
    pub offset: Option<usize>,
}

impl QueryResult {
    pub fn new(data: Vec<Value>, total: usize, limit: Option<usize>, offset: Option<usize>) -> Self {
        QueryResult {
            data,
            total,
            limit,
            offset,
        }
    }

    pub fn count(&self) -> usize {
        self.data.len()
    }

    pub fn has_data(&self) -> bool {
        !self.data.is_empty()
    }

    pub fn first(&self) -> Option<&Value> {
        self.data.first()
    }

    pub fn last(&self) -> Option<&Value> {
        self.data.last()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_query_new() {
        let query = Query::new("users");
        assert_eq!(query.collection(), "users");
        assert_eq!(query.filter_count(), 0);
        assert!(query.limit().is_none());
    }

    #[test]
    fn test_query_with_filter() {
        let query = Query::new("users").with_filter("name", Value::String("Alice".into()));
        assert_eq!(query.filter_count(), 1);
        assert!(query.has_filter("name"));
    }

    #[test]
    fn test_query_with_limit() {
        let query = Query::new("users").with_limit(10);
        assert_eq!(query.limit(), Some(10));
    }

    #[test]
    fn test_query_with_offset() {
        let query = Query::new("users").with_offset(5);
        assert_eq!(query.offset(), Some(5));
    }

    #[test]
    fn test_query_order_by() {
        let query = Query::new("users").order_by("name", SortOrder::Ascending);
        assert!(query.order_by().is_some());
        let (field, order) = query.order_by().unwrap();
        assert_eq!(field, "name");
        assert_eq!(*order, SortOrder::Ascending);
    }

    #[test]
    fn test_query_multiple_filters() {
        let query = Query::new("users")
            .with_filter("name", Value::String("Bob".into()))
            .with_filter("age", Value::Number(30.into()));
        assert_eq!(query.filter_count(), 2);
        assert!(query.has_filter("name"));
        assert!(query.has_filter("age"));
    }

    #[test]
    fn test_query_clear_filters() {
        let query = Query::new("users")
            .with_filter("name", Value::String("Charlie".into()))
            .clear_filters();
        assert_eq!(query.filter_count(), 0);
    }

    #[test]
    fn test_query_executor_matches_filters() {
        let doc = serde_json::json!({"name": "Diana", "age": 25});
        let mut filters = HashMap::new();
        filters.insert("name".to_string(), Value::String("Diana".into()));

        assert!(QueryExecutor::matches_filters(&doc, &filters));
    }

    #[test]
    fn test_query_executor_matches_filters_mismatch() {
        let doc = serde_json::json!({"name": "Eve", "age": 25});
        let mut filters = HashMap::new();
        filters.insert("name".to_string(), Value::String("Frank".into()));

        assert!(!QueryExecutor::matches_filters(&doc, &filters));
    }

    #[test]
    fn test_query_executor_matches_filters_missing_field() {
        let doc = serde_json::json!({"name": "Grace"});
        let mut filters = HashMap::new();
        filters.insert("age".to_string(), Value::Number(30.into()));

        assert!(!QueryExecutor::matches_filters(&doc, &filters));
    }

    #[test]
    fn test_query_executor_execute_with_filters() {
        let query = Query::new("users").with_filter("active", Value::Bool(true));
        let docs = vec![
            serde_json::json!({"name": "Henry", "active": true}),
            serde_json::json!({"name": "Iris", "active": false}),
            serde_json::json!({"name": "Jack", "active": true}),
        ];

        let results = QueryExecutor::execute(&query, docs);
        assert_eq!(results.len(), 2);
    }

    #[test]
    fn test_query_executor_execute_with_limit() {
        let query = Query::new("users").with_limit(2);
        let docs = vec![
            serde_json::json!({"name": "Kate"}),
            serde_json::json!({"name": "Leo"}),
            serde_json::json!({"name": "Mia"}),
        ];

        let results = QueryExecutor::execute(&query, docs);
        assert_eq!(results.len(), 2);
    }

    #[test]
    fn test_query_executor_execute_with_offset() {
        let query = Query::new("users").with_offset(1);
        let docs = vec![
            serde_json::json!({"name": "Nina"}),
            serde_json::json!({"name": "Oscar"}),
            serde_json::json!({"name": "Paul"}),
        ];

        let results = QueryExecutor::execute(&query, docs);
        assert_eq!(results.len(), 2);
    }

    #[test]
    fn test_query_executor_count() {
        let query = Query::new("users").with_filter("status", Value::String("active".into()));
        let docs = vec![
            serde_json::json!({"name": "Quinn", "status": "active"}),
            serde_json::json!({"name": "Rachel", "status": "inactive"}),
            serde_json::json!({"name": "Steve", "status": "active"}),
        ];

        let count = QueryExecutor::count(&query, docs);
        assert_eq!(count, 2);
    }

    #[test]
    fn test_query_executor_exists() {
        let query = Query::new("users").with_filter("name", Value::String("Tom".into()));
        let docs = vec![
            serde_json::json!({"name": "Uma"}),
            serde_json::json!({"name": "Tom"}),
        ];

        assert!(QueryExecutor::exists(&query, docs));
    }

    #[test]
    fn test_query_executor_exists_not_found() {
        let query = Query::new("users").with_filter("name", Value::String("Victor".into()));
        let docs = vec![
            serde_json::json!({"name": "Uma"}),
            serde_json::json!({"name": "Vera"}),
        ];

        assert!(!QueryExecutor::exists(&query, docs));
    }

    #[test]
    fn test_query_result_new() {
        let data = vec![serde_json::json!({"id": "1"})];
        let result = QueryResult::new(data, 1, Some(10), Some(0));
        assert_eq!(result.count(), 1);
        assert_eq!(result.total, 1);
    }

    #[test]
    fn test_query_result_has_data() {
        let data = vec![serde_json::json!({"id": "1"})];
        let result = QueryResult::new(data, 1, None, None);
        assert!(result.has_data());
    }

    #[test]
    fn test_query_result_first() {
        let data = vec![
            serde_json::json!({"id": "1"}),
            serde_json::json!({"id": "2"}),
        ];
        let result = QueryResult::new(data, 2, None, None);
        let first = result.first();
        assert!(first.is_some());
        assert_eq!(first.unwrap()["id"], "1");
    }

    #[test]
    fn test_query_result_last() {
        let data = vec![
            serde_json::json!({"id": "1"}),
            serde_json::json!({"id": "2"}),
        ];
        let result = QueryResult::new(data, 2, None, None);
        let last = result.last();
        assert!(last.is_some());
        assert_eq!(last.unwrap()["id"], "2");
    }

    #[test]
    fn test_query_result_empty() {
        let result: QueryResult = QueryResult::new(vec![], 0, None, None);
        assert!(!result.has_data());
        assert_eq!(result.count(), 0);
        assert!(result.first().is_none());
        assert!(result.last().is_none());
    }

    #[test]
    fn test_sort_order_ascending() {
        assert_eq!(SortOrder::Ascending, SortOrder::Ascending);
    }

    #[test]
    fn test_sort_order_descending() {
        assert_eq!(SortOrder::Descending, SortOrder::Descending);
    }

    #[test]
    fn test_query_builder_chain() {
        let query = Query::new("users")
            .with_filter("active", Value::Bool(true))
            .with_limit(10)
            .with_offset(5)
            .order_by("created", SortOrder::Descending);

        assert_eq!(query.filter_count(), 1);
        assert_eq!(query.limit(), Some(10));
        assert_eq!(query.offset(), Some(5));
        assert!(query.order_by().is_some());
    }
}
