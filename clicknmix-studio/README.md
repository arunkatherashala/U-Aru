# ClickNMix Studio 🚀

**Manam software users kaadu. Maname software creators.**

ClickNMix Studio is Sai's own cinematic 3D animation software, built
**in Killer — Sai's own language**. Only Killer. The character, the
animations, the scenes and the movie are all Killer code (`.killer`
files). As Studio grows, **Killer itself gains 3D, animation and
rendering superpowers** — no compromise: wherever Killer needs fixing,
we fix Killer.

Dream: one button click → watermelon superhero creates → fight
animations perform → cinematic movie renders. **v0.1 does exactly this.**

## Run the movie (one button)

```sh
cargo run --release -- examples/watermelon_hero.killer
```

Renders 90 vertical 9:16 frames (360×640 PNG) to `output/`, plus
`output/hero.png`. The whole movie is this Killer script:

```killer
let studio = ClickNMixStudio()
studio.title("Watermelon Superhero")
studio.environment("magic_forest")

include("../killer/characters/watermelon_hero.killer")   // hero, in Killer
include("../killer/animations/hero_moves.killer")        // moves, in Killer

studio.camera("cinematic", 9.0)
studio.play(hero, "idle", 1.0, "I am Watermelon Hero!")
studio.orbit(35)
studio.play(hero, "jump", 1.0, "Jump!")
studio.play(hero, "flying_kick", 1.2, "Flying kick!")
studio.play(hero, "spin", 1.0, "Spin!")
studio.orbit(-35)
studio.play(hero, "superhero_landing", 1.4, "Superhero landing!")
studio.play(hero, "dance", 2.0, "Yummy yummy, never give up!")
studio.render_movie("output", 90)
```

## Studio code is Killer code

| What | Killer file |
|---|---|
| Watermelon Superhero character (body, cape, eyes, arms, legs…) | `killer/characters/watermelon_hero.killer` |
| Animation clips (idle, jump, flying kick, spin, superhero landing, dance) | `killer/animations/hero_moves.killer` |
| Movie (scenes, camera, captions, render) | `examples/watermelon_hero.killer` |

Character parts are declared in Killer:

```killer
let hero = studio.character("WatermelonHero")
hero.part("WatermelonHero", "Body", "sphere", 1.05, "green", 0, 1.75, 0)
hero.part("Body", "Badge", "sphere", 0.34, "gold", 0, -0.28, 0.92)
hero.part("WatermelonHero", "Cape", "box", 1.5, "red", 0, 1.55, -0.78)
```

Animations are keyframed in Killer:

```killer
hero.clip("flying_kick", 1.2)
hero.key("flying_kick", "Body", 0.65, 0, 1.35, 0.9, -0.5, 0.9, 0)
hero.key("flying_kick", "RightLeg", 0.65, 0, 0, 0, -1.85, 0, 0)
```

Change a line in a `.killer` file, re-run, movie changes. That is the
whole point: **Studio is a Killer program.**

## Advanced Fruit Heroes 🍇🍉🍌🍓

Sai's advanced superhero cast — original characters in the glossy,
muscular, costumed style, all defined in Killer:

| Hero | Killer file | Costume | Signature move |
|---|---|---|---|
| Grapes Hero | `killer/characters/grapes_hero.killer` | grape-cluster body, leaf hair, sunglasses, white gloves, purple sneakers | `thumbs_up` bounce |
| Watermelon Fighter | `killer/characters/watermelon_fighter.killer` | muscular striped body, red wristbands, red belt sash, red sneakers | `flex` |
| Banana Ninja | `killer/characters/banana_ninja.killer` | black ninja outfit, headband with flowing tails, black sneakers | `ninja_stance`, `ninja_kick` |
| Strawberry Hero | `killer/characters/strawberry_hero.killer` | seeded red body, leaf crown, red cape, white gloves, red sneakers | `cape_landing` |

Team movie (cinematic introductions + team finale + poster frame):

```sh
cargo run --release -- examples/fruit_heroes.killer
# -> output/frame_*.png, output/fruit_heroes.png (team poster),
#    output/shot_*.png (one snapshot per shot)
```

Killer grew to make this possible (no compromise — fix Killer):
`for i in range(...)` loops with arithmetic and string building
(grape clusters, strawberry seeds, watermelon stripes are generated
in Killer), multi-character scenes (`studio.character` many times,
`hero.place/scale`), per-character clips, simultaneous team poses
(`studio.also(hero, clip)`), cinematic focus (`studio.focus(hero)`),
poster frames (`studio.poster(file, seconds)`), costume shapes
(`torus`/`band` for belts, wristbands, headbands), glossy/matte/glow
finishes (`hero.part_finish`), and the fruit-hero color palette.

