# K Studios — Cinematic Pipeline Step

Original Fruit Wars only (no Marvel assets/characters). Run:
`clicknmix-studio --cinematic-motion [out_dir]` (8 frames, 640×360).
Sheet: `output/cinematic_motion_sheet.png`,
before/after: `output/cinematic_motion_before_after.png`,
report: `output/cinematic_motion/cinematic_report.md`.

## Implemented (`crates/killer-core/src/cinematic.rs`)
- **ECS debris + particles (SoA)**: one column per component
  (pos/vel/rot/angvel/scale/kind/life/alive), burst spawn
  (debris/sparks/dust), gravity+drag per kind, ground bounce,
  spatial-hash debris separation, merged-mesh render nodes.
  Measured: 4000 entities, ~0.63 ms/step CPU.
- **Voronoi fracture**: exact convex cells — box clipped by every
  seed bisector half-space with cap faces; volume conserved
  (ratio 1.0000, 24 chunks in validation). Pillar explodes in the
  motion scene, chunks tumble and fall.
- **Corrective blendshapes**: pose-space RBF interpolation of
  sculpted deltas + muscle-bulge corrective generator (radial,
  gaussian along bone axis). Max delta 0.057 at flex pose.
- **SSS**: dipole-style per-channel transmittance + wrap diffuse +
  backlight term (red transmits most, as skin/fruit should).
- **SSR**: screen-space depth march with edge-fade confidence;
  validated on synthetic depth (hit + off-screen miss).
- **Path-trace approximation**: triangle BVH (median split),
  shadow ray + cosine-hemisphere one-bounce GI, variance reported
  (radiance 0.814, variance 0.0227 at 64 samples).
- **Volumetrics**: voxel density grid, trilinear sample,
  raymarch extinction + Henyey-Greenstein single scatter
  (transmittance 0.055 through the puff). Grid density drives the
  alpha puffs in the motion frames.
- **Deep compositing**: depth-sorted premultiplied accumulation;
  smoke half-hides the hero, order-independent (tested).

## Motion validation
8 frames, Benchmark02 CINEMATIC + fractured pillar + ECS burst +
volumetric puffs + reflective arena disc, camera dolly 24→29mm.
First render defect: pillar/debris cut off at right edge, sparks
spread across sky, puffs too opaque, disc too dark. Fixed by
moving the explosion downstage, lowering burst power, puff alpha
and disc alpha, then re-rendered and visually checked. Luma
0.316→0.347, clip ≤0.15%.

## Honest limits
CPU approximations, stylized prototype — not photorealistic, not
Hollywood. No GPU in this VM (ECS renders merged meshes, no
instanced draw), fracture chunks rigid (no FEM flesh/destruction
solver), corrector is RBF (no mocap), SSS is wrap+transmittance
(no true dipole diffusion in rasterizer), SSR/PT validated
numerically while the rasterizer uses env reflection, volumetrics
are voxel raymarch driving alpha puffs (no in-rasterizer volume),
deep composite numeric only. Next: GPU instancing + in-renderer
SSR/PT when a GPU device is available.
