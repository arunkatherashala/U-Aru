# 0003. Evaluation graph is an experiment behind a feature flag

Status: Accepted (2026-12-27)

## Context

Dependency tracking (arm length invalidates rig, skin, animation, physics, render data) is wanted, but wiring it into the scene would touch the undo stack and every derived cache.

## Decision

Build a small prototype (`killer-vm/src/evaluation.rs`): DAG, dirty set, memoised values with early cutoff, cycle detection with path, deterministic order, and a `computed` / `input` text syntax. Cargo feature `evaluation`, off by default. It does not replace the scene system or undo. Design in `docs/EVALUATION_GRAPH.md`.

## Consequences

Default builds are unchanged. Promotion to a default feature needs: a property table for the scene, handle-typed values for meshes, and one real derived cache (for example skin weights) moved onto it, with a benchmark.
