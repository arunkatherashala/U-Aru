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

## 7. World, bodies and simulations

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

## 8. Shape `piece`

- **What:** `studio.object("Piece " + i, shape = "piece", size = [8, 2.6, 0.45], pieces = 60, seed = 5, piece = i)` is one
  convex piece of a box broken into `pieces`, at its place in the box. A loop over `piece` gives the whole box.
- **Why:** a wall that falls is text, not stored triangles.
- **Tests:** `w14_the_film_is_saved_and_loaded_without_a_change` (studio-cli), `w11_pieces_fill_the_box...` (studio-physics).
- **Compatibility:** a new value of `shape`; it was an error before.
