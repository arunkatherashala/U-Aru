# KORE Studio: 120-Feature Master Specification

**Vision:** One unified cinematic production application for story, 3D animation, VFX, virtual production, and AI-assisted workflows. All departments share consistent project, scene, asset, timeline, and dependency systems.

**Architecture:**
- **Killer:** Primary language for creative logic, procedural systems, GPU computation
- **Rust:** Core runtime, performance infrastructure, scheduling, memory
- **wgpu:** GPU execution and graphics abstraction
- **egui:** Native desktop interface
- **KORE Studio:** Unified production experience

---

## Status Legend
- ✅ **Done** — Implemented, tested, shipping
- 🚧 **In Progress** — Active development  
- 📋 **Planned** — Designed, ready to implement
- 🔮 **Future** — Scoped, not yet started

---

## Department 1: Story Development (Features 1-6)
*Write, board, and structure the film*

| # | Feature | Status | Current | Phase | Effort |
|---|---------|--------|---------|-------|--------|
| 1 | Scriptwriting | 📋 | Text files | Studio-P6 | 20h |
| 2 | Storyboards | 🚧 | Fruit Wars previs | Studio-P6 | 30h |
| 3 | Shot lists | ✅ | 12 shots in Killer | Studio-Wave2 | Done |
| 4 | Animatics | 📋 | Timeline ready | Studio-P6 | 15h |
| 5 | Previsualization | 🚧 | Fruit Wars example | Studio-Wave2 | In progress |
| 6 | Continuity tracking | 🔮 | — | Studio-P7 | 25h |

---

## Department 2: Concept Art (Features 7-12)
*Visual design and reference materials*

| # | Feature | Status | Current | Phase | Effort |
|---|---------|--------|---------|-------|--------|
| 7 | Digital painting | 🔮 | — | Studio-P7 | 40h |
| 8 | Concept design | 🔮 | — | Studio-P7 | 20h |
| 9 | Character sheets | 🔮 | — | Studio-P7 | 15h |
| 10 | Environment concept | 🔮 | — | Studio-P7 | 25h |
| 11 | Matte painting | 🔮 | — | Studio-P8 | 30h |
| 12 | Reference boards | 🔮 | — | Studio-P7 | 10h |

---

## Department 3: 3D Modeling (Features 13-18)
*Polygon and precision tools for hard-surface and architectural design*

| # | Feature | Status | Current | Phase | Effort |
|---|---------|--------|---------|-------|--------|
| 13 | Polygon modeling | 🔮 | — | Studio-P8 | 60h |
| 14 | NURBS/curves | 🔮 | — | Studio-P9 | 50h |
| 15 | Subdivision surfaces | 🔮 | — | Studio-P8 | 30h |
| 16 | Boolean operations | 🔮 | — | Studio-P8 | 25h |
| 17 | Retopology | 📋 | — | Studio-P9 | 20h |
| 18 | CAD-style precision | 🔮 | — | Studio-P10 | 40h |

---

## Department 4: Digital Sculpting (Features 19-24)
*High-resolution organic sculpting and detail work*

| # | Feature | Status | Current | Phase | Effort |
|---|---------|--------|---------|-------|--------|
| 19 | Multiresolution sculpting | 🔮 | — | Studio-P9 | 50h |
| 20 | Dynamic topology | 🔮 | — | Studio-P9 | 35h |
| 21 | Sculpt brushes | 🔮 | — | Studio-P9 | 60h |
| 22 | Facial detailing | 🔮 | — | Studio-P9 | 40h |
| 23 | Anatomical sculpting | 🔮 | — | Studio-P9 | 50h |
| 24 | Displacement baking | 🔮 | — | Studio-P10 | 20h |

---

## Department 5: Materials & Textures (Features 25-30)
*PBR materials, UV editing, and procedural texturing*

| # | Feature | Status | Current | Phase | Effort |
|---|---------|--------|---------|-------|--------|
| 25 | UV editing | 🔮 | — | Studio-P8 | 40h |
| 26 | UDIM workflows | 📋 | — | Studio-P9 | 30h |
| 27 | PBR materials | ✅ | Metallic, roughness, normal | Wave1 | Done |
| 28 | Texture painting | 🔮 | — | Studio-P8 | 50h |
| 29 | Procedural materials | 🚧 | Killer nodes | Studio-P7 | In progress |
| 30 | Texture baking | 🔮 | — | Studio-P10 | 25h |

