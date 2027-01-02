# Killer language and VM changes

Every change to `crates/killer-vm` and `crates/killer-core` since the import (see `PROVENANCE.md`).
Each one is a separate commit, so it can be cherry-picked back. File paths match the source repository.

Compatibility gate: `crates/killer-vm/tests/compat_examples.rs` runs every existing example and compares the
full plan and scene with digests recorded from the unmodified crates.

## 1. Error messages name the line and suggest names

- **What:** errors start with `line N:`, or `file.killer, line N:` inside an `include`. Unknown methods and
  variables get `did you mean '...'?` when a known name is close.
- **Why:** the studio shows script errors to the person who writes the movie; without a line they cannot be fixed.
- **Tests:** `errors_name_the_line_and_suggest_a_name`, `errors_in_included_files_name_the_file`.
- **Compatibility:** only the text of errors changed; no script that ran before is affected.

## 2. Lists, named arguments, `true` and `false`

- **What:** `[a, b, c]` makes a list (usable in `for`), `call(name = value)` passes a named argument
  (`Value::Named` for the host), `true` / `false` are 1 / 0.
- **Why:** a scene node has many optional settings; `light("Sun", color = [1, 0.9, 0.8], intensity = 2)` can be
  read and edited, a row of 14 bare numbers cannot.
- **Tests:** `lists_named_arguments_and_booleans`.
- **Compatibility:** `[` and `name =` inside a call were syntax errors before. A script's own variable called
  `true` or `false` still wins.
- **Limit:** expressions and blocks may nest 100 levels deep; deeper ones overflowed the stack before.

## 3. Stage: scenes written node by node

- **What:** new `studio` methods `picture`, `backdrop`, `world_light`, `render_camera`, `material`, `mesh`,
  `group`, `object`, `light`, `stage_camera` (module `killer-vm/src/stage.rs`, with an example at its top). Each
  one that makes something returns its id, so it can be used as `parent =`, `mesh =` or `material =`. Rotation is
  `rotate` (degrees), `look_at` or `turn` (quaternion). Results are in `MoviePlan::stage`.
  `StageDef::to_killer()` writes a stage back as Killer text; running it gives an equal stage, bit for bit.
  `run_killer_stage()` runs text that may not `include` other files.
- **Why:** Killer-first rule: scenes, sets, lights and cameras are `.killer`, not Rust. The studio saves its
  projects in this form and starts new projects from `killer/studio/starter.killer`.
- **Tests:** module `stage::tests` (parse, write-back, 200,000 random numbers, error texts, use inside a movie script).
- **Compatibility:** only new method names. A script without `studio.play` is now accepted when it has a stage;
  before, every such script was an error.

## 4. Timeline: clips, tracks, shots and the movie

- **What:** blocks `clip "name" { ... }`, `track property of item { key time, value, curve }`, `shot "name" { ... }`
  and `movie { ... }` (module `killer-vm/src/timeline.rs`, with an example at its top; model and curve maths in
  `killer-core/src/timeline.rs`). Curves: `linear`, `ease_in`, `ease_out`, `ease_in_out`, `smoother`, `step`,
  `bezier(x1, y1, x2, y2)`. A shot plays clips over each other (`at`, `from`, `for`, `speed`, `weight`, `fade_in`,
  `fade_out`, `loop`, `add`) and may have its own `camera`, `backdrop` and `world_light`. The movie joins shots with
  hard cuts or `dissolve seconds`, and may declare `frame_rate` and `duration` (checked against the shots).
  `studio.effect(...)` places particles, debris and hanging cloth in movie time. `StageDef::to_killer()` writes all of it.
- **Why:** Killer-first rule: animation, shots and the cut of the film are text.
- **Tests:** `timeline::tests` in both crates (curves, write-back, 30 error texts with line numbers, cut and shuffled input).
- **Compatibility:** the words have a meaning only inside such blocks, and at the start of one (`clip "x"`, `shot "x"`,
  `movie {`), where every script failed before. Variables named `shot`, `key`, ... still work.

## 5. `if`, `else` and comparisons

