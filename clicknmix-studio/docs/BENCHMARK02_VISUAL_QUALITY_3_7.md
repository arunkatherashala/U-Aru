# K Studios VQ3.7 — Character Detail Upgrade

Baseline: `output/baseline_vq37_before/` (identical Benchmark02 cameras).
After: `output/benchmark02_cinematic_{wide,medium,close}.png`,
sheet `output/benchmark_vq37_before_after.png` (left before, right after;
close / medium / wide).

## Root causes seen in close-up
- Iris rays were emissive dots (confetti on the eye); cornea +
  catchlights were white balls; brows were thick floating black bars.
- Teeth were one white block; tongue/lips oversized; cheeks were
  floating pink discs; no nose.
- Hands had 3 stub fingers, no thumb/knuckles; elbow/knee/ankle
  joints had gaps; boots had no toe/heel detail.

## Fixes (identity, proportions, colors, rig, materials preserved)
- Eyes: 12 thin dark radial iris fibres, pupil rim + collarette ring,
  smaller/deeper pupil, small cornea reflection patch, smaller
  catchlights, thinner socket/limbal rings, thinner lids, lower
  waterline.
- Brows: thinner warm-brown brow + tapered tail, closer to lid.
- Face: segmented off-white teeth with gaps, smaller deeper tongue
  with groove, thinner lips, mouth-corner dimples, subtle nose
  bridge + nostrils, flatter embedded cheek blush.
- Body: elbow/knee/ankle joint spheres, calf, wrist cuffs, knuckle
  row, 4 fingers + thumb, armor toe caps with trim toe grooves, heel.
  Contact shadows already in CINEMATIC profile (0.85) unchanged.

## Measured (identical cameras, 960x540)
| Shot | Clip before | Clip after | Luma before | Luma after |
|---|---|---|---|---|
| CINEMATIC wide | 0.00% | 0.00% | 0.290 | 0.291 |
| CINEMATIC medium | 0.43% | 0.48% | 0.332 | 0.332 |
| CINEMATIC close | 2.30% | 2.69% | 0.363 | 0.370 |
| STYLIZED wide | 0.16% | 0.16% | 0.291 | 0.292 |

Faces 363,094 -> 435,286 (detail parts). Degenerate/UV errors 0/0.
Tests: 167 -> 168 pass (cargo test --release).
Visual check: close-up iris fibres, segmented teeth, brown tapered
brows readable; medium shot fingers/thumb and toe caps visible;
wide shot identity/staging unchanged.

## Honest limits
Still a stylized CPU prototype — not photorealistic. Characters are
framework-procedural (not sculpted), no transparency (cornea is a
reflection patch), facial blendshapes exist in facial.rs but framework
face is static geometry, hair strands still straw-like in close-up,
VFX particles still compete with faces, close-up clipping rose
slightly (2.30% -> 2.69%, teeth/eye highlights). Next: VQ3.8 castle/
environment, VQ3.9 lighting/VFX.
