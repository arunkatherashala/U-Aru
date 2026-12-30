# K Studios — 120 Items List

Source: U-Aru kore-studio/docs/KORE_STUDIO_MASTER_SPEC.md (134 commits) + Luna studio missing-6 phase2 (81 tests, main pushed).
Honest status: done = verified/spec done, partial = code undi kani UI/full quality ledu, missing = inka ledu. Missing anni partial ayyayi — ippudu partial ni done cheyyali (UI connect, GPU, quality).
**Summary: ✅ done 22 · 🟡 partial 98 · ❌ missing 0 / 120** (batch B: concept/CAD/anatomy/double/mocap/roto/audio/virtual/AI/USD via Killer studio.* natives, tests 137)

## Story Development
1. 🟡 **Scriptwriting** — partial (Luna production.rs screenplay parser: INT/EXT, dialogue, runtime estimate; editor UI pending)
2. 🟡 **Storyboards** — partial (in progress)
3. ✅ **Shot lists** — done (spec: done)
4. 🟡 **Animatics** — partial (Luna Animatic timing/panel_at/from_screenplay; panel art UI pending)
5. 🟡 **Previsualization** — partial (in progress)
6. 🟡 **Continuity tracking** — partial (Luna ContinuityTracker unexplained-change flags; shot UI pending)

## Concept Art
7. 🟡 **Digital painting** — partial (Luna concept.rs PaintCanvas soft brush/layers/coverage, studio.paint; brush UI pending)
8. 🟡 **Concept design** — partial (Luna concept_variants seeded proportions/palette; design UI pending)
9. 🟡 **Character sheets** — partial (Luna character_sheet views/palette/height-heads; sheet render UI pending)
10. 🟡 **Environment concept** — partial (Luna environment_concept matte layers; concept UI pending)
11. 🟡 **Matte painting** — partial (Luna MattePainting parallax/sample layers, studio.matte; paint UI pending)
12. 🟡 **Reference boards** — partial (Luna ReferenceBoard tags/by_tag; board UI pending)

## 3D Modeling
13. 🟡 **Polygon modeling** — partial (Luna modeling.rs extrude/bevel/weld/mirror/array, UI connect pending)
14. 🟡 **NURBS/curves** — partial (Luna curves.rs Bezier/Catmull-Rom/rational NURBS/arc-length/transport frames; curve editor UI pending)
15. 🟡 **Subdivision surfaces** — partial (Luna subdivision code, UI pending)
16. 🟡 **Boolean operations** — partial (Luna boolean union/intersect/difference+cap verified, UI pending)
17. 🟡 **Retopology** — partial (Luna retopo.rs quadric-error edge collapse+weld, target faces; quad-flow UI pending)
18. 🟡 **CAD-style precision** — partial (Luna cad_snap/dimension/tolerance/angle, studio.cad_snap; CAD UI pending)

## Digital Sculpting
19. 🟡 **Multiresolution sculpting** — partial (Luna multires delta framework, full sculpt UI pending)
20. 🟡 **Dynamic topology** — partial (Luna dyntopo.rs conforming edge bisect+collapse, studio.dyntopo Killer native; brush UI pending)
21. 🟡 **Sculpt brushes** — partial (Luna 7 brushes grab/smooth/crease/flatten/pinch/twist/inflate)
22. 🟡 **Facial detailing** — partial (Luna facial blendshapes+lip-sync visemes)
23. 🟡 **Anatomical sculpting** — partial (Luna anatomy_landmarks head-units + proportion_error; sculpt UI pending)
24. 🟡 **Displacement baking** — partial (Luna bake.rs signed-distance bake+apply, studio.bake_displacement; cage/ray bake pending)

## Materials & Textures
25. 🟡 **UV editing** — partial (Luna uv_planar/uv_spherical/coverage, UV editor UI missing)
26. 🟡 **UDIM workflows** — partial (Luna bake.rs UdimSet 1001 tiles paint/sample, studio.udim_tile; tile files on disk pending)
27. ✅ **PBR materials** — done (spec: done)
28. 🟡 **Texture painting** — partial (Luna texture.rs UV brush paint+checker, UI pending)
29. 🟡 **Procedural materials** — partial (in progress)
30. 🟡 **Texture baking** — partial (Luna bake_vertex_colors, AO bake pending)

## Character Creation
31. 🟡 **Character generators** — partial (fruit character framework config)
32. 🟡 **Digital doubles** — partial (Luna DigitalDouble bounds/centroid/symmetry/scale-fit; scan import pending)
33. 🟡 **Creature creation** — partial (fruit heroes procedural)
34. ✅ **Skeletons** — done (spec: done)
35. ✅ **Skin weights** — done (spec: done)
36. 🟡 **Muscle deformation** — partial (Luna muscle.rs belly bulge+activation curve, studio.muscle; FEM pending)