- **What:** `if condition { ... } else if ... else { ... }`; `<`, `<=`, `>`, `>=`, `==`, `!=`, `and`, `or`.
- **Why:** needed to describe character bodies in Killer.
- **Tests:** `if_else_and_comparisons`.
- **Compatibility:** these characters were errors before. Variables named `if`, `or`, `and` can still be assigned.

## 6. Shapes, surfaces, parts and content files

- **What:** `Scene()` starts a set (`sky`, `world_light`, `backdrop`, `light`, `part`); `hero.node("Head")` finds a part
  and `.part("Name", shape, surface, at =, euler =, scale =)` adds one below it. Shapes: `sphere`, `ball`, `box`,
  `cone`, `capsule`, `torus`, `cylinder`, `disc`. Surfaces: `matte`, `shiny`, `glowing`, `surface("preset", colour)`,
  each with named changes; `shade(colour, factor)`. Clip rows: `hero.keys`, `shifts`, `turns`, `grows`, `ik_walk`.
  `studio.handheld`, `studio.cape_shape`, `studio.effect_preset`, `effect_ring`, `effect_beam`, `effect_bolt`.
  `list[number]` reads a list. Modules `killer-vm/src/parts.rs` and `content.rs`.
- **Why:** Killer-first rule. The castle, forest and hero stages, the character body with its crowns and weapons, both
  clip libraries, the effect presets, the cape and the hand-held camera were Rust; now they are files in
  `killer/sets`, `killer/bodies`, `killer/animations` and `killer/studio`, read when the program runs
  (`KORE_STUDIO_KILLER`, then a `killer` folder next to the program, then the source folder, then a built-in copy).
  A new set, body, crown or weapon is a new file.
- **Tests:** `tests/content.rs`: 67 digests, recorded from the Rust code before the move, are unchanged.
  `tests/moved_content.rs`: the 13 killer-core tests of that content, same names and assertions.
- **Compatibility:** all names keep their meaning; an unknown environment is still the forest. Content files
  calculate with 32-bit numbers so that formulas give the same bits as before; other scripts still use 64-bit ones.
- **Removed from killer-core:** `clip_library`, `find_clip`, `standard_clips`, `standard_rig`, `build_character`,
  `watermelon_superhero`, `Scene::studio`, `magic_forest`, `dark_castle`, `Emitter::preset` (now in
  `killer_vm::content`). `build_vfx_node` takes an emitter instead of a name.

## Branch studio-killer-l2: embedding hook, range limit, new modules

Merge note: everything except the first two items is in NEW files (`host.rs`, `stdlib.rs`, `commands.rs`, `evaluation.rs`),
so a merge with other language branches touches `lib.rs` only at the points below.

### L2.1 Host hook (the only syntax-free language change)

- **What:** `pub trait Host { call(name, args) -> Option<Result<Value>>; tick() -> Result<()> }` and
  `run_hosted(source, vars, host)`. `Interpreter` has one new field `host: Option<Box<dyn Host>>`; unknown function
  calls go to the host (just before the final "unsupported call" error); `tick()` runs at every `for` iteration and every call.
  `interpret()` takes a `host` argument (`None` from the two existing callers).
- **Lines in `lib.rs`:** module list (`commands`, `evaluation` behind the feature, `host`, `stdlib`), the `pub use`, the field, `tick`,
  two `self.tick()?` calls, one match arm, the `interpret` signature and constructor.
- **Why:** editor commands need Rust functions, cancel and time limits without making the language know the Studio.
- **Tests:** `killer-vm/src/commands.rs` tests, `studio-killer/tests/commands.rs`.
- **Compatibility:** movie and stage scripts pass `None`; behaviour and the six example digests are unchanged (`compat_examples`).

### L2.2 `range` is limited to 10,000,000 items

- **What:** `range(a, b)` with more items is the error `range is limited to 10000000 items`.
- **Why:** a range is a list in memory; `range(0, 1e12)` froze the process before any tick could run.
- **Test:** `audit_capabilities::supported_range_is_bounded`. **Compatibility:** no existing script comes near the limit.

### L2.3 New modules (no change to the movie grammar)

