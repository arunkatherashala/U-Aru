//! KORE Studio Docs: Comprehensive documentation system for KORE Studio.
//!
//! This crate provides an integrated documentation system with support for:
//! * [`manuals`] - User and developer manuals
//! * [`tutorials`] - Step-by-step tutorials and guides
//! * [`api_docs`] - API documentation and reference
//! * [`search`] - Full-text search capabilities

pub mod api_docs;
pub mod manuals;
pub mod search;
pub mod tutorials;

pub use api_docs::{ApiDoc, ApiDocError, ApiDocReference, ApiFunction, ApiModule, ApiParameter};
pub use manuals::{Manual, ManualChapter, ManualError, ManualSection};
pub use search::{SearchEngine, SearchError, SearchIndex, SearchQuery, SearchResult};
pub use tutorials::{Tutorial, TutorialError, TutorialLesson, TutorialStep};

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Errors that can occur in the documentation system.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum DocsError {
    Manual(String),
    Tutorial(String),
    ApiDoc(String),
    Search(String),
    NotFound(String),
    InvalidContent(String),
}

impl std::fmt::Display for DocsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DocsError::Manual(e) => write!(f, "Manual error: {}", e),
            DocsError::Tutorial(e) => write!(f, "Tutorial error: {}", e),
            DocsError::ApiDoc(e) => write!(f, "API doc error: {}", e),
            DocsError::Search(e) => write!(f, "Search error: {}", e),
            DocsError::NotFound(e) => write!(f, "Not found: {}", e),
            DocsError::InvalidContent(e) => write!(f, "Invalid content: {}", e),
        }
    }
}

impl std::error::Error for DocsError {}

pub type Result<T> = std::result::Result<T, DocsError>;

/// Central documentation system that coordinates all documentation sources.
#[derive(Debug, Clone)]
pub struct DocumentationSystem {
    manuals: HashMap<String, Manual>,
    tutorials: HashMap<String, Tutorial>,
    api_docs: HashMap<String, ApiDoc>,
    search_index: SearchIndex,
}

impl DocumentationSystem {
    /// Creates a new documentation system.
    pub fn new() -> Self {
        Self {
            manuals: HashMap::new(),
            tutorials: HashMap::new(),
            api_docs: HashMap::new(),
            search_index: SearchIndex::new(),
        }
    }

    /// Adds a manual to the documentation system.
    pub fn add_manual(&mut self, id: String, manual: Manual) -> Result<()> {
        self.manuals.insert(id.clone(), manual.clone());
        self.search_index.index_manual(&id, &manual)?;
        Ok(())
    }

    /// Retrieves a manual by ID.
    pub fn get_manual(&self, id: &str) -> Result<Manual> {
        self.manuals
            .get(id)
            .cloned()
            .ok_or_else(|| DocsError::NotFound(format!("Manual '{}' not found", id)))
    }

    /// Lists all manual IDs.
    pub fn list_manuals(&self) -> Vec<String> {
        self.manuals.keys().cloned().collect()
    }

    /// Adds a tutorial to the documentation system.
    pub fn add_tutorial(&mut self, id: String, tutorial: Tutorial) -> Result<()> {
        self.tutorials.insert(id.clone(), tutorial.clone());
        self.search_index.index_tutorial(&id, &tutorial)?;
        Ok(())
    }

    /// Retrieves a tutorial by ID.
    pub fn get_tutorial(&self, id: &str) -> Result<Tutorial> {
        self.tutorials
            .get(id)
            .cloned()
            .ok_or_else(|| DocsError::NotFound(format!("Tutorial '{}' not found", id)))
    }

    /// Lists all tutorial IDs.
    pub fn list_tutorials(&self) -> Vec<String> {
        self.tutorials.keys().cloned().collect()
    }

    /// Adds API documentation to the system.
    pub fn add_api_doc(&mut self, id: String, api_doc: ApiDoc) -> Result<()> {
        self.api_docs.insert(id.clone(), api_doc.clone());
        self.search_index.index_api_doc(&id, &api_doc)?;
        Ok(())
    }

    /// Retrieves API documentation by ID.
    pub fn get_api_doc(&self, id: &str) -> Result<ApiDoc> {
        self.api_docs
            .get(id)
            .cloned()
            .ok_or_else(|| DocsError::NotFound(format!("API doc '{}' not found", id)))
    }

    /// Lists all API documentation IDs.
    pub fn list_api_docs(&self) -> Vec<String> {
        self.api_docs.keys().cloned().collect()
    }

    /// Performs a search across all documentation.
    pub fn search(&self, query: &str) -> Result<Vec<SearchResult>> {
        self.search_index.search(query)
    }

    /// Returns the number of indexed documents.
    pub fn doc_count(&self) -> usize {
        self.manuals.len() + self.tutorials.len() + self.api_docs.len()
    }
}

