# Killer L1-L2: Killer-defined editor tools (pre-registered)

Written and committed before the Phase B code is measured. The acceptance tests and targets below are not
changed afterwards; results go to the end of this file in a separate "Results" section.

## Rule of the work

Extend the existing Rust + wgpu + egui + Killer-first architecture. Killer owns behaviour (what a command
does, what a panel shows); Rust is the execution infrastructure (mesh storage, undo stack, drawing).
Three layers stay apart:

| Layer | Where | Studio types allowed |
|---|---|---|
| 1 Language (syntax, run control, errors) | `killer-vm/src/lib.rs`, `host.rs` | no |
| 2 Standard library (math, lists, seeded random) | `killer-vm/src/stdlib.rs` | no |
| 3 Studio library (mesh and node functions, commands, panels) | `killer-vm/src/commands.rs` (names, no Studio types), `studio-killer/src/commands.rs` (turns output into `studio_core::Command`), `studio-app` (egui) | yes |

Language changes are limited to one hook (a `Host` that answers unknown functions and is ticked at every loop
iteration and call). Everything else is a library. Levels: L1 = a Killer file defines a command that Studio runs;
L2 = commands create/modify geometry, have panels, can fail and be cancelled safely.

## Syntax under test

```
command NAME "Label" {            # file level, parsed by commands.rs, not by the movie parser
    param NAME: int|float|bool|text = DEFAULT [in MIN..MAX]
    ...Killer statements (body), host functions mesh_*, node_*, log, fail, seed, rand...
}
panel NAME "Title" for COMMAND {
    slider P | checkbox P | text P | label "t" | button "Label" run COMMAND | separator
}
```

## Acceptance tests (must pass)

| id | test (crate::file) | claim |
|---|---|---|
| T1 | killer-vm::commands tests | library parses; param types, defaults, ranges; errors name the line (bad param, unknown widget, panel for unknown command, widget bound to wrong type) |
| T2 | studio-killer::tests/commands.rs `command_is_undoable` | running a Killer command makes one undo step: project before == after undo, redo restores the same project; label is the command label |
| T3 | same, `generator_is_deterministic` | stairs generator: same params give identical mesh digest on two runs; a different seed gives a different digest; vertex count = 24 per step for the plain build |
| T4 | same, `command_modifies_existing_nodes` | `node_move` / `node_remove` produce undoable edits of an existing scene |
| T5 | same, `save_and_load_keep_the_result` | project after a Killer command is saved with the container store and loaded back equal; project file format version unchanged (no new section) |
| T6 | same, `errors_name_the_line` | runtime error and `fail(...)` give `line N:` of the failing statement in the file; parse error gives the line |
| T7 | same, `failed_command_changes_nothing` | error, `fail`, parameter out of range, unknown parameter: scene, assets and undo stack are exactly as before |
| T8 | same, `cancel_and_timeout` | a token cancelled before the run gives `cancelled`; cancel from another thread stops a long loop within 250 ms; a 50 ms timeout stops an endless loop within 1 s; step limit stops; scene unchanged in each case |
| T9 | same, `size_limit` | a generator asking for more than the vertex limit fails with a clear message and leaves the scene unchanged |
| T10 | studio-app::tests killer_panel | panel model: slider/checkbox/text edit the bound parameter within its range; the button returns the command to run; an egui frame with the panel draws without panic and produces shapes; the app's built-in library loads |
| T11 | killer-vm::evaluation tests (feature `evaluation`) | DAG: changing one input recomputes only its dependents (call counters), unchanged result stops propagation, memoised reads do not recompute, cycle detected with the path, order deterministic, `computed` block parsed and run by Killer |
| T12 | killer-vm::tests/compat_examples.rs | the 6 old `.killer` examples give the recorded digests (unchanged) |
| T13 | whole workspace | all 178 tests present at the base still pass; the feature `evaluation` is off by default |
| T14 | killer-vm::tests/audit_capabilities.rs | every item of the audit's "supported" list passes; every "missing" item still errors (pinned) |

## Targets (release build, median of 30 runs unless stated)

| id | measurement | target |
|---|---|---|
| B1 | trivial command (one `node_add`, no mesh) run + apply to the history | <= 1 ms |
| B2 | generator of >= 10,000 vertices (stairs, 420 steps = 10,080 vertices) run only | <= 50 ms |
| B3 | same generator, run + convert to `Command` + apply + undo | <= 120 ms |
| B4 | cancel latency: from `cancel()` to the run returning, tight loop | <= 100 ms |
| B5 | interpreter throughput (loop iterations with one call), information only | no target |

A target missed is reported as missed with the number; it is not edited.

## Out of scope (stubbed or missing, listed in KILLER_AUDIT.md)

User-defined functions, structs, static types, GPU compilation, plugins and permissions, a real
dependency graph over the whole scene (only the prototype), live editing of a scene property from a panel
(widgets bind to command parameters only), concurrency inside Killer, reflection of scene nodes.

## Results (2026-12-27)

All tests T1-T14 pass. Numbers from `cargo test -p studio-killer --release --test commands -- --ignored --nocapture`:

| id | measured | target | met |
|---|---|---|---|
| B1 | 0.016 ms | <= 1 ms | yes |
| B2 | 1.89 ms (10,080 vertices) | <= 50 ms | yes |
| B3 | 1.57 ms | <= 120 ms | yes |
| B4 | 42.3 ms | <= 100 ms | yes |
| B5 | 3.9 million steps/s | information | - |

Notes. The pinned digest in `generator_is_deterministic` was recorded from the first working run (the pre-registered text
said "a recorded digest", the value could not be known before the generator existed). Two expectations in my first test drafts
were wrong and were corrected before any result was recorded (default `rails` adds 48 vertices; a panel header line number);
no target or threshold was changed. Not built: a Cancel button in the panel (commands run synchronously with a 5 s timeout),
panel widgets bound to scene properties.
