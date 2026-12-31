//! KORE — Phase 0 RAG-ready data engine prototype.
//! See `docs/KORE_RAG_ENGINE.md`.
//!
//! What works today (deterministic, offline, zero dependencies):
//! - `.kore` file format: binary header (`KORE` magic, version,
//!   payload length, FNV-1a checksum) + UTF-8 JSON payload.
//!   Human-inspectable payload, tamper/corruption detected.
//! - Store: documents + fruit-fight warriors + match log in one file.
//! - Chunking: word-window chunks with overlap (RAG step: cut it up).
//! - Search: BM25 keyword search + feature-hashing embedding cosine
//!   search, fused hybrid ranking (RAG step: find + rerank).
//! - Ranking: wins/losses/points, `record_match`, sorted table.
//! - Grounded answer: extractive answer with `[doc:id]` citations,
//!   refuses when retrieval is too weak (RAG step: answer or refuse).
//! - Evals: recall@k, precision@k, MRR over golden queries.
//!
//! Neural search: [`neural`] adds a pluggable embedder interface
//! (external embedding program via `KILLER_NEURAL_EMBED_CMD`) with
//! the hash embedder as honestly-reported fallback — see
//! `KoreStore::search_best`. No neural model is bundled.
//!
//! Honest limits: hash embeddings are NOT neural embeddings (no
//! semantic understanding beyond shared words), there is no LLM,
//! no vector DB server, no access control, and the store is
//! in-memory + single file. Those are later phases, not claims.

pub mod neural;
pub use neural::{
    embed_doctor, parse_embedding_rows, EmbedDoctor, Embedder, HashEmbedder, NeuralEmbedder,
    SearchReport,
};

use std::collections::HashMap;
use std::fmt;
use std::fs;
use std::path::Path;

// ---------------------------------------------------------------- errors
#[derive(Debug)]
pub enum KoreError {
    Io(std::io::Error),
    BadMagic,
    UnsupportedVersion(u32),
    Truncated,
    ChecksumMismatch,
    Json(String),
    NotFound(String),
}
impl fmt::Display for KoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            KoreError::Io(e) => write!(f, "io error: {e}"),
            KoreError::BadMagic => write!(f, "not a .kore file (bad magic)"),
            KoreError::UnsupportedVersion(v) => write!(f, "unsupported .kore version {v}"),
            KoreError::Truncated => write!(f, ".kore file truncated"),
            KoreError::ChecksumMismatch => write!(f, ".kore checksum mismatch (corrupt/tampered)"),
            KoreError::Json(m) => write!(f, "json error: {m}"),
            KoreError::NotFound(m) => write!(f, "not found: {m}"),
        }
    }
}
impl std::error::Error for KoreError {}
impl From<std::io::Error> for KoreError {
    fn from(e: std::io::Error) -> Self { KoreError::Io(e) }
}
pub type Result<T> = std::result::Result<T, KoreError>;

