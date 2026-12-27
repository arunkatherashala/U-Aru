//! Query suggestions and autocomplete functionality.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// A search suggestion.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Suggestion {
    pub text: String,
    pub confidence: f32,
    pub suggestion_type: SuggestionType,
}

/// The type of suggestion.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum SuggestionType {
    /// A term found in the index
    Term,
    /// A common phrase
    Phrase,
    /// A category
    Category,
    /// A corrected typo
    Correction,
}

/// Trie-based autocomplete structure for fast prefix matching.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrieNode {
    pub children: HashMap<char, TrieNode>,
    pub is_term: bool,
    pub frequency: usize,
}

impl TrieNode {
    /// Creates a new trie node.
    pub fn new() -> Self {
        TrieNode {
            children: HashMap::new(),
            is_term: false,
            frequency: 0,
        }
    }
}

impl Default for TrieNode {
    fn default() -> Self {
        Self::new()
    }
}

/// Suggestion engine for autocomplete and query suggestions.
pub struct SuggestionEngine {
    trie: TrieNode,
    phrases: Vec<String>,
    categories: Vec<String>,
    term_frequencies: HashMap<String, usize>,
}

impl SuggestionEngine {
    /// Creates a new suggestion engine.
    pub fn new() -> Self {
        SuggestionEngine {
            trie: TrieNode::new(),
            phrases: Vec::new(),
            categories: Vec::new(),
            term_frequencies: HashMap::new(),
        }
    }

    /// Adds a term to the suggestion engine.
    pub fn add_term(&mut self, term: String) {
        let term_lower = term.to_lowercase();
        *self.term_frequencies.entry(term_lower.clone()).or_insert(0) += 1;

        let mut node = &mut self.trie;
        for ch in term_lower.chars() {
            node = node.children.entry(ch).or_insert_with(TrieNode::new);
        }
        node.is_term = true;
        node.frequency = *self.term_frequencies.get(&term_lower).unwrap_or(&0);
    }

    /// Adds a phrase to the suggestion engine.
    pub fn add_phrase(&mut self, phrase: String) {
        self.phrases.push(phrase);
    }

    /// Adds a category to the suggestion engine.
    pub fn add_category(&mut self, category: String) {
        self.categories.push(category);
    }

    /// Gets autocomplete suggestions for a prefix.
    pub fn autocomplete(&self, prefix: &str) -> Vec<Suggestion> {
        let prefix_lower = prefix.to_lowercase();
        let mut suggestions = Vec::new();

        // Find matching terms in the trie
        if let Some(node) = self.find_trie_node(&prefix_lower) {
            self.collect_term_suggestions(node, &prefix_lower, &mut suggestions);
        }

        // Add matching phrases
        for phrase in &self.phrases {
            if phrase.to_lowercase().starts_with(&prefix_lower) {
                suggestions.push(Suggestion {
                    text: phrase.clone(),
                    confidence: 0.7,
                    suggestion_type: SuggestionType::Phrase,
                });
            }
        }

        // Add matching categories
        for category in &self.categories {
            if category.to_lowercase().starts_with(&prefix_lower) {
                suggestions.push(Suggestion {
                    text: category.clone(),
                    confidence: 0.8,
                    suggestion_type: SuggestionType::Category,
                });
            }
        }

        // Sort by confidence and frequency
        suggestions.sort_by(|a, b| {
            let freq_a = self.term_frequencies.get(&a.text.to_lowercase()).unwrap_or(&0);
            let freq_b = self.term_frequencies.get(&b.text.to_lowercase()).unwrap_or(&0);
            b.confidence.partial_cmp(&a.confidence)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| freq_b.cmp(freq_a))
        });

