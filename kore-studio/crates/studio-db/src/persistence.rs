use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use uuid::Uuid;
use parking_lot::RwLock;
use std::sync::Arc;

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
        let now = chrono::Utc::now().to_rfc3339();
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
        let now = chrono::Utc::now().to_rfc3339();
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
        self.updated_at = chrono::Utc::now().to_rfc3339();
        self.version += 1;
    }
}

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
        Ok(collections.get(collection).and_then(|coll| coll.get(id).cloned()))
    }

    pub fn update(&self, collection: &str, id: &str, data: serde_json::Value) -> Result<Document, String> {
        let mut collections = self.collections.write();
        let coll_map = collections.get_mut(collection).ok_or_else(|| format!("Collection not found"))?;
        let doc = coll_map.get_mut(id).ok_or_else(|| format!("Document not found"))?;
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
        Ok(collections.get(collection).map(|coll| coll.values().cloned().collect()).unwrap_or_default())
    }

    pub fn collections(&self) -> Vec<String> {
        self.collections.read().keys().cloned().collect()
    }

    pub fn collection_size(&self, collection: &str) -> usize {
        self.collections.read().get(collection).map(|coll| coll.len()).unwrap_or(0)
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
    #[test] fn test_doc_new() { let doc = Document::new("users", serde_json::json!({"name": "A"})); assert_eq!(doc.collection, "users"); }
    #[test] fn test_doc_with_id() { let doc = Document::with_id("u1", "users", serde_json::json!({"name": "B"})); assert_eq!(doc.id, "u1"); }
    #[test] fn test_doc_update() { let mut doc = Document::new("users", serde_json::json!({"name": "C"})); let old_v = doc.version; doc.update_data(serde_json::json!({"name": "CC"})); assert_eq!(doc.version, old_v + 1); }
    #[test] fn test_insert() { let store = PersistenceStore::new(); let doc = Document::new("users", serde_json::json!({"name": "D"})); let id = doc.id.clone(); assert!(store.insert(doc).is_ok()); }
    #[test] fn test_get_found() { let store = PersistenceStore::new(); let doc = Document::new("users", serde_json::json!({"name": "E"})); let id = doc.id.clone(); store.insert(doc).unwrap(); assert!(store.get("users", &id).unwrap().is_some()); }
    #[test] fn test_get_not_found() { let store = PersistenceStore::new(); assert!(store.get("users", "none").unwrap().is_none()); }
    #[test] fn test_update() { let store = PersistenceStore::new(); let doc = Document::new("users", serde_json::json!({"name": "F"})); let id = doc.id.clone(); store.insert(doc).unwrap(); assert!(store.update("users", &id, serde_json::json!({"name": "FF"})).is_ok()); }
    #[test] fn test_delete() { let store = PersistenceStore::new(); let doc = Document::new("users", serde_json::json!({"name": "G"})); let id = doc.id.clone(); store.insert(doc).unwrap(); assert!(store.delete("users", &id).unwrap()); }
    #[test] fn test_list() { let store = PersistenceStore::new(); store.insert(Document::new("users", serde_json::json!({"name": "H"}))).unwrap(); store.insert(Document::new("users", serde_json::json!({"name": "I"}))).unwrap(); assert_eq!(store.list_collection("users").unwrap().len(), 2); }
    #[test] fn test_collections() { let store = PersistenceStore::new(); store.insert(Document::new("users", serde_json::json!({"name": "J"}))).unwrap(); store.insert(Document::new("posts", serde_json::json!({"title": "P"}))).unwrap(); assert_eq!(store.collections().len(), 2); }
    #[test] fn test_size() { let store = PersistenceStore::new(); store.insert(Document::new("users", serde_json::json!({"name": "K"}))).unwrap(); store.insert(Document::new("users", serde_json::json!({"name": "L"}))).unwrap(); assert_eq!(store.collection_size("users"), 2); }
    #[test] fn test_clear() { let store = PersistenceStore::new(); store.insert(Document::new("users", serde_json::json!({"name": "M"}))).unwrap(); store.clear_collection("users").unwrap(); assert_eq!(store.collection_size("users"), 0); }
    #[test] fn test_clone() { let s1 = PersistenceStore::new(); s1.insert(Document::new("users", serde_json::json!({"name": "N"}))).unwrap(); let s2 = s1.clone(); assert_eq!(s2.collection_size("users"), 1); }
    #[test] fn test_serialize() { let doc = Document::new("users", serde_json::json!({"name": "O"})); let _json = serde_json::to_string(&doc).unwrap(); }
    #[test] fn test_insert_many() { let store = PersistenceStore::new(); for i in 0..10 { store.insert(Document::new("users", serde_json::json!({"id": i}))).unwrap(); } assert_eq!(store.collection_size("users"), 10); }
    #[test] fn test_update_multiple() { let store = PersistenceStore::new(); let doc = Document::new("users", serde_json::json!({"val": 1})); let id = doc.id.clone(); store.insert(doc).unwrap(); for _ in 0..5 { store.update("users", &id, serde_json::json!({"val": 2})).unwrap(); } assert_eq!(store.get("users", &id).unwrap().unwrap().version, 6); }
    #[test] fn test_clear_all() { let store = PersistenceStore::new(); store.insert(Document::new("users", serde_json::json!({"name": "P"}))).unwrap(); store.insert(Document::new("posts", serde_json::json!({"title": "Q"}))).unwrap(); store.clear_all(); assert_eq!(store.collections().len(), 0); }
}
