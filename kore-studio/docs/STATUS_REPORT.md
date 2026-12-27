# KORE Studio: status report against the big plan (2026-12-27)

Legend: DONE = works and is tested | PARTIAL = basic version works, important parts missing |
IN PROGRESS = an agent is building it right now (not finished, not counted as done) | NOT STARTED.

Numbers below come from the test runs and result documents in `docs/` (M1_P1_P2_RESULTS.md, M1_P3_RESULTS.md).
Nothing here is a claim of film quality: quality is shown only by rendered shots.

## 1. Headline

| Question | Answer |
|---|---|
| Where are we in the 12-phase plan? | Phase 1, 2 and 6 basics done. Phase 10 partly. Everything else not started or partial |
| Which version of the staged plan? | Roughly 0.1 complete, 0.4 (animation) mostly complete. 0.2, 0.3, 0.5 to 1.0 not done |
| Tests | 178 pass, 1 ignored (P3 result). clippy and fmt clean |
| Code size | Rust about 21,000 lines (9 crates). Killer content about 2,900 lines |
| First success test (10 s film) | Works with an AVI file (no sound yet). The AVI has not been opened in a media player yet |
| Stack actually used | Rust + wgpu + egui, Killer as the scene/movie language (owner-approved defaults, not C++/Vulkan/Qt) |

## 2. First success test (from the plan)

| Step | Status |
|---|---|
| Open the studio | DONE |
| Create a new project | DONE |
| Add a 3D character model | PARTIAL (import glTF/OBJ and `.killer` characters; no modeling tools) |
| Add camera and lights | DONE (camera per shot; ambient + directional light + shadows) |
| Apply materials | PARTIAL (material presets, no textures/UV) |
| Animate the character | DONE (keyframes, curves, clips, auto-key) |
| Render a 10-second video | DONE as AVI (MJPEG). Same hashes over 4 runs. MP4 and audio IN PROGRESS |

## 3. The 20 engines

| # | Engine | Status | What exists / what is missing |
|---|---|---|---|
| 1 | 3D Modeling | NOT STARTED | Only primitives (cube, sphere, plane) and glTF/OBJ import. No extrude, bevel, boolean, subdivision |
| 2 | Digital Sculpting | NOT STARTED | Nothing |
| 3 | Materials and Texturing | PARTIAL | GGX shading and material presets in Killer. No UV, texture painting, maps, node graph, procedural materials |
| 4 | Character Rigging | NOT STARTED | Characters are built from parts in `.killer`. No skeleton, skin weights, IK in the studio |
| 5 | Animation | DONE (basic) | Tracks, keyframes (linear, ease, bezier, step), clips and blending, auto-key, curve editor, shots and movie blocks. Missing: mocap, retargeting, facial animation |
| 6 | Camera and Cinematography | PARTIAL | Cameras per shot, camera animation, fov. Missing: depth of field, tracking, crane/dolly rigs |
| 7 | Lighting | PARTIAL | Ambient and directional light with shadow map. Missing: point, spot, area, global illumination, volumetrics, HDR sky |
| 8 | Rendering | PARTIAL | Real-time wgpu renderer (GGX, shadows, selection outline) and deterministic offline frame render. Missing: path tracing, ray tracing, GI, denoise, 4K/8K tests (720p tested) |
| 9 | Environment Creation | PARTIAL | Terrain, sky, fog, water, scatter, props, house generator, rain and snow (P5_world_RESULTS.md). No textures, clouds, city tools |
| 10 | Physics | PARTIAL | Rigid bodies, joints, terrain, broken walls, baked to keys. No soft bodies, fluids, breaking on impact |
| 11 | VFX Simulation | PARTIAL | Inherited effect presets (text-editable). No fire, smoke, fluids, destruction simulation. UI for effects IN PROGRESS |
| 12 | Cloth, Hair, Grooming | NOT STARTED | Nothing |
| 13 | Facial Performance | NOT STARTED | Nothing in the studio |
| 14 | Movie Editing | PARTIAL | Shots, movie block, cut and dissolve, shot strip, deterministic render. Missing: multi-track video editor, trimming UI, proxies |
| 15 | Compositing | NOT STARTED | Nothing |
| 16 | Audio and Color | IN PROGRESS / NOT STARTED | Audio (tracks, mixing, sync) is being built now. Color grading and HDR mastering not started |
| 17 | AI Creation | NOT STARTED | (The KORE brain exists separately; not connected to the studio yet) |
| 18 | Asset Management | PARTIAL | Content in `.killer` library files (more IN PROGRESS). No asset database, search, tagging, versioning |
| 19 | Procedural and Scripting | PARTIAL | Killer language: scenes, materials, lights, cameras, timelines, shots, movies, line-numbered errors, write-back to text. This is the strongest part. Missing: node editors, plugin API, Python bridge |
| 20 | Production Management | PARTIAL | Project save and load (readable text), crash-safe saving (20 kills, 0 broken files), undo and redo. Missing: render queue, distributed rendering, collaboration, publishing |

