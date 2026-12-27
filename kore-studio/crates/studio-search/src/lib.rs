//! KORE Studio Search: A comprehensive search system for studio projects.
//!
//! This library provides:
//! * **Indexing**: Fast document indexing with inverted indices
//! * **Ranking**: Multiple ranking algorithms (TF, TF-IDF, BM25)
//! * **Filtering**: Flexible filtering and faceting capabilities
//! * **Suggestions**: Autocomplete and spell-correction suggestions

pub mod filtering;
pub mod indexing;
pub mod ranking;
pub mod suggestions;

pub use filtering::{FilterCondition, FilterConstraint, FilterEngine, Facet};
pub use indexing::{DocId, DocMetadata, DocumentStore, InvertedIndex, SearchIndex};
pub use ranking::{RankedResult, Ranker, RankingStrategy};
pub use suggestions::{Suggestion, SuggestionEngine, SuggestionType};

#[cfg(test)]
mod integration_tests {
    use super::*;

    fn create_sample_index() -> SearchIndex {
        let mut index = SearchIndex::new();

        let docs = vec![
            (1, "Rust Programming", "Learn Rust programming language for systems", "tutorial"),
            (2, "Python Guide", "Complete Python guide for beginners", "tutorial"),
            (3, "Web Development", "Build web applications with modern frameworks", "guide"),
            (4, "Data Science", "Data science with Python and machine learning", "advanced"),
            (5, "Rust Systems", "Systems programming in Rust for performance", "advanced"),
        ];

        for (id, title, content, category) in docs {
            index.index_document(DocMetadata {
                id: DocId(id),
                title: title.to_string(),
                content: content.to_string(),
                category: category.to_string(),
                timestamp: id as u64,
            });
        }

        index
    }

    #[test]
    fn test_full_search_workflow() {
        let index = create_sample_index();

        // Create a ranker and rank results for a query
        let ranker = Ranker::new(RankingStrategy::TfIdf);
        let query_terms = vec!["rust".to_string(), "programming".to_string()];

        let results = ranker.rank(
            &query_terms,
            &index.inverted_index,
            &index.document_store,
        );

        assert!(!results.is_empty());
    }

    #[test]
    fn test_search_with_filtering() {
        let index = create_sample_index();

        // Apply a category filter
        let filter = FilterCondition::new()
            .add_constraint(FilterConstraint::Category("tutorial".to_string()));

        let all_docs = index.document_store.all_ids();
        let engine = FilterEngine::new().set_filter(filter);
        let filtered = engine.apply_filter(&all_docs, &index.document_store);

        assert!(filtered.len() < all_docs.len());
    }

    #[test]
    fn test_search_with_facets() {
        let index = create_sample_index();

        let all_docs = index.document_store.all_ids();
        let engine = FilterEngine::new();
        let facets = engine.generate_facets(&["category"], &all_docs, &index.document_store);

        assert!(!facets.is_empty());
        assert!(!facets[0].values.is_empty());
    }

    #[test]
    fn test_autocomplete_workflow() {
        let mut suggestion_engine = SuggestionEngine::new();

        suggestion_engine.add_term("rust".to_string());
        suggestion_engine.add_term("rustacean".to_string());
        suggestion_engine.add_term("python".to_string());
        suggestion_engine.add_category("tutorial".to_string());

        let suggestions = suggestion_engine.autocomplete_top("rust", 3);
        assert!(!suggestions.is_empty());
    }

    #[test]
    fn test_complete_search_workflow() {
        let mut index = create_sample_index();

        // Build suggestion engine from indexed terms
        let mut suggestions = SuggestionEngine::new();
        for term in index.inverted_index.all_terms() {
            suggestions.add_term(term);
        }

        // Get autocomplete suggestions
        let autocomplete_results = suggestions.autocomplete_top("rust", 5);
        assert!(!autocomplete_results.is_empty());

        // Get corrections for misspellings
        let corrections = suggestions.suggest_corrections("ruste", 1);
        // May or may not have corrections based on similarity

        // Apply ranking to search results
        let ranker = Ranker::new(RankingStrategy::BM25);
        let query_terms = vec!["rust".to_string()];
        let ranked = ranker.rank(&query_terms, &index.inverted_index, &index.document_store);
        assert!(!ranked.is_empty());

        // Apply filtering by category
        let filter = FilterCondition::new()
            .add_constraint(FilterConstraint::Category("tutorial".to_string()));
        let all_docs: Vec<_> = ranked.iter().map(|r| r.doc_id).collect();
        let engine = FilterEngine::new().set_filter(filter);
        let filtered = engine.apply_filter(&all_docs, &index.document_store);
        assert!(filtered.len() <= all_docs.len());
    }

