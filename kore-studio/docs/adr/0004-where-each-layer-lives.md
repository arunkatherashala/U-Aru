# 0004. Where each layer lives in the workspace

Status: Accepted (2026-12-27)

## Context

Contributors need to know where a change belongs, and several branches edit the same crates in parallel.

## Decision

Language and host hook: `crates/killer-vm/src/lib.rs`, `host.rs` (keep changes tiny, one commit each, listed in `docs/KILLER_LANGUAGE_CHANGES.md`). Standard library: `crates/killer-vm/src/stdlib.rs`. Editor command and panel declarations and their runner: `crates/killer-vm/src/commands.rs`. Conversion to undoable Studio commands and the registry: `crates/studio-killer/src/commands.rs`. Killer text shipped with the Studio: `killer/studio/commands.killer`. Drawing: `crates/studio-app/src/killer_panel.rs`, the only egui code for Killer panels. Experiments: `crates/killer-vm/src/evaluation.rs`.

## Consequences

New language work goes in new modules where possible, so merges between parallel branches touch `lib.rs` only at the hook points (module list, one field, three call sites).
