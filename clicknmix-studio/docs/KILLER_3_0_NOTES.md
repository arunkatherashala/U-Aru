# Killer 3.0 — Sai's Notes & Engineering Vision

> Mana own brand software. Maya / Blender / Unreal lanti full 3D cinematic
> software, kani mana identity veru: **Killer language lone** characters,
> animation, scenes, movies. Manam software users kaadu, software creators.

## Identity rules (non-negotiable)

- Product language is **Killer only**. Host/runtime is Killer's own runtime
  gaining superpowers — never frame the product as Rust/Python/C++.
- Killer language changes go in the **Killer repo**
  (github.com/arunkatherashala/Killer).
- ClickNMix Studio app code goes in **U-Aru** under `clicknmix-studio/`.
- No compromise: wherever Killer needs fixing, fix Killer.
- No cheap work. Verify quality against top-company images, honest scores.
- Tests passing ≠ visual quality. Separate visual acceptance gate.
- Preserve working code. Inspect → bottlenecks → fix → validate.
  No blind rewrites. Every feature: tests + reproducible benchmark.
- All characters/story/code original. Marvel/Harry Potter/Pixar are
  inspiration/benchmark only, never copied.

## Vision: Killer Studio

Independent cinematic creation platform:
Character Studio · World Studio · VFX Studio · Animation Studio ·
Movie Studio. One button: watermelon superhero create ayi, fight
animations perform chesi, cinematic movie render avvali.

## Architecture — modular engines

Each engine independently testable; one failure must not crash the app.
Preserve Killer 2.0, add modular engines on top. Do not build all
engines in parallel; foundations first.

1. Geometry — mesh/sculpt/topology, subdivision, retopology, boolean,
   welding, normals, UV, sculpting, LOD, validation, procedural nodes
2. PBR Material/Texture — node graph, GGX BRDF, SSS, albedo/normal/
   roughness/height/displacement/AO/procedural, linear/sRGB/HDR,
   ACES/AgX, exposure, white balance
3. Character/Facial — eye system (sclera/iris/pupil/cornea/lids/brows/
   catchlights), blendshapes, gaze, blink, lip-sync pipeline
4. Lighting/Rendering — directional/point/spot/area/HDR/volumetric,
   soft+contact shadows, GI; raster/deferred/forward/ray/path modes;
   tile/progressive/adaptive/denoise/cancel/queue/checkpoint;
   correctness before path tracing
5. Animation/Rigging — skeleton, LBS then dual-quaternion, two-bone IK,
   FK, clips, state machine (idle/walk/run/jump/fall/land/attack/defend),
   blending, root motion, foot locking, retargeting
6. Physics — rigid/soft/cloth/hair/collision/constraints/fluid/particles;
   order bbox→sphere→capsule→rigid→constraints→cloth→soft→fluid;
   fixed timestep, deterministic tests
7. VFX/Particles — emitters/lifetime/velocity/gravity/turbulence/
   collision/instancing; magic beams/circles/portals/shields/shockwaves/
   trails; destruction fracture/debris/dust; sim state ≠ render state
8. Terrain/World — procedural terrain/heightmaps/vegetation/rocks/trees/
   water/sky/clouds/fog/scattering/streaming/LOD, frustum+occlusion culling
9. Hair/Cloth — cloth first (capes), then hair/fur
10. Audio — timeline/multi-track/spatial/automation/dialogue/lip-sync/
    SFX/music on shared timeline with animation
11. Compositing — node compositor, beauty/diffuse/specular/shadow/
    emission/depth/normal/motion/mask passes, linear HDR buffers,
    color/exposure/bloom/glare/fog/vignette/grain
12. AI Assistant — character/scene/material/animation/storyboard/camera/
    render-optimizer/quality-inspector; structured scene instructions
    validated + executed deterministically, never unrestricted code
13. Asset/Project — models/materials/textures/animations/skeletons/
    environments/audio/VFX/camera presets, dependency graph, versioned
    project container, documented schema, checksums, recovery
14. Performance/GPU — instancing, culling, LOD, texture streaming,
    batching, shader cache, async, multithreaded jobs, BVH, profiling;
    profile first, never optimize on intuition
15. Editor/UX — viewport, hierarchy, transform, material/shader editors,
    timeline, graph editor, asset browser, render settings, console/
    profiler, undo/redo, autosave, crash recovery, shortcuts, accessibility

Standards to integrate later (not scratch-build) where licensing permits:
USD/glTF/OpenEXR/Alembic/OpenColorIO/OpenImageIO/OpenSubdiv/OpenVDB,
plugin SDK + sandboxing/signing, crash reporting with consent,
version compatibility, backups, docs/SDK, CI/CD.