- `stdlib.rs`: `floor ceil round min max pow clamp lerp pi radians len seed rand rand_range` for hosted scripts only.
- `commands.rs`: file-level `command NAME "Label" { param ...; body }` and `panel NAME "Title" for COMMAND { widgets }`, parsed by
  a separate scanner that keeps file line numbers; functions `mesh_new mesh_vertex mesh_tri mesh_quad mesh_box mesh_translate
  mesh_scale mesh_displace mesh_vertex_count node_add node_exists node_position node_move node_remove log fail`.
- `evaluation.rs` (feature `evaluation`): `input NAME { number }` and `computed NAME { depends_on a, b; ... emit(x) }`.
- **Rule followed:** no new syntax inside the movie grammar; functions, types and loops were not added (see `KILLER_AUDIT.md`, missing 1-4).

## 7. Sound: generated sounds, audio tracks and the mix

- **What:** blocks `sound "name" { duration, tone, noise }`, `audio "name" { bus, gain, pan, play }` and
  `mix { music, effects, voice, master }` (module `killer-vm/src/audio.rs`, with an example at its top; model in
  `killer-core/src/audio.rs`, held in `Timeline::audio`). `play` takes a sound, a file below the project folder or a
  name from the new content file `killer/studio/sounds.killer`, and may be bound to a shot. `StageDef::to_killer()`
  writes all of it.
- **Why:** Killer-first rule: which sounds a film has, when they play and how they are mixed is text.
- **Tests:** `audio::tests` (meaning, write-back, 25 error texts with line numbers, cut and shuffled input).
- **Compatibility:** the words have a meaning only at the start of such a block (`sound "x"`, `audio "x"`, `mix {`),
  where every script failed before, and inside it. Variables named `sound`, `audio`, `mix`, `gain`, ... still work.
- **Limit:** files are given as `folder/name.wav`; paths that leave the project folder are refused.

## 8. Colour names and material presets are files

- **What:** `killer/libs/colors.killer` (`studio.color("name", [r, g, b])`) and `killer/libs/materials.killer`
  (`studio.surface_preset("name", roughness = ..., ...)`), read at run time like the other content files. New colours
  and surfaces are new lines. Both calls are only allowed in these files.
- **Why:** Killer-first rule; both were `match` tables in Rust.
- **Tests:** `tests/library.rs`: digests of 49 colours and 13 presets, recorded from the Rust code before the move, are
  unchanged; another colour gives another scene without a build; mistakes name file and line.
- **Compatibility:** all names keep their bits. An unknown colour is still grey, an unknown surface still shiny.
- **Removed from killer-core:** `Material::preset` (now `killer_vm::content::surface`). `Cloth::to_node` takes the
  surface instead of a colour.

## 9. Effects of shots, captions, cards, empty shots

- **What:** in a `shot`: `effect "name", ...` (the settings of `studio.effect`; `start` counts from the start of the
  shot), `caption text at time for seconds { ... }` and `empty` (the objects of the scene are hidden). Settings of a
  caption: `style`, `font`, `size`, `weight`, `position`, `width`, `align`, `color`, `outline`, `outline_color`,
  `plate`, `enter`, `leave` (movements `cut`, `fade`, `rise`, `drop`, `grow`, `type`). Outside of the shot:
  `caption text at "Shot"/time`. `card "kind", "line", "line", duration = 4` in the movie or outside makes a shot from
  a file of `killer/cards`. Styles are in `killer/libs/captions.killer`.
- **Library files that are stages:** `killer/libs/primitives.killer` (Add menu), `effects.killer`, `skies.killer`,
  `captions.killer`; loaded by `content::primitives`, `effect_templates`, `skies`, `caption_styles`, `card`.
- **Why:** effects must follow their shot when the film is cut; titles and subtitles are text and belong in the script.
- **Tests:** `d1_...` and `d3_...` in `timeline::tests` (write-back, error texts with lines, cut and shuffled input);
  200 random projects with all of it in `studio-killer`.
- **Compatibility:** the words have a meaning only inside a shot or movie, and outside where a text follows
  (`caption "x"`, `card "x"`), where every script failed before. `studio.effect` still means movie time. Styles and
  cards are written back as plain settings, so a later change of a library file does not change a saved film.
  Unlike elsewhere, an unknown colour name in a caption is an error.

## 10. Rigs: bones, IK, weights, poses and cycles