## Character Animation
37. ✅ **Keyframes** — done (spec: done)
38. ✅ **Graph editor** — done (spec: done)
39. ✅ **IK/FK** — done (spec: done)
40. 🟡 **Animation layers** — partial (animation layers basic)
41. 🟡 **Retargeting** — partial (retargeting basic in rig)
42. 🟡 **Motion blending** — partial (clip blending/crossfade)

## Performance Capture
43. 🟡 **Body motion capture** — partial (Luna capture.rs MarkerTrack gap-fill + joint_angle, studio.mocap_angle; device input pending)
44. 🟡 **Facial capture** — partial (Luna solve_blendshapes least-squares, studio.facial_solve; camera input pending)
45. 🟡 **Markerless tracking** — partial (Luna markerless_depth + smooth_track; ML pose model pending)
46. 🟡 **Lip synchronization** — partial (Luna lip-sync visemes, capture missing)
47. 🟡 **Eye animation** — partial (Luna gaze/saccades/blink)
48. 🟡 **Performance cleanup** — partial (Luna cleanup_track spike removal + foot_lock; cleanup UI pending)

## Hair, Cloth & Grooming
49. 🟡 **Hair grooming** — partial (Luna hair strands verlet+ribbon, groom UI missing)
50. 🟡 **Fur** — partial (Luna grooming.rs area-weighted scatter clump/curl/droop ribbons, studio.fur; groom UI pending)
51. 🟡 **Cloth simulation** — partial (cloth cape verlet, garment missing)
52. 🟡 **Garment patterns** — partial (Luna grooming.rs pattern pieces ear-clip triangulate+seam validation, studio.garment cape; sewing/drape sim pending)
53. 🟡 **Wind effects** — partial (wind on cloth/particles)
54. 🟡 **Hair/cloth collisions** — partial (hair head collision approx)

## Physics & Destruction
55. ✅ **Rigid bodies** — done (spec: done)
56. 🟡 **Soft bodies** — partial (Luna softbody.rs mass-spring lattice+pressure+ground; FEM/tearing pending)
57. ✅ **Collision detection** — done (spec: done)
58. ✅ **Fracturing** — done (spec: done)
59. ✅ **Destruction simulation** — done (spec: done)
60. 🟡 **Vehicle dynamics** — partial (Luna vehicle.rs bicycle model throttle/brake/drag/steering/suspension pose, studio.vehicle; tyre slip/chassis collision pending)

## Fluids & VFX
61. 🟡 **Fire** — partial (particle fire preset, fluid fire missing)
62. 🟡 **Smoke** — partial (particle smoke preset, volumetric missing)
63. 🟡 **Water** — partial (Luna fluids.rs SPH tank sim, render surface pending)
64. ✅ **Particles** — done (spec: done)
65. 🟡 **Volumetric simulation** — partial (Luna gi.rs scatter/fog/transmittance, grid sim pending)
66. 🟡 **Energy effects** — partial (energy VFX presets)

## Worlds & Environments
67. ✅ **Terrain** — done (spec: done)
68. 🟡 **Procedural cities** — partial (Luna worldgen.rs seeded blocks downtown height falloff parks, studio.city; roads/interiors pending)
69. ✅ **Vegetation** — done (spec: done)
70. 🟡 **Oceans** — partial (Luna ocean_height/normal waves, mesh/foam pending)
71. 🟡 **Weather** — partial (Luna weather.rs rain/snow/storm/fog, gusts, lightning, visibility; sky render connect pending)
72. 🟡 **World streaming** — partial (Luna worldgen.rs chunk load/unload hysteresis nearest-first, studio.streaming; async IO pending)

## Crowds & Creatures
73. 🟡 **Crowd agents** — partial (Luna crowd.rs boids separation/alignment/goal)
74. 🟡 **Behavior systems** — partial (Luna crowd goal/separation behavior; behavior trees pending)
75. 🟡 **Battle formations** — partial (Luna grid/line/circle/wedge slots + nearest assignment)
76. 🟡 **Crowd animation** — partial (Luna gait phase from speed; skeletal crowd clips pending)
77. 🟡 **Creature locomotion** — partial (Luna agent locomotion+gait; quadruped IK pending)
78. 🟡 **Crowd rendering** — partial (Luna instanced data + distance LOD; GPU instancing pending)

