//! KORE neural search — pluggable embedder interface.
//!
//! Phase 0 search used only the 128-dim feature-hashing embedding in
//! [`crate::embed`]: shared words => similar vectors, no semantics.
//! This module adds the real plug point for a neural embedder, the
//! same pattern as `killer-voice`'s neural TTS interface:
//!
//! - [`Embedder`] trait: `embed_batch(texts) -> Vec<Vec<f32>>`.
//! - [`HashEmbedder`]: the existing offline fallback, honestly named.
//! - [`NeuralEmbedder`]: an external program (sentence-transformers,
//!   llama.cpp embedding, an ONNX runner, ...) configured with
//!   `KILLER_NEURAL_EMBED_CMD`. Contract: the program is run via
//!   `sh -c "$KILLER_NEURAL_EMBED_CMD"`, reads one text per line on
//!   stdin (newlines in texts are flattened to spaces), and writes
//!   one embedding per line on stdout as whitespace- or
//!   comma-separated floats. Output is validated before use: row
//!   count must match input count, every row the same dimension,
//!   all values finite, no zero vector. Rows are L2-normalised here,
//!   so backends may emit raw vectors.
//! - [`crate::KoreStore::search_best`] / `search_best_with`: try the
//!   neural embedder, fall back to hash on any failure, and report
//!   which backend really ran and why it fell back. Never fakes
//!   neural results: with no backend configured the report says
//!   `hash` plainly.
//! - [`embed_doctor`]: readiness check (configured? why not?).
//!
//! Honest limits: no neural model is bundled or downloaded, and no
//! network call is made by KORE itself — a backend program Sai
//! installs (e.g. a small sentence-transformers script) is what
//! provides semantic embeddings. Until then search quality is the
//! hash baseline. The BM25 half of hybrid search is unchanged.

use crate::{embed, Hit, KoreError, KoreStore, Result};
use std::io::Write;
use std::process::{Command, Stdio};