- **What:** blocks `rig "name" { root, bone, ik, body, weights, pose }` and `cycle "name" { rig "..." kind "walk" stride 1.1 }`,
  the line `pose time, "Rig", "Pose", curve` inside a clip, `studio.rig_node("Rig", "bone or IK chain")`, and meshes with
  `shape = "capsules", parts = [...]` (module `killer-vm/src/rigging.rs`, with an example at its top; model in
  `killer-core/src/skeleton.rs`). Bones, IK targets and poles are nodes, so all tracks work on them. `weights` without
  a block are worked out from the bones; with a block they are written vertex by vertex. `StageDef::to_killer()`
  writes all of it. A pose line and a cycle become plain keys. Walk, run and jump are `killer/animations/cycle_*.killer`
  (they use `studio.setting`, `cycle_seconds`, `move_key`, `turn_key`); a new kind is a new file. The test character is
  `killer/rigs/biped.killer`.
- **Why:** Killer-first rule: skeletons, skin weights, IK chains, poses and cycles are text.
- **Tests:** `tests/rigs.rs` (nodes and keys, write-back, 37 error texts, cut and shuffled input), `skeleton::tests`.
- **Compatibility:** the words have a meaning only inside such blocks and in `rig "x"` / `cycle "x"` at the start of a
  line, where every script failed before. Variables named `rig`, `bone`, `pose`, ... still work.

## 11. Lamps, lenses, exposure and the film look

- **What:** `light(kind = "sun" | "point" | "spot" | "area", lumens = , lux = , kelvin = , range = , cone = , soft = ,
  size = [w, h], cascades = )`; `stage_camera(lens = mm, sensor = mm, fstop = , focus = metres or [x, y, z], shutter = ,
  vignette = , exposure = stops)`; `studio.film_look(bloom = , threshold = , sky_light = true)`. New tracks: `fstop`,
  `focus`, `exposure` of a camera, `kelvin`, `cone` of a light. Data, limits and formulas: `killer-core/src/optics.rs`.
- **Why:** Killer-first rule: light, lens and focus pulls of a shot are text.
- **Tests:** `optics::tests`, `lamps_lenses_and_the_look_are_text`, `mistakes_with_lamps_and_lenses_are_explained`.
- **Compatibility:** only new named settings, all left out of written text at their default. `intensity` lights are
  unchanged; `lumens` / `lux` switch a light to physical units. `StageLight::point` became `StageLight::kind`.

## 12. Particle recipes: `emitter`

- **What:** `studio.emitter("recipe", "layer", rate = , burst = , from = , life = , size = [...], color = [...], ...)`
  adds a layer to a recipe; `studio.effect("Fire", emitter = "recipe", at = , start = , for = , seed = , scale = ,
  strength = )` places it. Modules `killer-vm/src/emitter.rs` and `killer-core/src/particles.rs`; ready recipes (fire,
  smoke, sparks, magic_burst, dust, rain, explosion) in `killer/studio/particles.killer`.
- **Why:** effects are content. Every particle is a formula of seed and time, so scrubbing needs no simulation from the
  start.
- **Tests:** `particles::tests`, `emitter::tests`.
- **Compatibility:** new method and new setting only; `particles = "preset"` effects are unchanged.
## 13. World, bodies and simulations

- **What:** blocks `world { terrain, sky, scatter, prop, weather }`, `body node { ... }`, `constraint "name" { between a, b
  ball | hinge }` and `simulate "clip" { ... }` (module `killer-vm/src/world.rs`, with an example at its top; model and
  checks in `killer-core/src/world.rs`). Results are in `StageDef::world`; `to_killer()` writes them back.
  `terrain` can start `from "meadow"`, a file in `killer/terrains`. Props are files in `killer/props`; each gets the
  list `r` of 64 random numbers and its `variant`. Sky colours, skies and weather are in `killer/studio/world.killer`
  (`studio.sky_key`, `sky_preset`, `weather_preset`, for that file only).
- **Why:** Killer-first rule: environments, placement of props, weather and physics setups are text.
- **Tests:** `world::tests` (write-back, 21 mistakes with their line, text cut at every place, every content file).
- **Compatibility:** the words have a meaning only at the start of a block (`world {`, `body x {`, `constraint "x"`,
  `simulate "x"`), where every script failed before, and inside these blocks. Variables with these names still work.
  A script with only a world is now accepted.