## Architecture

```
┌──────────────────────────────────────────────────────────────┐
│  CLICKNMIX STUDIO — written in Killer (.killer files)        │
│  characters · animations · scenes · camera · movie          │
├──────────────────────────────────────────────────────────────┤
│  KILLER 3D RUNTIME  (Killer gains graphics superpowers)      │
│  killer-vm      Killer execution + Studio native API         │
│  killer-core    scene graph · math · meshes · animation     │
│  killer-render  renderer (CPU now → GPU/wgpu in v0.5)        │
│  killer-cli     the one-button movie command                 │
└──────────────────────────────────────────────────────────────┘
```

The runtime crates are **Killer's own implementation growing new
capabilities** (Killer's VM is implemented in Rust — that is Killer
itself, not a separate product). Studio application code — everything
Sai creates with — is Killer.

Renderer choice for v0.1: a CPU software renderer (z-buffer
rasterizer, lambert + specular lighting, sky gradient, blob shadows)
behind a `Renderer` trait, so movies render headlessly anywhere and
every frame is verifiable. The v0.5 cinematic GPU renderer implements
the same trait; Killer scripts do not change.

## Modules roadmap (all exposed to Killer)

| Module | Function | Status |
|---|---|---|
| 3D Model Engine | Characters, objects, environments | v0.1 ✅ primitives + Killer character builder |
| Animation Engine | Walking, running, flying, fighting | v0.1 ✅ keyframe clips in Killer |
| Camera Engine | Cinematic camera movements | v0.1 ✅ orbit/cinematic shots |
| Lighting Engine | Shadows and lighting | v0.1 ✅ sun + ambient + specular |
| Rendering Engine | 4K/8K movie rendering | v0.1 ✅ frames; GPU in v0.5 |
| Physics Engine | Gravity, collisions, destruction | v0.4 |
| VFX Engine | Fire, lightning, explosions, magic | v0.4 |
| Fluid Engine | Water, smoke, particles | v0.4+ |
| Audio Engine | Voice, music, sound effects | v0.6 |
| AI Engine | Text-to-character, animation assistance | Killer AI features |

## Versions

- **v0.1 ✅** 3D viewport (rendered frames), objects, camera, lighting,
  Killer scripting, watermelon superhero movie.
- **v0.2** Character creation and rigging — Killer builder for the full
  fruit cast (banana, apple, strawberry, mango, Bablu), joints/skeleton.
- **v0.3** Animation timeline and motion system — blending, easing
  curves, multi-character scenes, editor UI.
- **v0.4** Physics, particles, explosions — gravity, collisions, magic
  VFX, fruit rain, destruction.
- **v0.5** Cinematic rendering engine — GPU (wgpu/Vulkan), shadows,
  reflections, 4K export, MP4 muxing.
- **v1.0** Complete movie production studio — 3–5 minute movies,
  sound, AI assistance, one-button render.

## Killer improvement list (no compromise — fix Killer itself)

Studio needs these in Killer; each one makes Killer stronger for
everyone, not just Studio:

1. **Native graphics/animation module in Killer stdlib** — `studio.*`
   and `hero.*` as first-class Killer APIs (scene, character, clip,
   camera, render), shipped with Killer.
2. **Crate/FFI integration point** — Killer VM embeddable as a library
   with registered native functions, so `killer-vm` here is replaced by
   the real Killer VM calling the same native API. Scripts unchanged.
3. **`include`/module system for .killer files** — proper modules with
   namespaces (`import characters.watermelon_hero`), replacing path
   includes.
4. **Functions, conditionals, arrays/objects in Studio scripts** —
   full Killer language in character/animation files. (Loops +
   arithmetic landed with the Fruit Heroes: grape clusters, seeds and
   stripes are generated by Killer `for` loops; functions/conditionals
   are next.)
5. **Math types in Killer** — Vec3/Quat/Color as native values so
   positions/rotations are `Vec3(0, 1.75, 0)`, not loose numbers.
6. **Async/render jobs** — Killer async/channels driving frame renders
   in parallel; progress callbacks to scripts.
7. **Package manager entries** — publish `clicknmix-studio` as a Killer
   package; characters/animations as shareable Killer packages.
8. **LSP/editor support for Studio APIs** — autocomplete for
   `studio.`/`hero.` in the Killer VS Code extension.
9. **AI features wired to Studio** — Killer embeddings/RAG generating
   characters, clips and scenes from text prompts.
10. **Deterministic float/time semantics** — same script, same movie,
    every machine (important for rendering).