---

## Department 6: Character Creation (Features 31-36)
*Digital doubles, creatures, and character generators*

| # | Feature | Status | Current | Phase | Effort |
|---|---------|--------|---------|-------|--------|
| 31 | Character generators | 📋 | Fruit characters | Studio-P7 | 25h |
| 32 | Digital doubles | 📋 | Faces example ready | Studio-P7 | 40h |
| 33 | Creature creation | 🚧 | Fruit heroes | Wave1 | In progress |
| 34 | Skeletons | ✅ | Biped rig | Wave1 | Done |
| 35 | Skin weights | ✅ | Automatic weighting | Wave1 | Done |
| 36 | Muscle deformation | 🔮 | — | Studio-P10 | 50h |

---

## Department 7: Character Animation (Features 37-42)
*Keyframe animation, curves, motion, and blending*

| # | Feature | Status | Current | Phase | Effort |
|---|---------|--------|---------|-------|--------|
| 37 | Keyframes | ✅ | Full timeline system | Wave1 | Done |
| 38 | Graph editor | ✅ | Bezier curves | Wave1 | Done |
| 39 | IK/FK | ✅ | Solver implemented | Wave1 | Done |
| 40 | Animation layers | 📋 | Timeline ready | Studio-P7 | 20h |
| 41 | Retargeting | 📋 | Clip library available | Studio-P7 | 30h |
| 42 | Motion blending | 📋 | — | Studio-P7 | 25h |

---

## Department 8: Performance Capture (Features 43-48)
*Motion capture, facial capture, and performance transfer*

| # | Feature | Status | Current | Phase | Effort |
|---|---------|--------|---------|-------|--------|
| 43 | Body motion capture | 🔮 | — | Studio-P11 | 50h |
| 44 | Facial capture | 🔮 | — | Studio-P11 | 60h |
| 45 | Markerless tracking | 🔮 | — | Studio-P12 | 80h |
| 46 | Lip synchronization | ✅ | Speech sync ready | Wave1 | Done |
| 47 | Eye animation | 📋 | — | Studio-P11 | 20h |
| 48 | Performance cleanup | 📋 | — | Studio-P11 | 30h |

---

## Department 9: Hair, Cloth & Grooming (Features 49-54)
*Hair, fur, clothing simulation, and grooming*

| # | Feature | Status | Current | Phase | Effort |
|---|---------|--------|---------|-------|--------|
| 49 | Hair grooming | ✅ | Procedural hair in Killer | Wave1 | Done |
| 50 | Fur | ✅ | Particle-based fur | Wave1 | Done |
| 51 | Cloth simulation | ✅ | Cape and fabric | Wave1 | Done |
| 52 | Garment patterns | 📋 | — | Studio-P10 | 40h |
| 53 | Wind effects | ✅ | Particle system | Wave1 | Done |
| 54 | Hair/cloth collisions | ✅ | Physics constraints | Wave1 | Done |

---

## Department 10: Physics & Destruction (Features 55-60)
*Rigid bodies, soft bodies, fracturing, and vehicle dynamics*

| # | Feature | Status | Current | Phase | Effort |
|---|---------|--------|---------|-------|--------|
| 55 | Rigid bodies | ✅ | Full physics engine | Wave2 | Done |
| 56 | Soft bodies | 📋 | — | Studio-P11 | 50h |
| 57 | Collision detection | ✅ | Physics solver | Wave2 | Done |
| 58 | Fracturing | ✅ | Procedural breaking | Wave2 | Done |
| 59 | Destruction simulation | ✅ | Building collapse example | Wave2 | Done |
| 60 | Vehicle dynamics | 🔮 | — | Studio-P12 | 60h |

---

## Department 11: Fluids & VFX (Features 61-66)
*Fire, smoke, water, particles, and energy effects*

| # | Feature | Status | Current | Phase | Effort |
|---|---------|--------|---------|-------|--------|
| 61 | Fire | ✅ | Particle emitter | Wave1 | Done |
| 62 | Smoke | ✅ | Particle emitter | Wave1 | Done |
| 63 | Water | 📋 | Physics ready | Studio-P11 | 40h |
| 64 | Particles | ✅ | P0 frustum culling done | Wave1 | Done |
| 65 | Volumetric simulation | 🔮 | — | Studio-P13 | 70h |
| 66 | Energy effects | ✅ | Lasers, sparks, magic | Wave1 | Done |