## 14. Shape `piece`

- **What:** `studio.object("Piece " + i, shape = "piece", size = [8, 2.6, 0.45], pieces = 60, seed = 5, piece = i)` is one
  convex piece of a box broken into `pieces`, at its place in the box. A loop over `piece` gives the whole box.
- **Why:** a wall that falls is text, not stored triangles.
- **Tests:** `w14_the_film_is_saved_and_loaded_without_a_change` (studio-cli), `w11_pieces_fill_the_box...` (studio-physics).
- **Compatibility:** a new value of `shape`; it was an error before.

## 15. One `killer-core`

- **What:** the copy in `kore-studio/crates/killer-core` is gone; all crates use `clicknmix-studio/crates/killer-core`. Its own
  modules moved there: `audio`, `optics`, `particles`, `skeleton`, `timeline`, `world`, and the file-driven effects as `effects`
  (`vfx` there are fixed presets). `ik_leg_keys` takes a `Gait` in both.
- **Why:** two engines meant every improvement was made once and missed once.
- **Kept for existing films:** `Material::glossy` has the numbers `shiny` had; `CharacterConfig::validate_sizes` accepts bodies
  that are files; `hero.bind` may be repeated or heavier than 1; `Cloth::to_node_of` takes a surface.
- **Different on purpose:** faces. Blinks close the eye, teeth and lips follow the smile, and movement follows the size of the face.
- **Tests:** `compat_examples.rs` and `content.rs`, with the digests recorded at the import. `tests/recorded` leaves out fields
  the engine has gained since, only while they hold the value that does nothing.
- **Still two:** `killer-vm`. Each workspace has its own version of the language.

## 16. Films in the ClickNMix language, and `opacity`

- **What:** a file that KORE's language does not understand is read with the ClickNMix language (`clicknmix-vm` is that crate,
  also called `killer-vm`) and turned into the same plan: `studio-import/src/clicknmix.rs`. What cannot be shown yet is listed.
  If both fail, both messages are given. Surfaces have a twelfth setting, `opacity` (1 when left out), which can be animated.
- **Why:** one studio for all films. The list of what is missing is in `K_STUDIOS.md`.
- **Tests:** `clicknmix_films_move_like_their_script`, `clicknmix_glass_stays_see_through`,
  `a_film_no_language_knows_names_the_problem` (studio-import), `see_through_*` (studio-render).
- **Compatibility:** a script that KORE's language reads never reaches the other one. `opacity` is only written when it is not 1.
- **Package names:** there are two crates called `killer-vm`; on the command line write `-p killer-vm@0.2.0` for KORE's.

## 17. Surface patterns, wear, folds, and real holes

- **What:** surfaces have `pattern = "melon_stripes"` (20 of them, `killer_core::scene::PATTERN_NAMES`) with `detail` and `pore`, and
  `wear`, `sheen`, `fold_shade`, `fold_freq`, `curl_shade`. They work in `studio.material`, `studio.surface_preset` and `hero.material`.
  `killer/libs/materials.killer` has 22 new surfaces that use them, such as `watermelon_skin`, `denim`, `knit`, `stone` and `armor`.
- **Carves** of ClickNMix films (mouths, eye sockets, panels) are cut into the mesh: `killer_core::carve`. The wall of a hole is a
  child named `"<part> cavity 1"`.
- **Why:** fruit without its skin and faces without a mouth are not the film that was written.
- **Tests:** `every_surface_finish_shows_and_none_breaks` (studio-render), `carve::tests` (killer-core: no crack at the rim),
  `clicknmix_mouths_are_holes_and_skins_have_patterns` (studio-import), `d8_...` (studio-app: one undo step each), `mistakes_are_explained`.
- **Compatibility:** the old entries of `materials.killer` are unchanged (`melon_rind` stays plain), and the new settings are only
  written when they are used. A pattern cannot be animated; its strength can.

## 18. Living characters

