//! Index management and document storage for the search system.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// A document identifier used throughout the search system.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DocId(pub u32);

/// Metadata associated with a document.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocMetadata {
    pub id: DocId,
    pub title: String,
    pub content: String,
    pub category: String,
    pub timestamp: u64,
}

/// Tokenizes text into individual terms.
pub fn tokenize(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .collect()
}

/// The inverted index maps terms to the documents that contain them.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InvertedIndex {
    // term -> (doc_id, positions)
    index: HashMap<String, HashMap<DocId, Vec<usize>>>,
}

impl InvertedIndex {
    /// Creates a new empty inverted index.
    pub fn new() -> Self {
        InvertedIndex {
            index: HashMap::new(),
        }
    }

    /// Adds a document to the index.
    pub fn add_document(&mut self, doc_id: DocId, content: &str) {
        let tokens = tokenize(content);
        for (pos, term) in tokens.iter().enumerate() {
            self.index
                .entry(term.clone())
                .or_insert_with(HashMap::new)
                .entry(doc_id)
                .or_insert_with(Vec::new)
                .push(pos);
        }
    }

    /// Removes a document from the index.
    pub fn remove_document(&mut self, doc_id: DocId) {
        for positions in self.index.values_mut() {
            positions.remove(&doc_id);
        }
    }

    /// Gets all documents containing a specific term.
    pub fn get_documents_for_term(&self, term: &str) -> Vec<DocId> {
        self.index
            .get(term)
            .map(|docs| docs.keys().copied().collect())
            .unwrap_or_default()
    }

    /// Gets the positions of a term in a specific document.
    pub fn get_term_positions(&self, term: &str, doc_id: DocId) -> Vec<usize> {
        self.index
            .get(term)
            .and_then(|docs| docs.get(&doc_id))
            .cloned()
            .unwrap_or_default()
    }

    /// Checks if the index contains a term.
    pub fn contains_term(&self, term: &str) -> bool {
        self.index.contains_key(term)
    }

    /// Returns the total number of unique terms in the index.
    pub fn term_count(&self) -> usize {
        self.index.len()
    }

    /// Gets all terms in the index.
    pub fn all_terms(&self) -> Vec<String> {
        self.index.keys().cloned().collect()
    }
}

impl Default for InvertedIndex {
    fn default() -> Self {
        Self::new()
    }
}

/// Document storage system.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocumentStore {
    documents: HashMap<DocId, DocMetadata>,
}

impl DocumentStore {
    /// Creates a new empty document store.
    pub fn new() -> Self {
        DocumentStore {
            documents: HashMap::new(),
        }
    }

    /// Adds a document to the store.
    pub fn add(&mut self, doc: DocMetadata) {
        self.documents.insert(doc.id, doc);
    }

    /// Removes a document from the store.
    pub fn remove(&mut self, doc_id: DocId) -> Option<DocMetadata> {
        self.documents.remove(&doc_id)
    }

    /// Retrieves a document by ID.
    pub fn get(&self, doc_id: DocId) -> Option<&DocMetadata> {
        self.documents.get(&doc_id)
    }

    /// Retrieves a mutable reference to a document.
    pub fn get_mut(&mut self, doc_id: DocId) -> Option<&mut DocMetadata> {
        self.documents.get_mut(&doc_id)
    }

    /// Returns the total number of documents.
    pub fn count(&self) -> usize {
        self.documents.len()
    }

    /// Returns all document IDs.
    pub fn all_ids(&self) -> Vec<DocId> {
        self.documents.keys().copied().collect()
    }

    /// Returns all documents in the store.
    pub fn all_documents(&self) -> Vec<&DocMetadata> {
        self.documents.values().collect()
    }
}

impl Default for DocumentStore {
    fn default() -> Self {
        Self::new()
    }
}

/// Main search index combining inverted index and document storage.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchIndex {
    pub inverted_index: InvertedIndex,
    pub document_store: DocumentStore,
}

impl SearchIndex {
    /// Creates a new empty search index.
    pub fn new() -> Self {
        SearchIndex {
            inverted_index: InvertedIndex::new(),
            document_store: DocumentStore::new(),
        }
    }

    /// Indexes a document.
    pub fn index_document(&mut self, doc: DocMetadata) {
        let doc_id = doc.id;
        let content = format!("{} {}", doc.title, doc.content);
        self.inverted_index.add_document(doc_id, &content);
        self.document_store.add(doc);
    }

    /// Removes a document from the index.
    pub fn remove_document(&mut self, doc_id: DocId) {
        self.inverted_index.remove_document(doc_id);
        self.document_store.remove(doc_id);
    }

    /// Clears the entire index.
    pub fn clear(&mut self) {
        self.inverted_index = InvertedIndex::new();
        self.document_store = DocumentStore::new();
    }

    /// Gets the total number of indexed documents.
    pub fn document_count(&self) -> usize {
        self.document_store.count()
    }
}

impl Default for SearchIndex {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tokenize_simple() {
        let result = tokenize("Hello World");
        assert_eq!(result, vec!["hello", "world"]);
    }

    #[test]
    fn test_tokenize_with_punctuation() {
        let result = tokenize("Hello, World!");
        assert_eq!(result, vec!["hello", "world"]);
    }

    #[test]
    fn test_tokenize_mixed_case() {
        let result = tokenize("HeLLo WoRLd");
        assert_eq!(result, vec!["hello", "world"]);
    }

    #[test]
    fn test_tokenize_numbers() {
        let result = tokenize("Version 2.0.1");
        assert_eq!(result, vec!["version", "2", "0", "1"]);
    }

    #[test]
    fn test_tokenize_empty() {
        let result = tokenize("");
        assert!(result.is_empty());
    }

