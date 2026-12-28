# K Studios Native Quality — ULTRA profile

Own renderer only. **Not Blender, not Cycles, no external
renderer.** The Blender Python snippet Sai received was a
prototype idea; everything below is implemented natively in
`crates/killer-render` + `crates/killer-core` and driven from
Killer with `studio.quality("ultra")` (alias of
`studio.profile("ultra")`).

## What ULTRA turns on

| Feature | Implementation |
|---|---|
| AgX-like tone | Inset matrix -> log2 encode -> sigmoid contrast -> outset matrix -> medium-high-contrast look (`grade_agx`). Saturated fruit reds/magentas roll toward pastel instead of neon channel clipping. Sigmoid output is display-referred; no second sRGB encode (that double-brightened shadows, caught in testing). |
| Area softbox | Key-light emitter radius widened (`softbox 0.85`): GGX lobe widens with energy normalization + diffuse wrap terminator softens. Lobe-widening approximation, not true area integration. |
| PBR roughness | Dielectric roughness remapped toward a 0.32 centre with a 0.26 floor (authored near-zero roughness = hard plastic glint); metals keep authored response. Existing GGX + clearcoat + SSS unchanged. |
| Denoise approx | Edge-aware 3x3 bilateral filter (luminance + depth edge stop) at native resolution before bloom. Smooths micro-speckle, keeps silhouettes/eyes. Not a learned denoiser. |
| Cinematic profile | GI 0.95, contact shadow 0.92, volumetric 0.44, detail scale 1.25 — same assets/cameras as CINEMATIC. |

## Benchmark

`cargo run --release -p killer-cli -- --native-quality`
renders Benchmark02 wide+medium in CINEMATIC vs ULTRA, same
exposure, writes `output/native_quality_*.png` +
`output/native_quality_report.md`, gate on clipping/luma.

Measured 2026-12-28 (medium): clipped white 0.34% -> 0.06%,
near-black 10.29% -> 5.43%, mean luma 0.348 -> 0.364.
Render cost ~+7% CPU (denoise + detail).

## Honest limits

AgX is an approximation (no spectral rendering), denoise is
bilateral not learned, softbox is not true area-light
integration, CPU renderer (no GPU in this VM), characters
procedural. Stylized prototype upgraded — not photorealistic,
not Pixar range yet.