// ---------------------------------------------------------------- model
#[derive(Clone, Debug, PartialEq)]
pub struct Document {
    pub id: String,
    pub title: String,
    pub text: String,
    pub tags: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Warrior {
    pub name: String,
    pub team: String,
    pub wins: u32,
    pub losses: u32,
    pub points: i64,
    pub round: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MatchRecord {
    pub episode: u32,
    pub round: String,
    pub winner: String,
    pub loser: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct KoreStore {
    pub name: String,
    pub documents: Vec<Document>,
    pub warriors: Vec<Warrior>,
    pub matches: Vec<MatchRecord>,
}

// ---------------------------------------------------------------- tokenize / chunk
pub fn tokenize(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| s.len() > 1)
        .map(|s| s.to_string())
        .collect()
}

/// Split text into word-window chunks with overlap (RAG chunking step).
pub fn chunk_text(text: &str, max_words: usize, overlap: usize) -> Vec<String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.is_empty() || max_words == 0 { return Vec::new(); }
    if words.len() <= max_words { return vec![words.join(" ")]; }
    let step = max_words.saturating_sub(overlap).max(1);
    let mut out = Vec::new();
    let mut i = 0;
    while i < words.len() {
        let end = (i + max_words).min(words.len());
        out.push(words[i..end].join(" "));
        if end == words.len() { break; }
        i += step;
    }
    out
}

#[derive(Clone, Debug)]
pub struct Chunk {
    pub doc_id: String,
    pub index: usize,
    pub text: String,
}

// ---------------------------------------------------------------- embeddings (hash, honest)
pub const EMBED_DIM: usize = 128;

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// Deterministic feature-hashing embedding. Shared words => similar
/// vectors. This is a placeholder interface for a neural embedder,
/// NOT semantic understanding.
pub fn embed(text: &str) -> Vec<f32> {
    let mut v = vec![0f32; EMBED_DIM];
    for tok in tokenize(text) {
        let h = fnv1a(tok.as_bytes());
        let idx = (h % EMBED_DIM as u64) as usize;
        let sign = if (h >> 63) == 0 { 1.0 } else { -1.0 };
        v[idx] += sign;
    }
    let norm = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    if norm > 0.0 { for x in &mut v { *x /= norm; } }
    v
}

pub fn cosine(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

// ---------------------------------------------------------------- search
#[derive(Clone, Debug)]
pub struct Hit {
    pub doc_id: String,
    pub title: String,
    pub chunk_index: usize,
    pub text: String,
    pub score: f32,
    pub bm25: f32,
    pub vector: f32,
}

impl KoreStore {
    pub fn new(name: &str) -> Self {
        KoreStore { name: name.to_string(), ..Default::default() }
    }

    pub fn add_document(&mut self, doc: Document) {
        if let Some(d) = self.documents.iter_mut().find(|d| d.id == doc.id) {
            *d = doc;
        } else {
            self.documents.push(doc);
        }
    }

    pub fn chunks(&self) -> Vec<Chunk> {
        let mut out = Vec::new();
        for d in &self.documents {
            let body = format!("{} {} {}", d.title, d.tags.join(" "), d.text);
            for (i, c) in chunk_text(&body, 60, 10).into_iter().enumerate() {
                out.push(Chunk { doc_id: d.id.clone(), index: i, text: c });
            }
        }
        out
    }

    /// Hybrid search: BM25 (keyword) + hash-embedding cosine (vector),
    /// min-max normalised and fused 0.6/0.4. Returns best chunk per doc.
    /// For neural embeddings see [`KoreStore::search_best`].
    pub fn search(&self, query: &str, top_k: usize) -> Vec<Hit> {
        self.search_impl(None, query, top_k)
            .expect("hash embedder never errors")
            .0
    }

    /// Shared hybrid-search core. `embedder = None` uses the hash
    /// embedding; `Some(e)` embeds query + chunks in one batch call.
    pub(crate) fn search_impl(
        &self,
        embedder: Option<&dyn Embedder>,
        query: &str,
        top_k: usize,
    ) -> Result<(Vec<Hit>, usize)> {
        let chunks = self.chunks();
        if chunks.is_empty() || top_k == 0 { return Ok((Vec::new(), 0)); }
        let q_tokens = tokenize(query);
        // One batch: query first, then every chunk.
        let vectors: Vec<Vec<f32>> = match embedder {
            None => {
                let mut v = vec![embed(query)];
                v.extend(chunks.iter().map(|c| embed(&c.text)));
                v
            }
            Some(e) => {
                let mut texts: Vec<&str> = vec![query];
                texts.extend(chunks.iter().map(|c| c.text.as_str()));
                let rows = e.embed_batch(&texts)?;
                if rows.len() != texts.len() {
                    return Err(KoreError::Json(format!(
                        "embedder returned {} rows for {} texts",
                        rows.len(),
                        texts.len()
                    )));
                }
                rows
            }
        };
        let q_vec = &vectors[0];

        // BM25 stats
        let n = chunks.len() as f32;
        let chunk_tokens: Vec<Vec<String>> = chunks.iter().map(|c| tokenize(&c.text)).collect();
        let avg_len = chunk_tokens.iter().map(|t| t.len()).sum::<usize>() as f32 / n.max(1.0);
        let mut df: HashMap<&str, usize> = HashMap::new();
        for toks in &chunk_tokens {
            let mut seen: Vec<&str> = toks.iter().map(|s| s.as_str()).collect();
            seen.sort(); seen.dedup();
            for t in seen { *df.entry(t).or_insert(0) += 1; }
        }
        let (k1, b) = (1.2f32, 0.75f32);

        let mut scored: Vec<Hit> = Vec::new();
        for (ci, chunk) in chunks.iter().enumerate() {
            let toks = &chunk_tokens[ci];
            let mut tf: HashMap<&str, usize> = HashMap::new();
            for t in toks { *tf.entry(t.as_str()).or_insert(0) += 1; }
            let mut bm25 = 0f32;
            for qt in &q_tokens {
                let f = *tf.get(qt.as_str()).unwrap_or(&0) as f32;
                if f == 0.0 { continue; }
                let d = *df.get(qt.as_str()).unwrap_or(&0) as f32;
                let idf = ((n - d + 0.5) / (d + 0.5) + 1.0).ln();
                let denom = f + k1 * (1.0 - b + b * toks.len() as f32 / avg_len.max(1.0));
                bm25 += idf * f * (k1 + 1.0) / denom;
            }
            let vector = cosine(q_vec, &vectors[ci + 1]).max(0.0);
            let title = self.documents.iter().find(|d| d.id == chunk.doc_id)
                .map(|d| d.title.clone()).unwrap_or_default();
            scored.push(Hit {
                doc_id: chunk.doc_id.clone(), title,
                chunk_index: chunk.index, text: chunk.text.clone(),
                score: 0.0, bm25, vector,
            });
        }
        let max_bm25 = scored.iter().map(|h| h.bm25).fold(0f32, f32::max);
        for h in &mut scored {
            let nb = if max_bm25 > 0.0 { h.bm25 / max_bm25 } else { 0.0 };
            h.score = 0.6 * nb + 0.4 * h.vector;
        }
        scored.retain(|h| h.score > 0.0);
        scored.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
        // best chunk per document
        let mut seen = Vec::new();
        scored.retain(|h| {
            if seen.contains(&h.doc_id) { false } else { seen.push(h.doc_id.clone()); true }
        });
        scored.truncate(top_k);
        Ok((scored, q_vec.len()))
    }

    /// Grounded extractive answer with citations; refuses if weak.
    pub fn answer(&self, query: &str) -> String {
        let hits = self.search(query, 3);
        match hits.first() {
            None => "I don't know - no matching record in KORE.".to_string(),
            Some(h) if h.score < 0.15 => {
                "I don't know - KORE match too weak to answer safely.".to_string()
            }
            Some(_) => {
                let mut s = String::new();
                for h in &hits {
                    s.push_str(&format!("{} [doc:{}]\n", h.text, h.doc_id));
                }
                s.trim_end().to_string()
            }
        }
    }

    // ------------------------------------------------------------ ranking
    pub fn add_warrior(&mut self, name: &str, team: &str) {
        if !self.warriors.iter().any(|w| w.name == name) {
            self.warriors.push(Warrior {
                name: name.to_string(), team: team.to_string(),
                wins: 0, losses: 0, points: 0, round: "Round 1".to_string(),
            });
        }
    }

    /// Winner +3 points, loser +0. Both must already exist.
    pub fn record_match(&mut self, episode: u32, round: &str, winner: &str, loser: &str) -> Result<()> {
        if winner == loser {
            return Err(KoreError::Json("winner and loser must differ".into()));
        }
        for name in [winner, loser] {
            if !self.warriors.iter().any(|w| w.name == name) {
                return Err(KoreError::NotFound(name.to_string()));
            }
        }
        for w in &mut self.warriors {
            if w.name == winner { w.wins += 1; w.points += 3; w.round = round.to_string(); }
            if w.name == loser { w.losses += 1; w.round = round.to_string(); }
        }
        self.matches.push(MatchRecord {
            episode, round: round.to_string(),
            winner: winner.to_string(), loser: loser.to_string(),
        });
        Ok(())
    }

    /// Sorted: points desc, wins desc, losses asc, name asc.
    pub fn ranking(&self) -> Vec<Warrior> {
        let mut r = self.warriors.clone();
        r.sort_by(|a, b| {
            b.points.cmp(&a.points)
                .then(b.wins.cmp(&a.wins))
                .then(a.losses.cmp(&b.losses))
                .then(a.name.cmp(&b.name))
        });
        r
    }
}

// ---------------------------------------------------------------- evals
#[derive(Clone, Debug)]
pub struct GoldenQuery {
    pub query: String,
    pub expected_doc_id: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EvalReport {
    pub queries: usize,
    pub recall_at_k: f32,
    pub precision_at_k: f32,
    pub mrr: f32,
}

pub fn evaluate(store: &KoreStore, golden: &[GoldenQuery], k: usize) -> EvalReport {
    if golden.is_empty() || k == 0 {
        return EvalReport { queries: 0, recall_at_k: 0.0, precision_at_k: 0.0, mrr: 0.0 };
    }
    let (mut hits, mut rr_sum) = (0usize, 0f32);
    for g in golden {
        let results = store.search(&g.query, k);
        if let Some(pos) = results.iter().position(|h| h.doc_id == g.expected_doc_id) {
            hits += 1;
            rr_sum += 1.0 / (pos + 1) as f32;
        }
    }
    let q = golden.len() as f32;
    EvalReport {
        queries: golden.len(),
        recall_at_k: hits as f32 / q,
        precision_at_k: hits as f32 / (q * k as f32),
        mrr: rr_sum / q,
    }
}

// ---------------------------------------------------------------- seed data
pub const WARRIORS_17: &[(&str, &str)] = &[
    ("Watermelon Fighter", "Red"), ("Banana Ninja", "Gold"),
    ("Strawberry Hero", "Red"), ("Grapes Cool", "Purple"),
    ("Apple King", "Red"), ("Cherry Warrior", "Red"),
    ("Coconut Snow", "Blue"), ("Durian Villain", "Dark"),
    ("Kiwi Blade", "Green"), ("Mango Muscular", "Gold"),
    ("Orange Wrestler", "Gold"), ("Pineapple King", "Gold"),
    ("Pineapple Knight", "Gold"), ("Dark King", "Dark"),
    ("TitanX", "Dark"), ("Nova", "Purple"),
    ("Sai Arun Hero", "Captain"),
];

/// Seed store: 17 warriors + one searchable document per warrior,
/// so RAG search and ranking live in the same .kore file.
pub fn seed_fruit_fight() -> KoreStore {
    let mut s = KoreStore::new("fruit-fight-ranking");
    for (name, team) in WARRIORS_17 {
        s.add_warrior(name, team);
        let id = name.to_lowercase().replace(' ', "-");
        s.add_document(Document {
            id,
            title: name.to_string(),
            text: format!(
                "{name} is a fruit fight warrior in team {team}. \
                 Round 1 ranking entry with wins losses and points tracked in KORE."
            ),
            tags: vec!["fruit-fight".into(), team.to_lowercase(), "warrior".into()],
        });
    }
    s.add_document(Document {
        id: "fruit-fight-rules".into(),
        title: "Fruit Fight Rules".into(),
        text: "Fruit Fight rounds: Round 1 small fights between 17 warriors, \
               Round 2 winners fight, Round 3 final. Winner gets 3 points. \
               Ranking board shown every episode.".into(),
        tags: vec!["rules".into(), "rounds".into(), "ranking".into()],
    });
    s
}

// ---------------------------------------------------------------- .kore file format
// Layout: "KORE" magic | u32 version (LE) | u64 payload len (LE) |
//         u64 FNV-1a checksum of payload (LE) | JSON payload bytes.
pub const KORE_VERSION: u32 = 1;
const HEADER_LEN: usize = 4 + 4 + 8 + 8;

impl KoreStore {
    pub fn to_bytes(&self) -> Vec<u8> {
        let payload = self.to_json().into_bytes();
        let mut out = Vec::with_capacity(HEADER_LEN + payload.len());
        out.extend_from_slice(b"KORE");
        out.extend_from_slice(&KORE_VERSION.to_le_bytes());
        out.extend_from_slice(&(payload.len() as u64).to_le_bytes());
        out.extend_from_slice(&fnv1a(&payload).to_le_bytes());
        out.extend_from_slice(&payload);
        out
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        if bytes.len() >= 4 && &bytes[0..4] != b"KORE" { return Err(KoreError::BadMagic); }
        if bytes.len() < HEADER_LEN { return Err(KoreError::Truncated); }
        let version = u32::from_le_bytes(bytes[4..8].try_into().unwrap());
        if version != KORE_VERSION { return Err(KoreError::UnsupportedVersion(version)); }
        let len = u64::from_le_bytes(bytes[8..16].try_into().unwrap()) as usize;
        let checksum = u64::from_le_bytes(bytes[16..24].try_into().unwrap());
        let payload = bytes.get(HEADER_LEN..HEADER_LEN + len).ok_or(KoreError::Truncated)?;
        if fnv1a(payload) != checksum { return Err(KoreError::ChecksumMismatch); }
        let text = std::str::from_utf8(payload)
            .map_err(|_| KoreError::Json("payload is not utf-8".into()))?;
        Self::from_json(text)
    }

    pub fn save(&self, path: impl AsRef<Path>) -> Result<()> {
        fs::write(path, self.to_bytes())?;
        Ok(())
    }

    pub fn load(path: impl AsRef<Path>) -> Result<Self> {
        Self::from_bytes(&fs::read(path)?)
    }
}

// ---------------------------------------------------------------- minimal JSON
fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

impl KoreStore {
    pub fn to_json(&self) -> String {
        let mut s = String::new();
        s.push_str("{\"format\":\"kore\",\"version\":1,\"name\":\"");
        s.push_str(&json_escape(&self.name));
        s.push_str("\",\"documents\":[");
        for (i, d) in self.documents.iter().enumerate() {
            if i > 0 { s.push(','); }
            s.push_str(&format!(
                "{{\"id\":\"{}\",\"title\":\"{}\",\"text\":\"{}\",\"tags\":[{}]}}",
                json_escape(&d.id), json_escape(&d.title), json_escape(&d.text),
                d.tags.iter().map(|t| format!("\"{}\"", json_escape(t)))
                    .collect::<Vec<_>>().join(",")
            ));
        }
        s.push_str("],\"warriors\":[");
        for (i, w) in self.warriors.iter().enumerate() {
            if i > 0 { s.push(','); }
            s.push_str(&format!(
                "{{\"name\":\"{}\",\"team\":\"{}\",\"wins\":{},\"losses\":{},\"points\":{},\"round\":\"{}\"}}",
                json_escape(&w.name), json_escape(&w.team), w.wins, w.losses,
                w.points, json_escape(&w.round)
            ));
        }
        s.push_str("],\"matches\":[");
        for (i, m) in self.matches.iter().enumerate() {
            if i > 0 { s.push(','); }
            s.push_str(&format!(
                "{{\"episode\":{},\"round\":\"{}\",\"winner\":\"{}\",\"loser\":\"{}\"}}",
                m.episode, json_escape(&m.round),
                json_escape(&m.winner), json_escape(&m.loser)
            ));
        }
        s.push_str("]}");
        s
    }

    pub fn from_json(text: &str) -> Result<Self> {
        let v = Json::parse(text)?;
        let mut store = KoreStore::new(v.get_str("name").unwrap_or("kore"));
        if let Some(docs) = v.get_arr("documents") {
            for d in docs {
                store.documents.push(Document {
                    id: d.get_str("id").unwrap_or("").to_string(),
                    title: d.get_str("title").unwrap_or("").to_string(),
                    text: d.get_str("text").unwrap_or("").to_string(),
                    tags: d.get_arr("tags").map(|a| a.iter()
                        .filter_map(|t| t.as_str().map(|s| s.to_string())).collect())
                        .unwrap_or_default(),
                });
            }
        }
        if let Some(ws) = v.get_arr("warriors") {
            for w in ws {
                store.warriors.push(Warrior {
                    name: w.get_str("name").unwrap_or("").to_string(),
                    team: w.get_str("team").unwrap_or("").to_string(),
                    wins: w.get_num("wins").unwrap_or(0.0) as u32,
                    losses: w.get_num("losses").unwrap_or(0.0) as u32,
                    points: w.get_num("points").unwrap_or(0.0) as i64,
                    round: w.get_str("round").unwrap_or("Round 1").to_string(),
                });
            }
        }
        if let Some(ms) = v.get_arr("matches") {
            for m in ms {
                store.matches.push(MatchRecord {
                    episode: m.get_num("episode").unwrap_or(0.0) as u32,
                    round: m.get_str("round").unwrap_or("").to_string(),
                    winner: m.get_str("winner").unwrap_or("").to_string(),
                    loser: m.get_str("loser").unwrap_or("").to_string(),
                });
            }
        }
        Ok(store)
    }
}

/// Tiny JSON value parser - enough for the .kore payload schema.
#[derive(Clone, Debug, PartialEq)]
enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}
impl Json {
    fn as_str(&self) -> Option<&str> {
        if let Json::Str(s) = self { Some(s) } else { None }
    }
    fn get(&self, key: &str) -> Option<&Json> {
        if let Json::Obj(pairs) = self {
            pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v)
        } else { None }
    }
    fn get_str(&self, key: &str) -> Option<&str> { self.get(key).and_then(|v| v.as_str()) }
    fn get_num(&self, key: &str) -> Option<f64> {
        if let Some(Json::Num(n)) = self.get(key) { Some(*n) } else { None }
    }
    fn get_arr(&self, key: &str) -> Option<&[Json]> {
        if let Some(Json::Arr(a)) = self.get(key) { Some(a) } else { None }
    }
    fn parse(text: &str) -> Result<Json> {
        let chars: Vec<char> = text.chars().collect();
        let mut p = Parser { chars: &chars, pos: 0 };
        let v = p.value()?;
        p.ws();
        if p.pos != chars.len() {
            return Err(KoreError::Json(format!("trailing data at {}", p.pos)));
        }
        Ok(v)
    }
}
struct Parser<'a> { chars: &'a [char], pos: usize }
impl Parser<'_> {
    fn ws(&mut self) {
        while self.pos < self.chars.len() && self.chars[self.pos].is_whitespace() {
            self.pos += 1;
        }
    }
    fn peek(&mut self) -> Result<char> {
        self.ws();
        self.chars.get(self.pos).copied()
            .ok_or_else(|| KoreError::Json("unexpected end".into()))
    }
    fn expect(&mut self, c: char) -> Result<()> {
        if self.peek()? == c { self.pos += 1; Ok(()) }
        else { Err(KoreError::Json(format!("expected '{c}' at {}", self.pos))) }
    }
    fn value(&mut self) -> Result<Json> {
        match self.peek()? {
            '{' => {
                self.pos += 1;
                let mut pairs = Vec::new();
                if self.peek()? == '}' { self.pos += 1; return Ok(Json::Obj(pairs)); }
                loop {
                    let key = match self.value()? {
                        Json::Str(s) => s,
                        _ => return Err(KoreError::Json("object key must be string".into())),
                    };
                    self.expect(':')?;
                    let val = self.value()?;
                    pairs.push((key, val));
                    match self.peek()? {
                        ',' => { self.pos += 1; }
                        '}' => { self.pos += 1; break; }
                        c => return Err(KoreError::Json(format!("expected , or }} got {c}"))),
                    }
                }
                Ok(Json::Obj(pairs))
            }
            '[' => {
                self.pos += 1;
                let mut items = Vec::new();
                if self.peek()? == ']' { self.pos += 1; return Ok(Json::Arr(items)); }
                loop {
                    items.push(self.value()?);
                    match self.peek()? {
                        ',' => { self.pos += 1; }
                        ']' => { self.pos += 1; break; }
                        c => return Err(KoreError::Json(format!("expected , or ] got {c}"))),
                    }
                }
                Ok(Json::Arr(items))
            }
            '"' => Ok(Json::Str(self.string()?)),
            't' => { self.literal("true")?; Ok(Json::Bool(true)) }
            'f' => { self.literal("false")?; Ok(Json::Bool(false)) }
            'n' => { self.literal("null")?; Ok(Json::Null) }
            _ => self.number(),
        }
    }
    fn literal(&mut self, lit: &str) -> Result<()> {
        for c in lit.chars() {
            if self.chars.get(self.pos) == Some(&c) { self.pos += 1; }
            else { return Err(KoreError::Json(format!("bad literal, expected {lit}"))); }
        }
        Ok(())
    }
    fn number(&mut self) -> Result<Json> {
        let start = self.pos;
        while self.pos < self.chars.len()
            && matches!(self.chars[self.pos], '-' | '+' | '.' | 'e' | 'E' | '0'..='9')
        { self.pos += 1; }
        let s: String = self.chars[start..self.pos].iter().collect();
        s.parse::<f64>().map(Json::Num)
            .map_err(|_| KoreError::Json(format!("bad number '{s}'")))
    }
    fn string(&mut self) -> Result<String> {
        self.expect('"')?;
        let mut out = String::new();
        loop {
            let c = *self.chars.get(self.pos)
                .ok_or_else(|| KoreError::Json("unterminated string".into()))?;
            self.pos += 1;
            match c {
                '"' => break,
                '\\' => {
                    let e = *self.chars.get(self.pos)
                        .ok_or_else(|| KoreError::Json("bad escape".into()))?;
                    self.pos += 1;
                    match e {
                        '"' => out.push('"'), '\\' => out.push('\\'),
                        '/' => out.push('/'), 'n' => out.push('\n'),
                        'r' => out.push('\r'), 't' => out.push('\t'),
                        'b' => out.push('\u{0008}'), 'f' => out.push('\u{000c}'),
                        'u' => {
                            let hex: String = self.chars[self.pos..self.pos + 4].iter().collect();
                            let code = u32::from_str_radix(&hex, 16)
                                .map_err(|_| KoreError::Json("bad \\u escape".into()))?;
                            out.push(char::from_u32(code).unwrap_or('\u{fffd}'));
                            self.pos += 4;
                        }
                        _ => return Err(KoreError::Json("unknown escape".into())),
                    }
                }
                c => out.push(c),
            }
        }
        Ok(out)
    }
}

