# P5 world and physics: pre-registered acceptance tests

Written and committed BEFORE the code. Targets are not changed afterwards; a missed target is reported as missed.
Numbers are measured with a release build on the development machine, on the default GPU adapter unless stated.

## Decisions

- **Physics:** the inherited `killer-core/physics.rs` is not extended. Its boxes never turn in a collision (axis-aligned
  bounds), boxes do not collide with boxes by their faces, and it has no convex shapes, hinges, terrain or moved bodies.
  It stays unchanged, because old films (debris, capes) depend on its exact numbers. `studio-physics` is a new small core.
- **Recipes, not results:** a project keeps the recipe of its world (terrain, sky, scatter, weather, bodies) as Killer
  text. Triangles are made again from the recipe when shown.
- **Bake:** a simulation writes ordinary keys into an ordinary clip. Playback, scrubbing and rendering never simulate.

## Tests

| Id | Test | Pass condition |
|---|---|---|
| W1 | Terrain determinism | the same recipe gives the same mesh hash in 4 separate processes; another seed gives another hash |
| W2 | Terrain geometry | neighbouring chunks of equal detail share bit-identical edge vertices; chunks of different detail leave no hole (skirts reach below the lowest edge difference); all normals have length 1 (1e-3) and are within 5 degrees of the true slope of the height function's grid; every triangle is in exactly one material layer; rock only where the slope rule allows it, sand only below its height limit |
| W3 | Sky | day, sunset and night presets give a brighter day than sunset than night; the sun light of the scene points along the sky's sun direction (<= 0.1 degree); fog is 0 at its start and grows with distance |
| W4 | Scatter | same seed, same places; every instance obeys slope, height, exclusion and minimum distance; with no limits the count is within 10 % of density x area |
| W5 | Physics determinism | the demo baked by 4 separate processes gives bit-identical tracks |
| W6 | Physics against formulas | free fall error <= 1 % after 2 s; sliding distance v^2/(2 mu g) within 5 %; a sphere rolling down 20 degrees accelerates with 5/7 g sin(a) within 5 %; bounce height e^2 h within 10 %; 100 bodies without friction and with restitution 0: total energy never rises by more than 1 % of its start value |
| W7 | Penetration | 200 mixed bodies (box, sphere, capsule, convex; 0.3 to 1 m) dropped on terrain: after 10 s none has fallen through, deepest overlap <= 2 cm |
| W8 | Stack | one column of 50 boxes of 1 m, 10 s: every box leans <= 1 degree, the top moves sideways <= 5 cm, deepest overlap <= 2 cm, speeds at the end <= 1 cm/s |
| W9 | Constraints | a chain of 10 bodies on ball joints swings 10 s: gap at any joint <= 1 cm; a hinge keeps its axis within 1 degree; pendulum period within 2 % of the formula |
| W10 | Bake | at every film frame the baked clip is within 1 mm and 0.1 degree of the simulation; poses asked in random order equal those asked in order |
| W11 | Fracture | the pieces of a wall fill it (volume within 0.1 %), each is closed and convex; an untouched broken wall stands 2 s (every piece moves <= 1 cm) |
| W12 | Speed | terrain with 1,000,000 vertices: built in <= 1.0 s (median of 5); 1,000 mixed bodies in contact: one step of 1/120 s takes <= 8 ms median, <= 16 ms p95 |
| W13 | Killer text | 200 random worlds with bodies: text -> model -> text byte-identical and model equal; mistakes name their line and suggest names; text cut at every place does not panic |
| W14 | Undo/redo | 200 random sequences of 60 edits, world, body and placement edits included: undo all gives the initial project, redo all the final one; saving and loading gives the same bytes |
| W15 | Demo | `examples/rolling_fruit.killer` (10 s, 300 frames, 1280x720: fruit rolls down a hill, a wall falls) rendered by 4 processes: the same 300 hashes; <= 0.35 s per frame |
| W16 | Playback cost | posed frame of the demo with its world, 300 successive frames after the first: median <= 16.7 ms |
| W17 | App | headless window tests of the world panel (terrain, sky, scatter, placed prop, body, bake; each one undo step); 3 launches >= 5 s without panic; screenshots in `docs/screens/` |
| W18 | Quality gate | the existing tests pass, the 6 old examples keep their digests; clippy `-D warnings` and fmt clean for `studio-*` |

Out of scope: soft bodies, fluids, floating in water, caves and overhangs, textures, sculpting terrain by hand,
breaking at the moment of impact (a wall is broken into pieces beforehand; the pieces stand until hit).
