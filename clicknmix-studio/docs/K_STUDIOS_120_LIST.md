# K Studios — 120 Items List

Source: U-Aru kore-studio/docs/KORE_STUDIO_MASTER_SPEC.md (134 commits) + Luna studio missing-6 phase2 (81 tests, main pushed).
Honest status: done = verified/spec done, partial = code undi kani UI/full quality ledu, missing = inka ledu.
**Summary: ✅ done 22 · 🟡 partial 69 · ❌ missing 29 / 120** (batch: dyntopo/displacement/UDIM/muscle/fur/garment/vehicle/city/streaming via Killer studio.* natives, tests 130)

## Story Development
1. 🟡 **Scriptwriting** — partial (Luna production.rs screenplay parser: INT/EXT, dialogue, runtime estimate; editor UI pending)
2. 🟡 **Storyboards** — partial (in progress)
3. ✅ **Shot lists** — done (spec: done)
4. 🟡 **Animatics** — partial (Luna Animatic timing/panel_at/from_screenplay; panel art UI pending)
5. 🟡 **Previsualization** — partial (in progress)
6. 🟡 **Continuity tracking** — partial (Luna ContinuityTracker unexplained-change flags; shot UI pending)

## Concept Art
7. ❌ **Digital painting** — missing (planned/future)
8. ❌ **Concept design** — missing (planned/future)
9. ❌ **Character sheets** — missing (planned/future)
10. ❌ **Environment concept** — missing (planned/future)
11. ❌ **Matte painting** — missing (planned/future)
12. 🟡 **Reference boards** — partial (Luna ReferenceBoard tags/by_tag; board UI pending)

## 3D Modeling
13. 🟡 **Polygon modeling** — partial (Luna modeling.rs extrude/bevel/weld/mirror/array, UI connect pending)
14. 🟡 **NURBS/curves** — partial (Luna curves.rs Bezier/Catmull-Rom/rational NURBS/arc-length/transport frames; curve editor UI pending)
15. 🟡 **Subdivision surfaces** — partial (Luna subdivision code, UI pending)
16. 🟡 **Boolean operations** — partial (Luna boolean union/intersect/difference+cap verified, UI pending)
17. 🟡 **Retopology** — partial (Luna retopo.rs quadric-error edge collapse+weld, target faces; quad-flow UI pending)
18. ❌ **CAD-style precision** — missing (planned/future)

## Digital Sculpting
19. 🟡 **Multiresolution sculpting** — partial (Luna multires delta framework, full sculpt UI pending)
20. 🟡 **Dynamic topology** — partial (Luna dyntopo.rs conforming edge bisect+collapse, studio.dyntopo Killer native; brush UI pending)
21. 🟡 **Sculpt brushes** — partial (Luna 7 brushes grab/smooth/crease/flatten/pinch/twist/inflate)
22. 🟡 **Facial detailing** — partial (Luna facial blendshapes+lip-sync visemes)
23. ❌ **Anatomical sculpting** — missing (planned/future)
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
32. ❌ **Digital doubles** — missing (planned/future)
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
43. ❌ **Body motion capture** — missing (planned/future)
44. ❌ **Facial capture** — missing (planned/future)
45. ❌ **Markerless tracking** — missing (planned/future)
46. 🟡 **Lip synchronization** — partial (Luna lip-sync visemes, capture missing)
47. 🟡 **Eye animation** — partial (Luna gaze/saccades/blink)
48. ❌ **Performance cleanup** — missing (planned/future)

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
90. ❌ **Distributed rendering** — missing (planned/future)

## Compositing
91. 🟡 **Node compositing** — partial (Luna node graph+execution, UI missing)
92. 🟡 **Chroma keying** — partial (Luna chroma-key node)
93. ❌ **Rotoscoping** — missing (planned/future)
94. ❌ **Motion tracking** — missing (planned/future)
95. ❌ **Deep compositing** — missing (planned/future)
96. 🟡 **Lens effects** — partial (bloom/glare/vignette/grain)

## Editing & Finishing
97. ✅ **Multitrack editing** — done (spec: done)
98. ❌ **Multicam editing** — missing (planned/future)
99. ❌ **Proxy workflows** — missing (planned/future)
100. 🟡 **Color grading** — partial (studio-color LUT/ICC, grading UI pending)
101. ❌ **HDR mastering** — missing (planned/future)
102. ✅ **Delivery exports** — done (spec: done)

## Sound & Music
103. 🟡 **Dialogue editing** — partial (audio tracks basic)
104. ❌ **Foley** — missing (planned/future)
105. 🟡 **Sound design** — partial (synth/mix basic)
106. ❌ **Music editing** — missing (planned/future)
107. ❌ **Surround/immersive mixing** — missing (planned/future)
108. ❌ **Audio restoration** — missing (planned/future)

## Virtual Production & AI
109. ❌ **Real-time virtual sets** — missing (planned/future)
110. ❌ **Camera tracking integration** — missing (planned/future)
111. ❌ **LED-volume workflows** — missing (planned/future)
112. 🟡 **AI scene assistance** — partial (Luna AI validator+allowlist, Kore Brain connect pending)
113. ❌ **AI animation assistance** — missing (planned/future)
114. ❌ **AI production automation** — missing (planned/future)

## Pipeline & Developer Platform
115. 🟡 **Asset management** — partial (Luna assetdb.rs registry/tags/deps closure/versions/checksums/search; DB UI pending)
116. ✅ **Shot tracking** — done (spec: done)
117. ✅ **Version control** — done (spec: done)
118. ❌ **OpenUSD interoperability** — missing (planned/future)
119. ✅ **Killer plugins and SDK** — done (spec: done)
120. 🟡 **Automated testing** — partial (kore-studio 387 claimed + Luna 130 tests)

Next priority: concept art (7-11), CAD precision (18), anatomical sculpting (23), digital doubles (32), mocap/capture (43-45,48), distributed rendering (90), rotoscoping/tracking/deep comp (93-95), multicam/proxy/HDR (98,99,101), audio (104,106-108), virtual production/AI (109-111,113,114), OpenUSD (118), mesh path tracing/BVH (86,87), UI connect.