// ---------------------------------------------------------------- tests
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kore_roundtrip_bytes_and_json() {
        let mut s = seed_fruit_fight();
        s.record_match(1, "Round 1", "Banana Ninja", "Durian Villain").unwrap();
        let loaded = KoreStore::from_bytes(&s.to_bytes()).unwrap();
        assert_eq!(loaded, s);
        assert_eq!(loaded.warriors.len(), 17);
        assert_eq!(KoreStore::from_json(&s.to_json()).unwrap(), s);
    }

    #[test]
    fn kore_detects_corruption_and_bad_magic() {
        let s = seed_fruit_fight();
        let mut bytes = s.to_bytes();
        let last = bytes.len() - 1;
        bytes[last] ^= 0xFF;
        assert!(matches!(KoreStore::from_bytes(&bytes), Err(KoreError::ChecksumMismatch)));
        assert!(matches!(KoreStore::from_bytes(b"xlsx-not-kore........"), Err(KoreError::BadMagic)));
        assert!(matches!(KoreStore::from_bytes(b"KORE"), Err(KoreError::Truncated)));
    }

    #[test]
    fn json_escapes_roundtrip() {
        let mut s = KoreStore::new("test \"quoted\" \\ name\nline");
        s.add_document(Document {
            id: "a".into(), title: "T\t\"x\"".into(),
            text: "hello \"world\" \\ / \n".into(), tags: vec!["x".into()],
        });
        assert_eq!(KoreStore::from_bytes(&s.to_bytes()).unwrap(), s);
    }

    #[test]
    fn chunking_overlaps() {
        let text = (1..=25).map(|i| format!("w{i}")).collect::<Vec<_>>().join(" ");
        let chunks = chunk_text(&text, 10, 2);
        assert_eq!(chunks.len(), 3);
        assert!(chunks[0].ends_with("w10") && chunks[1].starts_with("w9"));
        assert!(chunk_text("", 10, 2).is_empty());
    }

    #[test]
    fn hybrid_search_finds_warrior_and_rules() {
        let s = seed_fruit_fight();
        let hits = s.search("banana ninja gold team", 3);
        assert_eq!(hits[0].doc_id, "banana-ninja");
        let hits = s.search("round 3 final winner points", 3);
        assert_eq!(hits[0].doc_id, "fruit-fight-rules");
        assert!(s.search("zzzqqq nonexistent", 3).is_empty());
    }

    #[test]
    fn grounded_answer_cites_or_refuses() {
        let s = seed_fruit_fight();
        let a = s.answer("who is banana ninja");
        assert!(a.contains("[doc:banana-ninja]"), "{a}");
        assert!(s.answer("quantum stock market price").contains("don't know"));
    }

    #[test]
    fn ranking_points_and_match_validation() {
        let mut s = seed_fruit_fight();
        s.record_match(1, "Round 1", "Banana Ninja", "Durian Villain").unwrap();
        s.record_match(1, "Round 1", "Banana Ninja", "Dark King").unwrap();
        s.record_match(1, "Round 1", "Watermelon Fighter", "TitanX").unwrap();
        let r = s.ranking();
        assert_eq!(r[0].name, "Banana Ninja");
        assert_eq!((r[0].wins, r[0].points), (2, 6));
        assert_eq!(r[1].name, "Watermelon Fighter");
        assert!(s.record_match(1, "Round 1", "Banana Ninja", "Banana Ninja").is_err());
        assert!(s.record_match(1, "Round 1", "Nobody", "TitanX").is_err());
    }

    #[test]
    fn evals_recall_mrr() {
        let s = seed_fruit_fight();
        let golden = vec![
            GoldenQuery { query: "banana ninja".into(), expected_doc_id: "banana-ninja".into() },
            GoldenQuery { query: "watermelon fighter red".into(), expected_doc_id: "watermelon-fighter".into() },
            GoldenQuery { query: "fruit fight rules rounds".into(), expected_doc_id: "fruit-fight-rules".into() },
        ];
        let report = evaluate(&s, &golden, 3);
        assert_eq!(report.queries, 3);
        assert_eq!(report.recall_at_k, 1.0);
        assert!(report.mrr > 0.9, "{report:?}");
        assert!((report.precision_at_k - 1.0 / 3.0).abs() < 0.01);
    }

    #[test]
    fn embedding_cosine_sanity() {
        let a = embed("banana ninja gold");
        assert!((cosine(&a, &a) - 1.0).abs() < 0.001);
        assert!(cosine(&a, &embed("banana ninja")) > cosine(&a, &embed("coconut snow blue")));
    }
}
