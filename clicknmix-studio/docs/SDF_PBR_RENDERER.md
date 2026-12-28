# K Studios SDF Ray-Marching + Cook-Torrance PBR

Reference concepts Sai shared (GLSL ray marching + PBR shader)
integrated **natively with our own code** — no external shader or
repository code copied, no Blender, no Shadertoy dependency.
Modules: `crates/killer-core/src/sdf.rs` (field + heroes),
`crates/killer-render/src/sdf.rs` (marcher + BRDF).

## What was integrated

| Concept | Native implementation |
|---|---|
| SDF scene | Sphere / ellipsoid / tapered capsule / rounded box / torus / plane primitives with per-primitive PBR material + pattern |
| Smooth union sculpting | Polynomial smooth-minimum with material blending; anatomy masses (pecs, abs, deltoids, biceps, calves, grape cluster, banana arc) melt into one surface instead of separate mesh spheres |
| Ray marching | Sphere-tracing with 0.92 seam safety factor, distance-scaled epsilon, bounding-sphere culling, row threads |
| Normals | Central-difference gradient of the composed field (seams shade as one surface) |
| Cook-Torrance PBR | GGX distribution, Smith geometry (Schlick-GGX), Schlick Fresnel, metallic F0, Lambert diffuse |
| Soft shadows | Cone-traced penumbra toward the warm key light |
| Ambient occlusion | 5-tap SDF AO along the normal |
| Reflections | One-bounce ray-marched reflection for glossy floor / metal / sunglass lenses, Fresnel-weighted |
| Subsurface | Wrap diffuse + backlight transmission for fruit skin |
| Fruit detail | Procedural patterns: melon rind bands, strawberry seed pits, banana ridges/speckle, grape bloom |
| Tone mapping | ACES filmic + sRGB encode, gentle distance fog |
| Killer API | `studio.renderer("sdf_pbr")` / `studio.renderer("mesh")`; example `examples/k_studios_sdf_pbr.killer` |

## Benchmark

`cargo run --release -p killer-cli -- --sdf-pbr [width height samples]`
renders the four smooth-union heroes (watermelon fighter,
strawberry cape hero, banana ninja, grapes sunglasses) on a
reflective studio floor, writes `output/sdf_pbr_heroes.png` +
`output/sdf_pbr_report.md`, gate on clipping/luma/primitive count.

## Honest limits

CPU sphere-tracing (no GPU in this VM) — a 960x540 2x2-sample
frame takes seconds, not real-time. Heroes are authored SDF
masses: seams are sculpted/smooth and shading is physically
based, but proportions/faces remain stylized and far from the
reference/Pixar range. One reflection bounce, procedural patterns
(not painted textures), static SDF pose in script path (animated
SDF posing next; mesh renderer keeps timeline animation).
Next: GPU port of the same field/BRDF on Sai's machine, SDF pose
animation, painted detail via triplanar pattern breakup.
