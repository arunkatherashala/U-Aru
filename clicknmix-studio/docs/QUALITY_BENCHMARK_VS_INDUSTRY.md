# K-Studio Quality Benchmark vs Industry — Honest Comparison

Date: 2026-12-31. Requested by Sai: compare K-Studio/Killer
honestly with Blender, Unreal Engine, Unity and Pixar
RenderMan, and bring that quality. This document is the truth
version, not marketing.

## The one-sentence truth

K-Studio today is a **CPU software renderer written in Rust**
(a few tens of thousands of lines, one project, no GPU
execution on this machine). Blender, Unreal, Unity and
RenderMan are **decades-old, GPU-accelerated, full production
pipelines** built by hundreds to thousands of engineers.
K-Studio is far behind every one of them in rendering,
geometry, animation, materials, performance and ecosystem.
Nothing in this pass changes that ranking. What this pass
does is close specific, measured defects (below) and make
the reviewer able to *measure* two gaps it previously could
not see. "Bring that quality" is a multi-year roadmap, not a
single pass — the roadmap at the end is ordered by impact.

## Measured gaps (numbers, not adjectives)

| Measure | K-Studio | Reference / industry | Source |
|---|---|---|---|
| Reviewer detail/edge density | **7.3%** edge pixels | **23.6%** in Sai's original reference art (~3.2x more detail) | Reviewer Engine vs `workspace/user/files/` originals |
| Reviewer score vs reference | ~75-77/100 | 100 = matches reference on measured metrics only | Reviewer Engine (metrics, not artistry) |
| Movie resolution | 720p (720x1280) | 1080p+ standard; Blender/RenderMan render 4K+ routinely | Current K-Studio exports |
| Anti-aliasing at quality 1 | Visible stair aliasing (no AA at q1; supersampling only at q2/q3) | Unreal/Unity: TAA/MSAA every frame; Blender/RenderMan: many samples/pixel | Renderer code (`supersample` 1-3) |
| Frame time, 540x675, q1 | **503.9 ms/frame** (CPU) | Unreal/Unity target 16.7 ms/frame at 1080p+ on GPU (60 fps realtime) | `benchmark_report.md` |
| Frame time, 640x360, q1 | **818.4 ms avg** | Realtime engines: ~50x faster at higher resolution | `benchmark_report.md` |
| Frame time, 1080p still | **1648.8 ms** | Blender Cycles/Eevee and RenderMan use GPU path tracing / RIS with denoising at far higher sample counts | `benchmark_report.md` |
| Voice | Robotic formant synth; neural TTS is an interface stub (`KILLER_NEURAL_TTS_CMD`), no model bundled | Industry: neural TTS / recorded voice actors | `crates/killer-voice` |

Frame-time honesty note: K-Studio numbers are CPU-only on a
shared VM with no GPU device (`/dev/dri` absent, see
`crates/killer-render/src/gpu.rs`). They are not comparable
to a GPU workstation — which is exactly the point: the
industry tools all assume a GPU.

## Area-by-area comparison

Severity: **CRITICAL** = blocks professional-looking output,
**HIGH** = clearly visible gap, **MEDIUM** = noticeable,
**LOW** = roughly comparable for our use.

### Rendering (path tracing / GPU / PBR / shadows / GI)

| | K-Studio | Blender | Unreal | Unity | RenderMan |
|---|---|---|---|---|---|
| Core renderer | CPU rasterizer, GGX PBR, clearcoat, SSS wrap approx, PCF soft shadows, one-bounce GI probe approx, ACES/AgX-like tone, bloom/AO post | Cycles: GPU/CPU path tracing; Eevee: realtime raster | Realtime raster + Lumen GI/reflections, Nanite virtual geometry, hardware ray tracing | URP/HDRP realtime raster, ray tracing in HDRP | RIS path tracing, film-proven (Pixar features) |
| Path tracing | Toy sphere-only Monte-Carlo module (`pathtrace.rs`), **not** connected to scene rendering | Full production | Path tracer mode for cinematics | Limited | The reference standard |
| GPU | wgpu buffers/shaders prepared, **never executed** (no device) | CUDA/OptiX/HIP/Metal | DirectX/Vulkan, full GPU pipeline | DirectX/Vulkan/Metal | GPU (XPU) + CPU |
| Shadows/GI | PCF from key light, probe GI approx, contact darkening | Path-traced, physically correct | Lumen dynamic GI, virtual shadow maps | Baked + realtime, SSAO/SSGI | Path-traced, production volumetrics |

**Gap: CRITICAL.** Our shading model has the right *names*
(GGX, clearcoat, SSS) but approximate, CPU, single-bounce
implementations. Industry GI/shadows/reflections are
physically based and GPU-accelerated.

### Geometry / sculpt

