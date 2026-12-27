# Killer Benchmark Report

Fixed Grape 2.0 scene/camera/lighting, 540x675, quality 1.

| Metric | Before (review) | After (this phase) |
|---|---|---|
| Vertices | 571160 | 39498 |
| Faces | 1139232 | 72964 |
| Degenerate faces | 0 | 0 |
| Non-manifold edges | 0 | 0 |
| Boundary edges | 66 | 64 (studio floor rim) |
| Invalid normals | 0 | 0 |
| Duplicate vertices | 1290 | 2763 (UV seams) |
| UV errors | 571160 (no UV channel) | 0 |
| Frame time | 2024.9 ms | 425.1 ms |
| Memory estimate | 28.54 MB | 4.47 MB |
| PSNR vs baseline | 13.42 dB | 13.26 dB |
| SSIM approx vs baseline | 0.8245 | 0.8129 |

Culling: 69640 triangles total, 1 frustum-culled (0 nodes), 36468 backface-culled, 33173 drawn.

Foot slide (walk, contact-phase horizontal speed, lower=better): left 0.643, right 0.611 units/s.

1080p reference render: 1760.9 ms (output/grape2_1080p.png).

## Grape 2.0 acceptance

- [x] Original grape identity preserved (cluster, leaf, sunglasses)
- [x] Natural grape skin (PBR + UV procedural albedo/roughness/normal)
- [x] Smooth connected geometry (0 degenerate / 0 non-manifold)
- [x] Detailed eye system (sclera/iris/pupil/cornea/lids/brows/catchlights + gaze)
- [x] Eight facial expressions (blendshapes, output/grape2_expressions.png)
- [x] Complete skeleton (humanoid rig + IK)
- [x] Walking cycle (output/grape2_walk.png, foot-slide measured)
- [x] Jump and landing (output/grape2_jump.png, output/grape2_land.png IK plant)
- [x] Cinematic lighting (3-point studio, soft shadows, ACES)
- [x] 1080p reference render (output/grape2_1080p.png)
- [x] Automated visual regression report (this file + benchmark_report.json)
- [x] Performance and memory report (above)