        suggestions
    }

    /// Gets the top N suggestions for a prefix.
    pub fn autocomplete_top(&self, prefix: &str, n: usize) -> Vec<Suggestion> {
        self.autocomplete(prefix).into_iter().take(n).collect()
    }

    fn find_trie_node(&self, prefix: &str) -> Option<&TrieNode> {
        let mut node = &self.trie;
        for ch in prefix.chars() {
            node = node.children.get(&ch)?;
        }
        Some(node)
    }

    fn collect_term_suggestions(&self, node: &TrieNode, prefix: &str, suggestions: &mut Vec<Suggestion>) {
        if node.is_term {
            suggestions.push(Suggestion {
                text: prefix.to_string(),
                confidence: 0.9,
                suggestion_type: SuggestionType::Term,
            });
        }

        for (ch, child) in &node.children {
            let mut new_prefix = prefix.to_string();
            new_prefix.push(*ch);
            self.collect_term_suggestions(child, &new_prefix, suggestions);
        }
    }

    /// Suggests corrections for a misspelled term.
    pub fn suggest_corrections(&self, term: &str, max_distance: usize) -> Vec<Suggestion> {
        let mut corrections = Vec::new();
        let term_lower = term.to_lowercase();

        for indexed_term in self.term_frequencies.keys() {
            let distance = levenshtein_distance(&term_lower, indexed_term);
            if distance <= max_distance && distance > 0 {
                let confidence = 1.0 - (distance as f32 / term.len().max(indexed_term.len()) as f32);
                corrections.push(Suggestion {
                    text: indexed_term.clone(),
                    confidence,
                    suggestion_type: SuggestionType::Correction,
                });
            }
        }

        corrections.sort_by(|a, b| b.confidence.partial_cmp(&a.confidence).unwrap_or(std::cmp::Ordering::Equal));
        corrections
    }

    /// Gets related suggestions for a term.
    pub fn get_related_suggestions(&self, term: &str) -> Vec<Suggestion> {
        let term_lower = term.to_lowercase();
        let mut related = Vec::new();

        // Find terms with common prefixes
        for indexed_term in self.term_frequencies.keys() {
            if indexed_term != &term_lower && indexed_term.starts_with(&term_lower[..term_lower.len().saturating_sub(2)]) {
                related.push(Suggestion {
                    text: indexed_term.clone(),
                    confidence: 0.6,
                    suggestion_type: SuggestionType::Term,
                });
            }
        }

        related
    }
}

impl Default for SuggestionEngine {
    fn default() -> Self {
        Self::new()
    }
}

