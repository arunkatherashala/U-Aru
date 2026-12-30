# Mesh Finish Pass — `hero.finish(amount)`

The gap vs other engines was never missing systems; it was finish.
Procedural meshes read faceted/lumpy because raw vertices keep
noise and fully-smoothed normals blur creases.

One reusable pass for every character, authored in Killer:

```killer
let parts = hero.finish(0.65)        // amount 0..1
let parts = hero.finish(0.65, 55)    // + crease angle degrees
```

Call after all parts/costume are authored, before poster/play.
Returns parts finished.

## What it does (Rust mechanism, `Mesh::finish`)

1. Weld seams (tolerance from mesh size).
2. Taubin lambda/mu smoothing — volume preserving, no shrink
   like plain Laplacian. Boundary vertices move at 1/4 weight so
   open rims (cape/leaf/gi hem) do not curl inward.
3. Crease-aware normals — faces meeting sharper than the crease
   angle keep a hard edge (armor/gi/sunglasses stay crisp) while
   curved skin shades smooth.

## Guards (identity protection)

- Micro parts (eyes/teeth/pupils, diag < 0.09) skipped.
- Thin/spiky parts (smallest axis < 0.32 × largest) skipped.
- Leaf/crown/spike/hair/tail named parts skipped — authored
  silhouettes, not noise.
- Skinned meshes skipped (finish before skinning).

## Proof

- `examples/finish_before_demo.killer` / `examples/finish_demo.killer`
  (pineapple + mango + banana, before/after posters; posters are
  deferred, so before needs its own run).
- Tests: `mesh_finish_smooths_noise_keeps_volume_and_creases`,
  `hero_finish_api_runs_mesh_finish_pass`.

Honest limit: meshes were already smooth, so the visual jump on
current heroes is subtle (cleaner limbs/edges). The pass matters
most for SDF/sculpt/clay meshes and future warriors. Next levers:
editor UI viewport, GPU path, animation contact depth.