- **What:** breathing, blinking, faces that change, layered clips, dance, `mode("cute")` and the soft change from one `studio.play`
  to the next of ClickNMix films. Where the cast stands at a moment is decided in one place for both programs:
  `clicknmix-studio/crates/killer-vm/src/perform.rs` (`MoviePlan::pose_cast`), moved there from the ClickNMix command line.
- **How:** the importer looks at the cast once per frame and keeps the keys it needs (within 0.1 mm), one clip per character and
  shot, so that everything can be edited on the timeline. Films that only play clips keep their clips as they were written.
- **Tests:** `clicknmix_characters_are_alive`, `a_blink_closes_the_eye_and_a_fade_has_no_jump` (studio-import), `perform::tests`
  (ClickNMix `killer-vm`). 15 ClickNMix films were rendered before and after the move: all frames are the same bytes.

## 19. Fine light

- **What:** `studio.film_look(fine_light = true, corners = 0.8, softness = 0.6, temperature = 0, saturation = 1, grain = 0)`.
  Corner shadows are ground truth ambient occlusion from the depth of the picture (`occlusion.wgsl`); the sun always gets 4 shadow
  maps and an edge that grows with the distance; the last three change the finished colours. New surface pattern `studio_floor`:
  the floor shows the painted backdrop, shadows and, by `detail`, a pool of light.
- **ClickNMix films** bring `studio.composite`, `post`, `rich` and `aperture` along (`clicknmix.rs`, `finish`). The camera is in
  focus where it looks. Open sets get 0.45 stops less light, because all their lights add up.
- **Why:** things without contact shadows float, and light without shadows in the corners makes everything look like plastic.
- **Tests:** `studio-render/tests/fine.rs` (corners, clean flat floors up to the border, shadow edges, studio floor, colours, grain),
  `clicknmix_films_bring_their_picture_settings` (studio-import), `lamps_lenses_and_the_look_are_text`.
- **Compatibility:** off unless a film asks for it. The shaders for it are separate (`FINE`), so the pictures of other films keep
  their bits, and the new words are only written when they are used.

## 20. Sculptures, paint and sheets

- **What:** `shape = "sculpture"` for `studio.mesh` and `studio.object`: round forms that melt into one smooth skin, as muscles do.

  ```
  studio.object("Arm", shape = "sculpture", detail = 120, forms = [
    ["limb", [0, 0, 0], [0.6, -0.3, 0], [0.16, 0.12]],
    ["ball", [0.3, -0.06, 0.05], [0.2, 0.13, 0.13], [0, 0, -27], 0.08]],
    paint = [[[0.7, 0.1, 0.1], 0.03, [["ball", [0.3, 0, 0.1], 0.1]]]])
  ```

  | Form | Values |
  |---|---|
  | `ball` | middle, half sizes, turn in degrees, blend |
  | `limb` | start, end, thickness at both, blend |
  | `box` | middle, half sizes, turn, blend, round |
  | `tube` | points of a smooth curve, thickness (one, or one for every point), blend |
  | `outline` | `[x, y]` points of a closed curve, depth in Z from and to, how much wider, blend; a point given twice is a sharp corner |

  `cut` before the name takes the form away, `keep` leaves only what is inside it. `paint = [[color, soft, forms], ...]` colours the
  skin inside forms; the colour is linear and can have a fourth value, how much it covers. `detail` is the number of cells along
  the longest side, 8 to 320.
- **Sheets:** `shape = "sheet", rows = [[[x, y, z], ...], ...], thick = 0.02, detail = 6`: cloth and leaves through rows of points.
- **Cape bones:** `weights cape, grid = [["Top 1", "Top 2"], ["Hem 1", "Hem 2"]]` in a `rig` block: rows and columns of bones behind a
  sheet. Every point of the cloth follows the four bones around it, softly. Any number of rows and columns.
- **Lists** can be joined: `a + b`. This was an error before.
- **New surface pattern** `melon_rind`: torn light stripes with veins on a dark rind.
- **How:** `killer-core/src/sculpture.rs` (surface nets on the distance to the forms, on all cores, the same result on any computer
  with the same arithmetic) and `sheet.rs`. In a project the result is stored as triangles, as with `capsules`; painted meshes need version 2 of the
  project file, projects without paint are still written as version 1.
