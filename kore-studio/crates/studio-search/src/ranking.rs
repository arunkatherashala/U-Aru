//! Ranking and scoring of search results.

use crate::indexing::{DocId, DocumentStore, InvertedIndex};
use serde::{Deserialize, Serialize};

/// A scored search result.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RankedResult {
    pub doc_id: DocId,
    pub score: f32,
}

impl Eq for RankedResult {}

impl PartialOrd for RankedResult {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        other.score.partial_cmp(&self.score)
    }
}

impl Ord for RankedResult {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.partial_cmp(other).unwrap_or(std::cmp::Ordering::Equal)
    }
}

/// Ranking strategy enumeration.
#[derive(Debug, Clone, Copy)]
pub enum RankingStrategy {
    /// Term frequency: count how many times terms appear
    TermFrequency,
    /// TF-IDF: term frequency inverse document frequency
    TfIdf,
    /// BM25: Okapi BM25 algorithm
    BM25,
}

/// Ranker for search results using various algorithms.
pub struct Ranker {
    strategy: RankingStrategy,
    k1: f32,
    b: f32,
}

impl Ranker {
    /// Creates a new ranker with the specified strategy.
    pub fn new(strategy: RankingStrategy) -> Self {
        Ranker {
            strategy,
            k1: 1.5,
            b: 0.75,
        }
    }

    /// Sets BM25 parameters.
    pub fn with_bm25_params(mut self, k1: f32, b: f32) -> Self {
        self.k1 = k1;
        self.b = b;
        self
    }

    /// Ranks documents based on query terms.
    pub fn rank(
        &self,
        query_terms: &[String],
        index: &InvertedIndex,
        store: &DocumentStore,
    ) -> Vec<RankedResult> {
        match self.strategy {
            RankingStrategy::TermFrequency => self.rank_tf(query_terms, index),
            RankingStrategy::TfIdf => self.rank_tfidf(query_terms, index, store),
            RankingStrategy::BM25 => self.rank_bm25(query_terms, index, store),
        }
    }

    fn rank_tf(&self, query_terms: &[String], index: &InvertedIndex) -> Vec<RankedResult> {
        let mut scores: std::collections::HashMap<DocId, f32> = std::collections::HashMap::new();

        for term in query_terms {
            let docs = index.get_documents_for_term(term);
            for doc_id in docs {
                let positions = index.get_term_positions(term, doc_id);
                let tf = positions.len() as f32;
                *scores.entry(doc_id).or_insert(0.0) += tf;
            }
        }

        let mut results: Vec<RankedResult> = scores
            .into_iter()
            .map(|(doc_id, score)| RankedResult { doc_id, score })
            .collect();
        results.sort();
        results
    }

    fn rank_tfidf(&self, query_terms: &[String], index: &InvertedIndex, store: &DocumentStore) -> Vec<RankedResult> {
        let total_docs = store.count() as f32;
        let mut scores: std::collections::HashMap<DocId, f32> = std::collections::HashMap::new();

        for term in query_terms {
            let docs = index.get_documents_for_term(term);
            let idf = if !docs.is_empty() {
                (total_docs / docs.len() as f32).ln()
            } else {
                0.0
            };

            for doc_id in docs {
                let positions = index.get_term_positions(term, doc_id);
                let tf = positions.len() as f32;
                let tfidf = tf * idf;
                *scores.entry(doc_id).or_insert(0.0) += tfidf;
            }
        }

        let mut results: Vec<RankedResult> = scores
            .into_iter()
            .map(|(doc_id, score)| RankedResult { doc_id, score })
            .collect();
        results.sort();
        results
    }

