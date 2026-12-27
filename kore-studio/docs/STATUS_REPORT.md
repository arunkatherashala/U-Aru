# KORE Studio: status report against the big plan (2026-12-27, after merge waves 1 and 2)

Legend: DONE = works and is tested | PARTIAL = basic version works, important parts missing |
IN PROGRESS = an agent is building it right now (not finished, not counted as done) | NOT STARTED.

Numbers below come from the test runs and result documents in `docs/` (M1_P1_P2_RESULTS.md, M1_P3_RESULTS.md,
M1_P4a_RESULTS.md, M1_P4b_RESULTS.md, P5_world_RESULTS.md, MERGE_WAVE1.md, MERGE_WAVE2.md).
Nothing here is a claim of film quality: quality is shown only by rendered shots. Scores were redone for the merged
studio (branch `studio-merge-wave2`); nothing is IN PROGRESS any more, all nine finished branches are merged.

## 1. Headline

| Question | Answer |
|---|---|
| Where are we in the 12-phase plan? | Phases 1, 2 and 6 done (basic). Phases 4, 5, 7, 8, 9, 10 partial. Phases 3, 11 and 12 not started |
| Which version of the staged plan? | 0.1 and 0.4 (animation) complete; much of 0.2 (rigging, lights), 0.3 (world, physics) and the sound part of 0.5 are basic versions. 0.6 and later not done |
| Tests | 387 pass, 0 fail, 9 ignored (MERGE_WAVE2.md; 402 test functions). clippy `-D warnings` and fmt clean for the studio crates |
| Code size | Rust about 41,500 lines in 14 crates (inline tests included) plus 5,600 lines in `tests/`. Killer content about 4,800 lines |
| First success test (10 s film) | Works as MP4 and AVI with sound. `examples/wave2_demo.killer` exports 300 frames, 10.00 s, with sound, 0.41 MB. Decoded by the test; not yet opened in a media player |
| Stack actually used | Rust + wgpu + egui, Killer as the scene/movie language (owner-approved defaults, not C++/Vulkan/Qt) |

## 2. First success test (from the plan)

| Step | Status |
|---|---|
| Open the studio | DONE |
| Create a new project | DONE |
| Add a 3D character model | PARTIAL (import glTF/OBJ and `.killer` characters; a biped rig with skin weights and IK can be added in the window: `r14_a_character_is_posed_keyed_and_walks`; no modeling tools) |
| Add camera and lights | DONE (camera per shot with lens and focus; point, spot, area and sun lights with soft shadows: `l1` to `l11`, `d1` to `d4`) |
| Apply materials | PARTIAL (material presets, clearcoat, variation; no textures/UV) |
| Animate the character | DONE (keyframes, curves, clips, layers, auto-key, poses and walk/run/jump cycles: `r9_*`, `r10_*`) |
| Render a 10-second video | DONE as MP4 and AVI with sound (`d9_*`, `wave1_demo`, `wave2_demo`). Same bytes in repeated runs (`d6_the_same_film_gives_the_same_bytes`) |

## 3. The 20 engines

