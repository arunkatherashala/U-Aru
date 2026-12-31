# KORE — RAG-Ready Data Engine (Phase 0 Prototype)

Owner: Sai. KORE is Killer's own data engine: instead of maintaining
the Fruit Fight ranking in Excel, ranking + searchable knowledge live
in one `.kore` file that Killer/K-Studio can load, search, rank and
evaluate. This document describes what is **actually built and tested**
in `crates/killer-kore`, and what is not built yet. No exaggeration.

## Why RAG-ready

The RAG roadmap Sai shared (parse → chunk → embed → vector store →
search/rerank → grounded answer → evals) is the shape KORE follows,
so a future LLM/agent layer can plug in without changing the file
format or the ranking model:

| RAG step | KORE Phase 0 (built) | Later phase |
|---|---|---|
| Parse documents | `Document { id, title, text, tags }` in `.kore` JSON payload | PDF/HTML parsers |
| Chunk | `chunk_text`: 60-word windows, 10-word overlap | semantic chunking |
| Embed | 128-dim feature-hashing embedding + pluggable neural embedder interface (`search_best`, external program via `KILLER_NEURAL_EMBED_CMD`, hash fallback reported) | bundled neural model |
| Store | single `.kore` file, in-memory store | vector index (HNSW), server |
| Search + rerank | BM25 + vector hybrid, fused 0.6/0.4, best chunk per doc | cross-encoder reranker |
| Answer or refuse | extractive grounded answer with `[doc:id]` citations, refuses on weak match | LLM generation over retrieved chunks |
| Evals | golden queries: recall@k, precision@k, MRR | LLM-as-judge, tracing |
| Access control | none yet | per-user permissions |

## `.kore` file format (v1)

Binary header + JSON payload — inspectable, checksummed:

```
"KORE" magic (4 bytes)
u32 version = 1          (little-endian)
u64 payload length       (little-endian)
u64 FNV-1a checksum      (little-endian, of payload)
JSON payload: { format, version, name, documents[], warriors[], matches[] }
```

Loading rejects bad magic (e.g. an `.xlsx` renamed to `.kore`),
unsupported versions, truncation, and checksum mismatch. The JSON
writer/parser is hand-written, zero dependencies, like the rest of
Killer's prototype crates (`killer-quantum`, `killer-voice`).

## Ranking model

- 17 warriors seeded with teams (Red/Gold/Purple/Blue/Green/Dark/Captain).
- `record_match(episode, round, winner, loser)`: winner +3 points,
  wins/losses updated, match appended to the log. Unknown names and
  winner == loser are rejected.
- `ranking()`: points desc → wins desc → losses asc → name asc.
  Round 1 small fights → Round 2 winners → Round 3 final; the same
  file carries the ranking board shown every episode.
- Every warrior is also a searchable document, so "banana ninja gold
  team" retrieves the warrior record from the same file that holds
  his points. Data and knowledge are one store — that is the point
  of KORE vs. a spreadsheet.

## CLI example

```sh
# Load (or seed + save) the ranking file, print table, search, evals
cargo run -p killer-kore --example kore_ranking -- \
  crates/killer-kore/data/fruit-fight-ranking.kore banana ninja

# Record a match and save
cargo run -p killer-kore --example kore_ranking -- \
  --win "Banana Ninja" "Durian Villain" \
  crates/killer-kore/data/fruit-fight-ranking.kore
```

Seed data file: `crates/killer-kore/data/fruit-fight-ranking.kore`
(17 warriors, 18 documents, 0 matches at seed).

## Tests

`cargo test -p killer-kore` — round-trip bytes/JSON, corruption and
bad-magic detection, JSON escaping, chunk overlap, hybrid search
(warrior + rules), grounded cite/refuse, ranking points + validation,
eval recall/MRR/precision, embedding cosine sanity, neural embedder
validation/fallback/synonym-search via a fake backend script.

## Honest limits (Phase 0)

- Hash embeddings match shared words only — **not** neural/semantic.
  "Ninja banana" works; a synonym with no shared words will not.
  Neural search plug point is built (`crates/killer-kore/src/neural.rs`):
  set `KILLER_NEURAL_EMBED_CMD` to an embedding program (one text per
  stdin line, one float vector per stdout line; output validated +
  normalised). `search_best` reports backend "neural" only when that
  program really ran, else "hash" with the fallback reason.
  `embed_doctor()` reports readiness. No model is bundled/downloaded
  and KORE makes no network call itself.
- No LLM: answers are extractive quotes with citations, by design.
- In-memory + single file; no concurrent writers, no HNSW index,
  no access control, no server. Fine for one channel's ranking;
  not a production vector database.
- FNV-1a checksum detects corruption, it is not a signature.
- Team assignments for the 17 are working labels from the roster
  doc; Sai confirms canon before episodes ship.