    fn rank_bm25(&self, query_terms: &[String], index: &InvertedIndex, store: &DocumentStore) -> Vec<RankedResult> {
        let total_docs = store.count() as f32;
        let mut scores: std::collections::HashMap<DocId, f32> = std::collections::HashMap::new();

        // Calculate average document length
        let total_length: usize = store
            .all_documents()
            .iter()
            .map(|d| d.content.len())
            .sum();
        let avg_doc_length = if store.count() > 0 {
            total_length as f32 / store.count() as f32
        } else {
            0.0
        };

        for term in query_terms {
            let docs = index.get_documents_for_term(term);
            if docs.is_empty() {
                continue;
            }

            let idf = ((total_docs - docs.len() as f32 + 0.5) / (docs.len() as f32 + 0.5) + 1.0).ln();

            for doc_id in docs {
                let positions = index.get_term_positions(term, doc_id);
                let freq = positions.len() as f32;

                if let Some(doc) = store.get(doc_id) {
                    let doc_length = doc.content.len() as f32;
                    let norm_factor = 1.0 - self.b + self.b * (doc_length / avg_doc_length);
                    let bm25_score = idf * ((self.k1 + 1.0) * freq) / (self.k1 * norm_factor + freq);
                    *scores.entry(doc_id).or_insert(0.0) += bm25_score;
                }
            }
        }

        let mut results: Vec<RankedResult> = scores
            .into_iter()
            .map(|(doc_id, score)| RankedResult { doc_id, score })
            .collect();
        results.sort();
        results
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::indexing::{DocMetadata, SearchIndex};

    fn create_test_index() -> SearchIndex {
        let mut index = SearchIndex::new();
        index.index_document(DocMetadata {
            id: DocId(1),
            title: "rust programming".to_string(),
            content: "learn rust programming language".to_string(),
            category: "tutorial".to_string(),
            timestamp: 0,
        });
        index.index_document(DocMetadata {
            id: DocId(2),
            title: "web development".to_string(),
            content: "build web applications with rust".to_string(),
            category: "guide".to_string(),
            timestamp: 1,
        });
        index.index_document(DocMetadata {
            id: DocId(3),
            title: "rust systems".to_string(),
            content: "rust for systems programming and performance".to_string(),
            category: "advanced".to_string(),
            timestamp: 2,
        });
        index
    }

    #[test]
    fn test_ranked_result_ordering() {
        let r1 = RankedResult {
            doc_id: DocId(1),
            score: 10.0,
        };
        let r2 = RankedResult {
            doc_id: DocId(2),
            score: 5.0,
        };
        assert!(r1 > r2);
    }

    #[test]
    fn test_ranker_tf() {
        let index = create_test_index();
        let ranker = Ranker::new(RankingStrategy::TermFrequency);

        let results = ranker.rank(
            &["rust".to_string()],
            &index.inverted_index,
            &index.document_store,
        );

        assert!(!results.is_empty());
    }

    #[test]
    fn test_ranker_tfidf() {
        let index = create_test_index();
        let ranker = Ranker::new(RankingStrategy::TfIdf);

        let results = ranker.rank(
            &["rust".to_string()],
            &index.inverted_index,
            &index.document_store,
        );

        assert!(!results.is_empty());
    }

    #[test]
    fn test_ranker_bm25() {
        let index = create_test_index();
        let ranker = Ranker::new(RankingStrategy::BM25);

        let results = ranker.rank(
            &["rust".to_string()],
            &index.inverted_index,
            &index.document_store,
        );

        assert!(!results.is_empty());
    }

    #[test]
    fn test_ranker_multiple_terms() {
        let index = create_test_index();
        let ranker = Ranker::new(RankingStrategy::TfIdf);

        let results = ranker.rank(
            &["rust".to_string(), "programming".to_string()],
            &index.inverted_index,
            &index.document_store,
        );

        assert!(!results.is_empty());
    }

    #[test]
    fn test_ranker_nonexistent_term() {
        let index = create_test_index();
        let ranker = Ranker::new(RankingStrategy::TfIdf);

        let results = ranker.rank(
            &["nonexistent".to_string()],
            &index.inverted_index,
            &index.document_store,
        );

        assert!(results.is_empty());
    }

    #[test]
    fn test_ranker_bm25_params() {
        let ranker = Ranker::new(RankingStrategy::BM25).with_bm25_params(2.0, 0.5);
        assert_eq!(ranker.k1, 2.0);
        assert_eq!(ranker.b, 0.5);
    }

    #[test]
    fn test_ranked_result_equality() {
        let r1 = RankedResult {
            doc_id: DocId(1),
            score: 5.0,
        };
        let r2 = RankedResult {
            doc_id: DocId(1),
            score: 5.0,
        };
        assert_eq!(r1, r2);
    }

    #[test]
    fn test_ranker_empty_query() {
        let index = create_test_index();
        let ranker = Ranker::new(RankingStrategy::TfIdf);

        let results = ranker.rank(
            &[],
            &index.inverted_index,
            &index.document_store,
        );

        assert!(results.is_empty());
    }

    #[test]
    fn test_ranker_tf_ranking_order() {
        let index = create_test_index();
        let ranker = Ranker::new(RankingStrategy::TermFrequency);

        let results = ranker.rank(
            &["rust".to_string()],
            &index.inverted_index,
            &index.document_store,
        );

        // Results should be sorted in descending order
        for i in 0..results.len() - 1 {
            assert!(results[i].score >= results[i + 1].score);
        }
    }
}