impl Default for DocumentationSystem {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_documentation_system_creation() {
        let system = DocumentationSystem::new();
        assert_eq!(system.doc_count(), 0);
        assert_eq!(system.list_manuals().len(), 0);
        assert_eq!(system.list_tutorials().len(), 0);
        assert_eq!(system.list_api_docs().len(), 0);
    }

    #[test]
    fn test_documentation_system_default() {
        let system = DocumentationSystem::default();
        assert_eq!(system.doc_count(), 0);
    }

    #[test]
    fn test_add_and_get_manual() {
        let mut system = DocumentationSystem::new();
        let manual = Manual::new("User Guide".to_string(), "v1.0".to_string());

        system.add_manual("guide".to_string(), manual.clone()).unwrap();

        let retrieved = system.get_manual("guide").unwrap();
        assert_eq!(retrieved.title, manual.title);
    }

    #[test]
    fn test_manual_not_found() {
        let system = DocumentationSystem::new();
        assert!(system.get_manual("nonexistent").is_err());
    }

    #[test]
    fn test_add_and_get_tutorial() {
        let mut system = DocumentationSystem::new();
        let tutorial = Tutorial::new("Getting Started".to_string(), "Basics".to_string());

        system.add_tutorial("basics".to_string(), tutorial.clone()).unwrap();

        let retrieved = system.get_tutorial("basics").unwrap();
        assert_eq!(retrieved.title, tutorial.title);
    }

    #[test]
    fn test_tutorial_not_found() {
        let system = DocumentationSystem::new();
        assert!(system.get_tutorial("nonexistent").is_err());
    }

    #[test]
    fn test_add_and_get_api_doc() {
        let mut system = DocumentationSystem::new();
        let api_doc = ApiDoc::new("Core API".to_string(), "v1.0".to_string());

        system.add_api_doc("core".to_string(), api_doc.clone()).unwrap();

        let retrieved = system.get_api_doc("core").unwrap();
        assert_eq!(retrieved.title, api_doc.title);
    }

    #[test]
    fn test_api_doc_not_found() {
        let system = DocumentationSystem::new();
        assert!(system.get_api_doc("nonexistent").is_err());
    }

    #[test]
    fn test_list_manuals() {
        let mut system = DocumentationSystem::new();
        system.add_manual("m1".to_string(), Manual::new("Manual 1".to_string(), "v1".to_string())).unwrap();
        system.add_manual("m2".to_string(), Manual::new("Manual 2".to_string(), "v1".to_string())).unwrap();

        let manuals = system.list_manuals();
        assert_eq!(manuals.len(), 2);
        assert!(manuals.contains(&"m1".to_string()));
        assert!(manuals.contains(&"m2".to_string()));
    }

    #[test]
    fn test_list_tutorials() {
        let mut system = DocumentationSystem::new();
        system.add_tutorial("t1".to_string(), Tutorial::new("T1".to_string(), "cat".to_string())).unwrap();
        system.add_tutorial("t2".to_string(), Tutorial::new("T2".to_string(), "cat".to_string())).unwrap();

        let tutorials = system.list_tutorials();
        assert_eq!(tutorials.len(), 2);
    }

    #[test]
    fn test_list_api_docs() {
        let mut system = DocumentationSystem::new();
        system.add_api_doc("a1".to_string(), ApiDoc::new("API1".to_string(), "v1".to_string())).unwrap();
        system.add_api_doc("a2".to_string(), ApiDoc::new("API2".to_string(), "v1".to_string())).unwrap();

        let docs = system.list_api_docs();
        assert_eq!(docs.len(), 2);
    }

    #[test]
    fn test_doc_count() {
        let mut system = DocumentationSystem::new();
        assert_eq!(system.doc_count(), 0);

        system.add_manual("m1".to_string(), Manual::new("M1".to_string(), "v1".to_string())).unwrap();
        assert_eq!(system.doc_count(), 1);

        system.add_tutorial("t1".to_string(), Tutorial::new("T1".to_string(), "cat".to_string())).unwrap();
        assert_eq!(system.doc_count(), 2);

        system.add_api_doc("a1".to_string(), ApiDoc::new("A1".to_string(), "v1".to_string())).unwrap();
        assert_eq!(system.doc_count(), 3);
    }

    #[test]
    fn test_docs_error_display() {
        let err = DocsError::Manual("test error".to_string());
        assert_eq!(err.to_string(), "Manual error: test error");

        let err = DocsError::Tutorial("test error".to_string());
        assert_eq!(err.to_string(), "Tutorial error: test error");

        let err = DocsError::ApiDoc("test error".to_string());
        assert_eq!(err.to_string(), "API doc error: test error");

        let err = DocsError::NotFound("item".to_string());
        assert_eq!(err.to_string(), "Not found: item");
    }

    #[test]
    fn test_docs_error_clone_and_eq() {
        let err = DocsError::Manual("test".to_string());
        let err_clone = err.clone();
        assert_eq!(err, err_clone);
    }
}