| | K-Studio | Industry |
|---|---|---|
| Modelling | Procedural primitives, SDF shapes, carves, drape/taper/profile ops authored in Killer code | Blender/Unreal/Unity: full mesh editing, booleans, subdivision, retopology tools |
| Sculpting | Phase-1 brushes over `Mesh` (grab/smooth/crease/flatten/pinch/twist/inflate) | Blender Sculpt Mode / ZBrush-class: dynamic topology, multires, millions of polygons |
| Detail density | Heroes read boxy/pastel vs reference; edge density 7.3% vs 23.6% | Sculpted muscle/skin detail, displacement, normal maps from high-res sculpts |

**Gap: CRITICAL** for hero quality. This is the single
biggest visual gap vs Sai's glossy muscular originals: the
geometry itself lacks modelled form detail, and no material
or lighting trick fully hides that.

### Rigging / animation

| | K-Studio | Industry |
|---|---|---|
| Rig | Bones as scene nodes, FK hierarchy, rigid part binding; fractional skinning weights recorded but do not deform yet | Full skeletal skinning, IK/FK switching, constraints, control rigs (Unreal Control Rig, Blender Rigify) |
| Animation | Keyframed part/bone clips, easing, layers, breathing, facial blendshape-ish expressions | Graph editor, NLA, motion capture retargeting, physics-based secondary motion, MetaHuman-level facial |
| Simulation | Basic cloth/debris/fluid prototypes in core modules | Production cloth/hair/fluid solvers (Blender Mantaflow, Unreal Chaos) |

**Gap: HIGH.** Enough for simple fruit-hero clips; far from
character-animation production.

### Materials / textures

| | K-Studio | Industry |
|---|---|---|
| Materials | PBR parameter presets per fruit, procedural UV patterns (stripes, pores, seeds, scales), variation/noise | Node-based shader graphs, layered materials, scanned PBR texture sets |
| Textures | Procedural patterns + basic UV paint; no image-texture pipeline in the hero path, no UDIM, no texture streaming | 4K-8K texture maps, UDIM, virtual texturing (Unreal), Substance-style authoring |
| SSS/hair/eyes | SSS wrap approximation, fresnel rim; eye parts modelled | True subsurface scattering, hair strand rendering, physically correct cornea/iris |

**Gap: HIGH.** Procedural fruit patterns are a real strength
for this project, but there is no path to scanned/painted
production texture detail today.

### Lighting

| | K-Studio | Industry |
|---|---|---|
| Rigs | 3-point studio rig, rich presets (vinyl/studio/hero/cinematic), area-radius softness approx | HDRI environment lighting, area lights with correct falloff, light linking, volumetrics |
| Environment | Gradient env probe approx, cyclorama backdrop | Image-based lighting from HDRIs, reflection captures, sky atmosphere systems |

**Gap: HIGH.** Lighting *direction* is right (key/fill/rim,
rich presets); physical correctness and environment
reflection quality are not close.

### Post / VFX

| | K-Studio | Industry |
|---|---|---|
| Post | Bloom, glare, vignette, grain, fog, AO, denoise approx, caption burn-in, render passes (depth/normal/albedo/shadow/clay/rig/texture/uv) | Full compositors (Blender Compositor, Nuke-class), motion blur, depth of field, lens effects |
| VFX | Particles/magic glow, transmission/refraction approx, caustic pool approx | Production particle systems (Niagara, Houdini-class), volumetrics, destruction |

**Gap: MEDIUM-HIGH.** Render passes and basic post exist and
are genuinely useful; quality/depth are basic.

### Performance

| | K-Studio | Industry |
|---|---|---|
| Frame time | 0.5-1.6 s/frame CPU at 540p-1080p, q1 | 16.7 ms/frame realtime (Unreal/Unity on GPU); Blender/RenderMan offline but GPU-accelerated with denoising |
| Resolution | 720p movies; 1080p stills ~1.6 s | 1080p-4K realtime or offline |

**Gap: CRITICAL.** Roughly 30-100x slower per frame at lower
resolution. GPU execution is the unlock; until then every
quality increase costs seconds per frame.

### Ecosystem

| | K-Studio | Industry |
|---|---|---|
| Assets/import | Killer-authored scenes; OBJ export; no glTF/FBX import pipeline in hero path | glTF/FBX/USD import-export, asset stores with millions of assets |
| Community/docs | This repo's docs, one user | Millions of users, tutorials, add-ons, studio pipelines |
| Unique strengths | Killer language simplicity, identity-card planning gates, reviewer metrics, .kore data, quantum simulator, voice-command grammar — none of the four has this exact combination for Sai's workflow | Everything else |