---

## Department 12: Worlds & Environments (Features 67-72)
*Terrain, procedural cities, vegetation, weather, oceans*

| # | Feature | Status | Current | Phase | Effort |
|---|---------|--------|---------|-------|--------|
| 67 | Terrain | ✅ | Terrain engine | Wave2 | Done |
| 68 | Procedural cities | 🔮 | — | Studio-P13 | 100h |
| 69 | Vegetation | ✅ | Trees, plants | Wave2 | Done |
| 70 | Oceans | 📋 | Water physics ready | Studio-P11 | 50h |
| 71 | Weather | 📋 | Particle storms | Studio-P11 | 30h |
| 72 | World streaming | 🔮 | — | Studio-P14 | 80h |

---

## Department 13: Crowds & Creatures (Features 73-78)
*Crowd simulation, behavior, battle formations, creature animation*

| # | Feature | Status | Current | Phase | Effort |
|---|---------|--------|---------|-------|--------|
| 73 | Crowd agents | 🔮 | — | Studio-P13 | 60h |
| 74 | Behavior systems | 🔮 | — | Studio-P13 | 70h |
| 75 | Battle formations | 🔮 | — | Studio-P13 | 40h |
| 76 | Crowd animation | 🔮 | — | Studio-P13 | 50h |
| 77 | Creature locomotion | 📋 | Walk/run cycles | Studio-P11 | 30h |
| 78 | Crowd rendering | 🔮 | — | Studio-P14 | 60h |

---

## Department 14: Cameras & Lighting (Features 79-84)
*Virtual cameras, lenses, tracking, and advanced lighting*

| # | Feature | Status | Current | Phase | Effort |
|---|---------|--------|---------|-------|--------|
| 79 | Virtual cameras | ✅ | Multiple cameras | Wave1 | Done |
| 80 | Lens simulation | ✅ | FOV, focus, depth of field | Wave1 | Done |
| 81 | Camera tracking | 📋 | — | Studio-P11 | 50h |
| 82 | Global illumination | ✅ | GGX rendering | Wave1 | Done |
| 83 | Volumetric lighting | 🚧 | Light shafts | Studio-Phase | In progress |
| 84 | HDR environments | ✅ | Backdrop system | Wave1 | Done |

---

## Department 15: Rendering (Features 85-90)
*Raster, ray tracing, path tracing, denoising, and distributed rendering*

| # | Feature | Status | Current | Phase | Effort |
|---|---------|--------|---------|-------|--------|
| 85 | Raster rendering | ✅ | wgpu viewport | Wave1 | Done |
| 86 | Ray tracing | ✅ | GGX shading | Wave1 | Done |
| 87 | Path tracing | 📋 | — | Studio-P14 | 60h |
| 88 | Denoising | 📋 | — | Studio-P14 | 40h |
| 89 | Render passes/AOVs | 📋 | — | Studio-P12 | 30h |
| 90 | Distributed rendering | 🔮 | — | Studio-P15 | 80h |

---

## Department 16: Compositing (Features 91-96)
*Node-based compositing, tracking, and deep compositing*

| # | Feature | Status | Current | Phase | Effort |
|---|---------|--------|---------|-------|--------|
| 91 | Node compositing | 🔮 | — | Studio-P15 | 100h |
| 92 | Chroma keying | 🔮 | — | Studio-P15 | 30h |
| 93 | Rotoscoping | 🔮 | — | Studio-P15 | 50h |
| 94 | Motion tracking | 🔮 | — | Studio-P15 | 60h |
| 95 | Deep compositing | 🔮 | — | Studio-P16 | 50h |
| 96 | Lens effects | 📋 | — | Studio-P12 | 20h |

---

## Department 17: Editing & Finishing (Features 97-102)
*Timeline editing, color grading, HDR mastering, and final delivery*

| # | Feature | Status | Current | Phase | Effort |
|---|---------|--------|---------|-------|--------|
| 97 | Multitrack editing | ✅ | Timeline with shots and clips | Wave1 | Done |
| 98 | Multicam editing | 📋 | — | Studio-P11 | 25h |
| 99 | Proxy workflows | 📋 | — | Studio-P11 | 20h |
| 100 | Color grading | 📋 | — | Studio-P12 | 40h |
| 101 | HDR mastering | 📋 | — | Studio-P13 | 30h |
| 102 | Delivery exports | ✅ | MP4, AVI, WAV | Wave1 | Done |