## Shared character framework rule

Character differences live in configurations + reusable modules, never
duplicated engine implementations:

```text
Characters/
  Grape/      config · materials · geometry · rig
  AppleKing/  config · materials · geometry · rig
  DarkKing/   config · materials · geometry · rig
Shared/
  geometry_engine · material_engine · facial_engine
  rig_engine · animation_engine
```

## Benchmarks & acceptance

Scientific benchmark: same character/camera/lighting/resolution every
build. Metrics: mesh validation errors, frame time ms, peak memory,
shader/shadow artifacts, foot sliding, joint deformation, image
comparison vs baseline (SSIM/PSNR complementary, not sole judge).
Visual benchmark: 5 camera angles (front/side/back/45°/facial close-up).

Grape 2.0 master benchmark acceptance: identity preserved, natural skin,
smooth connected geometry, detailed eyes, 8 expressions, complete
skeleton, walk cycle, jump/landing, cinematic lighting, 1080p reference,
automated visual regression report, performance/memory report.
Only then migrate pipeline to Apple King / Dark King.

### Verified progress log

- Killer 2.0 review: tests 24/24 → 27/27; geometry degenerate/non-manifold
  → 0; linear color workflow fixed; shadow camera/bias fixed; IK +
  clip blending added; scientific benchmark added.
- Grape 2.0 acceptance: tests 34/34; faces 1.14M → 73K (−94%);
  frame 2025ms → ~425ms (4.8×); UV errors 571K → 0;
  foot slide 2.9 → 0.64 u/s; blendshapes + gaze + 8 expressions;
  animation state machine; 1080p reference render.
  Honest note: 425ms ≈ 2.35 FPS — offline cinematic OK, interactive
  viewport needs GPU renderer. Foot slide improved, not zero.

## Roadmap

45-day target:
- Days 1–5 character framework → shared architecture
- Days 6–12 Apple King 2.0 → character acceptance
- Days 13–19 Dark King 2.0 → character acceptance
- Days 20–25 material + lighting → cinematic stills
- Days 26–32 particle engine → six reusable effects
  (solar sword, void portal, lightning, energy shield, shockwave, beam)
- Days 33–38 physics + collision → battle simulation
- Days 39–45 integration → 10-second battle sequence

6-month roadmap:
- Month 1 core quality (geometry/PBR/eyes-facial/benchmark → Grape 2.0)
- Month 2 cinematic rendering (lighting/camera/pipeline/compositing)
- Month 3 animation (rigging/IK-FK/state machine/retargeting)
- Month 4 simulation/VFX (physics/particles/cloth/fire-smoke-lightning)
- Month 5 world (terrain/environment/assets/audio)
- Month 6 production (editor/performance/AI/export/QA → Fruit Wars pipeline)

Maya/Unreal maturity is a years journey; measurable releases, never
claim it in 6 months. Advantage: built specially for our own universe.

## GitHub / release management

```text
main
  +-- release/killer-2.0
  +-- feature/character-framework
  +-- feature/apple-king-2.0
  +-- feature/dark-king-2.0
  +-- feature/particle-engine
  +-- feature/visual-benchmark
```

Preserve known-good release, tag exact working commit, feature branch,
unit+integration tests, benchmark renders, compare performance, merge
only after acceptance. Never overwrite known-good Grape 2.0 release.

## Fruit Wars franchise (first production)

FRUIT WARS: The Rise of the Dark King — Episode 01, 2-min, 16:9,
original cinematic universe. Characters: Apple King (solar, Solar Blade),
Dragon Fruit Dark King (dark energy, Void Staff), Watermelon Titan
(earthquake), Banana Phantom (speed, plasma blades), Strawberry
Sorceress (elemental/time freeze). Milestone 01: lock Apple King +
Dark King designs, then opening 30s battle.

## Testing strategy

Unit · Integration · Visual regression · Performance · Stability.
Targets: zero crashes 2h stress, no invalid refs/missing materials/
NaN-Inf/leaks, stable animation across frame rates, save/reopen survival.
Animation tests: flat/uphill/downhill walk, 90°/180° turns, jump-land,
run-stop, attack moving/standing, defend-counter. Record joint
positions, ground contact, root motion. Meaningful tests that catch real
failures matter more than test count.

---
*Sai's notes, documented 2026-12-27. Use avuthadi — prathi phase ee
document reference ga teesukovali.*

## Reference images (Sai sent in chat)

Benchmark/inspiration only — original characters, never copy franchise
designs. Key references Sai shared:

