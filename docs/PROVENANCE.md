# Provenance of imported code and assets

Source: the owner's own private repository `U-Aru`, folder `clicknmix-studio/`,
commit `afc81ae4a7144331b7b5eebca9a46ba863f85a26` (2026-12-27). Workspace licence there: MIT.

| Here | From | Changes at import |
|---|---|---|
| `crates/killer-core` | `crates/killer-core` | personal name removed from comments; no code change |
| `crates/killer-vm` | `crates/killer-vm` | personal name removed from comments; no code change |
| `examples/*.killer` | `examples/` | none |
| `killer/characters`, `killer/animations` | `killer/` | none |
| `crates/studio-render/src/shader.wgsl` (GGX, wrap diffuse, procedural detail, tone curve) | `crates/killer-render/src/lib.rs` (software renderer) | ported from CPU Rust to WGSL; not pixel-identical |

Paths are kept the same as in the source so later language commits can be cherry-picked back.
Later language/VM changes are listed in `KILLER_LANGUAGE_CHANGES.md`.

Not imported: `killer-render` (CPU rasteriser), `killer-cli`, benchmark reports, notes.
All other code is new in this repository. Third-party crates come from crates.io (see `Cargo.lock`).
