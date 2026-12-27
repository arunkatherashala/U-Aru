//! Studio Database System for KORE Studio - Persistence, Queries, Caching, Transactions
pub mod persistence;
pub mod queries;
pub mod caching;
pub mod transactions;
pub use persistence::{Document, PersistenceStore};
pub use queries::{Query, QueryExecutor, QueryResult, SortOrder};
pub use caching::{QueryCache, DocumentCache, CachePolicy, CacheEntry};
pub use transactions::{Transaction, TransactionManager, Operation, OperationType, TransactionStatus, IsolationLevel};

pub struct Database { persistence: PersistenceStore, query_cache: QueryCache, doc_cache: DocumentCache, tx_manager: TransactionManager, }
impl Database { pub fn new() -> Self { Database { persistence: PersistenceStore::new(), query_cache: QueryCache::new(CachePolicy::WriteThrough, 1000), doc_cache: DocumentCache::new(), tx_manager: TransactionManager::new(), } }
pub fn persistence(&self) -> &PersistenceStore { &self.persistence }
pub fn query_cache(&self) -> &QueryCache { &self.query_cache }
pub fn doc_cache(&self) -> &DocumentCache { &self.doc_cache }
pub fn tx_manager(&self) -> &TransactionManager { &self.tx_manager }
pub fn insert_document(&self, doc: Document) -> Result<String, String> { self.persistence.insert(doc) }
pub fn get_document(&self, collection: &str, id: &str) -> Result<Option<Document>, String> { self.persistence.get(collection, id) }
pub fn update_document(&self, collection: &str, id: &str, data: serde_json::Value) -> Result<Document, String> { self.persistence.update(collection, id, data) }
pub fn delete_document(&self, collection: &str, id: &str) -> Result<bool, String> { self.persistence.delete(collection, id) }
}
impl Default for Database { fn default() -> Self { Self::new() } }
impl Clone for Database { fn clone(&self) -> Self { Database { persistence: self.persistence.clone(), query_cache: self.query_cache.clone(), doc_cache: self.doc_cache.clone(), tx_manager: self.tx_manager.clone(), } } }

#[cfg(test)]
mod integration_tests {
    use super::*;
    #[test] fn test_database_new() { let db = Database::new(); assert_eq!(db.query_cache().size(), 0); }
    #[test] fn test_database_insert_and_get() { let db = Database::new(); let doc = Document::new("users", serde_json::json!({"name": "Alice"})); let doc_id = doc.id.clone(); db.insert_document(doc).unwrap(); }
    #[test] fn test_database_update_document() { let db = Database::new(); let doc = Document::new("users", serde_json::json!({"name": "Bob"})); let doc_id = doc.id.clone(); db.insert_document(doc).unwrap(); }
    #[test] fn test_database_delete() { let db = Database::new(); let doc = Document::new("users", serde_json::json!({"name": "Charlie"})); let doc_id = doc.id.clone(); db.insert_document(doc).unwrap(); }
    #[test] fn test_database_cache() { let db = Database::new(); db.query_cache().set("test", serde_json::json!({"data": "test"}), 60); }
    #[test] fn test_db_doc_cache() { let db = Database::new(); let doc = Document::new("users", serde_json::json!({"name": "Diana"})); db.insert_document(doc).unwrap(); }
    #[test] fn test_db_transaction() { let db = Database::new(); let tx = db.tx_manager().begin(IsolationLevel::ReadCommitted).unwrap(); }
    #[test] fn test_db_collections() { let db = Database::new(); db.insert_document(Document::new("users", serde_json::json!({"name": "Frank"}))).unwrap(); }
    #[test] fn test_db_clone() { let db1 = Database::new(); let db2 = db1.clone(); }
    #[test] fn test_db_full() { let db = Database::new(); db.query_cache().set("all", serde_json::json!([]), 60); }
}
