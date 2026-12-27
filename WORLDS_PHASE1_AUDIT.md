# World and Environment Systems - Phase 1 Audit + Setup

**Date:** 2026-12-27  
**Branch:** `feature/worlds`  
**Status:** Audit Complete, MVP Design Ready

## 1. Terrain Engine Assessment

### Current Implementation (studio-world + studio-physics)
- **Noise Generation:** Perlin-like gradient noise (FBM and Ridged modes)
- **Chunk System:** 64x64 grid with 5 LOD levels (STEPS: [1, 2, 4, 8, 16])
- **Height Field:** Float array stored on GPU, trilinear sampling
- **Mesh Generation:** Parallel chunk building with configurable LOD skirts
- **Layer System:** Material variant selection via slope/level rules
- **Performance:** 1M points generated in <1s (W12 benchmark)
- **Physics Integration:** HeightField in studio-physics with triangle collision

### Existing Procedural Features
- Noise-based terrain with octaves and gain control
- Hills (smooth additions) and flats (level plateaus)
- Water plane support (basic)
- Sky system (day/sunset/night with sun direction, fog, atmospheric scattering)

### What's Missing for Phase 2+
- **Erosion simulation:** Hydraulic/thermal erosion to shape realistic valleys
- **Advanced sculpting:** Procedural carving for rivers, roads, cliffs
- **Procedural cities:** Street grid, building generation, population
- **Advanced vegetation:** Tree placement with LOD, forest clustering
- **Ocean simulation:** Gerstner waves for realistic water
- **Dynamic weather:** Wind forces, particle interaction
- **World streaming:** Chunk-based out-of-core loading

## 2. Procedural Generation Architecture (Killer Integration)

### Current Killer-Core World Model
```
WorldDef {
    terrain: Option<Terrain>,
    sky: Option<Sky>,
    scatters: Vec<Scatter>,        // Noise-based prop placement
    props: Vec<PropPlace>,         // Hand-placed props
    weather: Vec<Weather>,         // Particle systems
    bodies: BTreeMap<u64, Body>,   // Physics
    constraints: Vec<Constraint>,
    simulations: BTreeMap<String, Simulation>
}
```

### Killer Procedural Workflow
1. **Terrain Generation:** `Killer → WorldDef::Terrain → Ground → Mesh`
2. **Asset Scattering:** `Killer Scatter → Places → Transforms`
3. **Props Placement:** `Killer Assets → Material Instances`
4. **Weather:** `Killer Weather → Sprites/Particles`

### Proposed Procedural Nodes System (Phase 1 Design)

**Goal:** Enable Killer scripts to call Rust generators for high-performance, non-destructive procedural content.

**Architecture:**
```
Killer Procedure Node
  ├─ Input: parameters (seed, density, scale, etc.)
  ├─ Call: Rust function (terrain_erode, trees_place, buildings_grid)
  └─ Output: WorldDef components (Scatter, PropPlace, etc.)
```

**Node Types for Phase 2:**

| Node | Input | Output | Rust Impl | Perf Target |
|------|-------|--------|-----------|------------|
| `terrain_erode` | Terrain, iterations, strength | Terrain (modified) | Hydraulic erosion | <5s for 256x256 |
| `trees_scatter` | Terrain, density, type, avoid | Vec<Scatter> + PropPlace | Noise-based clustering | <100ms for 1k trees |
| `buildings_grid` | Terrain, block_size, street_width, density | Vec<PropPlace>, Street mesh | L-system streets + buildings | <2s for 100 blocks |
| `ocean_waves` | Water plane, wave_height, frequency, direction | WaterDef with Gerstner params | Gerstner wave table | Realtime GPU |
| `weather_rain` | Intensity, wind, duration | Weather | Particle emission | Realtime |

## 3. Performance Baseline

### Current Measurements (from tests)
- **Terrain generation:** 1M points in ~600ms (W12 test)
- **Chunk mesh building:** <5ms per 64x64 chunk
- **Scatter placement:** Deterministic, <100ms for 20k pieces
- **Weather particles:** 10k particles, realtime sprite rendering

### Target Benchmarks (Phase 2+)
- Erosion simulation: <5 seconds for 256x256 terrain
- 1000 trees placed: <100ms
- 100 city blocks: <2 seconds
- 1M polygons + vegetation: streaming at 60fps
- Weather effects: <2ms overhead per frame

## 4. Killer/Rust Integration Split

### In Killer (Non-destructive, Editable)
- Procedure node definitions (names, parameters)
- Animation timelines (erosion visualization)
- Material assignments
- Lighting and camera setup

### In Rust (Performance-critical)
- Noise generation and terrain algorithms
- Spatial queries and LOD computation
- Mesh generation and GPU uploads
- Physics collider generation
- Particle emission calculations

**Data Flow:**
```
Killer Script → killer-vm → WorldDef → studio-world (geometry) → studio-physics (colliders)
                              ↓
                        studio-render (GPU upload)
```

## 5. Asset Streaming Architecture

### Current (Wave 2)
- All chunks load on demand, cached for current frame
- LRU cache keeps 4 Terrain definitions in memory

### Proposed (Phase 4-5)
```
World Streaming:
  ├─ Chunk request queue (sorted by distance)
  ├─ Background loader (1 chunk/frame)
  ├─ LOD levels (1x, 2x, 4x, 8x, 16x detail)
  └─ Unload distant chunks (>distance threshold)

Vegetation Streaming:
  ├─ Scatter placement on-demand
  ├─ LOD: full detail near, billboard far
  └─ Instanced rendering

Prop Streaming:
  ├─ Chunk-based loading
  ├─ State serialization (destruction, interaction)
  └─ Async mesh load
```

## 6. Killer File Library