- **Tests:** `sculpture::tests`, `sheet::tests` (killer-core), `sculpting::tests` (killer-vm), `paint_covers_the_material_and_only_there`
  (studio-render), `r13_card_and_processor_give_the_same_picture` (paint stays on a skin that bends), project round trips with painted meshes.
- **Example:** `examples/watermelon_cape.killer`: a hero with bones in arms, legs, boots and cape, who winds up and strikes.

## 21. Fog and light streaks

- **What:** `studio.film_look(fog = 0.02, fog_start = 6, fog_color = [0.5, 0.45, 0.7], glare = 0.3)`. `fog` is per metre from
  `fog_start` on and covers things, not the backdrop; its colour is meant as it looks in the picture. `glare` draws thin streaks to
  the left and right of very bright places (`threshold`), as a wide film lens does. A large lamp draws one from its middle.
  Both work with and without `fine_light`, and a world (`studio.world`) keeps its own haze as well.
- **ClickNMix films** bring both along: the fog of the set or of `studio.composite`, whichever is stronger. Films in front of a
  studio wall have no fog.
- **Tests:** `fog_covers_what_is_far_away`, `bright_lamps_draw_streaks_to_the_sides` (studio-render),
  `clicknmix_films_bring_their_picture_settings` (studio-import), `lamps_lenses_and_the_look_are_text`.
- **Compatibility:** off unless a film asks for it; the new words are only written when they are used.

## 22. Gloss and backdrop glow of ClickNMix films

- **What:** `studio.rich` of a ClickNMix film comes along completely: a coat of lacquer on fruit, tighter highlights, more light
  through soft skin, stronger colours, and a brighter backdrop behind the cast. Its lights came along before.
- **Different on purpose:** the stronger colours are for the cast only. On grass and sand they glared.
- **How:** `enrich` in `studio-import/src/clicknmix.rs` changes the materials when the film is opened, so they can be edited.
- **Tests:** `rich_makes_fruit_glossy_and_leaves_cloth_alone`.

## 23. Dimensional breach in 3D, 4D and 5D

- **What:** `studio.film_look(breach = 0.8, breach_dims = 5, breach_size = 0.5, breach_color = [0.2, 0.9, 1])`.
  A glowing cube tears into the finished picture and turns through itself as frames pass, with a rippling torn
  ring and colour split at the tear. `breach_dims` picks the dimension engine: 3 is a cube (8 corners, 12 edges),
  4 a tesseract (16 corners, 32 edges), 5 a penteract (32 corners, 80 edges). Each is turned in planes that mix
  its highest direction in, then projected down one dimension at a time (`hypercube_projected` in
  `killer-core/src/optics.rs`, the same sums in `film.wgsl`).
- **Film settings:** "Dimensional breach" rows set strength, size, dimensions and colour.
- **Tests:** `breach_cubes_have_their_corners_and_edges`, `breach_projection_stays_bounded_and_moves` (killer-core),
  `lamps_lenses_and_the_look_are_text` (the words round-trip, 5D included).
- **Compatibility:** off unless a film asks for it; a breach without `breach_dims` is the 4D tesseract, and
  `breach_dims` is only written when it is not 4.

## 24. ASCII code art and sound-reactive visuals

- **What:** `studio.film_look(ascii = 0.9, ascii_cell = 8, ascii_color = [0.5, 1, 0.75], pulse = 0.7,
  pulse_color = [1, 0.5, 0.25])`. `ascii` redraws the finished picture character by character
  (` .:-=+*#@`, nine 3-by-5 glyphs, each denser than the one before; brighter cells earn denser
  characters). `pulse` draws rings running out from the middle, bass/mid/high bars along the bottom and
  a glow, driven by the film's own soundtrack at that frame; silence rests them, and a loud moment also
  thickens the ASCII characters when both are on.
- **How:** glyphs in `killer-core/src/optics.rs` (`ASCII_GLYPHS`, `ascii_glyph`, `ascii_ink`), the same
  patterns in `film.wgsl`. Soundtrack levels in `killer-core/src/audio.rs` (`Audio::levels_at`, reached
  through `Timeline::audio_levels`): generated sounds count exactly from layer envelopes, pitches, gains
  and shot binding; a played file counts by gains and fades alone, spread over the bands — an estimate,
  labelled as one in the code. The renderer feeds level and bands through the film uniform
  (`lights.rs`/`lights.wgsl`).
