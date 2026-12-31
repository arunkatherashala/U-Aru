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
| Frame time | 2024.9 ms | 503.9 ms |
| Memory estimate | 28.54 MB | 4.47 MB |
| PSNR vs baseline | 13.42 dB | n/a (no baseline png) |
| SSIM approx vs baseline | 0.8245 | n/a |

Culling: 69640 triangles total, 1 frustum-culled (0 nodes), 36468 backface-culled, 33173 drawn.

Foot slide (walk, contact-phase horizontal speed, lower=better): left 0.331, right 0.331 units/s.

1080p reference render: 1648.8 ms (output/grape2_1080p.png).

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

Grape tessellation check: production 72900 faces vs lod(3) 174200 faces; SSIM by angle: front 0.9996, side 0.9996, back 0.9997, 45deg 0.9996, closeup 0.9987.

- AppleKing2: 104620 faces, degenerate 0, non-manifold 0, UV errors 0, walk foot slide L 0.313 / R 0.313 units/s (contact metric incl. liftoff/landing), stance plant drift 0.029 units, rig humanoid true.
- DarkKing2: 105472 faces, degenerate 0, non-manifold 0, UV errors 0, walk foot slide L 0.313 / R 0.313 units/s (contact metric incl. liftoff/landing), stance plant drift 0.029 units, rig humanoid true.

VFX battle still output/fruit_wars_vfx.png (1440x1080) rendered in 3155.9 ms; 4 timeline VFX instances (solar_sword, void_portal, lightning, shockwave).

Renders: output/poster_apple_king2.png, output/poster_dark_king2.png, output/fruit_wars_faceoff2.png, output/apple_king2_angles.png, output/dark_king2_angles.png, output/apple_king2_expressions.png, output/dark_king2_expressions.png, output/fruit_wars_vfx.png.

## Physics + rendering phase: 10s battle

- Sequence: 10.0s, 6 segments, captions: 0.5s The Dark King has come... | 1.5s The Dark King has come... | 2.5s Solar Blade! | 3.5s Solar Blade! | 4.5s Void Storm! | 5.5s Skyfall Strike! | 6.5s Skyfall Strike! | 7.5s For the Fruit Kingdom! | 8.5s For the Fruit Kingdom! | 9.5s FRUIT WARS
- Contact sheet output/battle_10s_sheet.png (10 stills 640x360), key stills output/battle_key_3.png, output/battle_key_8.png
- Render passes output/battle_passes.png (beauty/depth/normal/emission), motion blur output/battle_motion_blur.png (5 shutter samples)
- Frame time: 818.4 ms avg at 640x360 quality 1 (CPU offline; 120-frame sequence at this rate = 98.2s render for 10s of film)
- Camera path: 6 keys, lens 24->35->50->85->50->24mm, aperture 0.55, 3 impact shakes + handheld
- Physics: 2 cloth capes (max stretch 1.006 at 5s), 3 debris bursts (104 bodies; climax burst 44/44 settled (<0.3 u/s) 4s after blast), gravity 9.8, fixed-step 1/120s deterministic
- Compositor: bloom 0.42, glare 0.22, fog 0.32, grain 0.22, temperature 0.12, saturation 1.06
