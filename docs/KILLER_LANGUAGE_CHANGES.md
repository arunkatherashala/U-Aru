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