| # | Engine | Status | What exists / what is missing |
|---|---|---|---|
| 1 | 3D Modeling | NOT STARTED | Only primitives (cube, sphere, plane, broken-wall pieces) and glTF/OBJ import. Generators (terrain, house) belong to engine 9. No extrude, bevel, boolean, subdivision |
| 2 | Digital Sculpting | NOT STARTED | Nothing |
| 3 | Materials and Texturing | PARTIAL | GGX shading, material presets and colours as `.killer` files (`d4_material_presets_are_unchanged`), clearcoat, subsurface, variation. No UV, texture painting, maps, node graph |
| 4 | Character Rigging | PARTIAL | Bones as nodes, automatic skin weights (`r2_*`), linear and dual quaternion skinning against formulas (`r1_a_bent_cylinder_follows_the_formulas`), two-bone and chain IK (`r3_*`, `r4_*`), FK/IK blend, look-at, glTF skins (`r6_*`), poses, retargeting between equal skeletons (`r9_*`), cycles (`r10_*`), GPU skinning equals CPU (`r13_*`), rig panel in the window. Missing: weight painting, facial rigs, muscles, retargeting between different skeletons |
| 5 | Animation | DONE (basic) | Tracks, keyframes (linear, ease, bezier, step), clips, layers with weight and blend, auto-key, curve editor, shots, movie, dissolves, copy and paste of keys. Missing: mocap, facial animation |
| 6 | Camera and Cinematography | PARTIAL | Cameras per shot and animation, lens in mm, thin-lens depth of field (`d1_blur_and_view_angle_follow_the_thin_lens`, `d2_blur_has_the_predicted_size`), focus pulling (`d3_a_focus_track_moves_the_sharp_plane`), motion blur and vignette (`d4_motion_blur_length_and_vignette`). Missing: tracking, crane/dolly rigs, camera shake presets in the UI |
| 7 | Lighting | PARTIAL | Sun with cascaded and soft shadows, point, spot, area lights in lumens, colour temperature, sky light, exposure, light budget (`l1` to `l11`: area light against the integral, no shadow acne). Missing: global illumination, volumetrics, HDR sky images, particle shadows |
| 8 | Rendering | PARTIAL | Real-time wgpu renderer (GGX, shadows, outline, HDR film path with glow) and deterministic offline frame render. Missing: path tracing, ray tracing, GI, denoise, 4K/8K tests (1080p tested: 26 ms per demo frame, release) |
| 9 | Environment Creation | PARTIAL | Terrain from recipes (1,050,625 points in 0.15 s, `w1`, `w2`), sky with sun and stars and haze (`w3_skies`), scatter of trees/rocks (`w4_*`), 9 props with a house generator, rain and snow as particles (`weather_moves_with_time_and_stays_around_the_camera`), world panel (`w17_the_world_panel`). Missing: textures, clouds, water that moves, city tools, sun over time |
| 10 | Physics | PARTIAL | Rigid bodies, joints, terrain collision, sleeping, broken walls, baked to keys: free fall 0.1 %, bounce 2 % off the formulas, stack of 50 boxes stands, deepest overlap 0.9 mm after 10 s (`w5` to `w11`); byte-identical in 4 processes (`w1_w5_*`). Missing: soft bodies, fluids, breaking on impact; 1,000-body timing met in 2 of 4 runs under load |
| 11 | VFX Simulation | PARTIAL | Particle recipes in `.killer` (fire, smoke, sparks, magic, dust, rain, explosion: `p3_the_built_in_recipes_show_particles`), forces against closed formulas (`p2_*`), same seed same picture (`p1_*`), additive and alpha sprites (`p4_*`), effect UI. Missing: fluids, destruction on impact, GPU-scale counts (100,000 particles with 8 lamps missed the 33 ms target in wave 1: 83.5 ms) |
| 12 | Cloth, Hair, Grooming | NOT STARTED | Only the inherited cape effect. No hair, no cloth tools |
| 13 | Facial Performance | NOT STARTED | Nothing in the studio |
| 14 | Movie Editing | PARTIAL | Shots, movie block, cut and dissolve, shot overview, layers, effects and captions on the timeline, title cards (`d10_*`, `d7_*`). Missing: multi-track video editor, trimming UI, proxies |
| 15 | Compositing | NOT STARTED | Nothing beyond the camera effects of engine 6 |
| 16 | Audio and Color | PARTIAL | Audio done in basic form: generated tones and noise, WAV/FLAC/MP3/OGG files, buses, gain, pan, fades, mix, sample-exact sync, WAV and MP4 export (`d1_*` to `d9_*`; `d7_a_tone_starts_on_the_sample_of_its_frame`). Colour: film look and tone curve only; no grading tools, no HDR mastering |
| 17 | AI Creation | NOT STARTED | (The KORE brain exists separately; not connected to the studio yet) |
| 18 | Asset Management | PARTIAL | Content in `.killer` library files read at run time (`d4_the_other_libraries_are_read_at_run_time_too`): colours, materials, rigs, props, terrains, skies, effects, captions, cards, fonts. No asset database, search, tagging, versioning |
| 19 | Procedural and Scripting | PARTIAL | Killer language: scenes, materials, lights, lenses, cameras, rigs, cycles, timelines, shots, movies, sound, worlds, bodies, simulations; line-numbered errors with suggestions; write-back to text, byte-stable over 200 random projects each for rigs and worlds (`r7_*`, `w13_*`); embedding hook and stdlib (killer-l2). Strongest part. Missing: node editors, plugin API, Python bridge |
| 20 | Production Management | PARTIAL | Project save and load (readable text, `w14_the_film_is_saved_and_loaded_without_a_change`), crash-safe saving (`a5_killed_writer_never_leaves_a_broken_file`), undo and redo for all edits (`w14_undo_and_redo_of_worlds`, `r8_*`), CLI export. Missing: render queue, distributed rendering, collaboration, publishing |

Count: DONE 1 (basic) | PARTIAL 13 | IN PROGRESS 0 | NOT STARTED 6.
(Before the merges: DONE 1, PARTIAL 9, IN PROGRESS 1, NOT STARTED 9. Moved: 4 rigging NOT STARTED to PARTIAL; 16 audio
IN PROGRESS to PARTIAL; 7 lighting, 6 camera, 11 VFX, 10 physics, 9 environment deepened but were PARTIAL already;
20, 18 and 14 stay PARTIAL.)

## 4. The 12 phases

