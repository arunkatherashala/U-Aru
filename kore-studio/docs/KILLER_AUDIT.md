# Killer language capability audit

Scope: `crates/killer-vm` (lexer, parser, interpreter, host), `crates/killer-core` (engine data), the Studio bindings
in `crates/studio-killer`, and the tests. Method: read the code, then pin each claim with an executable test.
"unverified" means the claim was not tested or could not be tested in this audit.
Evidence tests: `crates/killer-vm/tests/audit_capabilities.rs` (A), `killer-vm/src/commands.rs` tests (C),
`studio-killer/tests/commands.rs` (S), `killer-vm/src/evaluation.rs` tests, feature `evaluation` (E),
`studio-app/src/killer_panel.rs` tests (U), `killer-vm/tests/compat_examples.rs` (G), `stage::tests` (ST).

Counts: 18 supported, 12 partially supported, 16 missing.

## Architecture in one paragraph

Hand-written lexer and recursive-descent parser (`lib.rs`) produce an AST (`Stmt`, `Expr`); a tree-walking
`Interpreter` runs it with one flat variable map. There is no bytecode: "VM" is a name. Values are a dynamic enum
(`Str`, `Num(f64)`, `List`, `Object`, `Named`, `Mesh`, `Material`, `Part`, `None`). Scripts talk to the host through
`StudioApi::call(object, method, args)` (movie/stage scripts) or, new, through `Host::call(name, args)` and
`Host::tick()` (editor commands, computed values). Content files run with 32-bit arithmetic so formulas match the
engine bit for bit. Speed measured: about 3.9 million interpreter steps per second (B5, release).

## 1. Already supported (each verified by a test)

| # | Capability | Evidence |
|---|---|---|
| 1 | Numbers, text, arithmetic, `%`, comparison, `and`/`or`, `sin cos sqrt abs` | A `supported_arithmetic_and_math` |
| 2 | Lists, `for ... in range`, `if/else`, list indexing | A `supported_lists_loops_conditions` |
| 3 | Named arguments and node handles (`parent = g`) | A `supported_named_arguments_and_nested_calls` |
| 4 | Errors that name the file and line, and suggest names | A `supported_errors_name_the_line`, C `body_errors_use_file_line_numbers` |
| 5 | Bounded nesting (100) and bounded `range` (10 million) | A `supported_nesting_is_bounded`, `supported_range_is_bounded` |
| 6 | Scenes, materials, lights, cameras as Killer text with exact write-back | A `supported_stage_round_trips_to_text`, ST |
| 7 | Deterministic evaluation | A `supported_scripts_are_deterministic`, ST (200,000 random numbers) |
| 8 | The six legacy movie scripts run unchanged | G `every_example_gives_the_recorded_plan` |
| 9 | Timelines, clips, shots as Killer words | `timeline::tests`, `moved_content.rs` |
| 10 | Standard library (floor, min, max, pow, clamp, lerp, len, seeded random) for hosted scripts | C `seeded_random_is_repeatable` |
| 11 | Embedding hook: host functions and a per-step tick | C, S (everything below uses it) |
| 12 | Killer-defined editor commands with typed, ranged parameters | C `library_parses_params_ranges_and_panels`, `arguments_are_checked` |
| 13 | Commands run through the real undo stack, one step each, exact undo/redo | S `command_is_undoable`, `command_modifies_existing_nodes` |
| 14 | Procedural geometry written in Killer, deterministic hash | S `generator_is_deterministic` |
| 15 | Cooperative cancel, timeout, step limit; scene unchanged after failure | C `cancel_timeout_and_limits_stop_the_run`, S `cancel_and_timeout`, `failed_command_changes_nothing` |
| 16 | Memory limit for generated meshes (vertex cap) | C `vertex_limit_is_enforced`, S `size_limit` |
| 17 | Declarative panels (slider, checkbox, text, label, button) drawn by egui, checked at load | C `declaration_errors_name_the_line`, U |
| 18 | Save/load of a project with a Killer-made mesh, file format unchanged | S `save_and_load_keep_the_result` |

## 2. Partially supported

