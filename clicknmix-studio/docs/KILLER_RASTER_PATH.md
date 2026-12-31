# K-Studios GPU-Ready Raster Path (Track 2)

Tile/binning rasterizer + depth prepass + early-z + command
buffer / draw-list abstraction, selectable from Killer, with a
CPU fallback that produces **pixel-identical** output to the
legacy row-band path.

**Honest scope:** this VM has no GPU device (`/dev/dri` absent)
and no wgpu/Vulkan dependency was added. Nothing executes on a
GPU today. What is built is the architecture a GPU backend
consumes — passes, pipelines, bind groups, indexed draws,
framebuffer formats, tile dispatch — recorded every frame,
validated, traced, and executed by the CPU fallback with
measured counters. Real GPU device execution is the remaining
step on a machine with a GPU (see `crates/killer-render/src/gpu.rs`
for the packed vertex/index/uniform staging + WGSL that pairs
with this command buffer).

## Killer API

```killer
// GPU-ready tiled path, 32px tiles (8..256; try 16 / 64)
studio.render_path("tiled", 32)

// Original row-band path (default; existing scripts unchanged)
studio.render_path("legacy")
```

Aliases: `"gpu_ready"` / `"gpu"` = tiled, `"bands"` / `"cpu"` =
legacy. Unknown names and out-of-range tiles are script errors.
Applies to movie frames and posters. Demo:
`examples/raster_path_demo.killer`.

## How it works

1. **Collect/project** (shared with legacy): frustum + backface
   culling, near clip, opaque front-to-back sort, transparent
   layers back-to-front.
2. **Tile binning/culling**: projected triangles are binned by
   screen bbox into tiles (default 32px). Empty tiles are never
   scheduled; each tile rasterizes only its bin, clipped to the
   tile rect. Bins preserve submission order, so for any pixel
   the triangle visit order matches legacy exactly.
3. **Depth prepass**: depth-only pass over opaque non-carve
   triangles writes nearest depth per pixel (`Depth32Float`
   attachment in the command buffer).
4. **Hi-Z tile culling**: per-tile farthest prepass depth; a
   triangle whose nearest vertex is behind it is occluded at
   every pixel of the tile — the whole tile-draw is culled
   without scanning its bbox.
5. **Early-z**: remaining occluded opaque fragments are
   rejected before normal interpolation/shading.
   Carve triangles bypass early-z (their effective depth is the
   cavity wall, deeper than the surface) and transparent layers
   keep back-to-front blending — together with order-preserving
   bins this is why output is pixel-identical, proven by
   `tiled_path_pixel_identical_to_legacy_with_early_z`
   (overdraw + carved hero + transparent shell, tiles 16/32/64)
   and by the benchmark's byte-identical PNGs.
6. **Command buffer**: `depth_prepass` → `opaque` →
   `transparent_layer_*` → `DispatchTiles` → `DispatchPost`
   (SSAO/bloom/grade) → `Submit`, with `SetPipeline` /
   `SetBindGroup` / `DrawIndexed` per pass. Validated
   (balanced passes, draws inside passes, depth formats) and
   available as a text trace (`CommandBuffer::trace`).
   Framebuffer formats are named for the GPU formats they map
   to (`Rgba8UnormSrgb`, `Depth32Float`, `Rgba16Float`, …);
   the CPU fallback stores RGB8 + f32 view-distance depth.
7. **Measured stats** (`SoftwareRenderer::raster_stats`):
   frame/raster ms, triangles, tiles touched/total/culled,
   bin entries, prepass fragments, fragments tested, early-z
   rejected, tile-culled draws, pixels shaded, covered pixels,
   overdraw. Counters are incremented in the rasterizer, never
   estimated.

CPU execution note: band threads own whole tile rows (disjoint
pixels, no locks). A GPU backend would dispatch tiles/draws to
hardware instead; the command buffer is the boundary.

## Benchmark (measured, this VM)

`cargo run --release -- --raster-bench 960 540 7`
(Benchmark01 scene, 216,822 triangles, supersample 1, median
wall-clock; full table + command-buffer trace in
`output/raster_bench_report.md`, renders in
`output/raster_{legacy,tiled16,tiled32,tiled64}.png`):

| Path | Median ms | Frags tested | Early-z rejected | Tile-culled draws | Pixels shaded | Overdraw | Identical |
|---|---|---|---|---|---|---|---|
| legacy | 1757.81 | 1,589,678 | 0 | 0 | 509,645 | 1.20 | — |
| tiled16 | 1906.99 | 1,092,741 | 642,060 | 59,519 | 439,292 | 1.03 | yes |
| tiled32 | 1881.05 | 1,198,405 | 747,724 | 22,734 | 439,292 | 1.03 | yes |
| tiled64 | 1839.77 | 1,332,925 | 882,244 | 6,444 | 439,292 | 1.03 | yes |

Honest reading: early-z + tile culling cut shaded fragments
14% and tested fragments up to 31%, and overdraw drops
1.20 → 1.03 — but on CPU the depth prepass (1.56M fragments)
costs about what it saves, because legacy front-to-back order
already rejects most occluded fragments at the depth test.
Wall-clock is roughly legacy-parity to ~8% slower on this
shared VM (run-to-run noise is large). The win this track
delivers is architectural: on a GPU, prepass/early-z/tile
scheduling are hardware work and fragment shading is the
bottleneck this path reduces; the CPU fallback proves the
semantics and the identical output today.

## Remaining gaps

- No GPU device execution (no device in VM; no wgpu/Vulkan
  dependency added, per scope). Backend replay of the command
  buffer + WGSL pipelines from `gpu.rs` is the next step on
  GPU hardware.
- Draw list is per-pass (one indexed draw per phase), not yet
  per-mesh/material; `gpu::pack_scene` draw items are the
  per-mesh source to merge in.
- Depth is view-distance f32 on CPU vs NDC depth on GPU; the
  mapping belongs in the backend's projection/uniforms.
- Post (SSAO/bloom/grade) is recorded as one dispatch; it is
  still CPU code, not compute shaders.