## Quality pass — benchmark vs top-company character posters

Sai asked to verify against top companies' images (Pixar / Marvel /
DreamWorks-style character posters and his reference images). We
benchmark quality *attributes* only — all characters are original.

| Attribute | Top-company standard | ClickNMix Studio now | Score |
|---|---|---|---|
| Smooth surfaces | Subdivision sculpted meshes | 48-seg spheres, smooth per-pixel normals, inverse-transpose normal fix | 7/10 |
| Skin/fruit shading | True subsurface scattering | Wrap diffuse + subsurface material term | 6/10 |
| Gloss | Clearcoat + env reflections | Clearcoat specular lobe, 3-point studio lights | 7/10 |
| Shadows | Soft area shadows | 1024px PCF soft shadow map | 7/10 |
| Rim light | Strong separation rim | Fresnel rim in shader | 7/10 |
| Eyes | Big, catchlights, iris detail | Big eyes + double catchlights, no iris texture yet | 6/10 |
| Costumes | Sculpted cloth, stitching | Detailed parts: laces, soles, gloves+fingers, belts, cape, sunglasses shine | 6/10 |
| Background | Clean radial gradient | Per-hero studio gradients (purple/green/yellow/red/team) | 8/10 |
| Color | Saturated, filmic grade | Tonemap + saturation/contrast grade + vignette | 8/10 |
| Anti-aliasing | Supersampled | 2x supersampling (posters 2160x2700 internal) | 8/10 |
| Proportions/pose | Heroic, readable silhouette | Dedicated poster poses, muscular limbs; still primitive-built | 6/10 |

Remaining gap and what closes it: sculpted/subdivision meshes and
texture painting (v0.2 rigging + mesh tools), true SSS + environment
reflections + area lights in the wgpu/Vulkan GPU renderer (v0.5),
iris/cloth detail via materials system. Hero posters render at
1080x1350: `output/poster_grapes.png`, `poster_watermelon.png`,
`poster_banana.png`, `poster_strawberry.png`, team `fruit_heroes.png`.
Killer API: `studio.background("purple")`,
`studio.hero_poster(file, hero, clip, background)`,
`studio.team_poster(file, background)`; CLI `--quality N` controls
supersampling. Killer improvements this pass: studio backdrop/poster
APIs, `rounded`/`belt`/`stripe` costume shapes, clearcoat finishes.

## Build & test

```sh
cargo test                                  # 22 tests
cargo run --release -- examples/watermelon_hero.killer
cargo run --release -- examples/watermelon_hero.killer --frames 180 --width 540 --height 960
cargo run --release -- examples/fruit_heroes.killer   # advanced team movie
```

## Honest limitations (v0.1)

- Rendering is CPU software rendering to PNG frames (no GPU viewport
  window yet, no MP4 muxing) — v0.5 fixes this behind the same trait.
- Multi-character team scenes work; environments are the magic forest
  plus reference-style studio gradient backdrops per hero.
- The Killer execution layer here implements the Killer-syntax subset
  Studio scripts use today; item 2 above replaces it with the real
  Killer VM without changing any `.killer` file.
- Marvel-level quality takes years of engineering. v0.1 is the first
  working version — built by us, in our language. ❤️

## FRUIT WARS: The Rise of the Dark King — Episode 01 (Milestone 01) 👑

Sai's original cinematic franchise, built in Killer Studio. All
characters, costumes, magic and story are original creations
(Marvel/Harry Potter are inspiration for broad cinematic quality
only — nothing copied).

| Character | Killer file | Power / weapon | Clips |
|---|---|---|---|
| Apple King (hero) | `killer/characters/apple_king.killer` | Solar energy, glowing Solar Blade, crown, red+gold armor, cape | `hero_stance`, `skyfall_strike`, `solar_explosion` |
| Dragon Fruit Dark King (villain) | `killer/characters/dark_king.killer` | Dark/void energy, Void Staff with glowing orb, horned crown, scale spikes, dark armor, cape | `portal_emerge`, `void_storm`, `shadow_devastation` |

Opening battle (30-second storyboard, 6 shots): storm-cloud castle
reveal → Apple King solar stance → Dark King portal emergence →
face-off → Shadow Devastation shockwave → Skyfall Strike leap.
Environment: `dark_castle` (procedural castle, towers, glowing
windows, broken tower, storm clouds, lightning, moon, magic ring).

```sh
cargo run --release -- examples/fruit_wars_ep01.killer
# -> output/frame_*.png (150 frames), shot snapshots,
#    output/poster_apple_king.png, output/poster_dark_king.png,
#    output/fruit_wars_faceoff.png (1080x1350 posters)
cargo run --release -- examples/fruit_wars_ep01.killer --posters-only
```