/// Anything that can turn texts into embedding vectors.
pub trait Embedder {
    /// Short backend name for reports ("hash", "neural", ...).
    fn name(&self) -> &str;
    /// Embed a batch. Must return exactly one row per input text,
    /// all rows the same dimension, finite, non-zero. Implementations
    /// should return L2-normalised rows; callers re-normalise anyway.
    fn embed_batch(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>>;
    /// Embed one text.
    fn embed_one(&self, text: &str) -> Result<Vec<f32>> {
        let mut rows = self.embed_batch(&[text])?;
        rows.pop()
            .ok_or_else(|| KoreError::Json("embedder returned no rows".into()))
    }
}

/// Offline fallback: the Phase 0 feature-hashing embedding.
/// Shared words only — NOT semantic. Named honestly in reports.
#[derive(Clone, Copy, Debug, Default)]
pub struct HashEmbedder;

impl Embedder for HashEmbedder {
    fn name(&self) -> &str {
        "hash"
    }
    fn embed_batch(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>> {
        Ok(texts.iter().map(|t| embed(t)).collect())
    }
}

/// Neural embedder backed by an external program. See module docs
/// for the stdin/stdout contract.
#[derive(Clone, Debug)]
pub struct NeuralEmbedder {
    pub command: Option<String>,
}

impl NeuralEmbedder {
    pub fn new(command: impl Into<String>) -> Self {
        Self { command: Some(command.into()) }
    }
    /// From `KILLER_NEURAL_EMBED_CMD` (unset/blank = not configured).
    pub fn from_env() -> Self {
        Self {
            command: std::env::var("KILLER_NEURAL_EMBED_CMD")
                .ok()
                .filter(|c| !c.trim().is_empty()),
        }
    }
    pub fn is_configured(&self) -> bool {
        self.command.as_deref().is_some_and(|c| !c.trim().is_empty())
    }
}

impl Embedder for NeuralEmbedder {
    fn name(&self) -> &str {
        "neural"
    }
    fn embed_batch(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>> {
        let cmd = self
            .command
            .as_deref()
            .map(str::trim)
            .filter(|c| !c.is_empty())
            .ok_or_else(|| {
                KoreError::Json(
                    "neural embedder not configured: set KILLER_NEURAL_EMBED_CMD \
                     to an embedding program (one text per stdin line, \
                     one float vector per stdout line)"
                        .into(),
                )
            })?;
        if texts.is_empty() {
            return Ok(Vec::new());
        }
        let mut child = Command::new("sh")
            .arg("-c")
            .arg(cmd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| KoreError::Json(format!("neural embedder failed to start: {e}")))?;
        {
            let mut stdin = child.stdin.take().expect("piped stdin");
            for t in texts {
                // One text per line: flatten embedded newlines.
                let flat = t.replace(['\n', '\r'], " ");
                // A backend that exits early closes stdin; that is
                // reported via its exit status/stderr below, not as a
                // bare BrokenPipe.
                if writeln!(stdin, "{flat}").is_err() {
                    break;
                }
            }
        }
        let out = child
            .wait_with_output()
            .map_err(|e| KoreError::Json(format!("neural embedder wait failed: {e}")))?;
        if !out.status.success() {
            let stderr = String::from_utf8_lossy(&out.stderr);
            let tail: String = stderr.trim().chars().rev().take(300).collect::<String>()
                .chars().rev().collect();
            return Err(KoreError::Json(format!(
                "neural embedder exited with {}: {tail}",
                out.status
            )));
        }
        let stdout = String::from_utf8_lossy(&out.stdout);
        parse_embedding_rows(&stdout, texts.len())
    }
}

/// Parse + validate backend stdout: one vector per line, floats
/// separated by whitespace and/or commas. Rows are L2-normalised.
pub fn parse_embedding_rows(stdout: &str, expected_rows: usize) -> Result<Vec<Vec<f32>>> {
    let mut rows: Vec<Vec<f32>> = Vec::new();
    for line in stdout.lines() {
        let line = line.trim().trim_matches(|c| c == '[' || c == ']');
        if line.is_empty() {
            continue;
        }
        let mut row = Vec::new();
        for tok in line.split(|c: char| c.is_whitespace() || c == ',') {
            if tok.is_empty() {
                continue;
            }
            let v: f32 = tok
                .parse()
                .map_err(|_| KoreError::Json(format!("neural embedder: bad float '{tok}'")))?;
            if !v.is_finite() {
                return Err(KoreError::Json(format!(
                    "neural embedder: non-finite value '{tok}'"
                )));
            }
            row.push(v);
        }
        if row.is_empty() {
            return Err(KoreError::Json("neural embedder: empty embedding row".into()));
        }
        rows.push(row);
    }
    if rows.len() != expected_rows {
        return Err(KoreError::Json(format!(
            "neural embedder returned {} rows for {} texts",
            rows.len(),
            expected_rows
        )));
    }
    let dim = rows.first().map_or(0, |r| r.len());
    for (i, row) in rows.iter_mut().enumerate() {
        if row.len() != dim {
            return Err(KoreError::Json(format!(
                "neural embedder row {i} has dim {}, expected {dim}",
                row.len()
            )));
        }
        let norm = row.iter().map(|x| x * x).sum::<f32>().sqrt();
        if norm == 0.0 {
            return Err(KoreError::Json(format!(
                "neural embedder row {i} is a zero vector"
            )));
        }
        for x in row.iter_mut() {
            *x /= norm;
        }
    }
    Ok(rows)
}

/// Which backend really produced a search, and why it fell back.
#[derive(Clone, Debug, PartialEq)]
pub struct SearchReport {
    /// "neural" or "hash".
    pub backend: String,
    /// Embedding dimension used (0 when the store is empty).
    pub dim: usize,
    /// Why neural was not used, when it was not.
    pub fallback_reason: Option<String>,
}

impl KoreStore {
    /// Hybrid search with a caller-supplied embedder for the vector
    /// half (BM25 half unchanged). Errors from the embedder surface
    /// as `Err` — use [`KoreStore::search_best_with`] for fallback.
    pub fn search_with(&self, embedder: &dyn Embedder, query: &str, top_k: usize) -> Result<Vec<Hit>> {
        Ok(self.search_impl(Some(embedder), query, top_k)?.0)
    }

    /// Try `neural`, fall back to [`HashEmbedder`] on any failure,
    /// and report which backend really ran. This is the honest
    /// entry point: no backend configured => backend "hash" with
    /// the reason, never a silent semantic claim.
    pub fn search_best_with(
        &self,
        neural: &NeuralEmbedder,
        query: &str,
        top_k: usize,
    ) -> (Vec<Hit>, SearchReport) {
        match self.search_impl(Some(neural), query, top_k) {
            Ok((hits, dim)) => (
                hits,
                SearchReport { backend: "neural".into(), dim, fallback_reason: None },
            ),
            Err(e) => (
                self.search(query, top_k),
                SearchReport {
                    backend: "hash".into(),
                    dim: crate::EMBED_DIM,
                    fallback_reason: Some(e.to_string()),
                },
            ),
        }
    }

