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

## 7. Colour names and material presets are files

- **What:** `killer/libs/colors.killer` (`studio.color("name", [r, g, b])`) and `killer/libs/materials.killer`
  (`studio.surface_preset("name", roughness = ..., ...)`), read at run time like the other content files. New colours
  and surfaces are new lines. Both calls are only allowed in these files.
- **Why:** Killer-first rule; both were `match` tables in Rust.
- **Tests:** `tests/library.rs`: digests of 49 colours and 13 presets, recorded from the Rust code before the move, are
  unchanged; another colour gives another scene without a build; mistakes name file and line.
- **Compatibility:** all names keep their bits. An unknown colour is still grey, an unknown surface still shiny.
- **Removed from killer-core:** `Material::preset` (now `killer_vm::content::surface`). `Cloth::to_node` takes the
  surface instead of a colour.

## 8. Effects of shots, captions, cards, empty shots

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
