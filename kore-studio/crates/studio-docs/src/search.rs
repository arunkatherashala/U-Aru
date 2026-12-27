//! Full-text search module for KORE Studio documentation.

use crate::api_docs::ApiDoc;
use crate::manuals::Manual;
use crate::tutorials::Tutorial;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Represents a search query.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SearchQuery {
    /// The search term.
    pub term: String,
    /// Whether to use regex matching.
    pub use_regex: bool,
    /// Maximum number of results to return.
    pub max_results: Option<usize>,
    /// Document types to search in (e.g., "manual", "tutorial", "api").
    pub doc_types: Vec<String>,
}

impl SearchQuery {
    /// Creates a new search query.
    pub fn new(term: String) -> Self {
        Self {
            term,
            use_regex: false,
            max_results: None,
            doc_types: vec![
                "manual".to_string(),
                "tutorial".to_string(),
                "api".to_string(),
            ],
        }
    }

    /// Enables regex matching.
    pub fn with_regex(mut self) -> Self {
        self.use_regex = true;
        self
    }

    /// Sets maximum results.
    pub fn with_max_results(mut self, max: usize) -> Self {
        self.max_results = Some(max);
        self
    }

    /// Restricts search to specific document types.
    pub fn with_doc_types(mut self, types: Vec<String>) -> Self {
        self.doc_types = types;
        self
    }

    /// Sets to search only manuals.
    pub fn manuals_only(mut self) -> Self {
        self.doc_types = vec!["manual".to_string()];
        self
    }

    /// Sets to search only tutorials.
    pub fn tutorials_only(mut self) -> Self {
        self.doc_types = vec!["tutorial".to_string()];
        self
    }

    /// Sets to search only API docs.
    pub fn api_docs_only(mut self) -> Self {
        self.doc_types = vec!["api".to_string()];
        self
    }
}

/// Represents a search result.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SearchResult {
    /// Document ID.
    pub doc_id: String,
    /// Document type.
    pub doc_type: String,
    /// Document title.
    pub title: String,
    /// Matched content excerpt.
    pub excerpt: String,
    /// Relevance score (0-100).
    pub relevance: u32,
    /// Context where the match occurred.
    pub context: String,
}

impl SearchResult {
    /// Creates a new search result.
    pub fn new(
        doc_id: String,
        doc_type: String,
        title: String,
        excerpt: String,
        relevance: u32,
    ) -> Self {
        Self {
            doc_id,
            doc_type,
            title,
            excerpt,
            relevance,
            context: String::new(),
        }
    }

    /// Sets the context.
    pub fn with_context(mut self, context: String) -> Self {
        self.context = context;
        self
    }
}

/// Represents the search index.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchIndex {
    /// Index of manuals.
    manual_index: HashMap<String, Vec<String>>,
    /// Index of tutorials.
    tutorial_index: HashMap<String, Vec<String>>,
    /// Index of API documentation.
    api_index: HashMap<String, Vec<String>>,
    /// Document metadata.
    doc_metadata: HashMap<String, (String, String)>, // (doc_id, doc_type) -> (title, content_preview)
}

impl SearchIndex {
    /// Creates a new search index.
    pub fn new() -> Self {
        Self {
            manual_index: HashMap::new(),
            tutorial_index: HashMap::new(),
            api_index: HashMap::new(),
            doc_metadata: HashMap::new(),
        }
    }

    /// Indexes a manual.
    pub fn index_manual(&mut self, id: &str, manual: &Manual) -> crate::Result<()> {
        let content = format!("{} {} {}", manual.title, manual.description, manual.audience);
        let words = self.tokenize(&content);

        let key = format!("manual:{}", id);
        self.manual_index.insert(key.clone(), words);
        self.doc_metadata
            .insert(key, (manual.title.clone(), manual.description.clone()));

        Ok(())
    }

