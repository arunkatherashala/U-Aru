# K Studios Benchmark 02 — Visual Quality 3.0 (Phase 3.1–3.4)

Same Benchmark 01 assets/cameras/VFX, upgraded rendering.
STYLIZED vs CINEMATIC = same character assets/skeleton/materials,
rendering profile only (`studio.profile("cinematic")` in Killer).

## Built
- **3.1 Fruit surface engine**: presets apple/grape/dragon/orange/
  banana/strawberry (+melon) — multi-scale procedural albedo,
  roughness maps, micro-normal pores, pattern kinds (speckle,
  bloom, scales, pores, ridges, seeds, stripes), SSS tint
  transmission. Material test: `output/benchmark02_fruit_surfaces.png`.
- **3.2 Character detail**: eye socket rim, limbal ring, lower
  lid, second catchlight, iris-ray pattern, pauldron rims.
  Identity/proportions unchanged.
- **3.3 Environment**: stone-block / roof-tile / ground-rock
  procedural materials, buttresses+caps, cornice, gate arch+
  columns+torches, window frames/sills, tower rings, broken
  foreground pillars for depth separation.
- **3.4 Lighting**: one-bounce GI irradiance probe (sky/ground),
  contact-shadow ground darkening, volumetric density → depth-fog
  haze, per-profile strengths.

## Renders (960x540 CPU, visual-checked)
- `output/benchmark02_cinematic_wide.png` (24mm)
- `output/benchmark02_cinematic_medium.png` (35mm)
- `output/benchmark02_cinematic_close.png` (85mm)
- `output/benchmark02_stylized_wide.png` (profile comparison)
- `output/benchmark02_fruit_surfaces.png` (6 presets)
- Report + metrics: `output/benchmark02_report.md`

## Honest limits
Stylized CPU prototype upgraded toward cinematic — NOT
photorealistic/Hollywood. Characters framework-procedural (not
sculpted), fruit patterns read as mottled detail at distance
(pores/seeds subtle), VFX particles busy in close-up, white
eye/VFX clipping remains in close shot, GI is one-bounce probe
(not path-traced), volumetrics are depth-fog haze (not marching),
SSS is wrap+transmission approximation, no GPU in this VM.
Next: 3.5 VFX layering, 3.6 cinematography, 3.7 GPU path tracing.