| # | Area | What exists | Limit |
|---|---|---|---|
| 1 | Types | Dynamic values; `mesh`, `material`, `part` values inside content files | no static types, no vector or matrix type, no structs, enums or generics; type errors appear only when the line runs (A `missing_static_types`) |
| 2 | Functions and modules | `include("file")` for movie scripts; built-in function families | no user-defined functions (A `missing_user_defined_functions`); included files share one global scope, no namespaces |
| 3 | Error handling | Errors stop the run and carry file and line | no try/catch, no error values; `fail(msg)` only inside commands |
| 4 | Collections | Lists with literals, index read, `len` (hosted) | no append, no slice, no index write, no maps/sets (A `missing_list_length_and_append`) |
| 5 | Memory for large meshes | Mesh data is held by Rust (`Vec<[f32;3]>`), `Arc<Mesh>` for content; vertex cap in commands | list values are boxed 16+ byte items and are cloned when a variable is read (O(n)); a 10,000-vertex generator takes 1.9 ms, a 1 million vertex one is unverified |
| 6 | Concurrency and cancellation | Cooperative cancel token, checked at every loop iteration and call; cancel from another thread measured at 42 ms | no tasks or async inside Killer; the egui panel runs commands synchronously (bounded by a 5 s timeout), so its Cancel button is not built |
| 7 | Native interop | Rust traits `StudioApi`, `Host`; Rust owns mesh ops | no FFI, no loading of native libraries, no derive-based binding of Rust structs |
| 8 | Reflection for editors | Command parameters (name, type, range, default) are data, so panels are generated and checked | scene nodes, assets and their properties are not reflected; panels cannot bind to a live scene property |
| 9 | Reactive dependencies | Prototype graph with caching, dirty set, cycle detection, `computed` syntax (E, feature `evaluation`) | experiment only: not connected to the scene, undo or rendering |
| 10 | Debugging and diagnostics | Line numbers, did-you-mean, `log()` in commands, step counter | no debugger, profiler, language server or formatter (searched the repo: none) |
| 11 | Optimisation | f32 content mode; early `if` short-circuit | tree walking only; no constant folding, no compiler |
| 12 | Sandboxing | Saved project text cannot `include`; command bodies have no file or network functions; step, time, vertex and range limits | not a security boundary against host bugs; memory use of lists is not capped except by `range`; plugin permissions do not exist |

## 3. Missing (tied to a Studio use case)

| # | Capability | Studio use case | Note |
|---|---|---|---|
| 1 | User-defined functions with local scope and `return` | reusable procedural parts (a step, a branch, a window); K3 libraries; a stdlib written in Killer | pinned by A; highest value |
| 2 | `while`, `break` | iterative generators (L-systems, relaxation) | `for` over a range covers most today |
| 3 | Structs/records and maps | rig and character parameter sets, command results, typed mesh handles | |
| 4 | Static type checker, generics | errors before the run; editor completion | |
| 5 | Vector and matrix types with operators | geometry code reads `a + b * 0.5` instead of three numbers | library first, not syntax |
| 6 | List mutation, slicing, text functions | collecting vertices, naming nodes | library first |
| 7 | try/catch or result values | a batch tool that skips a failing item | |
| 8 | Reading more of the scene (rotation, parent, bounds, selection) | commands that act on the selection | host API, not language |
| 9 | Scene-property reflection and live binding | panels that edit a node's fields | needs a property table in Rust |
| 10 | Wiring `computed` into the scene, rig, skin, physics, render caches | edit an arm length, recompute only dependents (K5) | design in `EVALUATION_GRAPH.md` |
| 11 | Animation control from Killer commands | K4 | commands emit only nodes and moves today |
| 12 | GPU compute: Killer to WGSL | K6; the renderer's WGSL is hand-written Rust strings | nothing exists; prove on one kernel first |
| 13 | Native compilation | hot generators | after functions and types |
| 14 | Packages, versions, namespaces | sharing libraries beyond Studio | `include` only |
| 15 | Plugins with permissions | K7 | sandbox limits above are the base |
| 16 | Debugger, profiler, LSP, test runner in Killer | developer workflow | tests are Rust `cargo test` today |

## Layering result

Language (hook only), standard library (`stdlib.rs`, no Studio types) and Studio library (`commands.rs` function names,
`studio-killer/src/commands.rs` conversion) are separate files. `killer-vm` still depends only on `killer-core`;
it does not depend on `studio-core`. Adding the command layer needed one language change (the `Host` hook, about 25 lines in
`lib.rs`) and one safety change (the `range` limit).
