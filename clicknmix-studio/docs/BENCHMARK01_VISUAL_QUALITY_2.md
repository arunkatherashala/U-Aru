# K Studios Benchmark 01 — Visual Quality 2.0

Same fixed scene (2 heroes, 1 villain, castle, 6 VFX, 3 cameras),
960x540 CPU render, before/after compared. No engine rewrite.

## Root causes found (diagnostics first)
1. **White clipping (6.03% of pixels):** unbounded GGX specular peaks
   at grazing angles + clearcoat 2.2x + rim light + emissive at full
   strength + bloom 0.55/glare 0.35/saturation 1.12 in the benchmark
   comp. Castle roofs and magic rings blew to featureless white.
2. **Horizontal streak artifacts:** anamorphic glare (threshold 0.80)
   streaking from every bright roof/rain pixel.
3. **Fragmented ground pattern:** two causes — (a) emissive geometry
   (VFX particles/rings, rain streaks, glowing windows) cast shadows;
   (b) terrain flat centre was exactly coplanar (y=0) with the castle
   ground disc -> z-fighting checker, proven by the albedo pass
   showing the same pattern unlit.
4. **Blocky shadows:** shadow map fitted the whole city/terrain
   (extent 40 -> ~8cm texels), rounded 3x3 PCF taps, fixed bias.
5. **Plastic fruit skin:** shiny preset roughness 0.30/clearcoat 0.9;
   apple skin subsurface only 0.12; no roughness micro-variation.
6. **Weak composition:** Wide camera too far/high; city and crowd
   competed in the foreground.

## Fixes
- ACES exposure control (`renderer.exposure`, benchmark 0.88) with
  highlight roll-off; saturation/contrast boosts reduced.
- Specular/coat energy clamp; clearcoat lobe widened (alpha 0.14,
  strength 0.9); rim light reduced.
- Emissive separated from surface brightness (0.55x; VFX glow
  0.95->0.62) and emissive materials no longer cast shadows.
- Shadow map focused (extent <= 17), texel/slope-scaled normal+depth
  bias, fractional 4x4 PCF. Terrain offset y=-0.08 (no coplanar fight).
- Fruit-skin presets: roughness up, clearcoat down, subsurface up
  (apple 0.12->0.38); per-pixel roughness micro-variation; SSS wrap
  0.55->0.85.
- Bloom threshold control (0.78), bloom 0.32, glare 0.07 with 0.88
  threshold; depth fog for fg/bg separation.
- Camera reframed closer/lower (z 12.6->10.3), DOF aperture 0.55
  focused on heroes; city/crowd pushed to background.
- Diagnostic passes: beauty/albedo/normal/depth/shadow/emission
  (`output/benchmark01_pass_*.png`), frame metrics in the report.

## Measured (960x540, same scene objects)
| Metric | Before | After |
|---|---|---|
| Clipped white pixels | 6.03% | 0.00% |
| Mean luminance | 0.358 | 0.235 (night scene, city out of frame) |
| Near-black pixels | 20.91% | 20.83% |
| Render time | ~1731 ms | ~1534 ms |
| Tests | 155 | 158 pass |

Metrics measure clipping/luminance, NOT artistic quality. Visual
check: roofs read purple with detail, all 3 characters readable and
larger in frame, ground shadow is one clean platform ellipse, no
horizontal streaks, rain reads as rain.

## Honest limits
- Still a stylized CPU prototype: framework-procedural characters
  (not sculpted), basic castle geometry, VFX rings/particles still
  busy across faces, hair strands read straw-like, city blocks plain
  beige at frame left, yellow crate flat. Not photorealistic, not
  Hollywood quality — tests passing does not claim that.
- No GPU device in this VM: no GPU particles/path tracing/volumetric
  light shafts yet; DOF is a depth-blur approximation; transparency
  is opaque emissive geometry (depth-sorted by z-buffer, no alpha
  sorting because there is no alpha blending yet).
- Next: sculpted character geometry + texture detail, castle
  stone/displacement detail, VFX layering/intensity curves per
  effect, GPU backend on Sai's machine, Benchmark 02 cinematic.