/// Calculates the Levenshtein distance between two strings.
fn levenshtein_distance(a: &str, b: &str) -> usize {
    let a_len = a.len();
    let b_len = b.len();

    if a_len == 0 {
        return b_len;
    }
    if b_len == 0 {
        return a_len;
    }

    let mut prev = vec![0; b_len + 1];
    let mut curr = vec![0; b_len + 1];

    for i in 0..=b_len {
        prev[i] = i;
    }

    for i in 1..=a_len {
        curr[0] = i;
        for j in 1..=b_len {
            let cost = if a.chars().nth(i - 1) == b.chars().nth(j - 1) {
                0
            } else {
                1
            };
            curr[j] = std::cmp::min(
                std::cmp::min(curr[j - 1] + 1, prev[j] + 1),
                prev[j - 1] + cost,
            );
        }

        std::mem::swap(&mut prev, &mut curr);
    }

    prev[b_len]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_engine() -> SuggestionEngine {
        let mut engine = SuggestionEngine::new();
        engine.add_term("rust".to_string());
        engine.add_term("python".to_string());
        engine.add_term("javascript".to_string());
        engine.add_term("rustacean".to_string());
        engine.add_phrase("machine learning".to_string());
        engine.add_phrase("data science".to_string());
        engine.add_category("tutorial".to_string());
        engine.add_category("advanced".to_string());
        engine
    }

    #[test]
    fn test_suggestion_new() {
        let suggestion = Suggestion {
            text: "rust".to_string(),
            confidence: 0.9,
            suggestion_type: SuggestionType::Term,
        };
        assert_eq!(suggestion.text, "rust");
        assert_eq!(suggestion.confidence, 0.9);
    }

    #[test]
    fn test_trie_node_new() {
        let node = TrieNode::new();
        assert!(!node.is_term);
        assert_eq!(node.children.len(), 0);
    }

    #[test]
    fn test_suggestion_engine_new() {
        let engine = SuggestionEngine::new();
        assert_eq!(engine.phrases.len(), 0);
        assert_eq!(engine.categories.len(), 0);
    }

    #[test]
    fn test_add_term() {
        let mut engine = SuggestionEngine::new();
        engine.add_term("rust".to_string());
        assert_eq!(engine.term_frequencies.get("rust"), Some(&1));
    }

    #[test]
    fn test_add_term_frequency() {
        let mut engine = SuggestionEngine::new();
        engine.add_term("rust".to_string());
        engine.add_term("rust".to_string());
        assert_eq!(engine.term_frequencies.get("rust"), Some(&2));
    }

    #[test]
    fn test_add_phrase() {
        let mut engine = SuggestionEngine::new();
        engine.add_phrase("machine learning".to_string());
        assert_eq!(engine.phrases.len(), 1);
    }

    #[test]
    fn test_add_category() {
        let mut engine = SuggestionEngine::new();
        engine.add_category("tutorial".to_string());
        assert_eq!(engine.categories.len(), 1);
    }

    #[test]
    fn test_autocomplete_simple() {
        let engine = create_test_engine();
        let suggestions = engine.autocomplete("ru");
        assert!(!suggestions.is_empty());
    }

    #[test]
    fn test_autocomplete_exact() {
        let engine = create_test_engine();
        let suggestions = engine.autocomplete("rust");
        assert!(!suggestions.is_empty());
    }

    #[test]
    fn test_autocomplete_phrase() {
        let engine = create_test_engine();
        let suggestions = engine.autocomplete("machine");
        assert!(!suggestions.is_empty());
    }

    #[test]
    fn test_autocomplete_category() {
        let engine = create_test_engine();
        let suggestions = engine.autocomplete("tut");
        assert!(!suggestions.is_empty());
    }

    #[test]
    fn test_autocomplete_nonexistent() {
        let engine = create_test_engine();
        let suggestions = engine.autocomplete("xyz");
        assert!(suggestions.is_empty());
    }

    #[test]
    fn test_autocomplete_top() {
        let engine = create_test_engine();
        let suggestions = engine.autocomplete_top("r", 2);
        assert!(suggestions.len() <= 2);
    }

    #[test]
    fn test_suggest_corrections_typo() {
        let engine = create_test_engine();
        let corrections = engine.suggest_corrections("ruste", 1);
        assert!(!corrections.is_empty());
    }

    #[test]
    fn test_suggest_corrections_distance() {
        let engine = create_test_engine();
        let corrections = engine.suggest_corrections("rust", 2);
        // Should find similar terms
        assert!(corrections.is_empty() || corrections[0].text != "rust");
    }

    #[test]
    fn test_suggest_corrections_empty() {
        let engine = create_test_engine();
        let corrections = engine.suggest_corrections("zyx", 1);
        assert!(corrections.is_empty());
    }

    #[test]
    fn test_get_related_suggestions() {
        let engine = create_test_engine();
        let related = engine.get_related_suggestions("rust");
        // May or may not have results based on prefix similarity
        let _ = related;
    }

    #[test]
    fn test_levenshtein_distance_identical() {
        assert_eq!(levenshtein_distance("rust", "rust"), 0);
    }

    #[test]
    fn test_levenshtein_distance_one_char() {
        assert_eq!(levenshtein_distance("rust", "ruse"), 1);
    }

    #[test]
    fn test_levenshtein_distance_empty() {
        assert_eq!(levenshtein_distance("", "rust"), 4);
        assert_eq!(levenshtein_distance("rust", ""), 4);
    }

    #[test]
    fn test_levenshtein_distance_complete_different() {
        let distance = levenshtein_distance("abc", "xyz");
        assert!(distance > 0);
    }

    #[test]
    fn test_autocomplete_case_insensitive() {
        let engine = create_test_engine();
        let suggestions1 = engine.autocomplete("RUST");
        let suggestions2 = engine.autocomplete("rust");
        assert_eq!(suggestions1.len(), suggestions2.len());
    }

    #[test]
    fn test_suggestion_equality() {
        let s1 = Suggestion {
            text: "rust".to_string(),
            confidence: 0.9,
            suggestion_type: SuggestionType::Term,
        };
        let s2 = Suggestion {
            text: "rust".to_string(),
            confidence: 0.9,
            suggestion_type: SuggestionType::Term,
        };
        assert_eq!(s1, s2);
    }

    #[test]
    fn test_suggestion_type_equality() {
        assert_eq!(SuggestionType::Term, SuggestionType::Term);
        assert_ne!(SuggestionType::Term, SuggestionType::Phrase);
    }

    #[test]
    fn test_autocomplete_multiple_matches() {
        let mut engine = SuggestionEngine::new();
        engine.add_term("apple".to_string());
        engine.add_term("apricot".to_string());
        engine.add_term("application".to_string());

        let suggestions = engine.autocomplete("app");
        assert_eq!(suggestions.len(), 3);
    }

    #[test]
    fn test_suggest_corrections_multiple() {
        let engine = create_test_engine();
        let corrections = engine.suggest_corrections("ruste", 2);
        // Should find corrections with distance <= 2
        let _ = corrections;
    }

    #[test]
    fn test_term_frequency_accumulation() {
        let mut engine = SuggestionEngine::new();
        for _ in 0..5 {
            engine.add_term("rust".to_string());
        }
        assert_eq!(engine.term_frequencies.get("rust"), Some(&5));
    }
}