    /// Indexes a tutorial.
    pub fn index_tutorial(&mut self, id: &str, tutorial: &Tutorial) -> crate::Result<()> {
        let content = format!("{} {} {}", tutorial.title, tutorial.description, tutorial.category);
        let words = self.tokenize(&content);

        let key = format!("tutorial:{}", id);
        self.tutorial_index.insert(key.clone(), words);
        self.doc_metadata
            .insert(key, (tutorial.title.clone(), tutorial.description.clone()));

        Ok(())
    }

    /// Indexes API documentation.
    pub fn index_api_doc(&mut self, id: &str, api_doc: &ApiDoc) -> crate::Result<()> {
        let content = format!("{} {} {}", api_doc.title, api_doc.version, api_doc.description);
        let words = self.tokenize(&content);

        let key = format!("api:{}", id);
        self.api_index.insert(key.clone(), words);
        self.doc_metadata
            .insert(key, (api_doc.title.clone(), api_doc.description.clone()));

        Ok(())
    }

    /// Tokenizes content into words.
    fn tokenize(&self, content: &str) -> Vec<String> {
        content
            .to_lowercase()
            .split_whitespace()
            .map(|s| s.to_string())
            .collect()
    }

    /// Performs a search.
    pub fn search(&self, query_str: &str) -> crate::Result<Vec<SearchResult>> {
        let mut results = Vec::new();

        for (key, words) in &self.manual_index {
            if self.matches_query(query_str, words) {
                if let Some((title, excerpt)) = self.doc_metadata.get(key) {
                    let doc_id = key.split(':').nth(1).unwrap_or("unknown").to_string();
                    let result = SearchResult::new(
                        doc_id,
                        "manual".to_string(),
                        title.clone(),
                        excerpt.clone(),
                        self.calculate_relevance(query_str, words),
                    );
                    results.push(result);
                }
            }
        }

        for (key, words) in &self.tutorial_index {
            if self.matches_query(query_str, words) {
                if let Some((title, excerpt)) = self.doc_metadata.get(key) {
                    let doc_id = key.split(':').nth(1).unwrap_or("unknown").to_string();
                    let result = SearchResult::new(
                        doc_id,
                        "tutorial".to_string(),
                        title.clone(),
                        excerpt.clone(),
                        self.calculate_relevance(query_str, words),
                    );
                    results.push(result);
                }
            }
        }

        for (key, words) in &self.api_index {
            if self.matches_query(query_str, words) {
                if let Some((title, excerpt)) = self.doc_metadata.get(key) {
                    let doc_id = key.split(':').nth(1).unwrap_or("unknown").to_string();
                    let result = SearchResult::new(
                        doc_id,
                        "api".to_string(),
                        title.clone(),
                        excerpt.clone(),
                        self.calculate_relevance(query_str, words),
                    );
                    results.push(result);
                }
            }
        }

        // Sort by relevance
        results.sort_by(|a, b| b.relevance.cmp(&a.relevance));

        Ok(results)
    }

    /// Checks if a query matches the words.
    fn matches_query(&self, query: &str, words: &[String]) -> bool {
        let query_lower = query.to_lowercase();
        let query_words = self.tokenize(&query_lower);

        query_words.iter().any(|qw| {
            words.iter().any(|w| w.contains(qw))
        })
    }

    /// Calculates relevance score.
    fn calculate_relevance(&self, query: &str, words: &[String]) -> u32 {
        let query_lower = query.to_lowercase();
        let query_words = self.tokenize(&query_lower);

        let mut score = 0u32;
        for qw in query_words {
            for w in words {
                if w == &qw {
                    score += 100;
                } else if w.contains(&qw) {
                    score += 50;
                }
            }
        }

        (score / words.len().max(1) as u32).min(100)
    }

    /// Returns the number of indexed documents.
    pub fn doc_count(&self) -> usize {
        self.manual_index.len() + self.tutorial_index.len() + self.api_index.len()
    }

    /// Clears the entire index.
    pub fn clear(&mut self) {
        self.manual_index.clear();
        self.tutorial_index.clear();
        self.api_index.clear();
        self.doc_metadata.clear();
    }
}