- Grape character benchmark (his own software output) — identity to preserve
- Apple King / Dark King character references (hero vs villain silhouettes)
- Fruit heroes: grapes sunglasses thumbs-up, muscular watermelon fighter,
  banana ninja, strawberry cape superhero
- Top-company quality references: Pixar/Marvel/DreamWorks-level shading,
  eyes (iris/cornea/catchlights), sculpted topology, PBR fruit skin
  macro textures (apple, grape bloom, dragon fruit skin)
- Lighting references: three-point, cinematic movie lighting, HDRI
- VFX references: portals, lightning sword, energy shields, shockwaves,
  explosions, magic circles
- World references: fantasy castle, enchanted mountains, dark battlefield
- Editor UI references: professional viewport/hierarchy/timeline layouts
- Rigging references: skeleton, walk cycle key poses, facial blendshapes

Note: reference images live in chat history; this doc records what each
reference is for so future phases benchmark against the right target.

## Physics + rendering phase notes (2026-12-27)

- Maya comparison table lives in README ("Maya vs Killer Studio
  today"): viewport 1/10 and editor 2/10 are the biggest gaps;
  materials/lighting 6, physics/VFX/animation/rigging 5, rendering 5.
  Closure order: GPU viewport -> sculpted geometry -> skinning ->
  editor -> fluids/volumetrics.
- Physics v1 done: rigid sphere/capsule/bbox + constraints + cloth
  cape + debris, fixed-step deterministic. Killer API studio.physics
  / studio.debris / hero.cloth (language changes for Killer repo:
  these three + studio.lens/aperture/camera_key/shake/composite).
- Renderer: GGX PBR, SSS transmission, area-light approx, env probe
  reflections, motion blur, beauty/depth/normal/emission passes,
  compositor (bloom/glare/fog/grade/grain/vignette), lens presets
  24/35/50/85 + DOF focus tracking + shake + camera paths.
- 10s battle integration rendered: 120 frames output/battle10s/,
  contact sheet output/battle_10s_sheet.png, ~526ms/frame 640x360
  CPU. Debris pile jitter fixed (resting-contact damping): climax
  burst 44/44 settled <0.3 u/s 4s after blast. Cloth max stretch
  1.006 at 5s.
- Honest remaining: no GPU viewport/editor/sculpt/skinning/fluids/
  volumetrics/audio yet; VFX rings still dominate close-ups; caption
  text bar only (no font engine); hero VFX origin follows placement,
  not animated hand.

## K Studios Missing 6 — Phase 1 (2026-12-27)
Sai: studio is not only for Fruit Wars — K Studios, own movie studio.
Luna built phase 1 of the 6 missing engines in killer-core:
- Modeling (`modeling.rs`): profile/face extrude, beveled box, weld,
  boolean union + exact box intersect/difference clipping, mirror,
  linear/radial arrays, subdivision integration.
- Sculpting (`sculpting.rs`): grab/smooth/crease/flatten/pinch/
  twist/inflate brushes, falloff, undo session, multires delta.
- Facial (`facial.rs` extension): viseme lip-sync track from text,
  auto-blink, gaze saccades (blendshapes/gaze already existed).
- Cloth/Hair (`hair.rs`): groomed verlet hair strands, wind,
  head collision, renderable node (cloth cape already existed).
- Compositing (`compositing.rs`): node graph over HDR passes
  (beauty/depth/normal/emission), grade/blur/bloom/vignette/
  chroma-key/over/mix/depth-fog, cycle detection, film-look graph.
- AI (`ai_assist.rs`): structured instruction allowlist + validator,
  dangerous/unknown rejected, validated plan -> Killer script.
Tests: 52 -> 68 pass. Pushed to U-Aru main clicknmix-studio/ (Sai approved 2026-12-27).
Phase 2: Killer natives studio.model/sculpt, hero.hair; true CSG
caps; sculpt multires transfer; compositor UI; Kore Brain connect.

## GPU Viewport + Missing-6 Phase 2 (2026-12-27)
Sai approved start + push. Built in Luna studio (U-Aru main
clicknmix-studio/): viewport navigation/picking/gizmo/adaptive
quality (killer-core viewport.rs), GPU staging + WGSL + buffer
cache + CPU-fallback ViewportRenderer (killer-render gpu.rs;
VM has no GPU device, wgpu device creation remains for a GPU
machine — honest, no fake GPU claim), boolean caps (closed
solids, volume-verified), hair ribbon/tube, compositor graph
spec/validation/execution over render passes in CLI, Killer
natives studio.model/sculpt/viewport/comp_graph + hero.hair.
Tests 68 -> 81 pass. Example rendered and visually checked.
Next: wgpu device + editor shell on GPU machine, sculpt
multires transfer, compositor UI, Kore Brain connect.
