# KORE Studio

Movie-making software: one app, one project, one scene. Movie content is written in **Killer**; Rust is the
engine room (window, GPU, files, video, maths, the Killer VM).

State: milestone M1, work packages P1 (app shell, project), P2 (viewport) and P3 (timeline). Targets and results
are in `docs/M1_P1_P2.md`, `docs/M1_P1_P2_RESULTS.md`, `docs/M1_P3.md` and `docs/M1_P3_RESULTS.md`.

## Use

```
cargo run --release -p studio-app                     # the desktop app
cargo run --release -p studio-cli                     # help of the command-line version

kore-studio-cli new film
kore-studio-cli new battle --from examples/fruit_wars_battle10s.killer
kore-studio-cli movie battle --avi battle.avi --size 1280x720
kore-studio-cli import film model.glb
kore-studio-cli render film --out frames --frames 48 --orbit 360 --avi turn.avi
kore-studio-cli script film film.killer
```

In the viewport: middle or right drag turns, with Shift it pans, the wheel zooms, a click selects.
`W` `E` `R` choose move, rotate, scale; Ctrl snaps; `F` frames; `C` looks through the film camera; `1` `3` `7`
are front, side and top. The *Killer script* tab shows the scene as text and applies edits as one undo step.

## Timeline

`Space` plays, the arrow keys step one frame, `K` sets keys for the selection, `Del` deletes chosen keys. With
*Auto-key* on, every change of an object, light, camera or material becomes a key at the playhead. *Keys* shows the
keys of the current shot (of the selection, or all): drag a diamond to retime it, double-click a line to add one.
*Curves* edits the values and bezier handles of one track. The shot strip selects shots; drag an edge to change the
length; the *Shot* menu has name, camera, dissolve and order. Ctrl + wheel zooms, Shift + wheel moves.

The same in Killer (the *Killer script* tab, or a `.killer` file):

```
clip "Hop" {
  duration 1.2
  track position of 3 {
    key 0, [0, 0, 0], ease_out
    key 0.6, [0, 1, 0], bezier(0.4, 0, 0.8, 1)
    key 1.2, [0, 0, 0]
  }
}
shot "Hello" {
  duration 4
  camera 7
  play "Hop", loop
}
movie {
  shot "Hello"
}
```

Sets, character bodies, clips and effects are files in `killer/`; see `docs/KILLER_LANGUAGE_CHANGES.md`, number 6.

## World and physics

The *World* tab makes ground from a recipe, sets the sky, scatters or places props and gives bodies to the selection.
*Break* turns a cube (stretched to a wall) into pieces. *Run* simulates once and writes the movement as keys, so playing,
scrubbing and rendering never simulate. In Killer:

```
world {
  terrain "Valley" { from "meadow"  seed 7  hill [0, -20], radius = 25, height = 9 }
  sky "sunset"
  scatter "Trees" { prop "tree"  density 0.01  avoid [0, 0, 12] }
  weather "rain"
}
body ball { bounce 0.3  velocity [0, 0, 4] }
simulate "Fall" { duration 6 }
shot "One" { duration 6  play "Fall" }
```

`examples/rolling_fruit.killer` is a whole film of it; `kore-studio-cli world film.killer` shows what it consists of.
Results are in `docs/P5_world_RESULTS.md`.

## Crates

| Crate | Job |
|---|---|
| `killer-core`, `killer-vm` | the Killer language and its kernels (imported, see `docs/PROVENANCE.md`; changes in `docs/KILLER_LANGUAGE_CHANGES.md`) |
| `studio-core` | scene graph, assets, undoable commands, animation, camera, picking and gizmo maths |
| `studio-killer` | projects to and from Killer text; the starter scene; film frames with simulated effects |
| `studio-world` | terrain, sky, props, scatter, weather from the world recipe; physics baked into keys |
| `studio-physics` | rigid bodies, joints, terrain contacts, breaking boxes; deterministic |
| `studio-project` | project files, atomic saves, autosave; `ProjectStore` is the seam for the KORE engine |
| `studio-import` | OBJ, glTF, Killer scenes |
| `studio-render` | wgpu renderer, the same for viewport and final frames |
| `studio-app` | desktop app `kore-studio` |
| `studio-cli` | command line `kore-studio-cli`, AVI writer, benchmarks |

## Checks

```
S="-p studio-core -p studio-killer -p studio-project -p studio-import -p studio-render -p studio-app -p studio-cli -p studio-world -p studio-physics"
cargo test --workspace
cargo clippy $S --all-targets --no-deps -- -D warnings
cargo fmt $S --check
```

The `killer-*` crates keep their original formatting so that changes can be cherry-picked back.
Renderer tests need a graphics adapter.
