use std::collections::{HashMap, HashSet};
use std::sync::{Arc, RwLock};

/// Unique document identifier
#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct DocId(pub u64);

/// Metadata associated with a document
#[derive(Debug, Clone)]
pub struct DocMetadata {
    pub id: DocId,
    pub title: String,
    pub content: String,
    pub url: String,
    pub created_at: i64,
    pub tags: Vec<String>,
}

impl DocMetadata {
    pub fn new(id: DocId, title: String, content: String, url: String) -> Self {
        Self {
            id,
            title,
            content,
            url,
            created_at: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs() as i64,
            tags: Vec::new(),
        }
    }

    pub fn with_tags(mut self, tags: Vec<String>) -> Self {
        self.tags = tags;
        self
    }
}

/// Tokenizes text into normalized tokens
pub fn tokenize(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|token| !token.is_empty() && token.len() > 1)
        .map(|token| token.to_string())
        .collect()
}

/// Inverted index mapping tokens to documents
#[derive(Debug, Clone)]
pub struct InvertedIndex {
    // token -> (doc_id -> position list)
    index: Arc<RwLock<HashMap<String, HashMap<DocId, Vec<usize>>>>>,
}

impl InvertedIndex {
    pub fn new() -> Self {
        Self {
            index: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Add a document to the index
    pub fn add_document(&self, doc_id: DocId, tokens: Vec<String>) {
        let mut index = self.index.write().unwrap();
        for (position, token) in tokens.into_iter().enumerate() {
            let docs = index.entry(token).or_insert_with(HashMap::new);
            docs.entry(doc_id)
                .or_insert_with(Vec::new)
                .push(position);
        }
    }

    /// Remove a document from the index
    pub fn remove_document(&self, doc_id: DocId) {
        let mut index = self.index.write().unwrap();
        for entry in index.values_mut() {
            entry.remove(&doc_id);
        }
        index.retain(|_, docs| !docs.is_empty());
    }

    /// Get all documents containing a token
    pub fn get_documents(&self, token: &str) -> Vec<DocId> {
        let index = self.index.read().unwrap();
        index
            .get(&token.to_lowercase())
            .map(|docs| docs.keys().copied().collect())
            .unwrap_or_default()
    }

    /// Get term frequency for a token in a document
    pub fn get_term_frequency(&self, token: &str, doc_id: DocId) -> usize {
        let index = self.index.read().unwrap();
        index
            .get(&token.to_lowercase())
            .and_then(|docs| docs.get(&doc_id))
            .map(|positions| positions.len())
            .unwrap_or(0)
    }

    /// Get total number of unique tokens
    pub fn token_count(&self) -> usize {
        self.index.read().unwrap().len()
    }

    /// Get total number of documents with this token
    pub fn document_count(&self, token: &str) -> usize {
        let index = self.index.read().unwrap();
        index
            .get(&token.to_lowercase())
            .map(|docs| docs.len())
            .unwrap_or(0)
    }

    /// Get all tokens in the index
    pub fn all_tokens(&self) -> Vec<String> {
        let index = self.index.read().unwrap();
        index.keys().cloned().collect()
    }
}

impl Default for InvertedIndex {
    fn default() -> Self {
        Self::new()
    }
}

/// Stores document metadata
#[derive(Debug, Clone)]
pub struct DocumentStore {
    documents: Arc<RwLock<HashMap<DocId, DocMetadata>>>,
}

impl DocumentStore {
    pub fn new() -> Self {
        Self {
            documents: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Store a document
    pub fn store(&self, doc: DocMetadata) {
        let mut docs = self.documents.write().unwrap();
        docs.insert(doc.id, doc);
    }

    /// Retrieve a document
    pub fn get(&self, doc_id: DocId) -> Option<DocMetadata> {
        let docs = self.documents.read().unwrap();
        docs.get(&doc_id).cloned()
    }

    /// Remove a document
    pub fn remove(&self, doc_id: DocId) -> Option<DocMetadata> {
        let mut docs = self.documents.write().unwrap();
        docs.remove(&doc_id)
    }

    /// Get all documents
    pub fn all(&self) -> Vec<DocMetadata> {
        let docs = self.documents.read().unwrap();
        docs.values().cloned().collect()
    }

    /// Get all document IDs
    pub fn all_ids(&self) -> Vec<DocId> {
        let docs = self.documents.read().unwrap();
        docs.keys().copied().collect()
    }

    /// Total document count
    pub fn count(&self) -> usize {
        self.documents.read().unwrap().len()
    }

    /// Check if document exists
    pub fn exists(&self, doc_id: DocId) -> bool {
        self.documents.read().unwrap().contains_key(&doc_id)
    }
}

impl Default for DocumentStore {
    fn default() -> Self {
        Self::new()
    }
}

/// Complete search index combining inverted index and document store
#[derive(Debug, Clone)]
pub struct SearchIndex {
    inverted_index: InvertedIndex,
    document_store: DocumentStore,
}

impl SearchIndex {
    pub fn new() -> Self {
        Self {
            inverted_index: InvertedIndex::new(),
            document_store: DocumentStore::new(),
        }
    }

    /// Index a document
    pub fn index_document(&self, doc: DocMetadata) {
        let tokens = tokenize(&format!("{} {}", doc.title, doc.content));
        let doc_id = doc.id;
        self.document_store.store(doc);
        self.inverted_index.add_document(doc_id, tokens);
    }

    /// Remove a document from index
    pub fn remove_document(&self, doc_id: DocId) {
        self.inverted_index.remove_document(doc_id);
        self.document_store.remove(doc_id);
    }

    /// Find documents containing token
    pub fn find(&self, token: &str) -> Vec<DocId> {
        self.inverted_index.get_documents(token)
    }

    /// Find documents containing all tokens
    pub fn find_all_tokens(&self, tokens: &[String]) -> Vec<DocId> {
        if tokens.is_empty() {
            return self.document_store.all_ids();
        }

        let mut result = self.inverted_index.get_documents(&tokens[0]);
        for token in &tokens[1..] {
            let next = self.inverted_index.get_documents(token);
            result.retain(|id| next.contains(id));
        }
        result
    }

    /// Get document metadata
    pub fn get_document(&self, doc_id: DocId) -> Option<DocMetadata> {
        self.document_store.get(doc_id)
    }

    /// Get term frequency
    pub fn term_frequency(&self, token: &str, doc_id: DocId) -> usize {
        self.inverted_index.get_term_frequency(token, doc_id)
    }

    /// Get document frequency (number of documents containing token)
    pub fn document_frequency(&self, token: &str) -> usize {
        self.inverted_index.document_count(token)
    }

    /// Get total documents in index
    pub fn total_documents(&self) -> usize {
        self.document_store.count()
    }

    /// Get all tokens in index
    pub fn all_tokens(&self) -> Vec<String> {
        self.inverted_index.all_tokens()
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
    fn test_tokenize_basic() {
        let tokens = tokenize("Hello World");
        assert_eq!(tokens, vec!["hello", "world"]);
    }

    #[test]
    fn test_tokenize_punctuation() {
        let tokens = tokenize("Hello, World! How are you?");
        assert!(tokens.contains(&"hello".to_string()));
        assert!(tokens.contains(&"world".to_string()));
        assert!(!tokens.contains(&"".to_string()));
    }

    #[test]
    fn test_tokenize_numbers() {
        let tokens = tokenize("Version 2.0 released on 2024-01-01");
        assert!(tokens.contains(&"version".to_string()));
        assert!(tokens.contains(&"released".to_string()));
    }

    #[test]
    fn test_tokenize_single_char_filtered() {
        let tokens = tokenize("a b c test");
        assert!(!tokens.contains(&"a".to_string()));
        assert!(tokens.contains(&"test".to_string()));
    }

    #[test]
    fn test_doc_metadata_creation() {
        let doc = DocMetadata::new(
            DocId(1),
            "Title".to_string(),
            "Content".to_string(),
            "http://example.com".to_string(),
        );
        assert_eq!(doc.id, DocId(1));
        assert_eq!(doc.title, "Title");
        assert!(doc.created_at > 0);
    }

    #[test]
    fn test_doc_metadata_with_tags() {
        let doc = DocMetadata::new(
            DocId(1),
            "Title".to_string(),
            "Content".to_string(),
            "http://example.com".to_string(),
        )
        .with_tags(vec!["tag1".to_string(), "tag2".to_string()]);

        assert_eq!(doc.tags.len(), 2);
        assert!(doc.tags.contains(&"tag1".to_string()));
    }

    #[test]
    fn test_inverted_index_add_document() {
        let index = InvertedIndex::new();
        let tokens = vec!["hello".to_string(), "world".to_string()];
        index.add_document(DocId(1), tokens);

        assert_eq!(index.get_documents("hello"), vec![DocId(1)]);
    }

    #[test]
    fn test_inverted_index_multiple_documents() {
        let index = InvertedIndex::new();
        index.add_document(DocId(1), vec!["hello".to_string()]);
        index.add_document(DocId(2), vec!["hello".to_string()]);
        index.add_document(DocId(3), vec!["world".to_string()]);

        let docs = index.get_documents("hello");
        assert_eq!(docs.len(), 2);
        assert!(docs.contains(&DocId(1)));
        assert!(docs.contains(&DocId(2)));
    }

    #[test]
    fn test_inverted_index_remove_document() {
        let index = InvertedIndex::new();
        index.add_document(DocId(1), vec!["hello".to_string()]);
        index.add_document(DocId(2), vec!["hello".to_string()]);

        index.remove_document(DocId(1));

        let docs = index.get_documents("hello");
        assert_eq!(docs.len(), 1);
        assert_eq!(docs[0], DocId(2));
    }

    #[test]
    fn test_inverted_index_term_frequency() {
        let index = InvertedIndex::new();
        let tokens = vec![
            "hello".to_string(),
            "world".to_string(),
            "hello".to_string(),
        ];
        index.add_document(DocId(1), tokens);

        assert_eq!(index.get_term_frequency("hello", DocId(1)), 2);
        assert_eq!(index.get_term_frequency("world", DocId(1)), 1);
        assert_eq!(index.get_term_frequency("missing", DocId(1)), 0);
    }

    #[test]
    fn test_inverted_index_document_count() {
        let index = InvertedIndex::new();
        index.add_document(DocId(1), vec!["test".to_string()]);
        index.add_document(DocId(2), vec!["test".to_string()]);
        index.add_document(DocId(3), vec!["other".to_string()]);

        assert_eq!(index.document_count("test"), 2);
        assert_eq!(index.document_count("other"), 1);
        assert_eq!(index.document_count("missing"), 0);
    }

    #[test]
    fn test_inverted_index_all_tokens() {
        let index = InvertedIndex::new();
        index.add_document(DocId(1), vec!["hello".to_string(), "world".to_string()]);

        let tokens = index.all_tokens();
        assert_eq!(tokens.len(), 2);
        assert!(tokens.contains(&"hello".to_string()));
        assert!(tokens.contains(&"world".to_string()));
    }

    #[test]
    fn test_document_store_store_and_get() {
        let store = DocumentStore::new();
        let doc = DocMetadata::new(
            DocId(1),
            "Title".to_string(),
            "Content".to_string(),
            "http://example.com".to_string(),
        );

        store.store(doc.clone());
        let retrieved = store.get(DocId(1)).unwrap();

        assert_eq!(retrieved.id, doc.id);
        assert_eq!(retrieved.title, doc.title);
    }

    #[test]
    fn test_document_store_remove() {
        let store = DocumentStore::new();
        let doc = DocMetadata::new(
            DocId(1),
            "Title".to_string(),
            "Content".to_string(),
            "http://example.com".to_string(),
        );

        store.store(doc);
        assert!(store.exists(DocId(1)));

        let removed = store.remove(DocId(1));
        assert!(removed.is_some());
        assert!(!store.exists(DocId(1)));
    }

    #[test]
    fn test_document_store_all() {
        let store = DocumentStore::new();
        for i in 1..=3 {
            let doc = DocMetadata::new(
                DocId(i),
                format!("Title {}", i),
                "Content".to_string(),
                "http://example.com".to_string(),
            );
            store.store(doc);
        }

        let all = store.all();
        assert_eq!(all.len(), 3);
    }

    #[test]
    fn test_document_store_count() {
        let store = DocumentStore::new();
        assert_eq!(store.count(), 0);

        let doc = DocMetadata::new(
            DocId(1),
            "Title".to_string(),
            "Content".to_string(),
            "http://example.com".to_string(),
        );
        store.store(doc);

        assert_eq!(store.count(), 1);
    }

    #[test]
    fn test_search_index_index_document() {
        let index = SearchIndex::new();
        let doc = DocMetadata::new(
            DocId(1),
            "Hello World".to_string(),
            "Test content".to_string(),
            "http://example.com".to_string(),
        );

        index.index_document(doc);

        assert!(index.find("hello").contains(&DocId(1)));
        assert!(index.find("world").contains(&DocId(1)));
    }

    #[test]
    fn test_search_index_remove_document() {
        let index = SearchIndex::new();
        let doc = DocMetadata::new(
            DocId(1),
            "Hello World".to_string(),
            "Test content".to_string(),
            "http://example.com".to_string(),
        );

        index.index_document(doc);
        assert!(index.find("hello").contains(&DocId(1)));

        index.remove_document(DocId(1));
        assert!(!index.find("hello").contains(&DocId(1)));
        assert!(!index.get_document(DocId(1)).is_some());
    }

    #[test]
    fn test_search_index_find() {
        let index = SearchIndex::new();
        let doc1 = DocMetadata::new(
            DocId(1),
            "Hello World".to_string(),
            "Content".to_string(),
            "http://example1.com".to_string(),
        );
        let doc2 = DocMetadata::new(
            DocId(2),
            "Hello Universe".to_string(),
            "Content".to_string(),
            "http://example2.com".to_string(),
        );

        index.index_document(doc1);
        index.index_document(doc2);

        let results = index.find("hello");
        assert_eq!(results.len(), 2);
    }

    #[test]
    fn test_search_index_find_all_tokens() {
        let index = SearchIndex::new();
        let doc1 = DocMetadata::new(
            DocId(1),
            "Hello World".to_string(),
            "Content".to_string(),
            "http://example1.com".to_string(),
        );
        let doc2 = DocMetadata::new(
            DocId(2),
            "Hello Universe".to_string(),
            "Content".to_string(),
            "http://example2.com".to_string(),
        );

        index.index_document(doc1);
        index.index_document(doc2);

        let results = index.find_all_tokens(&["hello".to_string(), "world".to_string()]);
        assert_eq!(results.len(), 1);
        assert_eq!(results[0], DocId(1));
    }

    #[test]
    fn test_search_index_term_frequency() {
        let index = SearchIndex::new();
        let doc = DocMetadata::new(
            DocId(1),
            "test test".to_string(),
            "test content test".to_string(),
            "http://example.com".to_string(),
        );

        index.index_document(doc);
        assert!(index.term_frequency("test", DocId(1)) > 0);
    }

    #[test]
    fn test_search_index_total_documents() {
        let index = SearchIndex::new();
        assert_eq!(index.total_documents(), 0);

        for i in 1..=3 {
            let doc = DocMetadata::new(
                DocId(i),
                format!("Doc {}", i),
                "Content".to_string(),
                "http://example.com".to_string(),
            );
            index.index_document(doc);
        }

        assert_eq!(index.total_documents(), 3);
    }

    #[test]
    fn test_search_index_all_tokens() {
        let index = SearchIndex::new();
        let doc = DocMetadata::new(
            DocId(1),
            "Hello World".to_string(),
            "Test content".to_string(),
            "http://example.com".to_string(),
        );

        index.index_document(doc);

        let tokens = index.all_tokens();
        assert!(!tokens.is_empty());
        assert!(tokens.contains(&"hello".to_string()));
    }
}