Killer grew for Milestone 01 (no compromise — fix Killer):
`hero.key_scale(clip, node, time, sx, sy, sz)` scale keyframes so
energy effects grow/shrink (solar aura, void portal, shockwave,
sparks); weapon/armor shapes (`blade`, `spike`, `cylinder`, `orb`,
`ring`); `energy` and `metal` material finishes; Fruit Wars color
palette; `apple_king`/`dark_king` studio backdrops;
`studio.faceoff_poster(file, heroA, clipA, heroB, clipB, background)`;
`dark_castle` environment; CLI `--posters-only` for fast poster
iteration.

Next Fruit Wars milestones: Watermelon Titan, Banana Phantom and
Strawberry Sorceress designs; full 2-minute Episode 01 (15–20
shots, 16:9); orchestral score + sound design; 4K GPU rendering
(v0.5).

## Quality upgrade roadmap — Grape 2.0 benchmark 🍇

Sai's benchmark: take an existing character (Grape Hero) to
top-company quality **without changing identity** — same character,
realistic materials and professional finish. Priorities in order:

1. **Realistic materials** — grape skin with pores, roughness
   variation and true subsurface scattering; fruit-skin texture
   painting, clearcoat, cloth/armor material library.
2. **Advanced eyes & face** — iris detail, cornea with reflections,
   eyelids, eyelashes, facial rig with expressions and lip-sync.
3. **Lighting engine** — global illumination, HDR environment
   lighting, soft area shadows, reflections, ambient occlusion
   (GPU renderer, v0.5).
4. **Animation engine** — full-body skeletal rigging, IK,
   facial animation, motion blur, motion-capture-quality clips
   (walk / jump / fight cycles).
5. **Advanced VFX** — particle systems, fire, smoke, fluid
   simulation, collisions and destruction (v0.4 physics/VFX).

Grape 2.0 acceptance test: same Grape Hero identity, realistic
grape-skin material, professional eyes, realistic lighting/shadows,
full-body rig, and walk/jump/fight animation — verified against
top-company character posters before shipping.

## Killer 2.0 — Cinematic Rendering & Animation Engine 🎬

Killer 1.0 was a 3D Character Generator. Killer 2.0 is the
Cinematic 3D Rendering & Animation Engine: same Killer language,
same characters, professional quality systems underneath. First
benchmark: **Grape 2.0** (`killer/characters/grapes_hero2.killer`,
`examples/grape2_benchmark.killer`).

### Technical gap analysis (inspected before building)

| Area | Existed (1.0) | Missing | Rewrite / build (2.0) |
|---|---|---|---|
| Rendering pipeline | CPU rasterizer, z-buffer, per-pixel smooth shading, PCF soft shadows, supersampling, radial studio backdrops, filmic grade, vignette | PBR shading, procedural detail, ACES, bloom, DOF, GPU | Extended in place: PBR + procedural noise detail + ACES + controlled bloom + DOF approximation; GPU wgpu renderer still v0.5 |
| Geometry | Primitives (sphere/box/cone/capsule/torus/cylinder/disc), high segments | Subdivision, bevel, smooth/weighted normals, LOD, mesh blending | Added `Mesh::subdivided`, `Mesh::rounded_box` (bevel), `recompute_smooth_normals`, `studio.lod(0..2)`; sculpted meshes still future |
| Materials/shaders | Color + shininess/clearcoat/subsurface/emissive, glossy plastic look | Roughness/metallic/specular, normal/height/AO, per-fruit skins, variation | Full PBR fields + presets (`grape_skin`, `apple_skin`, `dragon_skin`, `melon_rind`, cloth/leather/metal/eye/cornea/sunglass); procedural pores/bloom/variation in shader |
| Camera/lighting | Orbit camera, key/fill/rim, shadow map | Lens presets, DOF, motion blur, GI/HDR, area lights | DOF approximation + ACES + bloom now; GI/HDR/area lights with GPU v0.5 |
| Character generation | Killer `part()` assembly, loops, costumes, weapons | Rig, eyes detail, expressions, connected geometry | Skeletal rig + skin bindings, professional eye system, expression clips, overlapping connected cluster |
| Animation | Keyframe clips, smoothstep, scale keys, team poses | Skeletal FK/IK, walk/jump cycles, blending, facial | FK bone hierarchy + walk/jump/expression clips now; IK/blending/motion blur next |
| Tests/benchmarks | 22 unit tests (functionality) | Visual quality benchmark | Grape 2.0 standard benchmark scene + posters + scoring table below; tests prove function, posters prove quality |