| Phase | Goal | Status |
|---|---|---|
| 1 | Foundation and application | DONE (window, dark UI, project, undo, logging, crash recovery). Plugin interface not done |
| 2 | GPU and rendering foundation | DONE (wgpu, shaders, depth, cascaded and soft shadows, lights of all kinds, real-time viewport) |
| 3 | Geometry and modeling | NOT STARTED |
| 4 | Materials and textures | PARTIAL (presets and surface looks; no textures or UV) |
| 5 | Character rigging | PARTIAL (skeleton, weights, IK, poses, cycles; no weight painting or facial rig) |
| 6 | Animation | DONE (basic). Mocap and facial animation not done |
| 7 | Cinematic rendering | PARTIAL (lens, depth of field, focus pull, motion blur, vignette, exposure; no path tracing or GI) |
| 8 | Physics and VFX | PARTIAL (rigid bodies, joints, baked; particles; no fluids, soft bodies, cloth) |
| 9 | Environment creation | PARTIAL (terrain, sky, haze, scatter, props, weather; no textures, clouds, city tools) |
| 10 | Movie production | PARTIAL (shots, layers, captions, cards, sound, MP4/AVI with sound done; compositing and colour grading not started) |
| 11 | AI integration | NOT STARTED |
| 12 | Professional platform | NOT STARTED |

Count: DONE 3 | PARTIAL 6 | IN PROGRESS 0 | NOT STARTED 3.

## 5. Measured numbers (Intel Arc 140V; sources in the result documents)

| Measurement | Result |
|---|---|
| Whole frame of the wave 2 demo, 640x360, release | 5 to 6 ms (render 0.157 and 0.183 s per second of film; encode 0.024 to 0.030 s); two runs, machine load not measured |
| Whole frame of the wave 2 demo, 1920x1080, release | about 26 ms render (0.787 s per second of film) plus 0.435 s encode per second of film |
| Battle frame 1080p, 4x MSAA, shadow, 179,896 triangles (wave 1, release) | median 13.6 ms, p95 18.9 ms |
| Terrain with 1,050,625 points | 0.15 s (0.23 s under full load) |
| 1,000 rigid bodies per step | median 4.2 to 8.1 ms, p95 8.2 to 22.4 ms; 2 of 4 runs miss the target under load |
| 100,000 particles, 8 lamps, 100k triangles, 1080p (wave 1) | median 83.5 ms, p95 118 ms: a MISS against 33.3 ms |
| Window frame with the world tab open | median 17 to 23 ms (32 to 42 ms with all cores taken) |
| Animation accuracy (battle film, 300 frames) | worst error 2.2e-6 |
| Determinism | same 300 hashes in 4 processes (battle film, world film); battle film and wave 1 demo byte-identical before and after wave 2 |
| Crash test | 20 kills, 0 broken files |

## 6. Killer vs Rust

| | Lines |
|---|---|
| Killer content (`.killer`) | about 4,800 (examples included) |
| Rust engine and app | about 41,500 (14 crates, inline tests included); tests in `tests/` 5,600 |
| Still hard-coded in Rust (to move to Killer) | Add-menu defaults of the older kinds, the shapes of the particle looks, the sprite look of weather |

All 6 original `.killer` examples still run with identical results (`compat_examples`).

## 7. In progress right now

Nothing in the studio branches. All of them (killer-l2, p4a, p4b, p5-rig, p5-light, p5-world, story-previs) are merged
into `studio-merge-wave2`; it still has to be merged into `kore-studio` by the owner's decision.

## 8. Honest limits and risks

| Item | Note |
|---|---|
| Scale | 20 engines is a multi-year effort for one person. The plan is to grow around one concrete film |
| Quality | No claim of film-level quality yet. Real-time GGX is not path tracing. The demo shot shows the pieces work together, not a finished look |
| Output not yet checked in a player | MP4 and AVI structure and decoded frames were checked by tests only |
| Content | Characters, voices, music are real assets that software does not replace |
| Killer stability | Killer is the scripting layer; its production readiness is tracked separately |
| Timing | Several measurements were made with other builds running; on an idle machine they may be better, but none was measured idle. 2 of the real-time targets are missed (100,000 particles with 8 lamps; 1,000 bodies under load) |
| Merge | Two simplifications: the app's Script tab does not run simulations (the cli and the World tab do); rain and snow are particles without shadows |

## 9. Suggested next steps (in order)

| Step | Why |
|---|---|
| Merge `studio-merge-wave2` into `kore-studio`, then open the MP4 in a player and fix what breaks | Confirms the output is really usable |
| Run the Script tab's apply through the same baking as the cli | Closes the one gap found in wave 2 |
| Particle speed: 100,000 particles with lamps under 33 ms | One of the two missed targets |
| Textures and UV, clouds | Biggest visual gap of environments and materials |
| Compositing and colour grading | Finishing |
| Facial rig and weight painting | Completes character work |
| Modeling and sculpting tools | Large effort, after the film pipeline works |
