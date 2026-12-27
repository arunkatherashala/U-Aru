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
| Frame time | 2024.9 ms | 498.3 ms |
| Memory estimate | 28.54 MB | 4.47 MB |
| PSNR vs baseline | 13.42 dB | 13.26 dB |
| SSIM approx vs baseline | 0.8245 | 0.8129 |

Culling: 69640 triangles total, 1 frustum-culled (0 nodes), 36468 backface-culled, 33173 drawn.

Foot slide (walk, contact-phase horizontal speed, lower=better): left 0.331, right 0.331 units/s.

1080p reference render: 1824.8 ms (output/grape2_1080p.png).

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

## Framework phase: Kings 2.0 + VFX

Grape tessellation check: production 72900 faces vs lod(3) 174200 faces; SSIM by angle: front 0.9992, side 0.9993, back 0.9995, 45deg 0.9992, closeup 0.9981.

- AppleKing2: 70208 faces, degenerate 0, non-manifold 0, UV errors 0, walk foot slide L 0.313 / R 0.313 units/s (contact metric incl. liftoff/landing), stance plant drift 0.029 units, rig humanoid true.
- DarkKing2: 71060 faces, degenerate 0, non-manifold 0, UV errors 0, walk foot slide L 0.313 / R 0.313 units/s (contact metric incl. liftoff/landing), stance plant drift 0.029 units, rig humanoid true.

VFX battle still output/fruit_wars_vfx.png (1440x1080) rendered in 1987.0 ms; 4 timeline VFX instances (solar_sword, void_portal, lightning, shockwave).

Renders: output/poster_apple_king2.png, output/poster_dark_king2.png, output/fruit_wars_faceoff2.png, output/apple_king2_angles.png, output/dark_king2_angles.png, output/apple_king2_expressions.png, output/dark_king2_expressions.png, output/fruit_wars_vfx.png.