Count: DONE 1 (basic) | PARTIAL 9 | IN PROGRESS 1 | NOT STARTED 9.

## 4. The 12 phases

| Phase | Goal | Status |
|---|---|---|
| 1 | Foundation and application | DONE (window, dark UI, project, undo, logging, crash recovery). Plugin interface not done |
| 2 | GPU and rendering foundation | DONE (wgpu, shaders, depth, shadows, basic lighting, real-time viewport) |
| 3 | Geometry and modeling | NOT STARTED |
| 4 | Materials and textures | PARTIAL |
| 5 | Character rigging | NOT STARTED |
| 6 | Animation | DONE (basic). Mocap, blending extras, facial animation not done |
| 7 | Cinematic rendering | NOT STARTED (no path tracing or GI yet) |
| 8 | Physics and VFX | PARTIAL (rigid bodies) |
| 9 | Environment creation | PARTIAL |
| 10 | Movie production | PARTIAL (shots, render to AVI). Audio and MP4 IN PROGRESS. Compositing and color not started |
| 11 | AI integration | NOT STARTED |
| 12 | Professional platform | NOT STARTED |

## 5. Measured numbers (from the test runs, Intel Arc 140V)

| Measurement | Result |
|---|---|
| 100k-triangle 1080p frame | 2.5 to 6.8 ms median |
| Scrub at 100k triangles | 3.3 ms |
| 5,000 animation tracks | 0.82 ms |
| Project load / save (100k triangles) | 15 ms / 21 ms |
| 10 s 720p AVI render | 0.097 s per frame, same hashes in 4 runs |
| Animation accuracy (battle film, 300 frames) | worst error 2.2e-6 |
| Decoded video frames vs render | at least 31 dB at 720p (one 320x180 frame 25.3 dB) |
| Crash test | 20 kills, 0 broken files |

## 6. Killer vs Rust

| | Lines |
|---|---|
| Killer content (`.killer`) | about 2,900 (was 2,299 before P3) |
| Rust engine and app | about 21,000 |
| Still hard-coded in Rust (to move to Killer) | colour names, material presets, Add-menu defaults (P4b is moving them) |

All 6 original `.killer` examples still run with identical results.

## 7. In progress right now

| Work | Branch | What |
|---|---|---|
| P4a Audio and video export | `studio-p4a-audio-mp4` | `.killer` audio tracks, mixer, sample-exact sync, AVI with sound, MP4 |
| P4b Layers, effects, captions UI | `studio-p4b-layers-ui` | UI for layers, effects and backdrops, captions and title cards, Killer-first content libraries |

## 8. Honest limits and risks

| Item | Note |
|---|---|
| Scale | 20 engines is a multi-year effort for one person. The plan is to grow around one concrete film |
| Quality | No claim of film-level quality yet. Real-time GGX is not path tracing |
| AVI not yet checked in a player | Structure and decoded frames were checked by tests only |
| Content | Characters, voices, music are real assets that software does not replace |
| Killer stability | Killer is the scripting layer; its production readiness is tracked separately |

## 9. Suggested next steps (in order)

| Step | Why |
|---|---|
| Finish P4a and P4b (audio, MP4, effects/captions UI) | Completes a first 1-minute short film pipeline |
| Open the rendered AVI/MP4 in a player and fix what breaks | Confirms the output is really usable |
| Character tools: skeleton, skin weights, IK | Needed for fighting and walking characters |
| Point and spot lights, depth of field, simple fire/smoke particles | Biggest visual gain for the cost |
| Environments (terrain, sky, props) and physics wiring | Needed for the Fruit Wars world |
| Compositing and color grading | Finishing |
| Modeling and sculpting tools | Large effort, after the film pipeline works |
