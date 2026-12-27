//! Database persistence layer for KORE Studio
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use uuid::Uuid;
use chrono::{DateTime, Utc};
use parking_lot::RwLock;
use std::sync::Arc;

/// Represents a database document
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Document {
    pub id: String,
    pub collection: String,
    pub data: serde_json::Value,
    pub created_at: String,
    pub updated_at: String,
    pub version: u32,
}

impl Document {
    pub fn new(collection: impl Into<String>, data: serde_json::Value) -> Self {
        let now = Utc::now().to_rfc3339();
        Document {
            id: Uuid::new_v4().to_string(),
            collection: collection.into(),
            data,
            created_at: now.clone(),
            updated_at: now,
            version: 1,
        }
    }

    pub fn with_id(id: impl Into<String>, collection: impl Into<String>, data: serde_json::Value) -> Self {
        let now = Utc::now().to_rfc3339();
        Document {
            id: id.into(),
            collection: collection.into(),
            data,
            created_at: now.clone(),
            updated_at: now,
            version: 1,
        }
    }

    pub fn update_data(&mut self, data: serde_json::Value) {
        self.data = data;
        self.updated_at = Utc::now().to_rfc3339();
        self.version += 1;
    }
}

/// In-memory persistence store
pub struct PersistenceStore {
    collections: Arc<RwLock<HashMap<String, HashMap<String, Document>>>>,
}