---

## Department 18: Sound & Music (Features 103-108)
*Dialogue, foley, sound design, music, and surround mixing*

| # | Feature | Status | Current | Phase | Effort |
|---|---------|--------|---------|-------|--------|
| 103 | Dialogue editing | ✅ | Audio tracks in Killer | Wave1 | Done |
| 104 | Foley | 📋 | — | Studio-P12 | 20h |
| 105 | Sound design | ✅ | Generated sounds, mixing | Wave1 | Done |
| 106 | Music editing | 📋 | — | Studio-P12 | 25h |
| 107 | Surround/immersive mixing | 🔮 | — | Studio-P13 | 40h |
| 108 | Audio restoration | 🔮 | — | Studio-P14 | 30h |

---

## Department 19: Virtual Production & AI (Features 109-114)
*Real-time virtual sets, LED stages, camera tracking, AI assistance*

| # | Feature | Status | Current | Phase | Effort |
|---|---------|--------|---------|-------|--------|
| 109 | Real-time virtual sets | 📋 | Viewport ready | Studio-P13 | 50h |
| 110 | Camera tracking integration | 📋 | — | Studio-P13 | 60h |
| 111 | LED-volume workflows | 🔮 | — | Studio-P14 | 80h |
| 112 | AI scene assistance | 🔮 | — | Studio-P15 | 100h |
| 113 | AI animation assistance | 🔮 | — | Studio-P15 | 120h |
| 114 | AI production automation | 🔮 | — | Studio-P16 | 150h |

---

## Department 20: Pipeline & Developer Platform (Features 115-120)
*Asset management, version control, USD interoperability, Killer SDK*

| # | Feature | Status | Current | Phase | Effort |
|---|---------|--------|---------|-------|--------|
| 115 | Asset management | 📋 | Killer file system | Studio-P10 | 50h |
| 116 | Shot tracking | ✅ | Timeline + Killer | Wave1 | Done |
| 117 | Version control | ✅ | Git integration | Studio-Wave1 | Done |
| 118 | OpenUSD interoperability | 📋 | — | Studio-P11 | 80h |
| 119 | Killer plugins and SDK | ✅ | Host hook system | Wave1 | Done |
| 120 | Automated testing | 📋 | 387 tests, expanding | Studio-ongoing | In progress |

---

## Implementation Phases & Milestones

### **Phase 0: Foundation** (COMPLETE ✅)
- Core architecture: Killer + Rust + wgpu + egui
- Project model: timeline, scenes, clips, keys
- Basic rendering: viewport, materials, GGX shading
- Tests: 387 passing

### **Phase 1: Wave 1 (COMPLETE ✅)**
- Character rigging (IK/FK, skeletons, skin weights)
- Animation (keyframes, graph editor, motion curves)
- Lighting (spot/area lights, shadows, depth of field)
- Particles & VFX (emitters, sparks, fire, smoke)
- Audio production (mixing, sound generation, MP4 export)
- Captions & effects (shot-based, caption rendering)

### **Phase 2: Wave 2 (COMPLETE ✅)**
- Physics simulation (rigid bodies, collisions, baking)
- Terrain & worlds (procedural terrain, sky, vegetation)
- Destruction (fracturing, collapse, debris)
- Performance P0 (particle frustum culling, 3-5ms gain)
- Script editor polish (captions in free view, physics baking button)
- Story files (Fruit Wars previs, 12-shot example)

### **Phase 3: Wave 3 (PLANNED 📋) — UI Polish & 3D Modeling**
- Frustum culling for all geometry (P1 optimization)
- Polygon modeling tools (extrude, inset, bevel)
- UV editor and UDIM workflows
- Procedural materials node system
- Animation layers and blending
- 2D animation support (frame-by-frame, vector)

### **Phase 4: Wave 4 (PLANNED 📋) — Sculpting & Concept**
- Multiresolution sculpting (dynamic topology, brushes)
- Facial detail tools
- Concept art integration (digital painting, boards)
- Texture painting (Substance-like workflow)
- Matte painting and digital doubles
- Storyboard and animatic tools

