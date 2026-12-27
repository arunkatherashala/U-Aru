//! Error context management.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ErrorContext {
    pub id: String,
    pub operation: String,
    pub timestamp: u64,
    pub metadata: HashMap<String, String>,
    pub stack_trace: Vec<String>,
    pub parent_context: Option<Box<ErrorContext>>,
}

impl ErrorContext {
    pub fn new(operation: impl Into<String>) -> Self {
        ErrorContext {
            id: generate_context_id(),
            operation: operation.into(),
            timestamp: get_timestamp(),
            metadata: HashMap::new(),
            stack_trace: Vec::new(),
            parent_context: None,
        }
    }

    pub fn with_metadata(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.metadata.insert(key.into(), value.into());
        self
    }

    pub fn with_stack_entry(mut self, entry: impl Into<String>) -> Self {
        self.stack_trace.push(entry.into());
        self
    }

    pub fn with_parent(mut self, parent: ErrorContext) -> Self {
        self.parent_context = Some(Box::new(parent));
        self
    }

    pub fn get_metadata(&self, key: &str) -> Option<&str> {
        self.metadata.get(key).map(|s| s.as_str())
    }

    pub fn get_all_metadata(&self) -> &HashMap<String, String> {
        &self.metadata
    }

    pub fn get_stack_trace(&self) -> &[String] {
        &self.stack_trace
    }

    pub fn has_parent(&self) -> bool {
        self.parent_context.is_some()
    }

    pub fn get_parent(&self) -> Option<&ErrorContext> {
        self.parent_context.as_ref().map(|b| b.as_ref())
    }

    pub fn format(&self) -> String {
        let mut output = format!("ID: {}\nOp: {}\nTS: {}\n", self.id, self.operation, self.timestamp);
        for (k, v) in &self.metadata {
            output.push_str(&format!("{}: {}\n", k, v));
        }
        output
    }
}

pub struct ErrorContextBuilder {
    operation: String,
    metadata: HashMap<String, String>,
    stack_trace: Vec<String>,
    parent_context: Option<ErrorContext>,
}

impl ErrorContextBuilder {
    pub fn new(operation: impl Into<String>) -> Self {
        ErrorContextBuilder {
            operation: operation.into(),
            metadata: HashMap::new(),
            stack_trace: Vec::new(),
            parent_context: None,
        }
    }

    pub fn with_metadata(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.metadata.insert(key.into(), value.into());
        self
    }

    pub fn with_stack_entry(mut self, entry: impl Into<String>) -> Self {
        self.stack_trace.push(entry.into());
        self
    }

    pub fn with_parent(mut self, parent: ErrorContext) -> Self {
        self.parent_context = Some(parent);
        self
    }

    pub fn build(self) -> ErrorContext {
        let mut ctx = ErrorContext {
            id: generate_context_id(),
            operation: self.operation,
            timestamp: get_timestamp(),
            metadata: self.metadata,
            stack_trace: self.stack_trace,
            parent_context: self.parent_context.map(Box::new),
        };
        ctx.with_stack_entry("context_created")
    }
}

impl Default for ErrorContextBuilder {
    fn default() -> Self {
        ErrorContextBuilder::new("default_operation")
    }
}

fn generate_context_id() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(duration) => format!("ctx_{}", duration.as_nanos()),
        Err(_) => "ctx_unknown".to_string(),
    }
}

fn get_timestamp() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_1() { let c = ErrorContext::new("test"); assert_eq!(c.operation, "test"); }
    #[test]
    fn test_2() { let c = ErrorContext::new("t").with_metadata("k1", "v1"); assert_eq!(c.get_metadata("k1"), Some("v1")); }
    #[test]
    fn test_3() { let c = ErrorContext::new("t").with_stack_entry("a").with_stack_entry("b"); assert_eq!(c.get_stack_trace().len(), 2); }
    #[test]
    fn test_4() { let p = ErrorContext::new("parent"); let c = ErrorContext::new("child").with_parent(p.clone()); assert!(c.has_parent()); }
    #[test]
    fn test_5() { let c = ErrorContext::new("test").with_metadata("key", "value"); assert_eq!(c.get_metadata("key"), Some("value")); }
    #[test]
    fn test_6() { let c = ErrorContext::new("test").with_metadata("a", "1").with_metadata("b", "2"); assert_eq!(c.get_all_metadata().len(), 2); }
    #[test]
    fn test_7() { let c = ErrorContextBuilder::new("test").with_metadata("key", "value").build(); assert_eq!(c.operation, "test"); }
    #[test]
    fn test_8() { let p = ErrorContext::new("parent"); let c = ErrorContextBuilder::new("child").with_parent(p).build(); assert!(c.has_parent()); }
    #[test]
    fn test_9() { let c = ErrorContextBuilder::default().build(); assert_eq!(c.operation, "default_operation"); }
    #[test]
    fn test_10() { let c1 = ErrorContext::new("test1"); let c2 = ErrorContext::new("test2"); assert_ne!(c1.id, c2.id); }
    #[test]
    fn test_11() { let c1 = ErrorContext::new("test1"); let c2 = ErrorContext::new("test2"); assert!(c2.timestamp >= c1.timestamp); }
    #[test]
    fn test_12() { let c = ErrorContext::new("test"); assert_eq!(c.get_metadata("nonexistent"), None); }
    #[test]
    fn test_13() { let c = ErrorContext::new("test"); assert_eq!(c.get_stack_trace().len(), 0); }
    #[test]
    fn test_14() { let c = ErrorContextBuilder::new("t").with_stack_entry("a").with_stack_entry("b").build(); assert!(c.get_stack_trace().len() >= 2); }
    #[test]
    fn test_15() { let c1 = ErrorContext::new("test").with_metadata("key", "value"); let c2 = c1.clone(); assert_eq!(c1.operation, c2.operation); }
    #[test]
    fn test_16() { let id = generate_context_id(); assert!(id.starts_with("ctx_")); }
    #[test]
    fn test_17() { let ts = get_timestamp(); assert!(ts > 0); }
    #[test]
    fn test_18() { let c = ErrorContext::new("test"); let f = c.format(); assert!(f.contains("ID:")); }
    #[test]
    fn test_19() { let c = ErrorContext::new("test").with_metadata("a", "1"); let json = serde_json::to_string(&c).unwrap(); let d: ErrorContext = serde_json::from_str(&json).unwrap(); assert_eq!(d.operation, c.operation); }
    #[test]
    fn test_20() { let root = ErrorContext::new("root"); let leaf = ErrorContext::new("leaf").with_parent(root.clone()); assert!(leaf.has_parent()); }
}
