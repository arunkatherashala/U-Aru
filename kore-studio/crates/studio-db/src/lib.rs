//! Studio Database System for KORE Studio
//!
//! A comprehensive database layer providing:
//! - Persistence layer for document storage
//! - Query operations with filtering and pagination
//! - Caching layer with TTL and eviction policies
//! - Transaction management with ACID support

pub mod persistence;
pub mod queries;
pub mod caching;
pub mod transactions;

pub use persistence::{Document, PersistenceStore};
pub use queries::{Query, QueryExecutor, QueryResult, SortOrder};
pub use caching::{QueryCache, DocumentCache, CachePolicy, CacheEntry};
pub use transactions::{Transaction, TransactionManager, Operation, OperationType, TransactionStatus, IsolationLevel};

/// Database engine combining all components
pub struct Database {
    persistence: PersistenceStore,
    query_cache: QueryCache,
    doc_cache: DocumentCache,
    tx_manager: TransactionManager,
}

impl Database {
    pub fn new() -> Self {
        Database {
            persistence: PersistenceStore::new(),
            query_cache: QueryCache::new(CachePolicy::WriteThrough, 1000),
            doc_cache: DocumentCache::new(),
            tx_manager: TransactionManager::new(),
        }
    }

    pub fn persistence(&self) -> &PersistenceStore {
        &self.persistence
    }

    pub fn query_cache(&self) -> &QueryCache {
        &self.query_cache
    }

    pub fn doc_cache(&self) -> &DocumentCache {
        &self.doc_cache
    }

    pub fn tx_manager(&self) -> &TransactionManager {
        &self.tx_manager
    }

    pub fn insert_document(&self, doc: Document) -> Result<String, String> {
        self.persistence.insert(doc)
    }

    pub fn get_document(&self, collection: &str, id: &str) -> Result<Option<Document>, String> {
        self.persistence.get(collection, id)
    }

    pub fn update_document(&self, collection: &str, id: &str, data: serde_json::Value) -> Result<Document, String> {
        self.persistence.update(collection, id, data)
    }

    pub fn delete_document(&self, collection: &str, id: &str) -> Result<bool, String> {
        self.persistence.delete(collection, id)
    }
}

impl Default for Database {
    fn default() -> Self {
        Self::new()
    }
}

impl Clone for Database {
    fn clone(&self) -> Self {
        Database {
            persistence: self.persistence.clone(),
            query_cache: self.query_cache.clone(),
            doc_cache: self.doc_cache.clone(),
            tx_manager: self.tx_manager.clone(),
        }
    }
}

#[cfg(test)]
mod integration_tests {
    use super::*;

    #[test]
    fn test_database_new() {
        let db = Database::new();
        assert_eq!(db.query_cache().size(), 0);
        assert_eq!(db.doc_cache().size(), 0);
    }

    #[test]
    fn test_database_insert_and_get() {
        let db = Database::new();
        let doc = Document::new("users", serde_json::json!({"name": "Alice"}));
        let doc_id = doc.id.clone();

        db.insert_document(doc).unwrap();
        let retrieved = db.get_document("users", &doc_id).unwrap();
        assert!(retrieved.is_some());
        assert_eq!(retrieved.unwrap().data["name"], "Alice");
    }

    #[test]
    fn test_database_update_document() {
        let db = Database::new();
        let doc = Document::new("users", serde_json::json!({"name": "Bob"}));
        let doc_id = doc.id.clone();

        db.insert_document(doc).unwrap();
        let updated = db.update_document("users", &doc_id, serde_json::json!({"name": "Bobby"})).unwrap();
        assert_eq!(updated.data["name"], "Bobby");
    }

    #[test]
    fn test_database_delete_document() {
        let db = Database::new();
        let doc = Document::new("users", serde_json::json!({"name": "Charlie"}));
        let doc_id = doc.id.clone();

        db.insert_document(doc).unwrap();
        let deleted = db.delete_document("users", &doc_id).unwrap();
        assert!(deleted);

        let retrieved = db.get_document("users", &doc_id).unwrap();
        assert!(retrieved.is_none());
    }

