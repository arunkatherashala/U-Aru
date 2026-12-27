# KORE Studio

Movie-making software: one app, one project, one scene. Movie content is written in **Killer**; Rust is the
engine room (window, GPU, files, video, maths, the Killer VM).

State: milestone M1, work packages P1 (app shell, project) and P2 (viewport). Targets and results are in
`docs/M1_P1_P2.md` and `docs/M1_P1_P2_RESULTS.md`.

## Use

```
cargo run --release -p studio-app                     # the desktop app
cargo run --release -p studio-cli                     # help of the command-line version

kore-studio-cli new film
kore-studio-cli new battle --from examples/fruit_wars_battle10s.killer --at 3.3
kore-studio-cli import film model.glb
kore-studio-cli render film --out frames --frames 48 --orbit 360 --avi turn.avi
kore-studio-cli play examples/fruit_wars_battle10s.killer --out frames --avi battle.avi
kore-studio-cli script film film.killer
```

In the viewport: middle or right drag turns, with Shift it pans, the wheel zooms, a click selects.
`W` `E` `R` choose move, rotate, scale; Ctrl snaps; `F` frames; `C` looks through the film camera; `1` `3` `7`
are front, side and top. The *Killer script* tab shows the scene as text and applies edits as one undo step.

## Crates

| Crate | Job |
|---|---|
| `killer-core`, `killer-vm` | the Killer language and its kernels (imported, see `docs/PROVENANCE.md`; changes in `docs/KILLER_LANGUAGE_CHANGES.md`) |
| `studio-core` | scene graph, assets, undoable commands, camera, picking and gizmo maths |
| `studio-killer` | projects to and from Killer text; the starter scene |
| `studio-project` | project files, atomic saves, autosave; `ProjectStore` is the seam for the KORE engine |
| `studio-import` | OBJ, glTF, Killer scenes |
| `studio-render` | wgpu renderer, the same for viewport and final frames |
| `studio-app` | desktop app `kore-studio` |
| `studio-cli` | command line `kore-studio-cli`, AVI writer, benchmarks |

## Checks

```
S="-p studio-core -p studio-killer -p studio-project -p studio-import -p studio-render -p studio-app -p studio-cli"
cargo test --workspace
cargo clippy $S --all-targets --no-deps -- -D warnings
cargo fmt $S --check
```

The `killer-*` crates keep their original formatting so that changes can be cherry-picked back.
Renderer tests need a graphics adapter.
