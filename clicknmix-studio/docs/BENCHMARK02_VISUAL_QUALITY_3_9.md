# K Studios VQ3.9 — Motion Validation & Temporal Stabilization

Validation with moves (Sai's ask): stills hide temporal defects, so
VQ3.9 renders a 12-frame animated sequence on the fixed Benchmark02
CINEMATIC scene — camera dolly/orbit (24→30mm), character bob/yaw
(hair/cape follow), VFX particle drift, rain fall — and measures
flicker/pop, purple-cast drift, clipping and luma stability across
frames. Run: `clicknmix-studio --vq39-motion [out_dir]`
(640×360). Sheets: `output/vq39_motion_{before,after}_sheet.png`,
`output/benchmark_vq39_motion_before_after.png` (frames 0/6/11).

## Biggest issues seen in motion (before)
1. **Opaque VFX** — particles/rings/rain were solid geometry with
   depth write, occluding faces as hard dots/dashes that pop
   frame-to-frame. No transparency existed in the renderer.
2. **Purple cast** — blue key light + violet rim + blue env/fog +
   blue-gray materials stacked; mean B 98 vs G 74, lavender ground.
3. **Aliasing shimmer** — benchmark rendered at supersample 1; thin
   hair ribbons, rings and rain dashes crawled under camera move.
   Ultra-micro procedural detail also shimmered at distance.
4. **Bloom/DOF popping** — hard bloom threshold and hard DOF onset
   switched on/off as highlights/depth edges crossed them.
5. Hair read as a black straw cage over AppleKing's face.

## Fixes
- **Transparency**: `Material.alpha` (default 1). Renderer splits
  opaque (front-to-back, early-z) and transparent (back-to-front,
  depth-tested, no depth write, blended, no shadow cast). VFX
  alpha 0.55, rain 0.35 (thinner/shorter streaks), hair 0.85
  (thinner ribbons), magic ring 0.62, void orbs 0.72.
- **Purple cast**: key/rim lights, env, fog, sky and ground/stone/
  roof albedos neutralized toward slate (night identity kept);
  saturation 1.04 → 1.0.
- **Temporal AA**: Benchmark02 + motion render at supersample 2.
- **Distance detail fade**: micro-detail fades beyond ~7 units
  (full on faces, calm on castle/ground) to stop shimmer.
- **Soft-knee bloom** (smoothstep knee, strength 0.30 → 0.24) and
  **smooth DOF ramp**.

## Measured (identical 12-frame motion)
| Metric | Before | After |
|---|---|---|
| Purple index mean (std) | 27.9 (2.06) | **19.6 (1.43)** |
| Mean R/G/B frame 0 | 79.5/74.2/98.1 | 82.7/78.7/93.1 |
| Consecutive-frame MAD mean | 34.76 | **30.55** |
| Pop pixels (>24) mean | 35.81% | 35.61% |
| Luma mean (std) | 0.319 (0.0079) | 0.329 (0.0066) |
| Clip frame 11 | 0.22% | 0.20% |

MAD/pop are dominated by the deliberate large camera move between
the 12 sampled frames, so they are stability proxies, not flicker
proof; the visual sheet is the primary evidence (faces readable
through translucent VFX, rain subtle, ground slate not lavender).
Benchmark02 stills after: wide clip 0.00%, medium 0.34%, close
2.47% (VQ3.8: 0.00/0.45/2.63), gate PASS.
Tests: 172 pass (new transparency blend regression test).

## Honest limits
Still a stylized CPU prototype — not photorealistic, not Hollywood.
Transparency is per-triangle sorted alpha (no refraction, no
soft particles, intersecting transparencies can sort wrong);
supersample 2 costs ~4× render time (Benchmark02 ~18s CPU);
hair is still ribbon strands, clouds still disc silhouettes,
fog is depth haze not volumetrics, no GPU in this VM.
Next: VQ4.0 production benchmark.
