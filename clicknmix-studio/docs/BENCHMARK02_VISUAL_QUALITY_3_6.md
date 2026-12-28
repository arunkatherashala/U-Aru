# K Studios VQ3.6 — Fruit Surface Fix

Baseline: `output/baseline_vq36_fruit_before/` (identical cameras).
After: `output/benchmark02_*.png`, sheet
`output/benchmark_vq36_fruit_before_after.png`.

## Root causes of the plastic look
- Apple speckle used equal RGB multipliers; a red apple's green/blue
  albedo is tiny, so speckles were invisible — flat red plastic.
- Coarse noise variation (0.20–0.30) made mottled blotches instead
  of fine skin detail.
- Micro-normal gradient was too weak to catch light.
- Clearcoat lobe was fixed at alpha 0.14 (hard plastic glint);
  white fresnel rim + env sheen read as plastic edges.
- SSS was backlit-transmission only; terminator stayed hard.

## Fixes
- Apple: cream lenticel dot grid (strong g/b multipliers), blush
  streaks, micro pores. Dragon: domed scale cells, dark seams with
  subtle green scale-tip tint, per-cell tone. Melon: wavy stripes
  over pale rind + raised netting lines. Orange pores softened.
- Presets (apple/dragon/melon): subsurface 0.52–0.62, detail
  0.88–0.95, variation down to 0.12–0.18, normal strength up.
- Renderer: ultra-micro noise scale, roughness from pattern height
  + micro grain, micro-normal from analytic pattern-height gradient
  (capped), SSS terminator tint toward subsurface color, stronger
  transmission, waxy clearcoat lobe widened by roughness, rim tinted
  by subsurface color, reduced env sheen on fruit.
- Identity, geometry, proportions, colors, animation unchanged.

## Measured (identical Benchmark02 cameras, 960x540)
| Shot | Clip before | Clip after | Luma before | Luma after |
|---|---|---|---|---|
| CINEMATIC wide | 0.00% | 0.00% | 0.292 | 0.290 |
| CINEMATIC medium | 0.44% | 0.43% | 0.331 | 0.332 |
| CINEMATIC close | 2.40% | 2.30% | 0.360 | 0.363 |
| STYLIZED wide | 0.16% | 0.16% | 0.294 | 0.291 |

Tests: 165 -> 167 pass (cargo test --release).
Visual check: lenticels visible on apple, dragon scales domed with
seams, melon stripes + netting readable in wide and close shots.

## Honest limits
Still a stylized CPU prototype — not photorealistic. Patterns are
procedural UV-space (no painted textures / true displacement), SSS
is wrap + terminator tint + transmission approximation (no thickness
map), lenticel/net grids are regular, no GPU in this VM. Next:
VQ3.7 eyes/face, then castle, lighting/VFX.