### Grape 2.0 — what was built

- **Identity kept**: purple cluster, leaf hair, sunglasses (poster
  with and without), white gloves, purple sneakers.
- **Natural grape skin**: `grape_skin` PBR preset — per-grape seed
  variation, powdery bloom (roughness variation), procedural
  pores/micro normal detail, tuned subsurface (0.55).
- **Connected geometry**: overlapping cluster parented across
  Chest/Head bones, subdivided spheres, rounded-box bevels,
  weighted smooth normals — no joint gaps.
- **Professional eyes**: sclera, violet iris with radial rays,
  pupil, glossy cornea, double catchlights, eyelids, brows;
  expressions `expr_happy/determined/surprised/laugh` in Killer.
- **Skeletal rig**: Root→Pelvis→Spine→Chest→Neck→Head, arms
  (upper/forearm/hand), legs (thigh/shin/foot); `hero.bone(...)`,
  `hero.bind(part, bone, weight)` skinning records; FK posing —
  parts/weapons parented to bones never detach. Walk + jump
  cycles use the rig.
- **Cinematic lighting**: key/fill/rim, PCF soft shadows, ACES
  filmic tonemap, controlled bloom, DOF approximation.
- **Killer API additions**: `studio.lod`, `hero.material(part,
  preset, seed)`, `hero.pbr(...)`, `hero.bone/bind/expression/
  visible`, poster option `"no_sunglasses"`.

```sh
cargo run --release -- examples/grape2_benchmark.killer
# -> output/grape2_benchmark.png (eyes showcase, no sunglasses)
#    output/grape2_cool.png (sunglasses identity poster)
#    output/grape2_determined/surprised/laugh.png (expressions)
#    walk/jump shot snapshots + movie frames
```

### Visual benchmark vs top-company standard (honest scores)

| Test | Target | Grape 2.0 | Score |
|---|---|---|---|
| Geometry | No gaps/broken joints, organic sculpt | Connected subdivided cluster, bevels; still primitive-assembled | 7/10 |
| Materials | Realistic fruit skin variation | PBR + procedural pores/bloom/variation/SSS term | 7/10 |
| Eyes | Detailed reflections + expressions | Iris rays, cornea, catchlights, lids, 4 expressions | 7/10 |
| Lighting | Natural shadows/highlights | 3-point + soft shadows + ACES + bloom + DOF approx | 7/10 |
| Animation | Smooth walk/jump/fight | Rig FK walk/jump cycles; no IK/blending yet | 6/10 |
| Camera | Stable cinematic framing | Focus/orbit/poster framing | 7/10 |
| VFX | Controlled effects | Bloom/glow; particles/fire next | 5/10 |
| Performance | Consistent render timing | CPU renderer, posters slow; GPU v0.5 | 4/10 |

Remaining gap: sculpted subdivision meshes + painted textures,
true SSS/GI/HDR/area lights and IK/motion blur in the GPU
renderer (v0.5), particle/fire/fluid VFX (v0.4). Next priority:
apply Grape 2.0 systems to Apple King/Dark King, then VFX
particle engine.

## Killer 3.0 — World-Class Cinematic Engine (roadmap)

Preserve Killer 2.0; modular, independently-testable engines; no blind
rewrites. Product language is **Killer only** — the host crates are
Killer runtime internals, not a separate product identity.

| Month | Engines | Target |
|---|---|---|
| M1 | Geometry, PBR, Facial/Eyes, benchmark automation | Grape 2.0 master benchmark |
| M2 | Lighting, Camera, Render pipeline, Compositing | Cinematic still |
| M3 | Rigging/IK/FK, state machine, retargeting | Walk/jump/fight |
| M4 | Physics, Particles, Cloth, Fire/Smoke/Lightning | Battle effects |
| M5 | Terrain/World, Assets, Audio | Fantasy environment |
| M6 | Editor, Performance, AI assistant, Export/QA | Fruit Wars pipeline |

Grape 2.0 acceptance (before Apple/Dark migration): identity, natural
skin, connected geometry, detailed eyes, 8 expressions, skeleton,
walk, jump/land, cinematic lighting, 1080p reference, visual
regression + performance/memory reports. Standards (glTF/USD/EXR/
OCIO/OpenSubdiv/OpenVDB) will be integrated, not scratch-built.

### Code review + fix phase (engineering, measurable)

Inspect-first review of Killer 2.0; top concrete fixes:
- Geometry: sphere/capsule/torus primitives generated degenerate pole
  triangles and seam duplicates -> single-pole fans + wrap indexing;
  new `validate_mesh`/`validate_scene` (degenerate, non-manifold,
  boundary, invalid normals, duplicates, UV errors).