## Cameras & Lighting
79. ✅ **Virtual cameras** — done (spec: done)
80. ✅ **Lens simulation** — done (spec: done)
81. 🟡 **Camera tracking** — partial (studio-camera tracking code, integration pending)
82. 🟡 **Global illumination** — partial (Luna gi.rs irradiance probe+one-bounce Lambert, path GI pending)
83. 🟡 **Volumetric lighting** — partial (Luna volumetric_scatter HG phase+fog, renderer connect pending)
84. 🟡 **HDR environments** — partial (Luna hdr_sky gradient+sun, HDR file load pending)

## Rendering
85. ✅ **Raster rendering** — done (spec: done)
86. 🟡 **Ray tracing** — partial (Luna pathtrace.rs sphere ray intersection + metal/dielectric; triangle/BVH/GPU pending)
87. 🟡 **Path tracing** — partial (Luna deterministic Monte-Carlo path tracer, cosine diffuse, Russian roulette; mesh/GPU pending)
88. 🟡 **Denoising** — partial (Luna edge-aware bilateral denoiser, variance-verified; OIDN-class pending)
89. 🟡 **Render passes/AOVs** — partial (Luna beauty/depth/normal/emission passes)
90. 🟡 **Distributed rendering** — partial (Luna split_tiles worker assignment + checksum, studio.render_tiles; network workers pending)

## Compositing
91. 🟡 **Node compositing** — partial (Luna node graph+execution, UI missing)
92. 🟡 **Chroma keying** — partial (Luna chroma-key node)
93. 🟡 **Rotoscoping** — partial (Luna RotoShape keyframe polygon + feather alpha, studio.roto_alpha; roto UI pending)
94. 🟡 **Motion tracking** — partial (Luna track_template SSD template match; planar tracker pending)
95. 🟡 **Deep compositing** — partial (Luna deep_composite sorted depth samples; deep EXR pending)
96. 🟡 **Lens effects** — partial (bloom/glare/vignette/grain)

## Editing & Finishing
97. ✅ **Multitrack editing** — done (spec: done)
98. 🟡 **Multicam editing** — partial (Luna multicam_offset cross-correlation sync, studio.multicam; multicam UI pending)
99. 🟡 **Proxy workflows** — partial (Luna proxy_size/proxy_ladder; proxy render pipeline pending)
100. 🟡 **Color grading** — partial (studio-color LUT/ICC, grading UI pending)
101. 🟡 **HDR mastering** — partial (Luna pq_encode/decode + hdr_metadata MaxCLL; HDR display pending)
102. ✅ **Delivery exports** — done (spec: done)

## Sound & Music
103. 🟡 **Dialogue editing** — partial (audio tracks basic)
104. 🟡 **Foley** — partial (Luna foley_footstep/whoosh procedural synth, studio.audio_batch; foley library pending)
105. 🟡 **Sound design** — partial (synth/mix basic)
106. 🟡 **Music editing** — partial (Luna beat_grid + loop_crossfade; music editor UI pending)
107. 🟡 **Surround/immersive mixing** — partial (Luna surround_gains 5.1 panning; immersive renderer pending)
108. 🟡 **Audio restoration** — partial (Luna audio_declick + noise_gate; spectral repair pending)

## Virtual Production & AI
109. 🟡 **Real-time virtual sets** — partial (Luna virtual_set_parallax + tracked frustum, studio.virtual_set; realtime engine pending)
110. 🟡 **Camera tracking integration** — partial (Luna tracked_project yaw/pitch/fov projection; tracker hardware pending)
111. 🟡 **LED-volume workflows** — partial (Luna led_tiles_visible frustum culling; LED hardware pending)
112. 🟡 **AI scene assistance** — partial (Luna AI validator+allowlist, Kore Brain connect pending)
113. 🟡 **AI animation assistance** — partial (Luna ai_inbetween smoothstep inbetweening, studio.ai_batch; ML model pending)
114. 🟡 **AI production automation** — partial (Luna production_schedule critical path; automation UI pending)

## Pipeline & Developer Platform
115. 🟡 **Asset management** — partial (Luna assetdb.rs registry/tags/deps closure/versions/checksums/search; DB UI pending)
116. ✅ **Shot tracking** — done (spec: done)
117. ✅ **Version control** — done (spec: done)
118. 🟡 **OpenUSD interoperability** — partial (Luna usd_export/usd_import USDA subset, studio.usd_export; full USD pending)
119. ✅ **Killer plugins and SDK** — done (spec: done)
120. 🟡 **Automated testing** — partial (kore-studio 387 claimed + Luna 137 tests)

Next priority: partial 98 ni done cheyyadam — editor UI connect, GPU viewport/render, mesh path tracing/BVH, ML mocap, network render, full USD, quality verification.