impl Default for SearchIndex {
    fn default() -> Self {
        Self::new()
    }
}

/// Search engine for documentation.
#[derive(Debug, Clone)]
pub struct SearchEngine {
    /// Search index.
    index: SearchIndex,
}

impl SearchEngine {
    /// Creates a new search engine.
    pub fn new() -> Self {
        Self {
            index: SearchIndex::new(),
        }
    }

    /// Indexes a manual.
    pub fn index_manual(&mut self, id: &str, manual: &Manual) -> crate::Result<()> {
        self.index.index_manual(id, manual)
    }

    /// Indexes a tutorial.
    pub fn index_tutorial(&mut self, id: &str, tutorial: &Tutorial) -> crate::Result<()> {
        self.index.index_tutorial(id, tutorial)
    }

    /// Indexes API documentation.
    pub fn index_api_doc(&mut self, id: &str, api_doc: &ApiDoc) -> crate::Result<()> {
        self.index.index_api_doc(id, api_doc)
    }

    /// Performs a search.
    pub fn search(&self, query: &str) -> crate::Result<Vec<SearchResult>> {
        self.index.search(query)
    }

    /// Performs an advanced search with a query object.
    pub fn advanced_search(&self, query: &SearchQuery) -> crate::Result<Vec<SearchResult>> {
        let mut results = self.index.search(&query.term)?;

        // Filter by document types
        results.retain(|r| query.doc_types.contains(&r.doc_type));

        // Limit results
        if let Some(max) = query.max_results {
            results.truncate(max);
        }

        Ok(results)
    }

    /// Returns the number of indexed documents.
    pub fn doc_count(&self) -> usize {
        self.index.doc_count()
    }

    /// Clears the index.
    pub fn clear(&mut self) {
        self.index.clear();
    }

    /// Gets a reference to the search index.
    pub fn get_index(&self) -> &SearchIndex {
        &self.index
    }
}

impl Default for SearchEngine {
    fn default() -> Self {
        Self::new()
    }
}

/// Errors specific to search operations.
#[derive(Debug, Clone, PartialEq)]
pub enum SearchError {
    /// Query is empty.
    EmptyQuery,
    /// Invalid regex pattern.
    InvalidPattern(String),
    /// No results found.
    NoResults,
    /// Search failed.
    SearchFailed(String),
}

impl std::fmt::Display for SearchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SearchError::EmptyQuery => write!(f, "Search query is empty"),
            SearchError::InvalidPattern(p) => write!(f, "Invalid regex pattern: {}", p),
            SearchError::NoResults => write!(f, "No search results found"),
            SearchError::SearchFailed(e) => write!(f, "Search failed: {}", e),
        }
    }
}

