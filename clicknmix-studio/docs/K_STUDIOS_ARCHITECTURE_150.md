# K Studios — Master Architecture (150 capabilities)

Sai's vision: one software, modular professional production platform —
not one giant engine. 120 existing + 30 new = **150 capabilities**.
Achievement is not the number; it is turning partial (L1) into
integrated, production-quality (L2→L4) features.

## Acceptance levels
- **L0** missing · **L1** implemented (code + tests)
- **L2** integrated (UI + engine connected, render verified)
- **L3** production (performance + quality validated)
- **L4** verified (automated + visual tests, documented release)

Current honest state: Done 28 (mostly L2 editor-verified, spec-done = L1),
Partial 101 (L1), Missing 21 (L0). Tests 152.

## Modular studios (shared foundation)
```
K STUDIOS — Unified Cinematic Production Platform
  K Story Studio      script, storyboards, editing
  K Design Studio     concept art, modeling, sculpting
  K Character Studio  rigging, animation, mocap
  K FX Studio         physics, particles, fluids
  K World Studio      terrain, crowds, environments
  K Film Studio       camera, rendering, compositing
  K Audio Studio      sound, music, mixing
  K Pipeline Studio   assets, AI, collaboration
        |
KORE CORE ENGINE (shared: one project/scene/asset DB/timeline/render)
  Scene Graph · ECS · Geometry Core · GPU Backend · Rendering Core
  Physics Core · Animation Core · Asset Database · Plugin Runtime
  Job System · Memory Manager · Serialization · Dependency Manager
  Node/Shader Graph · Procedural Geometry API
```
Product language is **Killer** (`studio.*` natives); host runtime is
Killer's own runtime gaining capabilities. AI models are pluggable —
never tightly coupled to the app.

## Kore GPU Engine (design; device pending — VM has no GPU)
```
KORE GPU ENGINE
  Device Manager · Resource Manager (buffers/textures/memory pools)
  Shader System (compiler, pipeline cache; WGSL generation exists L1)
  Compute Pipeline (particles / cloth / crowds)
  Graphics Pipeline (rasterization / ray tracing / post)
  Synchronization · GPU Profiler
```
Start with one backend (wgpu: Vulkan/DX12/Metal), add others later.
Vulkan/DirectX are alternatives, not simultaneous requirements.

## Unified project format
```
FruitWars.kstudio/
  project.json        (manifest: format kstudio, version 1)
  story/ storyboard/ characters/ environments/ animations/
  materials/ textures/ vfx/ audio/ cameras/ shots/
  renders/ composites/ exports/
```
Scene files: versioned `KSTUDIO_SCENE v1` + FNV checksum, corrupt
detection, newer-version rejection (core_engine.rs, item 129 L1).

## Phase plan
1. **Core foundation** — scene graph, ECS, jobs, memory, serialization,
   dependencies, node/shader graph, procedural geometry ✅ L1 built
   (121,122,124-130; GPU compute 123 pending device).
2. **Connect existing 120** — all editor UIs, shared project model,
   asset database, common undo/redo (partial→done batches).
3. **Cinematic quality** — mesh path tracing, BVH, denoising,
   GPU particles, volumetrics, lighting.
4. **Production workflows** — script → storyboard → animatic →
   character → animation → render → final movie, one project.
5. **AI + collaboration** — assistants, ML mocap, team workflows,
   render farm, plugin SDK.

## K Studios Benchmark 01 (integration proof, not feature count)
One fixed production scene: 2 heroes, 1 villain, 1 detailed
environment, 1 animated battle, 6 VFX, 3 cameras, dialogue + BGM,
1080p final render. Measure: geometry/material/animation quality,
GPU + CPU memory, frame time, render time, crash recovery, export
quality. All studios working in this one benchmark proves integration.

## Honest limits
Editor UI is panel definitions + command bus (desktop window frontend
pending); GPU device not available in this VM so viewport/compute are
CPU fallback with the same API; 101 partial items are L1 code+tests,
not production-ready. Next: Phase 2 connect + Benchmark 01 scene.