### Existing Terrain Presets
- `dunes.killer` - Desert terrain (Ridged noise, sand layers)
- `island.killer` - Ocean surrounded island
- `meadow.killer` - Rolling hills (FBM, grass/rock layers)
- `mountains.killer` - Alpine terrain (Ridged, steep slopes)

### Existing Prop Assets
- Vegetation: `tree.killer`, `bush.killer`, `pine.killer`
- Structures: `house.killer`, `barrel.killer`, `crate.killer`
- Natural: `rock.killer`, `fence.killer`

### New Killer Procedures Needed
- `terrain_erode.killer` - Procedural erosion demo
- `city_generator.killer` - Urban procedural example
- `forest_ecosystem.killer` - Complex vegetation clustering
- `ocean_scene.killer` - Water with waves and splashes

## 7. Recommended Phase 2 Implementation Order

### Week 2: Terrain & Vegetation (Core)
1. **Terrain Erosion** (Mon-Tue)
   - Simple hydraulic erosion simulation
   - Drop water particles, erode downslope
   - Target: <5s for 256x256
   - New file: `studio-world/src/erosion.rs`

2. **Procedural Trees** (Wed-Thu)
   - Noise-based clustering (avoid overcrowding)
   - Slope/height constraints from scatter system
   - Integrate with existing LOD system
   - Extend: `studio-world/src/scatter.rs`

3. **Weather Particles** (Thu-Fri)
   - Rain/snow with wind interaction
   - Sprite rendering via studio-render
   - Already implemented in `studio-world/src/weather.rs`

### Week 3: Water & Advanced (Optional)
1. **Ocean Simulation**
   - Gerstner wave generation
   - GPU compute or CPU precompute
   - New file: `studio-world/src/ocean.rs`

2. **Procedural Cities** (if time)
   - Street grid generation
   - Building placement (L-system variation)
   - New file: `studio-world/src/cities.rs`

## 8. Test Strategy

### Unit Tests (Phase 1)
- Noise function consistency
- Terrain layer assignment logic
- Scatter spacing constraints

### Integration Tests (Phase 2)
- Terrain erosion produces realistic valleys (<5s)
- 1000 trees placed respecting constraints
- Weather particles update with time/wind
- Ocean waves render without flickering
- LOD reduces geometry 10x at distance

### Stress Tests
- 1M terrain polygons + 100k vegetation
- 10k weather particles simultaneously
- Chunk streaming with dynamic LOD

## 9. Key Dependencies & Risks

### Dependencies
- `killer-vm` for procedure node parsing ✓ (exists)
- `studio-physics` for HeightField ✓ (exists)
- `studio-render` for particle sprites ✓ (exists)
- Rayon (or stdlib threads) for parallelization ✓ (exists)

### Risks & Mitigations
| Risk | Mitigation |
|------|-----------|
| Erosion too slow | Pre-compute as offline bake step |
| Vegetation LOD pop-in | Fade-in/out transitions, dithering |
| Procedural repeatability | Store seed in WorldDef, deterministic RNG |
| Memory for 1M polys | Chunk-based streaming, discard distant LOD |
| Complex city logic | Start with simple grid, iterate |

## 10. Success Metrics

- [x] Terrain engine stress test: 1M polygons
- [ ] Erosion simulation: <5 seconds
- [ ] Procedural cities: <10 seconds
- [ ] 1000 trees + 100k vegetation: streaming
- [ ] Weather effects: visible and performant
- [ ] 60+ integration tests passing
- [ ] No regression in existing tests (W1-W14)

## 11. Files to Modify/Create

### Core Implementation
- **Extend:** `studio-world/src/terrain.rs` (erosion functions)
- **Extend:** `studio-world/src/scatter.rs` (tree clustering)
- **Extend:** `studio-world/src/weather.rs` (wind forces)
- **Create:** `studio-world/src/erosion.rs` (hydraulic erosion sim)
- **Create:** `studio-world/src/ocean.rs` (Gerstner waves)
- **Create:** `studio-world/src/cities.rs` (procedural streets/buildings)

### Killer Integration
- **Extend:** `killer-core/src/world.rs` (WorldDef procedures)
- **Extend:** `killer-vm/src/world.rs` (procedure execution)

### Tests
- **Create:** `studio-world/tests/phase2_mvp.rs` (5 core tests)
- **Create:** `studio-world/tests/erosion.rs` (erosion-specific)
- **Create:** `studio-world/tests/vegetation.rs` (tree placement)

### Examples/Content
- **Create:** `killer/procedures/erode_demo.killer`
- **Create:** `killer/procedures/city_simple.killer`
- **Create:** `killer/procedures/forest_dense.killer`

## 12. Next Steps

1. ✅ **Phase 1 (This Week):** Audit + Setup complete
   - Codebase structure documented
   - Procedural node system designed
   - 5 integration tests written (specs)

2. **Phase 2 (Weeks 2-3):** Core MVP
   - Terrain erosion implementation
   - Procedural tree placement
   - Weather particle integration
   - 5+ tests passing

3. **Phase 3 (Week 4-5):** Advanced
   - Ocean waves (Gerstner)
   - Procedural cities (streets + buildings)
   - World streaming LOD
   - Performance tuning

4. **Phase 6 (Week 6):** Polish & Testing
   - 60+ tests
   - Stress test: 1M polygons + 100k vegetation
   - Performance benchmarks
   - Documentation

---

## Conclusion

The world system has a solid foundation with terrain generation, vegetation scattering, weather, and physics. Phase 2 MVP can be built by extending existing systems (erosion on terrain, clustering on scatter) and adding new components (ocean, cities). The Killer procedural node system will enable non-destructive, real-time generation while maintaining determinism and performance.

**Ready to implement Phase 2 on 2026-12-30.**