- **Film settings:** "ASCII code art" (strength, character size, colour) and "Sound pulse" (strength,
  colour) rows.
- **Tests:** `ascii_glyphs_fill_up_with_brightness` (killer-core optics), `levels_follow_the_soundtrack`
  (killer-core audio), `lamps_lenses_and_the_look_are_text` (the words round-trip).
- **Compatibility:** off unless a film asks for it; the new words are only written when they differ from
  the usual look.

## 25. Bending skin of ClickNMix characters

- **What:** `hero.skin` and the arms, legs and trunk of `hero.human` become a rig of the project, one per character, with the parts as
  bones. It can be edited like any other rig.
- **Different on purpose:** dual quaternions keep joints round. ClickNMix pushed the skin outwards instead, so the two differ a
  little inside a joint and are equal everywhere else.
- **Not missing:** parts tied with `hero.bind` follow one bone in ClickNMix as well, so this is no longer listed as left out.
- **How:** `add_part_skins` in `studio-import/src/rigs.rs`.
- **Tests:** `clicknmix_skin_bends_at_the_joints` compares every point of the skin with the ClickNMix engine.

## 26. Posters: a shot as a picture

- **What:** `picture 1080, 1350, at = 0.5` in a shot says that it is also a picture of that size, taken 0.5 s into the shot.
  Defaults: 1080 x 1350, `at = 0`. Sides go from 16 to 8192. A shot that the movie does not use is a poster only.
- **Command line:** `posters <project | script> --out DIR` writes every such shot as a PNG file, `picture <project | script> out.png --at SEC`
  one moment of the film.
- **In the window:** "Poster" on the Shot panel, a row of posters on the Shots tab, "Save this moment as a picture" and "Save all
  posters" in the File menu.
- **Old films:** `hero_poster`, `team_poster`, `faceoff_poster`, `carousel` with `poster_camera`, `poster_target`, `poster_shift`,
  `frame_all` and `poster_size` become such shots, each with its own camera. Of `breakdown` only the final picture is made.
- **How:** `Still` in `killer-core/src/timeline.rs`, `studio-import/src/posters.rs`, `still` and `stills` in `studio-killer/src/film.rs`.
- **Tests:** `posters_become_shots_that_the_film_does_not_use`, `every_script_can_have_posters_and_pictures`,
  `a_moment_becomes_a_poster_beside_the_film`, `blocks_become_a_timeline`.
- **Compatibility:** `picture` is a new word; a film without it is written and drawn as before. Importing an old film with posters
  adds shots, cameras and sometimes a hidden set to the project.

## 27. Black bars, contrast and full motion blur

- **What:** `studio.film_look(contrast = 1.1, letterbox = 2.39, blur_steps = 8)`. `contrast` is 1 when left out. `letterbox` is the
  width of the picture by its height between the black bars, 0 for none. With `blur_steps` of 2 or more, that many moments while the shutter is open are drawn and
  averaged as light, so arms and legs blur and not only the camera. The camera needs a `shutter` angle.
- **In the window:** "Contrast", "Black bars" and "Motion blur steps" in the film settings.
- **Cost:** a picture with 8 steps takes about 8 times as long. The preview in the window draws one step.
- **How:** `frames_at` in `studio-killer/src/film.rs`, `Offscreen::render_frames` and `Image::joined` in `studio-render`.
- **Tests:** `bars_and_contrast_are_in_the_finished_picture`, `what_moves_is_blurred_when_the_film_asks_for_steps`.
- **Compatibility:** off unless asked for.

## 28. Fades of a shot, and camera moves of ClickNMix films

- **What:** `fade_in 0.5` and `fade_out 1` in a shot, in seconds. The picture comes out of black and goes into it, captions with it.
- **In the window:** "From black" and "To black" on the Shot panel.
- **Old films:** moves and transitions of `studio.shot` become camera keys and fades.
- **Tests:** `shots_fade_from_and_to_black`, `clicknmix_camera_moves_and_fades_come_along`.
- **Compatibility:** two new words; a film without them is written and drawn as before.
