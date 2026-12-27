# 0002. Killer owns behaviour, in three separated layers

Status: Accepted (2026-12-27)

## Context

Creative content, editor commands, procedural generation and UI layout should be written in Killer, but Killer must also stay a general language that does not depend on the Studio.

## Decision

Three layers: (1) Language: syntax, run control, errors, in `killer-vm/src/lib.rs` and `host.rs`; (2) Standard library: math, lists, seeded random, in `killer-vm/src/stdlib.rs`, no Studio types; (3) Studio library: mesh and node functions, commands, panels, in `killer-vm/src/commands.rs` (names only) and `studio-killer/src/commands.rs` (turns output into `studio_core::Command`). A language feature is added only when a library or an existing construct cannot solve the problem, and needs tests, a benchmark when it affects speed, and a Studio use case.

## Consequences

`killer-vm` depends on `killer-core` only. Rust executes low-level work (mesh storage, applying commands); Killer decides what happens. Where Killer cannot yet express something (functions, types), the audit lists it as missing instead of adding syntax ad hoc.
