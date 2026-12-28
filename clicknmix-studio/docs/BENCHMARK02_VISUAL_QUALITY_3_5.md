# K Studios Visual Quality 3.5 — Cinematic Quality Refinement

Baseline saved before changes: `output/baseline_vq30/` (wide/medium/close/
fruit-surfaces + report, sha256 recorded in share package).
Same Benchmark02 scene/cameras/settings for before/after.

## Root causes found (diagnostics, not guesses)
1. **Ground black patches / dark arena ellipse** — intentional
   BattlePlatform geometry (r=4.6 cylinder) rendered near-black:
   dark albedo (0.32) + renderer ground-AO floor 0.45 + contact-shadow
   darkening applied to the upward-facing ground top itself.
   Not z-fighting (fixed in VQ2, terrain y=-0.08), not shadow acne
   (shadow pass clean ellipse).
2. **Toy fruit skin** — apple/dragon/melon clearcoat + low roughness,
   plus a literal lighter "BodyShine" sphere patch on the body.
3. **Cornea white ball** — opaque white cornea sphere covered the iris
   (CPU renderer has no transparency); eye-shine spheres oversized.
4. **VFX competing with faces** — thick aura/shield/sword rings,
   large emissive particle spheres, no distance falloff.
5. **Purple-heavy / beige city** — saturated purple rim light + env
   horizon; procedural city warm-beige against night scene.
6. **Castle basic shapes** — sharp box keep/buttresses/cornice,
   texture-only stone, no quoins/eaves/balcony geometry.

## Fixes
- Renderer: upward-facing receivers exempt from ground-AO/contact
  double-darkening; emissive depth fade with camera distance.
- Ground/platform albedo lifted; paving rings + radial joints geometry.
- Castle: beveled (rounded_box_lod) keep/battlements/buttresses/
  cornice, alternating corner quoins, individual front stone blocks
  with depth offsets, roof eaves, tower balconies.
- Fruit presets apple/dragon/melon: roughness up, clearcoat down,
  pore/detail up, SSS up; BodyShine patch shrunk/flattened.
- Facial: cornea -> small reflection patch, eye-shines smaller,
  lid crease, tear duct, lower lip, chin crease. Identity unchanged.
- VFX: rings 0.62x tube, particles 0.62x size, emissive 0.62->0.48.
- Lighting: rim desaturated/dimmed, env horizon desaturated;
  city buildings cool night slate.

## Measured (same scene, 960x540, metrics = clipping/luma only)
| Shot | Clip before | Clip after | Luma before | Luma after |
|---|---|---|---|---|
| CINEMATIC wide | 0.00% | 0.00% | 0.244 | 0.289 |
| CINEMATIC medium | 0.79% | 0.44% | 0.317 | 0.327 |
| CINEMATIC close | 3.95% | 2.40% | 0.403 | 0.360 |

Tests: 164 -> 165 pass (132 core + 15 render + 18 VM).
Faces ~363k, degenerate 0, UV errors 0, Benchmark02 gate PASS.
Before/after: `output/benchmark02_vq35_before_after.png`
Passes: `output/benchmark_vq35_passes_sheet.png`

## Honest limits
Still a stylized CPU prototype — NOT photorealistic/Hollywood.
Characters framework-procedural (not sculpted), no transparency
(cornea/particles are opaque approximations), GI one-bounce probe,
volumetrics depth-fog haze, SSS wrap+transmission approximation,
no GPU in this VM, hair strands cross the forehead in close-up,
near-black % dominated by night sky. Next: sculpted geometry,
true transparency sorting, GPU on Sai's machine, Benchmark02
animation/audio, then Phase 3.5+ VFX volumetrics.