- Materials/color: authored sRGB colors were shaded as linear and
  ACES output written without sRGB encoding -> linear workflow
  (sRGB decode -> lighting -> ACES -> sRGB encode), retuned exposure.
- Shadows: fixed extent/bias + `y<1.35` height hack -> bounds-fitted
  shadow camera, slope-scaled bias, shadows at all heights.
- Animation: added two-bone IK solver (stable at full extension) and
  clip blending; foot-sliding/retargeting remain M3.
- Benchmark: `cargo run --release -- --benchmark` renders the fixed
  Grape 2.0 scene (540x675) and writes `benchmark_report.json/md`
  (mesh errors, frame ms, memory estimate, PSNR/SSIM vs baseline)
  plus `output/grape2_benchmark_after.png`.
- Known gaps: no UV channel (procedural materials only), no true
  SSS/GI/HDR, CPU renderer (~2s/frame at 1.14M faces — LOD/GPU is
  the performance frontier), VFX particles not yet, motion blur not
  yet. Visual scores remain self-assessed; benchmark metrics are the
  objective regression signal.

### Next engineering phase — performance, UV, facial, IK/state, acceptance

Measured on the fixed Grape benchmark (540x675, quality 1):

| Metric | Before | After |
|---|---|---|
| Faces | 1,139,232 | 72,964 |
| Frame time | 2,024.9 ms | ~425 ms |
| UV errors | 571,160 | 0 |
| Memory estimate | 28.54 MB | ~4.5 MB |
| SSIM vs baseline | 0.8245 | ~0.813 (UV texture change) |

- **Performance**: size-aware tessellation budget per part
  (`seg_budget` in the Killer API: silhouette error held constant,
  no blanket subdivision), node frustum culling (off-screen casters
  still shadow), backface culling (36,468 of 69,640 triangles),
  front-to-back sort for early-z, row-band triangle binning,
  transform-each-vertex-once. Culling stats in `benchmark_report.json`.
- **UV channel**: every primitive (sphere/capsule/box/torus/cone/
  cylinder/disc/rounded) generates 0..1 UVs with duplicated seams;
  subdivision interpolates UVs. Renderer samples procedural
  albedo/roughness/normal texture in UV space (seamless cylinder
  embedding + tangent-frame normal perturbation). Validation UV
  errors: 0.
- **Facial blendshapes** (`crates/killer-core/src/facial.rs`):
  per-vertex `MorphMesh` targets + `FacialController` channels
  (blink/smile/frown/brow_raise/brow_angry/jaw_open/cheek_raise),
  gaze, 8 expression presets, smooth expression lerp. Killer API:
  `hero.expression("laugh")`, `hero.blendshape("smile", 0.8)`,
  `hero.gaze(x, y)`.
- **IK + state machine**: `hero.ik(clip, upper, lower, time, l1, l2,
  reach, direction_deg)` writes two-bone IK keys (FK-verified to hit
  the target); Grape walk rebuilt with IK foot plants — foot-slide
  metric 2.90/2.01 -> 0.64/0.61 units/s. Animation state machine
  (idle/walk/run/jump/fall/land/attack/defend) with validated
  transitions + crossfade blending (no-pop test); Killer API
  `hero.state("walk")`. New stdlib clips: walk/run/fall/land/
  attack/defend.
- **Grape 2.0 acceptance**: `--benchmark` also renders
  `output/grape2_1080p.png` (1920x1080), `grape2_walk.png`,
  `grape2_jump.png`, `grape2_land.png` (IK plant) and
  `grape2_expressions.png` (8 expressions, 4x2 sheet); checklist +
  metrics in `benchmark_report.md/json`. Acceptance criteria met;
  Apple King/Dark King 2.0 migration is next.
- Tests: 34/34 (`cargo test --release`).

Remaining gaps: GPU renderer (true SSS/GI/HDR/area lights, motion
blur), particle VFX, sculpted meshes/painted texture maps, lip-sync,
retargeting, editor. CPU frame ~425 ms at 540x675 is still not
real-time; LOD budget + culling bought ~4.8x without visible loss.

## Framework phase: shared characters, Kings 2.0, particle VFX

- **Shared character framework**: a character is configuration only,
  written in Killer (`hero.config("body","apple")`, skin/armor/crown/
  weapon/iris/energy/... then `hero.build()`). Geometry, materials,
  face, rig and animation are shared engines; standard clips
  (idle/poster/walk/run/jump/attack/defend, IK foot plants) retarget
  across characters via the identical humanoid rig.