### **Phase 5: Wave 5 (PLANNED 📋) — Advanced Dynamics**
- Cloth simulation improvements (garment patterns)
- Soft body simulation
- Fluid simulation (water, oceans, splashes)
- Advanced particles (volumetric, caching)
- Procedural cities and world generation
- Vegetation and environment proceduralism

### **Phase 6: Wave 6 (PLANNED 📋) — Capture & Crowds**
- Motion capture integration
- Facial capture cleanup
- Eye animation refinement
- Crowd simulation system
- Behavior trees and formation AI
- Creature locomotion library

### **Phase 7-10: Advanced Workflows**
- Compositing (node-based, tracking, keying)
- Color grading and HDR mastering
- Real-time virtual production
- Render passes and AOVs
- Distributed rendering
- Path tracing and denoising

### **Phase 11-16: AI & Polish**
- AI scene generation
- AI animation assistance
- AI production automation
- Multicamera workflows
- Advanced camera tracking
- Final delivery and mastering

---

## Critical Supporting Systems

Every phase must include:

1. **Evaluation Graph**
   - Dependency tracking and dirty-state propagation
   - Deterministic computation and caching
   - Incremental updates

2. **Non-Destructive Workflow**
   - Modifier stacks for modeling
   - Reversible operations
   - Full undo/redo

3. **Simulation Caching**
   - Reproducible playback
   - Baked simulation results (implemented Wave 2)
   - Cache invalidation

4. **Color Science**
   - Scene-linear processing
   - ACES workflows
   - OpenColorIO integration
   - EXR and HDR support

5. **Asset Interchange**
   - USD/Alembic/glTF import/export
   - OpenVDB for volumetric data
   - Standard image/audio formats
   - Proprietary `.kore` project format

6. **Reliability**
   - Autosave (every 10s)
   - Crash recovery
   - Project migration
   - Full undo/redo history

7. **Performance**
   - Multithreading for simulation and rendering
   - GPU compute via wgpu
   - Memory budgeting
   - Out-of-core processing for large worlds

8. **Security**
   - Sandboxed Killer plugins
   - Controlled file access
   - No network access unless explicit

9. **Collaboration**
   - Shared projects (future)
   - Review notes and approvals
   - Version history
   - Asset conflict resolution

10. **Developer Platform**
    - Killer SDK documentation
    - Debugger and profiler
    - Package management
    - Automated test framework
    - CI/CD integration

---

## Effort Estimation Summary

| Phase | Features | Est. Effort | Timeline |
|-------|----------|-------------|----------|
| 0-2 (Complete) | 54 | ~2000h | 6 months ✅ |
| 3 | 20 | ~400h | 8 weeks |
| 4 | 15 | ~350h | 8 weeks |
| 5 | 20 | ~600h | 12 weeks |
| 6 | 15 | ~450h | 10 weeks |
| 7-10 | 30 | ~1500h | 24 weeks |
| 11-16 | 20 | ~1200h | 20 weeks |
| **Total** | **120** | **~5500h** | **~18 months** |

---

## 2D Animation Support (Supplementary)

Add to any phase:
- Traditional frame-by-frame animation
- Vector animation workspace
- 2D character rigging
- Cutout animation system
- Onion skinning
- 2D/3D hybrid scenes
- Motion graphics templates
- Hand-drawn effects

---

## Key Design Principles

1. **Killer-First:** Every feature expressed in Killer first, then compiled to Rust if needed
2. **Modular:** Each department has independent library in Killer (characters, particles, terrain)
3. **Deterministic:** Same input → same output, every time (for reproducibility)
4. **Non-Destructive:** No operation is final; all can be edited or undone
5. **Performance:** Profile first; optimize only where measurements show it matters
6. **Quality:** 387+ tests, CI/CD gating all merges, code review required
7. **Interoperability:** USD, Alembic, glTF, OpenVDB, standard media formats

---

## Success Metrics

- **Render quality:** Match DaVinci Resolve / RenderMan
- **Performance:** Real-time at 1080p with shadows, particles, physics
- **Reliability:** 99.9% uptime, crash recovery works
- **Language:** Killer ecosystem with 50+ built-in types and operations
- **Community:** Open-source Killer plugins, user libraries
- **Features:** All 120 implemented and tested within 18 months

---

**Last Updated:** 2026-12-27  
**Author:** KORE Studio Development Team  
**Status:** Master Specification — Ready for Phase 3 Planning
