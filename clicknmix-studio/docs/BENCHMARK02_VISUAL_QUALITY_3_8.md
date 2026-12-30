# K Studios VQ3.8 — Environment Detail Upgrade

Baseline: `output/baseline_vq38_before/` (identical Benchmark02 cameras).
After: `output/benchmark02_cinematic_{wide,medium,close}.png`,
sheet `output/benchmark_vq38_before_after.png` (left before, right
after; castle crop / arena crop / wide / medium).

## Root causes seen in VQ3.7 render
- Purple wash everywhere: saturated roof/stone/sky/env/rim-light
  stacked; castle read as one muddy violet mass.
- Windows were flat yellow rectangles (stickers), no mullions/arch.
- Roofs smooth purple cones; tile pattern had rows only, no columns.
- Stone pattern low block-tone contrast; masonry invisible at wide.
- Arena platform edge undefined; ground flat lavender; background
  black sky + black-disc clouds, weak fog depth separation.

## Fixes (layout, cameras, characters preserved)
- Lighting/color: roof/stone/ground/platform desaturated toward
  slate, sky/env/volumetric desaturated, violet rim light softened
  (0.62->0.50), fog density 0.42->0.58 for atmospheric depth.
- Castle: window mullion crosses + stone arches + tower mullions,
  tower crenellations (merlons), crimson banners with gold trim,
  keep string courses, gate door planks.
- Materials (renderer): stone blocks wider per-block tone + warm/cool
  hue shift + stronger mortar; roof tiles gain vertical tile
  columns, per-tile tone, stronger lip shadow.
- Arena: outer step ring, 28 perimeter trim stones, stone path
  from arena to castle gate. Contact shadows unchanged (CINEMATIC).
- Background: far fog-tinted mountain ridge behind castle, 6 dark
  pine silhouettes flanking arena, clouds lifted with slight glow
  (no longer pure black discs).

## Measured (identical cameras, 960x540)
| Shot | Clip before | Clip after | Luma before | Luma after |
|---|---|---|---|---|
| CINEMATIC wide | 0.00% | 0.00% | 0.291 | 0.302 |
| CINEMATIC medium | 0.48% | 0.45% | 0.332 | 0.340 |
| CINEMATIC close | 2.69% | 2.63% | 0.370 | 0.369 |
| STYLIZED wide | 0.16% | 0.20% | 0.292 | 0.304 |

Degenerate/UV errors 0/0. Gate PASS.
Tests: 168 -> 169 pass (cargo test --release).
Visual check: medium shot window mullions/arches clearly readable,
banners/merlons visible in wide, trim-stone arena border + pines +
ridge give depth, purple wash reduced (stone reads slate-gray).

## Honest limits
Still a stylized CPU prototype — not photorealistic. Castle geometry
is procedural boxes/cylinders/cones (no sculpted displacement),
roof tile detail still subtle at wide distance, clouds still disc-
like silhouettes, fog is depth-fog haze (not true volumetrics),
ground texture still flat away from arena. Next: VQ3.9 cinematic
lighting/VFX, VQ4.0 production benchmark.
