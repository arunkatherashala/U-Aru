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