    /// [`KoreStore::search_best_with`] using `KILLER_NEURAL_EMBED_CMD`.
    pub fn search_best(&self, query: &str, top_k: usize) -> (Vec<Hit>, SearchReport) {
        self.search_best_with(&NeuralEmbedder::from_env(), query, top_k)
    }
}

/// Readiness check for neural search, mirroring `tts_doctor`.
#[derive(Clone, Debug, PartialEq)]
pub struct EmbedDoctor {
    pub neural_configured: bool,
    pub command: Option<String>,
    pub missing: Vec<String>,
    pub fallback: String,
}

pub fn embed_doctor() -> EmbedDoctor {
    let neural = NeuralEmbedder::from_env();
    let mut missing = Vec::new();
    if !neural.is_configured() {
        missing.push(
            "KILLER_NEURAL_EMBED_CMD not set (point it at an embedding program, \
             e.g. a sentence-transformers script reading one text per stdin line)"
                .to_string(),
        );
    }
    EmbedDoctor {
        neural_configured: neural.is_configured(),
        command: neural.command,
        missing,
        fallback: "hash (128-dim feature hashing, shared words only)".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::seed_fruit_fight;

    #[test]
    fn parse_rows_validates_and_normalises() {
        let rows = parse_embedding_rows("3 4\n0, 2\n", 2).unwrap();
        assert!((rows[0][0] - 0.6).abs() < 1e-6);
        assert!((rows[0][1] - 0.8).abs() < 1e-6);
        assert_eq!(rows[1], vec![0.0, 1.0]);
        // Wrong row count, ragged dims, zero vector, NaN, junk.
        assert!(parse_embedding_rows("1 0\n", 2).is_err());
        assert!(parse_embedding_rows("1 0\n1 0 0\n", 2).is_err());
        assert!(parse_embedding_rows("0 0\n", 1).is_err());
        assert!(parse_embedding_rows("nan 1\n", 1).is_err());
        assert!(parse_embedding_rows("hello world\n", 1).is_err());
    }

    #[test]
    fn unconfigured_neural_falls_back_to_hash_with_reason() {
        let s = seed_fruit_fight();
        let neural = NeuralEmbedder { command: None };
        let (hits, report) = s.search_best_with(&neural, "banana ninja", 3);
        assert_eq!(hits[0].doc_id, "banana-ninja");
        assert_eq!(report.backend, "hash");
        assert_eq!(report.dim, crate::EMBED_DIM);
        assert!(report.fallback_reason.unwrap().contains("not configured"));
    }

    #[test]
    fn failing_neural_falls_back_and_surfaces_stderr() {
        let s = seed_fruit_fight();
        let neural = NeuralEmbedder::new("echo model-missing >&2; exit 3");
        let (hits, report) = s.search_best_with(&neural, "banana ninja", 3);
        assert_eq!(hits[0].doc_id, "banana-ninja");
        assert_eq!(report.backend, "hash");
        assert!(report.fallback_reason.unwrap().contains("model-missing"));
    }

    /// A fake "neural" backend with real semantic behaviour for the
    /// test vocabulary: it maps synonyms to shared dimensions, so a
    /// query with NO shared words still retrieves. This proves the
    /// plug point carries semantics when a real model is attached;
    /// KORE itself bundles no model.
    #[test]
    fn neural_backend_enables_synonym_search_hash_cannot() {
        let s = seed_fruit_fight();
        // Script: banana/ninja/gold synonyms -> dim0, rules -> dim1.
        let script = r#"while IFS= read -r line; do
          case "$line" in
            *Banana*|*banana*|*shinobi*|*yellow*) echo "1 0 0" ;;
            *rules*|*Rules*|*law*) echo "0 1 0" ;;
            *) echo "0 0 1" ;;
          esac
        done"#;
        let neural = NeuralEmbedder::new(script);
        // "shinobi yellow" shares no words with the banana doc:
        // hash search finds nothing useful, neural finds banana.
        let (hits, report) = s.search_best_with(&neural, "shinobi yellow", 3);
        assert_eq!(report.backend, "neural");
        assert_eq!(report.dim, 3);
        assert!(report.fallback_reason.is_none());
        assert_eq!(hits[0].doc_id, "banana-ninja", "{hits:?}");
        assert!(hits[0].vector > 0.99);
    }

    #[test]
    fn search_with_hash_embedder_matches_plain_search() {
        let s = seed_fruit_fight();
        let a = s.search("banana ninja gold team", 3);
        let b = s.search_with(&HashEmbedder, "banana ninja gold team", 3).unwrap();
        assert_eq!(a.len(), b.len());
        assert_eq!(a[0].doc_id, b[0].doc_id);
        assert!((a[0].score - b[0].score).abs() < 1e-6);
    }

    #[test]
    fn embed_doctor_reports_missing_config() {
        // Env may or may not be set in CI; only assert shape.
        let d = embed_doctor();
        assert!(d.fallback.contains("hash"));
        assert_eq!(d.neural_configured, d.missing.is_empty());
    }
}