**Gap: CRITICAL** as a general tool; **the niche workflow**
(script-to-movie in a simple language, measured quality
gates, Sai's characters) is the reason K-Studio exists at
all. It should not try to out-Blender Blender.

## What this pass actually fixed (2026-12-31, code+tests, no renders)

1. **Rich gloss now reaches fruit heroes.** Root cause:
   fruit-skin presets author clearcoat 0.06-0.18 and rich
   gloss only scaled that / gated roughness at clearcoat
   > 0.15, so `studio.rich("vinyl")` barely touched apple,
   melon, banana, orange. `effective_clearcoat()` lifts
   fruit-like materials (subsurface >= 0.35, non-metal) when
   rich gloss > 1; cloth/metal/no-rich unchanged. Test proof:
   highlight pixels on an apple-skin sphere grow >33% with
   gloss 1.0 -> 1.4, same lights.
2. **Tent-filter supersampling resolve** for the beauty pass
   (box filter kept for depth/normal/uv data passes). Test
   proof: step-edge max jump 255 -> 191 with intermediate
   edge values; flat fields resolve exactly. This improves
   q2/q3 edge quality; **q1 still has no AA** — honest gap.
3. **Reviewer measures gloss + form shading.** New reference
   metrics: `ref: gloss highlight` (centre specular-highlight
   %) and `ref: local contrast` (mean gradient = muscle/form
   shading below the hard-edge threshold). Reference gap is
   now the mean of 6 metrics. Flat pastel heroes can no
   longer pass on saturation alone.
4. **Neural voice interface hardened.** Input validation,
   silent/truncated/too-short backend audio rejected (falls
   back instead of shipping a silent "neural" line), backend
   stderr surfaced, chunk-walk WAV parsing, and
   `synthesize_best_report()` reports *why* a configured
   neural backend fell back. Still no neural model — voice
   remains robotic formant until a backend is configured.
5. **Planning P2 API completed** (pre-existing build break):
   `identity_part` / `present_terms` / `rollback_decision` /
   `Ledger::best_entry` implemented in killer-core so the
   killer-vm measured-gate/rollback API compiles and its
   tests run; `examples/heroes_p2_demo.killer` added.

## Roadmap — top fixes in impact order (not done, honest)

1. **GPU execution** (wgpu device path already prepared):
   unlocks 1080p, q2/q3 supersampling always-on, and every
   other quality item. Without it, quality costs seconds.
2. **Hero geometry detail**: sculpted/modelled muscle form,
   subdivision + displacement/normal detail. Target: edge
   density 7.3% -> toward 23.6% reference.
3. **Real image textures** (painted/scanned PBR maps, normal
   maps) alongside procedural patterns.
4. **1080p default movie export** once frame time allows.
5. **True skinning deformation** (weights already recorded)
   + IK, for believable limb bending.
6. **Neural TTS backend** configured behind the existing
   interface; lip-sync after that.
7. **Environment lighting**: HDRI-style image-based lighting
   instead of gradient probe.
8. **glTF import/export** for ecosystem compatibility.

## Bottom line for Sai

K-Studio is not close to Blender/Unreal/Unity/RenderMan
today, and this document will not pretend otherwise. It is
a working, tested, CPU movie engine with a simple language,
measured quality gates and Sai's own characters — and each
pass should close one measured gap at a time, with the
reviewer numbers to prove it.

## Fix pass 2026-12-31 (Sai: fix ALL gaps, no K-Studio videos)

Done, code+tests only, no videos created:

1. **Geometry**: true Loop subdivision (odd 3/8+1/8, even valence
   beta, boundary 3/4+1/8+1/8) replaces midpoint+bulge hack.
   Proof: mean face-normal angle falls after 2 levels; open-sheet
   boundary extent kept >0.95. Still not sculpted hero geometry.
2. **Textures**: real image albedo end-to-end — PNG/JPEG load
   (`Frame::load_texture`), `Node::with_texture`, trilinear mip
   sampling in shading, texture-luminance normal detail.
   Bilinear+mip chain in killer-core (checker shimmer spread
   cut >75% at high LOD in test).
3. **Aliasing**: FXAA at quality 1 (was no AA), flat areas exact,
   specular peaks preserved. q2/q3 tent resolve unchanged.
4. **1080p**: CLI default now 720x1280 q1+FXAA (same shaded
   pixels as old 360x640 q2, 4x output pixels); `--1080p`
   preset 1080x1920, `--preview` old default.
5. **CPU speed**: adaptive bands (2/core, was fixed 4),
   parallel background, tiled+early-z default (pixel-identical),
   fast_pow_pos replacing per-fragment libm powf.
   Measured raster-bench 960x540 legacy median 1531 -> 1468 ms
   (~4%); tiled ~neutral wall-clock on this VM (prepass cost
   offsets early-z), identical pixels. Still CPU, ~30-100x
   behind GPU realtime. GPU execution still not done (no device).
6. **Lighting**: HDRI-style equirect env texture on renderer
   (`env_texture`), roughness selects mip (prefiltered env).
   Gradient probe remains default. No true GI/path tracing.
7. **Voice**: sentence pitch contour (declination, question
   rise, exclamation lift) + lip-sync viseme track aligned to
   synth timing (`viseme_track`/`viseme_at`). Still robotic
   formant, no neural model bundled.
8. **Other issues found**: u8-overflow panics in render tests
   (debug) fixed; all compiler warnings fixed (zero warnings).

Remaining honest gaps: GPU execution, sculpted hero geometry /
detail density vs reference, true skinning+IK quality, neural
TTS/STT, HDRI authoring in Killer syntax, glTF, 1080p frame
time on CPU, artistic quality judgement. No K-Studio videos
until Sai says quality feels good.

## Gap #1 — GPU execution path (2026-12-31, 1-by-1 order)

Real wgpu execution implemented behind `--features gpu-wgpu`
(`killer-render/src/gpu.rs::render_scene_wgpu`): adapter/device
request, packed vertex/index/uniform buffers, VIEWPORT_WGSL
pipeline (GGX/wrap/rim), offscreen RGBA8 + Depth24Plus target,
256-byte-row readback to Frame. `ViewportRenderer` tries GPU
first and records the backend/adapter that actually drew
(`last_backend`, `last_adapter_name`); any error falls back to
CPU and says so. Probe: `cargo run -p killer-render
--features gpu-wgpu --example gpu_probe`.

Honest status: compile-verified against wgpu 22.1 and the probe
really requests an adapter; in this VM there is no GPU device
(no /dev/dri, no Vulkan ICD), so it returns "no wgpu adapter"
and CPU fallback runs — GPU execution itself is NOT yet proven
on hardware. First run on Sai's GPU machine is the proof step;
expected unlock is realtime viewport/1080p, not yet measured.
Default build stays dependency-light (feature off).


## Gaps 1-5 pass (2026-12-31, code+tests, no K-Studio videos)

1. **GPU**: wgpu offscreen path behind `gpu-wgpu`, honest CPU
   fallback; check steps in `docs/GPU_CHECK.md`. Not yet
   proven on GPU hardware (VM has no device).
2. **Sculpted geometry**: `hero_detail` muscle-detail
   displacement + detail-density metric (mean adjacent face
   angle). Procedural detail, not a hand sculpt; reference
   edge density still not reached.
3. **Skinning/IK**: FABRIK multi-bone IK (length-preserving)
   + distance skin weights (top-4 normalised) in `ik.rs`,
   alongside existing two-bone IK/LBS. No pole vectors yet.
4. **Neural TTS**: Piper preset + `tts_doctor()` +
   `docs/NEURAL_TTS_SETUP.md`. No model bundled; formant
   fallback until Sai installs Piper + a voice model.
5. **glTF**: embedded-buffer glTF 2.0 export/import
   round-trip in `gltf.rs` (positions/normals/UV/indices/PBR
   color). No skins/animations/textures yet.

## Update: next gaps pass
- IK pole vectors: `fabrik_solve_pole` (rotation around root->end axis, lengths preserved).
- glTF skins/animations/textures: `export_gltf_full`/`import_gltf_full` (JOINTS_0/WEIGHTS_0, inverse bind matrices, translation animation, PNG base-color texture).
- Hero detail v2: two-scale displacement + unsharp crease sharpening, `detail_report`.
- HDRI syntax: `studio.hdri("sky.hdr", 1.2)` validated in Killer VM (renderer env texture exists; .hdr/.exr decoding still pending).
- Reviewer artistic composition proxies: thirds, balance, hue harmony, focal contrast (proxies, not taste).

## Update: keep-fixing pass (HDRI/hero/voice/artistic)
- HDRI decode DONE: Radiance .hdr (RGBE flat+RLE) and OpenEXR
  scanline (uncompressed/RLE, half/float/uint) in
  `killer-render/src/hdri.rs`; linear HDR values >1 preserved,
  `studio.hdri()` wired in CLI (movie + poster renderers),
  loud failure instead of silent gradient. EXR ZIP/PIZ/DWA
  and tiled EXR still rejected with clear error.
- Hero detail v3: domain-warped FBM ridges (beats v2 detail
  density at equal topology) + normal/bump detail at zero
  topology cost. Still procedural, not a hand sculpt.
- Neural voice setup fixes: Piper preset now actually used
  by the best-voice path; Piper 22050Hz WAV resampled to
  movie rate instead of rejected; per-language models
  KILLER_PIPER_MODEL_EN/TE/HI + doctor languages_ready.
  Still no model bundled; formant fallback until installed.
- Artistic reviewer v2: subject scale (15-60%), value
  contrast, warm/cool separation added to thirds/balance/
  harmony/focal; per-metric denominators. Proxies, not taste.
