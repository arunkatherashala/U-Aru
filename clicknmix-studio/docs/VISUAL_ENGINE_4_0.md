# K Studios Visual Engine 4.0

Sample concepts Sai received (Python material/lighting/quality
data layer) integrated **natively** in our engine — no Python,
no Blender, no external renderer. Module:
`crates/killer-core/src/quality.rs`.

## What was integrated

| Sample concept | Native implementation |
|---|---|
| `MaterialEngine.fruit_skin` | `Material::fruit_skin` + preset name `fruit_skin`. Values adapted to our shading model: subsurface 0.55 (sample 0.12 is a different SSS scale), roughness 0.44 (below ~0.4 reads glossy-plastic here, VQ2.0). |
| `polished_metal` | `Material::polished_metal`, sample values kept (roughness 0.16, metallic 1.0, specular 0.80) — they match our GGX. |
| `castle_stone` | `Material::castle_stone` = stone-block pattern preset, roughness 0.88, specular 0.25. |
| `Material.validate` asserts | `Material::validate() -> Result` checks **all** channels (roughness/metallic/specular/subsurface/clearcoat/alpha/detail/pore/ao/variation/normal/height, colors finite ≥ 0, pattern known) and names the bad field. `validate_all_presets()` gates every preset. |
| `LightingEngine.cinematic_rig` | `cinematic_rig()`: warm key (4,6,4) 1200, cool fill (-4,3,2) 450, warm rim (0,5,-4) 1600, emitter radii 4/5/3. Converted to renderer lights aimed at camera target; intensity /1050, radius → area softness. Killer: `studio.lighting("cinematic")`. |
| `QualityEngine` profiles | `QualityProfile::Fast` added; `spec()` table FAST 1280x720/32 no bloom+reflections, STYLIZED 1920x1080/64, CINEMATIC 2560x1440/128, ULTRA 3840x2160/256. Renderer gates bloom + env reflections by spec; FAST also lowers GI/contact/volumetric/detail. Killer: `studio.quality("fast")`. |
| `test_k_studios` | Rust tests in `quality.rs` + Killer API test (fast + rig + fruit_skin through script) + `--quality4` CLI gate. |

## Benchmark

`cargo run --release -p killer-cli -- --quality4` renders
Benchmark02 medium in all four profiles plus ULTRA+rig, same
assets/camera/exposure, writes `output/quality4_*.png` +
`output/quality4_report.md`.

Measured 2026-12-28 (medium): FAST clip 0.12% luma 0.331,
STYLIZED 0.56%/0.346, CINEMATIC 0.34%/0.348, ULTRA 0.06%/0.364,
ULTRA+rig 0.00%/0.308 (moodier warm-key look, tuned up after
first render read too dark). FAST vs ULTRA diff 19.99,
ULTRA vs ULTRA+rig diff 16.19. Gate PASS.

## Honest limits

Resolution/samples are authored production targets mapped to
detail scale + feature gates in the CPU renderer — not literal
path-traced samples and no GPU in this VM. Rig lights are
directional conversions of authored positions (no true area
integration / inverse-square falloff yet). Characters remain
procedural; stylized prototype, not photorealistic/Pixar range.
Next: PBR shader pipeline depth, real shadow mapping per light,
SSR/ray tracing in-renderer, GPU backend on Sai's machine.
