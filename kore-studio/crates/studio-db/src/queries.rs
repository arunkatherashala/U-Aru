use serde_json::Value;
use std::collections::HashMap;

pub struct Query {
    collection: String,
    filters: HashMap<String, Value>,
    limit: Option<usize>,
    offset: Option<usize>,
    order_by: Option<(String, SortOrder)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortOrder { Ascending, Descending, }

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

    pub fn with_limit(mut self, limit: usize) -> Self { self.limit = Some(limit); self }
    pub fn with_offset(mut self, offset: usize) -> Self { self.offset = Some(offset); self }
    pub fn order_by(mut self, field: impl Into<String>, order: SortOrder) -> Self { self.order_by = Some((field.into(), order)); self }
    pub fn collection(&self) -> &str { &self.collection }
    pub fn filters(&self) -> &HashMap<String, Value> { &self.filters }
    pub fn limit(&self) -> Option<usize> { self.limit }
    pub fn offset(&self) -> Option<usize> { self.offset }
    pub fn order_by(&self) -> Option<&(String, SortOrder)> { self.order_by.as_ref() }
    pub fn filter_count(&self) -> usize { self.filters.len() }
    pub fn has_filter(&self, field: &str) -> bool { self.filters.contains_key(field) }
    pub fn clear_filters(mut self) -> Self { self.filters.clear(); self }
}

pub struct QueryExecutor;

impl QueryExecutor {
    pub fn execute(query: &Query, documents: Vec<Value>) -> Vec<Value> {
        let mut results = documents;
        results = results.into_iter().filter(|doc| Self::matches_filters(doc, query.filters())).collect();
        if let Some(offset) = query.offset() { results = results.into_iter().skip(offset).collect(); }
        if let Some(limit) = query.limit() { results.truncate(limit); }
        results
    }

    pub fn matches_filters(doc: &Value, filters: &HashMap<String, Value>) -> bool {
        for (field, expected_value) in filters {
            match (doc.get(field), expected_value) {
                (Some(actual), expected) => { if actual != expected { return false; } }
                (None, _) => return false,
            }
        }
        true
    }

    pub fn count(query: &Query, documents: Vec<Value>) -> usize {
        documents.iter().filter(|doc| Self::matches_filters(doc, query.filters())).count()
    }

    pub fn exists(query: &Query, documents: Vec<Value>) -> bool {
        documents.iter().any(|doc| Self::matches_filters(doc, query.filters()))
    }
}

pub struct QueryResult {
    pub data: Vec<Value>,
    pub total: usize,
    pub limit: Option<usize>,
    pub offset: Option<usize>,
}

impl QueryResult {
    pub fn new(data: Vec<Value>, total: usize, limit: Option<usize>, offset: Option<usize>) -> Self {
        QueryResult { data, total, limit, offset, }
    }

    pub fn count(&self) -> usize { self.data.len() }
    pub fn has_data(&self) -> bool { !self.data.is_empty() }
    pub fn first(&self) -> Option<&Value> { self.data.first() }
    pub fn last(&self) -> Option<&Value> { self.data.last() }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn test_query_new() { let q = Query::new("users"); assert_eq!(q.collection(), "users"); assert_eq!(q.filter_count(), 0); }
    #[test] fn test_query_filter() { let q = Query::new("users").with_filter("name", Value::String("A".into())); assert_eq!(q.filter_count(), 1); assert!(q.has_filter("name")); }
    #[test] fn test_query_limit() { let q = Query::new("users").with_limit(10); assert_eq!(q.limit(), Some(10)); }
    #[test] fn test_query_offset() { let q = Query::new("users").with_offset(5); assert_eq!(q.offset(), Some(5)); }
    #[test] fn test_query_order() { let q = Query::new("users").order_by("name", SortOrder::Ascending); assert!(q.order_by().is_some()); }
    #[test] fn test_query_multi_filter() { let q = Query::new("users").with_filter("name", Value::String("B".into())).with_filter("age", Value::Number(30.into())); assert_eq!(q.filter_count(), 2); }
    #[test] fn test_query_clear() { let q = Query::new("users").with_filter("name", Value::String("C".into())).clear_filters(); assert_eq!(q.filter_count(), 0); }
    #[test] fn test_matches_filters() { let doc = serde_json::json!({"name": "D", "age": 25}); let mut f = HashMap::new(); f.insert("name".to_string(), Value::String("D".into())); assert!(QueryExecutor::matches_filters(&doc, &f)); }
    #[test] fn test_matches_mismatch() { let doc = serde_json::json!({"name": "E"}); let mut f = HashMap::new(); f.insert("name".to_string(), Value::String("F".into())); assert!(!QueryExecutor::matches_filters(&doc, &f)); }
    #[test] fn test_execute_filters() { let q = Query::new("users").with_filter("active", Value::Bool(true)); let docs = vec![serde_json::json!({"name": "G", "active": true}), serde_json::json!({"name": "H", "active": false})]; assert_eq!(QueryExecutor::execute(&q, docs).len(), 1); }
    #[test] fn test_execute_limit() { let q = Query::new("users").with_limit(2); let docs = vec![serde_json::json!({"name": "I"}), serde_json::json!({"name": "J"}), serde_json::json!({"name": "K"})]; assert_eq!(QueryExecutor::execute(&q, docs).len(), 2); }
    #[test] fn test_count() { let q = Query::new("users").with_filter("status", Value::String("active".into())); let docs = vec![serde_json::json!({"status": "active"}), serde_json::json!({"status": "inactive"}), serde_json::json!({"status": "active"})]; assert_eq!(QueryExecutor::count(&q, docs), 2); }
    #[test] fn test_exists() { let q = Query::new("users").with_filter("name", Value::String("L".into())); let docs = vec![serde_json::json!({"name": "M"}), serde_json::json!({"name": "L"})]; assert!(QueryExecutor::exists(&q, docs)); }
    #[test] fn test_result_new() { let r = QueryResult::new(vec![serde_json::json!({"id": "1"})], 1, Some(10), Some(0)); assert_eq!(r.count(), 1); }
    #[test] fn test_result_first() { let d = vec![serde_json::json!({"id": "1"}), serde_json::json!({"id": "2"})]; let r = QueryResult::new(d, 2, None, None); assert_eq!(r.first().unwrap()["id"], "1"); }
    #[test] fn test_result_last() { let d = vec![serde_json::json!({"id": "1"}), serde_json::json!({"id": "2"})]; let r = QueryResult::new(d, 2, None, None); assert_eq!(r.last().unwrap()["id"], "2"); }
    #[test] fn test_query_chain() { let q = Query::new("users").with_filter("active", Value::Bool(true)).with_limit(10).with_offset(5).order_by("created", SortOrder::Descending); assert_eq!(q.filter_count(), 1); assert_eq!(q.limit(), Some(10)); }
}