    #[test]
    fn test_inverted_index_new() {
        let index = InvertedIndex::new();
        assert_eq!(index.term_count(), 0);
    }

    #[test]
    fn test_inverted_index_add_document() {
        let mut index = InvertedIndex::new();
        index.add_document(DocId(1), "hello world");
        assert!(index.contains_term("hello"));
        assert!(index.contains_term("world"));
    }

    #[test]
    fn test_inverted_index_get_documents() {
        let mut index = InvertedIndex::new();
        index.add_document(DocId(1), "hello world");
        index.add_document(DocId(2), "hello there");

        let docs = index.get_documents_for_term("hello");
        assert_eq!(docs.len(), 2);
        assert!(docs.contains(&DocId(1)));
        assert!(docs.contains(&DocId(2)));
    }

    #[test]
    fn test_inverted_index_term_positions() {
        let mut index = InvertedIndex::new();
        index.add_document(DocId(1), "hello world hello");

        let positions = index.get_term_positions("hello", DocId(1));
        assert_eq!(positions.len(), 2);
    }

    #[test]
    fn test_inverted_index_remove_document() {
        let mut index = InvertedIndex::new();
        index.add_document(DocId(1), "hello world");
        assert!(index.contains_term("hello"));

        index.remove_document(DocId(1));
        assert!(!index.contains_term("hello"));
    }

    #[test]
    fn test_document_store_add() {
        let mut store = DocumentStore::new();
        let doc = DocMetadata {
            id: DocId(1),
            title: "Test".to_string(),
            content: "Content".to_string(),
            category: "cat".to_string(),
            timestamp: 0,
        };
        store.add(doc.clone());
        assert_eq!(store.count(), 1);
        assert_eq!(store.get(DocId(1)).unwrap().title, "Test");
    }

    #[test]
    fn test_document_store_remove() {
        let mut store = DocumentStore::new();
        let doc = DocMetadata {
            id: DocId(1),
            title: "Test".to_string(),
            content: "Content".to_string(),
            category: "cat".to_string(),
            timestamp: 0,
        };
        store.add(doc);
        store.remove(DocId(1));
        assert_eq!(store.count(), 0);
    }

    #[test]
    fn test_document_store_get() {
        let mut store = DocumentStore::new();
        let doc = DocMetadata {
            id: DocId(1),
            title: "Title".to_string(),
            content: "Content".to_string(),
            category: "cat".to_string(),
            timestamp: 100,
        };
        store.add(doc);
        let retrieved = store.get(DocId(1)).unwrap();
        assert_eq!(retrieved.id, DocId(1));
        assert_eq!(retrieved.timestamp, 100);
    }

    #[test]
    fn test_search_index_new() {
        let index = SearchIndex::new();
        assert_eq!(index.document_count(), 0);
    }

    #[test]
    fn test_search_index_document_indexing() {
        let mut index = SearchIndex::new();
        let doc = DocMetadata {
            id: DocId(1),
            title: "Hello".to_string(),
            content: "World".to_string(),
            category: "test".to_string(),
            timestamp: 0,
        };
        index.index_document(doc);
        assert_eq!(index.document_count(), 1);
    }

    #[test]
    fn test_search_index_multiple_documents() {
        let mut index = SearchIndex::new();
        for i in 0..5 {
            let doc = DocMetadata {
                id: DocId(i),
                title: format!("Doc {}", i),
                content: format!("Content {}", i),
                category: "test".to_string(),
                timestamp: i as u64,
            };
            index.index_document(doc);
        }
        assert_eq!(index.document_count(), 5);
    }

    #[test]
    fn test_search_index_clear() {
        let mut index = SearchIndex::new();
        let doc = DocMetadata {
            id: DocId(1),
            title: "Test".to_string(),
            content: "Content".to_string(),
            category: "cat".to_string(),
            timestamp: 0,
        };
        index.index_document(doc);
        assert_eq!(index.document_count(), 1);

        index.clear();
        assert_eq!(index.document_count(), 0);
    }

    #[test]
    fn test_inverted_index_all_terms() {
        let mut index = InvertedIndex::new();
        index.add_document(DocId(1), "apple banana cherry");

        let terms = index.all_terms();
        assert_eq!(terms.len(), 3);
    }

    #[test]
    fn test_document_store_all_ids() {
        let mut store = DocumentStore::new();
        for i in 0..3 {
            store.add(DocMetadata {
                id: DocId(i),
                title: format!("Doc {}", i),
                content: "Content".to_string(),
                category: "cat".to_string(),
                timestamp: i as u64,
            });
        }

        let ids = store.all_ids();
        assert_eq!(ids.len(), 3);
    }

    #[test]
    fn test_tokenize_multiple_spaces() {
        let result = tokenize("hello    world");
        assert_eq!(result, vec!["hello", "world"]);
    }

    #[test]
    fn test_inverted_index_get_nonexistent_term() {
        let index = InvertedIndex::new();
        let docs = index.get_documents_for_term("nonexistent");
        assert!(docs.is_empty());
    }

    #[test]
    fn test_document_store_get_nonexistent() {
        let store = DocumentStore::new();
        assert!(store.get(DocId(999)).is_none());
    }

    #[test]
    fn test_search_index_remove_document() {
        let mut index = SearchIndex::new();
        let doc = DocMetadata {
            id: DocId(1),
            title: "Test".to_string(),
            content: "Content".to_string(),
            category: "cat".to_string(),
            timestamp: 0,
        };
        index.index_document(doc);
        assert_eq!(index.document_count(), 1);

        index.remove_document(DocId(1));
        assert_eq!(index.document_count(), 0);
    }
}