- **Grape 2.0 migrated** to framework config; its cluster geometry is
  the accepted geometry override (preserved exactly) and walk/run/
  attack/defend now come from shared framework clips
  (`grape.framework_walk()`). Production tessellation vs lod(3)
  silhouette SSIM >= 0.998 at front/side/back/45/close-up.
- **Apple King 2.0 / Dark King 2.0** (`killer/characters/apple_king2.killer`,
  `dark_king2.killer`): config-only framework builds — organic apple /
  dragon-fruit scale silhouette, PBR skin, armor, crown, detailed
  eyes + 8 expressions/gaze, full rig, Solar Blade / Void Staff.
  Posters, face-off, 5-angle and expression sheets in `output/`.
- **Particle VFX v1**: deterministic seeded simulation (emitter,
  lifecycle, velocity, gravity, turbulence, floor collision;
  fixed-step, frame-rate independent). Presets: solar_sword,
  void_portal, lightning, energy_shield, shockwave, energy_beam.
  Killer API: `hero.vfx(preset, seed, start, duration, x, y, z)` and
  `studio.vfx(preset, x, y, z, seed, start, duration)`, timeline-driven
  in movie frames. Battle still: `output/fruit_wars_vfx.png`.
- Run: `cargo run --release -- examples/fruit_wars2.killer --posters-only`
  and `cargo run --release -- --benchmark` (Grape + Kings + VFX report).
- Repo split: Killer language/API improvements belong in the Killer
  repo; Studio app code belongs in U-Aru `clicknmix-studio/`.

## Physics + rendering phase (Maya-gap closure, 2026-12-27)

Sai: "inka Maya range ki raledu, compare chala improve cheyali."
Honest comparison first, then the gap-closure work in this phase.

### Maya vs Killer Studio today (honest scores /10)

| Area | Maya | Killer today | Gap / closure plan |
|---|---|---|---|
| Viewport | 10 realtime GPU, manipulators | 1 offline CPU frames only | GPU viewport (wgpu) is the #1 gap; renderer trait ready |
| Modeling / sculpt | 10 full poly/sculpt/retopo | 3 procedural primitives, validation, LOD | Sculpt/subdiv surface, boolean, retopo, UV editor |
| Rigging | 10 joints, skinning, constraints | 5 humanoid rig, IK, blendshapes, retarget-by-framework | True skinning deformation (LBS/DQ), constraint nodes |
| Animation | 10 graph editor, layers, mocap | 5 clips, state machine, blending, foot-lock metric | Curve editor, layers, retargeting, mocap import |
| Materials | 9 Hypershade node graph | 6 PBR presets + procedural UV detail, GGX | Node graph, painted textures, UDIM |
| Lighting | 9 area/HDR/GI via Arnold | 6 3-point + area approx + env probe, PCF shadows | HDR env, GI, true area lights (GPU) |
| Rendering | 10 Arnold path tracing | 5 CPU GGX raster, SSS approx, passes, compositor, motion blur | GPU raster + path mode, denoise, EXR |
| Physics | 8 rigid/soft/cloth (nDynamics/Bifrost) | 5 rigid+constraints+cloth cape+debris, deterministic | Soft body, hair, fluid, fracture |
| VFX | 9 Bifrost particles/fluids | 5 deterministic particles, 6 presets | GPU particles, volumetrics, fire/smoke |
| Editor / UX | 10 full DCC UI | 2 Killer code only, no GUI | Editor shell: viewport, hierarchy, timeline, undo |
| Pipeline | 10 USD/glTF/plugins, studio-proven | 3 Killer scripts, benchmark reports, git | glTF/USD export, asset manager, project format |

What Killer already does differently: one-button character->movie in
our own language, deterministic seeded everything (same script =
same film), automated visual-regression benchmark, AI-ready
structured scene API. Maya range is years of work; the plan closes
the biggest gaps in order: GPU viewport -> sculpted geometry ->
skinning -> editor -> fluids/volumetrics.

### Built in this phase

- **Physics engine v1** (`crates/killer-core/src/physics.rs`):
  rigid bodies (sphere/capsule/bbox collision, gravity, restitution,
  friction, sleeping), distance/spring/anchor constraints, cloth
  cape sim (verlet, wind gusts, structural+shear constraints,
  self-collision approx, pinned shoulders), destruction debris
  bursts. Fixed timestep 1/120s, deterministic, frame-rate
  independent. Killer API: `studio.physics(g)`, `studio.debris(...)`,
  `hero.cloth(wind_x, wind_z, color)`.