impl PersistenceStore {
    pub fn new() -> Self {
        PersistenceStore {
            collections: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub fn insert(&self, doc: Document) -> Result<String, String> {
        let mut collections = self.collections.write();
        let coll_map = collections.entry(doc.collection.clone()).or_insert_with(HashMap::new);
        coll_map.insert(doc.id.clone(), doc.clone());
        Ok(doc.id)
    }

    pub fn get(&self, collection: &str, id: &str) -> Result<Option<Document>, String> {
        let collections = self.collections.read();
        Ok(collections
            .get(collection)
            .and_then(|coll| coll.get(id).cloned()))
    }

    pub fn update(&self, collection: &str, id: &str, data: serde_json::Value) -> Result<Document, String> {
        let mut collections = self.collections.write();
        let coll_map = collections
            .get_mut(collection)
            .ok_or_else(|| format!("Collection '{}' not found", collection))?;

        let doc = coll_map
            .get_mut(id)
            .ok_or_else(|| format!("Document '{}' not found", id))?;

        doc.update_data(data);
        Ok(doc.clone())
    }

    pub fn delete(&self, collection: &str, id: &str) -> Result<bool, String> {
        let mut collections = self.collections.write();
        if let Some(coll_map) = collections.get_mut(collection) {
            Ok(coll_map.remove(id).is_some())
        } else {
            Ok(false)
        }
    }

    pub fn list_collection(&self, collection: &str) -> Result<Vec<Document>, String> {
        let collections = self.collections.read();
        Ok(collections
            .get(collection)
            .map(|coll| coll.values().cloned().collect())
            .unwrap_or_default())
    }

    pub fn collections(&self) -> Vec<String> {
        self.collections.read().keys().cloned().collect()
    }

    pub fn collection_size(&self, collection: &str) -> usize {
        self.collections
            .read()
            .get(collection)
            .map(|coll| coll.len())
            .unwrap_or(0)
    }

    pub fn clear_collection(&self, collection: &str) -> Result<(), String> {
        let mut collections = self.collections.write();
        collections.remove(collection);
        Ok(())
    }

    pub fn clear_all(&self) {
        self.collections.write().clear();
    }
}

impl Default for PersistenceStore {
    fn default() -> Self {
        Self::new()
    }
}

impl Clone for PersistenceStore {
    fn clone(&self) -> Self {
        PersistenceStore {
            collections: Arc::clone(&self.collections),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_document_new() {
        let doc = Document::new("users", serde_json::json!({"name": "Alice"}));
        assert_eq!(doc.collection, "users");
        assert_eq!(doc.data["name"], "Alice");
        assert_eq!(doc.version, 1);
    }

    #[test]
    fn test_document_with_id() {
        let doc = Document::with_id("user-1", "users", serde_json::json!({"name": "Bob"}));
        assert_eq!(doc.id, "user-1");
        assert_eq!(doc.collection, "users");
        assert_eq!(doc.version, 1);
    }

    #[test]
    fn test_document_update_data() {
        let mut doc = Document::new("users", serde_json::json!({"name": "Charlie"}));
        let old_version = doc.version;
        let old_updated = doc.updated_at.clone();
        doc.update_data(serde_json::json!({"name": "Charles"}));
        assert_eq!(doc.version, old_version + 1);
        assert_eq!(doc.data["name"], "Charles");
        assert_ne!(doc.updated_at, old_updated);
    }

    #[test]
    fn test_persistence_insert() {
        let store = PersistenceStore::new();
        let doc = Document::new("users", serde_json::json!({"name": "Diana"}));
        let doc_id = doc.id.clone();
        let result = store.insert(doc);
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), doc_id);
    }

    #[test]
    fn test_persistence_get_found() {
        let store = PersistenceStore::new();
        let doc = Document::new("users", serde_json::json!({"name": "Eve"}));
        let doc_id = doc.id.clone();
        store.insert(doc.clone()).unwrap();

        let retrieved = store.get("users", &doc_id).unwrap();
        assert!(retrieved.is_some());
        assert_eq!(retrieved.unwrap().data["name"], "Eve");
    }

    #[test]
    fn test_persistence_get_not_found() {
        let store = PersistenceStore::new();
        let result = store.get("users", "nonexistent").unwrap();
        assert!(result.is_none());
    }

    #[test]
    fn test_persistence_update() {
        let store = PersistenceStore::new();
        let doc = Document::new("users", serde_json::json!({"name": "Frank"}));
        let doc_id = doc.id.clone();
        store.insert(doc).unwrap();

        let updated = store.update("users", &doc_id, serde_json::json!({"name": "Franklin"})).unwrap();
        assert_eq!(updated.data["name"], "Franklin");
        assert_eq!(updated.version, 2);
    }

    #[test]
    fn test_persistence_update_nonexistent() {
        let store = PersistenceStore::new();
        let result = store.update("users", "nonexistent", serde_json::json!({"name": "Grace"}));
        assert!(result.is_err());
    }

    #[test]
    fn test_persistence_delete() {
        let store = PersistenceStore::new();
        let doc = Document::new("users", serde_json::json!({"name": "Henry"}));
        let doc_id = doc.id.clone();
        store.insert(doc).unwrap();

        let deleted = store.delete("users", &doc_id).unwrap();
        assert!(deleted);

        let retrieved = store.get("users", &doc_id).unwrap();
        assert!(retrieved.is_none());
    }

    #[test]
    fn test_persistence_delete_nonexistent() {
        let store = PersistenceStore::new();
        let deleted = store.delete("users", "nonexistent").unwrap();
        assert!(!deleted);
    }

    #[test]
    fn test_persistence_list_collection() {
        let store = PersistenceStore::new();
        store.insert(Document::new("users", serde_json::json!({"name": "Iris"}))).unwrap();
        store.insert(Document::new("users", serde_json::json!({"name": "Jack"}))).unwrap();
        store.insert(Document::new("posts", serde_json::json!({"title": "Post 1"}))).unwrap();

        let users = store.list_collection("users").unwrap();
        assert_eq!(users.len(), 2);

        let posts = store.list_collection("posts").unwrap();
        assert_eq!(posts.len(), 1);
    }

    #[test]
    fn test_persistence_collections() {
        let store = PersistenceStore::new();
        store.insert(Document::new("users", serde_json::json!({"name": "Kate"}))).unwrap();
        store.insert(Document::new("posts", serde_json::json!({"title": "Post 1"}))).unwrap();

        let collections = store.collections();
        assert_eq!(collections.len(), 2);
        assert!(collections.contains(&"users".to_string()));
        assert!(collections.contains(&"posts".to_string()));
    }

    #[test]
    fn test_persistence_collection_size() {
        let store = PersistenceStore::new();
        store.insert(Document::new("users", serde_json::json!({"name": "Leo"}))).unwrap();
        store.insert(Document::new("users", serde_json::json!({"name": "Mia"}))).unwrap();

        assert_eq!(store.collection_size("users"), 2);
        assert_eq!(store.collection_size("nonexistent"), 0);
    }

    #[test]
    fn test_persistence_clear_collection() {
        let store = PersistenceStore::new();
        store.insert(Document::new("users", serde_json::json!({"name": "Nina"}))).unwrap();
        store.insert(Document::new("posts", serde_json::json!({"title": "Post 1"}))).unwrap();

        store.clear_collection("users").unwrap();
        assert_eq!(store.collection_size("users"), 0);
        assert_eq!(store.collection_size("posts"), 1);
    }

    #[test]
    fn test_persistence_clear_all() {
        let store = PersistenceStore::new();
        store.insert(Document::new("users", serde_json::json!({"name": "Oscar"}))).unwrap();
        store.insert(Document::new("posts", serde_json::json!({"title": "Post 1"}))).unwrap();

        store.clear_all();
        assert_eq!(store.collections().len(), 0);
    }

    #[test]
    fn test_persistence_clone() {
        let store1 = PersistenceStore::new();
        store1.insert(Document::new("users", serde_json::json!({"name": "Paul"}))).unwrap();

        let store2 = store1.clone();
        let users = store2.list_collection("users").unwrap();
        assert_eq!(users.len(), 1);
    }

    #[test]
    fn test_document_serialization() {
        let doc = Document::new("users", serde_json::json!({"name": "Quinn"}));
        let json = serde_json::to_string(&doc).unwrap();
        let deserialized: Document = serde_json::from_str(&json).unwrap();
        assert_eq!(doc.id, deserialized.id);
        assert_eq!(doc.collection, deserialized.collection);
    }
}
