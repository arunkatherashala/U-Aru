# Killer language and VM changes

Every change to `crates/killer-vm` and `crates/killer-core` since the import (see `PROVENANCE.md`).
Each one is a separate commit, so it can be cherry-picked back. File paths match the source repository.

Compatibility gate: `crates/killer-vm/tests/compat_examples.rs` runs every existing example and compares the
full plan and scene with digests recorded from the unmodified crates.

## 1. Error messages name the line and suggest names

- **What:** errors start with `line N:`, or `file.killer, line N:` inside an `include`. Unknown methods and
  variables get `did you mean '...'?` when a known name is close.
- **Why:** the studio shows script errors to the person who writes the movie; without a line they cannot be fixed.
- **Tests:** `errors_name_the_line_and_suggest_a_name`, `errors_in_included_files_name_the_file`.
- **Compatibility:** only the text of errors changed; no script that ran before is affected.

## 2. Lists, named arguments, `true` and `false`

- **What:** `[a, b, c]` makes a list (usable in `for`), `call(name = value)` passes a named argument
  (`Value::Named` for the host), `true` / `false` are 1 / 0.
- **Why:** a scene node has many optional settings; `light("Sun", color = [1, 0.9, 0.8], intensity = 2)` can be
  read and edited, a row of 14 bare numbers cannot.
- **Tests:** `lists_named_arguments_and_booleans`.
- **Compatibility:** `[` and `name =` inside a call were syntax errors before. A script's own variable called
  `true` or `false` still wins.
- **Limit:** expressions and blocks may nest 100 levels deep; deeper ones overflowed the stack before.

## 3. Stage: scenes written node by node

- **What:** new `studio` methods `picture`, `backdrop`, `world_light`, `render_camera`, `material`, `mesh`,
  `group`, `object`, `light`, `stage_camera` (module `killer-vm/src/stage.rs`, with an example at its top). Each
  one that makes something returns its id, so it can be used as `parent =`, `mesh =` or `material =`. Rotation is
  `rotate` (degrees), `look_at` or `turn` (quaternion). Results are in `MoviePlan::stage`.
  `StageDef::to_killer()` writes a stage back as Killer text; running it gives an equal stage, bit for bit.
  `run_killer_stage()` runs text that may not `include` other files.
- **Why:** Killer-first rule: scenes, sets, lights and cameras are `.killer`, not Rust. The studio saves its
  projects in this form and starts new projects from `killer/studio/starter.killer`.
- **Tests:** module `stage::tests` (parse, write-back, 200,000 random numbers, error texts, use inside a movie script).
- **Compatibility:** only new method names. A script without `studio.play` is now accepted when it has a stage;
  before, every such script was an error.