- **Rendering quality jump**: proper GGX microfacet PBR (D*G*F,
  Smith geometry, Schlick fresnel, metallic F0 tint), improved SSS
  (wrap diffuse + backlight transmission + fresnel thickness),
  area-light approx (lobe widening + energy normalization, point
  light falloff), reflection-probe/env approx (gradient env sampled
  by reflection direction, roughness blur), temporal motion blur
  (shutter samples), render passes (beauty/depth/normal/emission,
  fixed near/far depth), compositor (bloom, anamorphic glare,
  depth fog, color grade exposure/temperature/saturation, film
  grain, vignette) via `studio.composite(...)`.
- **Camera**: lens presets 24/35/50/85mm (real full-frame FOV),
  DOF focus tracking + aperture (`studio.lens`, `studio.aperture`),
  cinematic camera paths (`studio.camera_key(t,x,y,z,tx,ty,tz,lens)`
  smootherstep + crane lift), impact shake (`studio.shake`) +
  handheld drift, deterministic.
- **10-second Fruit Wars battle** (`examples/fruit_wars_battle10s.killer`):
  Apple King vs Dark King at the castle, 6 story beats with
  captions, 10 VFX timeline instances, 2 cloth capes, 3 debris
  bursts (104 bodies), camera path 24->85->24mm, 3 impact shakes.
  120 frames rendered to `output/battle10s/` (640x360, ~87s incl.
  posters); contact sheet `output/battle_10s_sheet.png`, passes
  `output/battle_passes.png`, motion blur `output/battle_motion_blur.png`.
  Frame time ~526ms avg at 640x360 quality 1 (CPU offline honest:
  ~63s render for 10s of film at 12fps; realtime needs GPU).
- Tests 39 -> 52 (physics 6, camera 3, renderer 3, VM 1 new).

## GPU viewport + Missing-6 phase 2 (2026-12-27)

Sai: "Ha mama start cheyu" — next priority after the missing-6
audit. Tests **68 -> 81 pass**.

- **Viewport navigation** (`crates/killer-core/src/viewport.rs`):
  orbit/pan/zoom/fly camera with pitch/distance clamps,
  front/side/top/perspective presets, frame-bounds, wgpu-clip
  view/projection matrices, screen-ray picking (sphere +
  triangle), transform-gizmo drag math (axis-constrained
  translate/rotate/scale), shading/overlay/selection state,
  redraw-on-dirty, adaptive internal resolution toward 60fps.
  This replaces the placeholder viewport-nav logic.
- **GPU renderer staging** (`crates/killer-render/src/gpu.rs`):
  scene -> draw items with world transforms, interleaved
  vertex/index buffer packing, 112-byte uniform buffer
  (view-proj/camera/light) in wgpu layout, WGSL viewport shader
  (GGX + wrap diffuse + rim, filmic), mesh-buffer cache with
  dirty-only re-upload policy, `ViewportRenderer` with adaptive
  resolution. **Honest limit:** this VM has no GPU device
  (`/dev/dri` absent), so no wgpu device runs here — the
  viewport draws through the CPU renderer as fallback with the
  same API; wgpu device creation is the remaining step on a
  GPU machine. Nothing claims GPU execution that did not happen.
- **Boolean caps** (`modeling.rs`): box difference/intersection
  now cap the cut (grid cells on interior cut planes tested
  point-in-mesh by ray parity). Closed solids: cube minus half
  box signed volume = 4.0 exact, quarter cut = 6.0. Curved
  silhouettes stair-step at grid resolution (adaptive 4..24).
- **Hair ribbon/tube** (`hair.rs`): camera-facing tapered
  ribbons (double-sided, UV along strand) and parallel-transport
  tube strands for close-ups.
- **Compositor execution** (`compositing.rs` + `gpu.rs` + CLI):
  graph validation, `from_spec("beauty>bloom:0.8,0.6>grade:...")`
  parser, execution stats (nodes/cache hits), HDR image <->
  display bytes, and CLI execution over captured
  beauty/depth/normal/emission passes.
- **Killer natives**: `studio.model(name, op, color, x,y,z,
  size, detail)` (beveled_box/box/sphere/cone/cylinder/cut_box),
  `studio.sculpt(name, brush, cx,cy,cz, radius, strength,
  dx,dy,dz)`, `hero.hair(count, length, color, thickness,
  head_y, head_radius)`, `studio.viewport(yaw, pitch, distance,
  target_y, lens)`, `studio.comp_graph(spec)`. Example:
  `examples/k_studios_missing6.killer` (rendered + visually
  checked: modeled props, hair, viewport framing, comp look).
