# M1 / P1 + P2: results

Measured 2026-12-27, release build, Intel Arc 140V (integrated), Vulkan. Targets are in `M1_P1_P2.md`.

| Id | Result | Measured |
|---|---|---|
| A1 | pass | 132 tests pass, 1 ignored (helper process of A5); clippy and fmt clean for all `studio-*` crates |
| A2 | pass | empty, sample, battle and 200 random projects byte-identical |
| A3 | pass | every truncation; every byte with 3 changes (bit 0, bit 7, all bits). The CRC-32 catches any single-byte change |
| A4 | pass | 300 sequences of 60 commands |
| A5 | pass | 20 kills, 0 unreadable files |
| A6 | pass | 100k triangles: load 14.5 ms, save 20.6 ms. Battle project (2.4 MB): load 16.8 ms (medians) |
| A7 | pass | only `.kore` files; the log is plain text |
| B1 | pass | equal PNG SHA-256 from two processes (640x360, 3 frames) |
| B2 | pass | first run median 2.5 ms, p95 4.3 ms; second run median 6.8 ms, p95 7.6 ms (the GPU clock varies) |
| B3 | pass | counts equal at 4 times; import p95 85 ms |
| B4 | pass | OBJ, glTF, GLB fixtures |
| B5 | pass | 0.03 to 0.06 ms median; 40 rays checked against brute force |
| B6 | pass | maths, plus a simulated mouse drag in the real window layout |
| B7 | pass | shadow, highlight, extreme materials |
| B8 | pass | 12-frame test video. The 10 s battle film (300 frames, 1280x720, 53 MB) was written at 0.45 s per frame, PNG included. Not opened in a media player: none was used on this machine |
| B9 | pass | 4 launches of 6 to 7 s, median window frame 16.7 ms (screen refresh), screenshots in `screens/` |
| K1 | pass | all 6 examples unchanged |
| K2 | pass | 3 changes, 3 commits |

Decided after the tests were registered: the owner's Killer-first rule. It changed the project file from an
all-binary layout to Killer text plus mesh data. No target was changed.

## Killer and Rust

Content that loads from `.killer`: the scene of a new project, every saved project (scene graph, materials, lights,
cameras, film settings), movies, characters and sets that are imported.

Content still in Rust, all inherited with `killer-core`: backdrops and the dark castle set (`scene.rs`), the shared
character body and clip library (`framework.rs`, `animation.rs`), effect presets (`vfx.rs`). Moving these to Killer
needs procedural mesh and clip syntax. In `studio-import/src/killer.rs`: cape size and anchor and the hand-held
camera amount, copied from the original program's frame loop. In `studio-app`: start values for Add > Cube, Lamp etc.

## Not done

- Timeline is a placeholder; imported movies become the pose at one moment (`play` in the command line does
  show movement, by importing every frame again).
- Not imported from Killer: camera path, rigs and clips as editable data, captions, compositor, depth of field, posters.
- glTF: no textures, skins, animations, morph targets, strips, transparency.
- The real KORE engine is not connected: `ProjectStore` is the seam, `// TODO(kore)` marks the place.
- One shadow light (a sun), at most 8 lights, no frustum culling.
- The picture is not pixel-identical to the original CPU renderer: no added contrast, a different ambient term, and
  backdrop colours are shown as authored.
- Two windows on one project are not locked against each other.