    #[test]
    fn test_database_with_query_cache() {
        let db = Database::new();
        db.query_cache().set("test-query", serde_json::json!({"result": "data"}), 60);

        let cached = db.query_cache().get("test-query");
        assert!(cached.is_some());
    }

    #[test]
    fn test_database_with_document_cache() {
        let db = Database::new();
        let doc = Document::new("users", serde_json::json!({"name": "Diana"}));
        let doc_id = doc.id.clone();

        db.insert_document(doc).unwrap();
        db.doc_cache().cache_document(&doc_id, serde_json::json!({"name": "Diana"}), 60);

        let cached = db.doc_cache().get_cached(&doc_id);
        assert!(cached.is_some());
    }

    #[test]
    fn test_database_with_transaction() {
        let db = Database::new();
        let tx = db.tx_manager().begin(IsolationLevel::ReadCommitted).unwrap();

        tx.add_operation(Operation::insert("users", "user-1", serde_json::json!({"name": "Eve"}))).unwrap();
        assert_eq!(tx.operation_count(), 1);

        tx.commit().unwrap();
        assert_eq!(tx.status(), TransactionStatus::Committed);
    }

    #[test]
    fn test_database_multiple_collections() {
        let db = Database::new();

        db.insert_document(Document::new("users", serde_json::json!({"name": "Frank"}))).unwrap();
        db.insert_document(Document::new("posts", serde_json::json!({"title": "Post 1"}))).unwrap();
        db.insert_document(Document::new("comments", serde_json::json!({"text": "Comment 1"}))).unwrap();

        let collections = db.persistence().collections();
        assert_eq!(collections.len(), 3);
    }

    #[test]
    fn test_database_clone() {
        let db1 = Database::new();
        let doc = Document::new("users", serde_json::json!({"name": "Grace"}));
        let doc_id = doc.id.clone();
        db1.insert_document(doc).unwrap();

        let db2 = db1.clone();
        let retrieved = db2.get_document("users", &doc_id).unwrap();
        assert!(retrieved.is_some());
    }

    #[test]
    fn test_database_cache_invalidation() {
        let db = Database::new();
        db.query_cache().set("query1", serde_json::json!({"data": "value"}), 60);

        assert!(db.query_cache().get("query1").is_some());
        db.query_cache().invalidate("query1");
        assert!(db.query_cache().get("query1").is_none());
    }

    #[test]
    fn test_database_transaction_rollback() {
        let db = Database::new();
        let tx = db.tx_manager().begin(IsolationLevel::ReadCommitted).unwrap();
        let tx_id = tx.id().to_string();

        tx.add_operation(Operation::insert("users", "user-1", serde_json::json!({"name": "Henry"}))).unwrap();

        db.tx_manager().rollback_transaction(&tx_id).unwrap();
        let rolled_back = db.tx_manager().get_transaction(&tx_id).unwrap();
        assert_eq!(rolled_back.status(), TransactionStatus::RolledBack);
    }

    #[test]
    fn test_database_query_cache_policy() {
        let db = Database::new();
        assert_eq!(db.query_cache().policy(), CachePolicy::WriteThrough);
    }

    #[test]
    fn test_database_full_workflow() {
        let db = Database::new();

        // Insert documents
        let doc1 = Document::new("users", serde_json::json!({"name": "Iris", "age": 25}));
        let doc1_id = doc1.id.clone();
        let doc2 = Document::new("users", serde_json::json!({"name": "Jack", "age": 30}));

        db.insert_document(doc1).unwrap();
        db.insert_document(doc2).unwrap();

        // Cache a query result
        let query_result = serde_json::json!([
            {"name": "Iris", "age": 25},
            {"name": "Jack", "age": 30}
        ]);
        db.query_cache().set("all_users", query_result, 60);

        // Start a transaction
        let tx = db.tx_manager().begin(IsolationLevel::ReadCommitted).unwrap();
        tx.add_operation(Operation::delete("users", &doc1_id)).unwrap();
        tx.commit().unwrap();

        // Verify cache
        assert!(db.query_cache().get("all_users").is_some());

        // Verify persistence
        let collections = db.persistence().collections();
        assert!(collections.contains(&"users".to_string()));
    }
}