    #[test]
    fn test_multiple_ranking_strategies() {
        let index = create_sample_index();
        let query_terms = vec!["rust".to_string()];

        let tf_ranker = Ranker::new(RankingStrategy::TermFrequency);
        let tfidf_ranker = Ranker::new(RankingStrategy::TfIdf);
        let bm25_ranker = Ranker::new(RankingStrategy::BM25);

        let tf_results = tf_ranker.rank(&query_terms, &index.inverted_index, &index.document_store);
        let tfidf_results = tfidf_ranker.rank(&query_terms, &index.inverted_index, &index.document_store);
        let bm25_results = bm25_ranker.rank(&query_terms, &index.inverted_index, &index.document_store);

        assert!(!tf_results.is_empty());
        assert!(!tfidf_results.is_empty());
        assert!(!bm25_results.is_empty());
    }

    #[test]
    fn test_index_document_lifecycle() {
        let mut index = SearchIndex::new();

        // Add a document
        let doc = DocMetadata {
            id: DocId(1),
            title: "Test".to_string(),
            content: "Test content".to_string(),
            category: "test".to_string(),
            timestamp: 0,
        };

        index.index_document(doc.clone());
        assert_eq!(index.document_count(), 1);

        // Remove the document
        index.remove_document(DocId(1));
        assert_eq!(index.document_count(), 0);
    }

    #[test]
    fn test_filter_with_time_range() {
        let index = create_sample_index();

        let filter = FilterCondition::new()
            .add_constraint(FilterConstraint::TimeRange(2, 4));

        let all_docs = index.document_store.all_ids();
        let engine = FilterEngine::new().set_filter(filter);
        let filtered = engine.apply_filter(&all_docs, &index.document_store);

        assert!(!filtered.is_empty());
    }

    #[test]
    fn test_combined_filters() {
        let index = create_sample_index();

        let filter = FilterCondition::new()
            .add_constraint(FilterConstraint::Category("tutorial".to_string()))
            .add_constraint(FilterConstraint::TimeRange(0, 2));

        let all_docs = index.document_store.all_ids();
        let engine = FilterEngine::new().set_filter(filter);
        let filtered = engine.apply_filter(&all_docs, &index.document_store);

        assert!(filtered.len() <= all_docs.len());
    }

    #[test]
    fn test_facet_generation_multiple_fields() {
        let index = create_sample_index();

        let all_docs = index.document_store.all_ids();
        let engine = FilterEngine::new();
        let facets = engine.generate_facets(&["category", "title"], &all_docs, &index.document_store);

        assert_eq!(facets.len(), 2);
        assert!(!facets[0].values.is_empty());
    }

    #[test]
    fn test_ranked_results_sorting() {
        let index = create_sample_index();
        let ranker = Ranker::new(RankingStrategy::TfIdf);
        let query_terms = vec!["rust".to_string()];

        let mut results = ranker.rank(&query_terms, &index.inverted_index, &index.document_store);

        // Check if results are sorted in descending order
        for i in 0..results.len().saturating_sub(1) {
            assert!(results[i].score >= results[i + 1].score);
        }
    }

    #[test]
    fn test_empty_query_handling() {
        let index = create_sample_index();
        let ranker = Ranker::new(RankingStrategy::TfIdf);

        let results = ranker.rank(&[], &index.inverted_index, &index.document_store);
        assert!(results.is_empty());
    }

    #[test]
    fn test_case_insensitive_search() {
        let mut index = SearchIndex::new();

        index.index_document(DocMetadata {
            id: DocId(1),
            title: "RUST Programming".to_string(),
            content: "Learn RUST".to_string(),
            category: "tutorial".to_string(),
            timestamp: 0,
        });

        let ranker = Ranker::new(RankingStrategy::TfIdf);
        let results = ranker.rank(
            &["rust".to_string()],
            &index.inverted_index,
            &index.document_store,
        );

        assert!(!results.is_empty());
    }

    #[test]
    fn test_suggestion_integration() {
        let index = create_sample_index();
        let mut engine = SuggestionEngine::new();

        // Add all indexed terms to suggestion engine
        for doc in index.document_store.all_documents() {
            engine.add_term(doc.title.clone());
            engine.add_category(doc.category.clone());
        }

        let suggestions = engine.autocomplete("rust");
        assert!(!suggestions.is_empty());
    }

    #[test]
    fn test_large_index_performance() {
        let mut index = SearchIndex::new();

        // Index 100 documents
        for i in 0..100 {
            index.index_document(DocMetadata {
                id: DocId(i),
                title: format!("Document {}", i),
                content: format!("Content for document {} with rust programming", i),
                category: if i % 2 == 0 { "tutorial" } else { "advanced" }.to_string(),
                timestamp: i as u64,
            });
        }

        assert_eq!(index.document_count(), 100);

        let ranker = Ranker::new(RankingStrategy::BM25);
        let results = ranker.rank(
            &["rust".to_string(), "programming".to_string()],
            &index.inverted_index,
            &index.document_store,
        );

        assert!(!results.is_empty());
    }

    #[test]
    fn test_filter_no_matches() {
        let index = create_sample_index();

        let filter = FilterCondition::new()
            .add_constraint(FilterConstraint::Category("nonexistent".to_string()));

        let all_docs = index.document_store.all_ids();
        let engine = FilterEngine::new().set_filter(filter);
        let filtered = engine.apply_filter(&all_docs, &index.document_store);

        assert!(filtered.is_empty());
    }
}
