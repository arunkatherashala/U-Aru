# P5 world and physics: results

Measured 2026-12-27, release build, 8 cores, Intel Arc 140V (integrated), Vulkan. Other builds ran on the machine
nearly all the time, so times are given with the load. Targets are in `P5_world.md`.

| Id | Result | Measured |
|---|---|---|
| W1 | pass | 4 processes: the same digest of all ground triangles; another seed differs |
| W2 | pass | borders bit-identical; no gap deeper than the skirts; normals at most 0.03 degrees off; 131,072 triangles, each in one layer |
| W3 | pass, with a limit | brightness 2.12, 1.29, 0.33 (day, sunset, night); sun within 0.1 degree for day, morning, sunset and overcast. At night the sun is below the ground, so the light is a moon in another direction |
| W4 | pass | every rule holds; 2,560 pieces of 2,560 asked for |
| W5 | pass | 4 processes: the same digest of all keys of 81 bodies |
| W6 | pass | fall 0.1 %, sliding 0.1 %, rolling 0.1 %, bounce 2 % off the formulas; energy rises by 0.004 % at most |
| W7 | pass | deepest overlap 0.9 mm after 10 s, 3.7 mm at worst in the last 5 s; nothing fell through |
| W8 | pass | 50 boxes, sleep switched off: lean 0.011 degrees, 2.0 mm sideways, overlap 0.4 mm, 5.7 mm/s |
| W9 | pass | chain gap 3.1 mm; hinge 0.06 degrees; pendulum period 0.05 % off |
| W10 | pass | 0.50 mm and 0.04 degrees at most, with 142 of 484 keys |
| W11 | pass | pieces fill the box; the broken wall moves 4.5 mm in 2 s when awake, 0 when it rests until hit |
| W12 | terrain pass; bodies: 2 of 4 runs pass | 1,050,625 points in 0.15 s (0.23 s under full load). 1,000 bodies, median / p95 in ms with the processor load just before: 4.2 / 8.2 (76 %), 6.5 / 9.6 (95 %), 8.0 / 22.4 (84 %), 8.1 / 19.7 (100 %). The last two miss the target. Other programs were building all the time; it was never measured on an idle machine |
| W13 | pass | 200 worlds byte-stable; 21 mistakes with their line; text cut at every place |
| W14 | pass | 200 sequences of 60 edits, 4,929 of them edits of worlds; the film's project file is byte-stable (1.0 MB, nearly all of it keys) |
| W15 | pass | 4 processes: the same 300 hashes; 0.07 to 0.08 s per frame |
| W16 | pass | median 0.5 ms, p95 0.8 ms. First measured as a MISS (19.8 ms) |
| W17 | pass | 2 window tests, 7 edits each one undo step; 3 launches of 6 to 9 s without panic. Window frames: median 17 to 23 ms, 32 to 42 ms with all cores taken by other programs |
| W18 | pass | 218 tests pass, 4 ignored (3 of them measure time); the 178 old ones and the 6 examples unchanged; clippy and fmt clean for all `studio-*` crates |

## Found on the way

- Crossing edges of long pieces were missed; pieces stuck up to 38 cm deep in each other. Fixed, with a test of 30 walls.
- A contact between two resting bodies divided by zero, and tests that compare with NaN passed. Every test step now
  checks that all bodies are at a usable place.
- 32-bit positions shook high stacks (4 micrometres are a real force in a stiff contact). Positions are 64-bit now.
- Clips, shots and the movie of a scene script without `studio.play` were dropped by the importer. They are kept now.

## Killer and Rust

| Lines | Before | Now |
|---|---|---|
| `.killer` | 2,900 | 3,211 |
| Rust in all crates (tests not counted) | 16,875 | about 22,700 |

Content in Killer: 9 props (house generator included), 4 terrains, sky colours, 5 skies, 3 kinds of weather, the film.

## Files shared with other work

`studio-render`: `atmosphere.wgsl` is new and separate (sky with sun and stars, haze). `shader.wgsl` calls it in two
places, `pipelines.rs` joins the two texts, `renderer.rs` fills four spare numbers of `Globals`; its layout is unchanged.
A project without a world draws the same picture as before. `studio-core`: `Project::world`, `Command::SetWorld`,
`RenderSettings::atmosphere`, `Primitive::Piece`. `studio-app`: one tab, one option (`--world`).

## Not done

- Weather is drawn as one mesh of strips, a stand-in: the particle renderer should take `studio_world::weather::pieces`.
- Borders between ground layers follow the triangles; there are no textures and no soft blending. Water is a flat, solid
  surface: not see-through, no waves, nothing floats.
- No sun over time, no clouds. Scattered props have no colliders; placed ones collide as a box.
- Walls are broken beforehand, not at the moment of impact. Hinges have no limits or motors.
- Boxes meet terrain with their corners only: a sharp peak can poke through a large face.
- Level of detail follows the film camera, also in the free view. A placed prop is moved by numbers, not with the gizmo.
- The same bits are proven on one machine only, not between different processors.