impl std::error::Error for SearchError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_search_query_creation() {
        let query = SearchQuery::new("test".to_string());
        assert_eq!(query.term, "test");
        assert!(!query.use_regex);
        assert_eq!(query.max_results, None);
        assert_eq!(query.doc_types.len(), 3);
    }

    #[test]
    fn test_search_query_with_regex() {
        let query = SearchQuery::new("test".to_string()).with_regex();
        assert!(query.use_regex);
    }

    #[test]
    fn test_search_query_with_max_results() {
        let query = SearchQuery::new("test".to_string()).with_max_results(10);
        assert_eq!(query.max_results, Some(10));
    }

    #[test]
    fn test_search_query_manuals_only() {
        let query = SearchQuery::new("test".to_string()).manuals_only();
        assert_eq!(query.doc_types.len(), 1);
        assert!(query.doc_types.contains(&"manual".to_string()));
    }

    #[test]
    fn test_search_query_tutorials_only() {
        let query = SearchQuery::new("test".to_string()).tutorials_only();
        assert_eq!(query.doc_types.len(), 1);
        assert!(query.doc_types.contains(&"tutorial".to_string()));
    }

    #[test]
    fn test_search_query_api_docs_only() {
        let query = SearchQuery::new("test".to_string()).api_docs_only();
        assert_eq!(query.doc_types.len(), 1);
        assert!(query.doc_types.contains(&"api".to_string()));
    }

    #[test]
    fn test_search_result_creation() {
        let result = SearchResult::new(
            "doc1".to_string(),
            "manual".to_string(),
            "My Manual".to_string(),
            "This is an excerpt".to_string(),
            75,
        );

        assert_eq!(result.doc_id, "doc1");
        assert_eq!(result.doc_type, "manual");
        assert_eq!(result.title, "My Manual");
        assert_eq!(result.relevance, 75);
    }

    #[test]
    fn test_search_result_with_context() {
        let result = SearchResult::new(
            "doc1".to_string(),
            "manual".to_string(),
            "Title".to_string(),
            "excerpt".to_string(),
            75,
        )
        .with_context("Chapter 1".to_string());

        assert_eq!(result.context, "Chapter 1");
    }

    #[test]
    fn test_search_index_creation() {
        let index = SearchIndex::new();
        assert_eq!(index.doc_count(), 0);
    }

    #[test]
    fn test_search_index_tokenize() {
        let index = SearchIndex::new();
        let tokens = index.tokenize("Hello World Test");

        assert_eq!(tokens.len(), 3);
        assert_eq!(tokens[0], "hello");
        assert_eq!(tokens[1], "world");
        assert_eq!(tokens[2], "test");
    }

    #[test]
    fn test_search_index_manual_indexing() {
        let mut index = SearchIndex::new();
        let manual = Manual::new("User Guide".to_string(), "1.0".to_string());

        index.index_manual("guide1", &manual).unwrap();
        assert_eq!(index.doc_count(), 1);
    }

    #[test]
    fn test_search_index_tutorial_indexing() {
        let mut index = SearchIndex::new();
        let tutorial = Tutorial::new("Getting Started".to_string(), "Basics".to_string());

        index.index_tutorial("tut1", &tutorial).unwrap();
        assert_eq!(index.doc_count(), 1);
    }

    #[test]
    fn test_search_index_api_indexing() {
        let mut index = SearchIndex::new();
        let api = ApiDoc::new("My API".to_string(), "1.0".to_string());

        index.index_api_doc("api1", &api).unwrap();
        assert_eq!(index.doc_count(), 1);
    }

    #[test]
    fn test_search_engine_creation() {
        let engine = SearchEngine::new();
        assert_eq!(engine.doc_count(), 0);
    }

    #[test]
    fn test_search_engine_default() {
        let engine = SearchEngine::default();
        assert_eq!(engine.doc_count(), 0);
    }

    #[test]
    fn test_search_engine_index_manual() {
        let mut engine = SearchEngine::new();
        let manual = Manual::new("Manual".to_string(), "1.0".to_string());

        engine.index_manual("m1", &manual).unwrap();
        assert_eq!(engine.doc_count(), 1);
    }

    #[test]
    fn test_search_engine_index_tutorial() {
        let mut engine = SearchEngine::new();
        let tutorial = Tutorial::new("Tutorial".to_string(), "Cat".to_string());

        engine.index_tutorial("t1", &tutorial).unwrap();
        assert_eq!(engine.doc_count(), 1);
    }

    #[test]
    fn test_search_engine_index_api_doc() {
        let mut engine = SearchEngine::new();
        let api = ApiDoc::new("API".to_string(), "1.0".to_string());

        engine.index_api_doc("a1", &api).unwrap();
        assert_eq!(engine.doc_count(), 1);
    }

    #[test]
    fn test_search_engine_clear() {
        let mut engine = SearchEngine::new();
        let manual = Manual::new("Manual".to_string(), "1.0".to_string());

        engine.index_manual("m1", &manual).unwrap();
        assert_eq!(engine.doc_count(), 1);

        engine.clear();
        assert_eq!(engine.doc_count(), 0);
    }

    #[test]
    fn test_search_error_display() {
        let err = SearchError::EmptyQuery;
        assert_eq!(err.to_string(), "Search query is empty");

        let err = SearchError::NoResults;
        assert_eq!(err.to_string(), "No search results found");
    }

    #[test]
    fn test_search_error_clone_and_eq() {
        let err = SearchError::InvalidPattern("test[".to_string());
        let err_clone = err.clone();
        assert_eq!(err, err_clone);
    }

    #[test]
    fn test_search_query_clone_and_eq() {
        let query = SearchQuery::new("test".to_string());
        let query_clone = query.clone();
        assert_eq!(query, query_clone);
    }

    #[test]
    fn test_search_result_clone_and_eq() {
        let result = SearchResult::new(
            "doc1".to_string(),
            "manual".to_string(),
            "Title".to_string(),
            "excerpt".to_string(),
            75,
        );

        let result_clone = result.clone();
        assert_eq!(result, result_clone);
    }

    #[test]
    fn test_search_multiple_indexed_docs() {
        let mut engine = SearchEngine::new();

        for i in 1..=5 {
            let manual = Manual::new(format!("Manual {}", i), "1.0".to_string());
            engine.index_manual(&format!("m{}", i), &manual).unwrap();
        }

        for i in 1..=5 {
            let tutorial = Tutorial::new(format!("Tutorial {}", i), "Cat".to_string());
            engine.index_tutorial(&format!("t{}", i), &tutorial).unwrap();
        }

        for i in 1..=5 {
            let api = ApiDoc::new(format!("API {}", i), "1.0".to_string());
            engine.index_api_doc(&format!("a{}", i), &api).unwrap();
        }

        assert_eq!(engine.doc_count(), 15);
    }

    #[test]
    fn test_search_index_clone() {
        let mut index = SearchIndex::new();
        let manual = Manual::new("Manual".to_string(), "1.0".to_string());
        index.index_manual("m1", &manual).unwrap();

        let index_clone = index.clone();
        assert_eq!(index.doc_count(), index_clone.doc_count());
    }

    #[test]
    fn test_search_engine_clone() {
        let mut engine = SearchEngine::new();
        let manual = Manual::new("Manual".to_string(), "1.0".to_string());
        engine.index_manual("m1", &manual).unwrap();

        let engine_clone = engine.clone();
        assert_eq!(engine.doc_count(), engine_clone.doc_count());
    }

    #[test]
    fn test_advanced_search_with_doc_type_filter() {
        let mut engine = SearchEngine::new();

        let manual = Manual::new("Search Test".to_string(), "1.0".to_string());
        engine.index_manual("m1", &manual).unwrap();

        let tutorial = Tutorial::new("Search Test".to_string(), "Cat".to_string());
        engine.index_tutorial("t1", &tutorial).unwrap();

        let query = SearchQuery::new("search".to_string()).manuals_only();
        let results = engine.advanced_search(&query).unwrap();

        assert_eq!(results.iter().filter(|r| r.doc_type == "manual").count(), 1);
    }

    #[test]
    fn test_advanced_search_with_max_results() {
        let mut engine = SearchEngine::new();

        for i in 1..=10 {
            let manual = Manual::new(format!("Test Manual {}", i), "1.0".to_string());
            engine.index_manual(&format!("m{}", i), &manual).unwrap();
        }

        let query = SearchQuery::new("manual".to_string()).with_max_results(5);
        let results = engine.advanced_search(&query).unwrap();

        assert!(results.len() <= 5);
    }

    #[test]
    fn test_search_index_matches_query() {
        let mut index = SearchIndex::new();
        let manual = Manual::new("Python Guide".to_string(), "1.0".to_string());
        index.index_manual("m1", &manual).unwrap();

        let result = index.search("python").unwrap();
        assert!(!result.is_empty());
    }

    #[test]
    fn test_search_index_relevance_calculation() {
        let index = SearchIndex::new();
        let words = vec!["test".to_string(), "query".to_string(), "search".to_string()];

        let relevance = index.calculate_relevance("test", &words);
        assert!(relevance > 0);
        assert!(relevance <= 100);
    }
}
