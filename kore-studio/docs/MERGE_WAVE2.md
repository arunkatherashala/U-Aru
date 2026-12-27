# Merge wave 2

Two branches on top of wave 1 (`kore-studio` 41acf7c), one at a time with `git merge --no-ff`, in the worktree
`studio-merge2` (branch `studio-merge-wave2`). Wave 1 is in `MERGE_WAVE1.md`.

## Order and conflicts

| # | Branch | Conflicts | How they were resolved |
|---|--------|-----------|------------------------|
| 1 | studio-p5-world | 53 hunks in 27 files (26 source and doc files, plus `Cargo.lock`) | see below |
| 2 | studio-story-previs | 0 | clean: `docs/story/*` and `examples/fruit_wars_collapse.killer` (docs and example only). The example builds in the merged studio: 334 nodes, 12 shots |

### 1. studio-p5-world, every conflict

| File | Resolution |
|---|---|
| `Cargo.toml` | dev profile `opt-level 2` for `studio-rig`, `studio-physics`, `studio-world`, `glam` (all four kept) |
| `Cargo.lock` | not merged by hand: wave 1's file taken, cargo regenerated it |
| `README.md` | both sections kept (shots/captions and world/physics); the `S="-p ..."` line lists all crates of both |
| `studio-app`, `studio-import`, `studio-killer` `Cargo.toml`; `studio-cli` `Cargo.toml` | `studio-world` added next to `studio-rig`; the cli keeps `studio-audio`, `studio-media` and the world branch's `jpeg-encoder` |
| `killer-vm/content.rs` | file table: cards, libs, `props/*` (9 new props), `rigs/biped` |
| `killer-vm/lib.rs` | block opener `movie`, `mix`, `world`; named words from `timeline::NAMED` and `world::NAMED`; `body node {` line; `world_presets` next to colours and surfaces |
| `killer-vm/stage.rs` | `StageDef` holds rigs, capsules and `world`; shape hint lists `capsules` and `piece`; writer order rigs, world, timeline, audio, simulations |
| `killer-vm/timeline.rs` | `Open::World` next to caption, sound, audio, mix; allowed words of shot and movie from wave 1; `rigging::run`, then `world::run`, then the top-level words of wave 1 |
| `studio-core/lib.rs` | re-exports of both (`world`, `particles`, `audio`, `skeleton`, `Atmosphere`) |
| `studio-core/command.rs` | `SetWorld` next to `SetAudio`, `PutRig`, `PutRecipe`; coalescing of both; "the timeline, a rig or a body still uses this node" |
| `studio-core/project.rs` | `world` next to `rigs` and `shown` (struct, `Project::new`, the loader) |
| `studio-core/animation.rs` | removing a node forgets its rig entries and its bodies |
| `studio-core/testkit.rs` (no git conflict, name clash) | audio `Layer`/`NOISES` and world `Layer`/`NOISES` are named by module |
| `studio-import/lib.rs`, `killer.rs` | both modules; `import` and `import_stage` call one `add_film` (timeline, sound note, world) and then bake simulations |
| `studio-killer/lib.rs` | stage and project carry rigs, capsules and world; `build` sets rigs and world |
| `studio-killer/film.rs` | `posed_at`: rigs, film effects, shot effects, emitters, then the world (see overlap 2) |
| `studio-render/pipelines.rs` | `atmosphere.wgsl` joined to the one shader text |
| `studio-render/renderer.rs` | sky flag and haze numbers go into the spare numbers of `Globals`, with the new light code of wave 1 |
| `studio-render/shader.wgsl` | sky backdrop at the start of `backdrop()`; haze in the window mesh path; the film path has its own entry (see overlap 3) |
| `studio-app/app.rs` | options `--shots`, `--shot`, `--item`, `--world`; tabs Timeline, Shots, Script, World; both test sets (rig and world panel) |
| `studio-app/main.rs` | all four flags |
| `studio-cli/lib.rs`, `main.rs` | modules `export`, `bench_light`, `world`; commands `export` and `world`; one script opener (`open_script`) for both |
| `KILLER_LANGUAGE_CHANGES.md` | sections concatenated and renumbered 1 to 14 |

### Semantic overlaps (found by the compiler and the tests, not by git)

1. **Importing a script's film, twice.** The world branch's `stage_film` and wave 1's `stage_timeline` both brought clips,
   shots, cuts and effects. `stage_timeline` (which also does captions and per-shot effects) is the only one; it returns
   the new clip names, and `stage_film::add_world` uses them for the simulations. `stage_film::bake` stays. A command
   that does not apply is reported when it is applied, not while importing (test
   `d1_sound_of_a_movie_script_follows_its_shots`).
2. **Rain and snow.** studio-light (wave 1) owns particle drawing. The world branch drew weather as one stand-in mesh and
   said the particle renderer should take `weather::pieces`. Done: `weather::sprites` turns the same pieces into particle
   sprites (a thin piece is a stretched spark, a round one a soft flake) and they are added to
   `Project::shown.sprites`. `show_weather` no longer makes a mesh; `weather::mesh` stays only for its own test and for
   tools without sprites. One implementation draws; the places still come from `weather::pieces`. Emitters were shown
   twice per frame (once per effect list) and overwrote each other; now once per frame, before the weather, and the
   weather is appended (test `emitters_run_in_their_time_and_leave_the_project_alone` caught 794 instead of 397 sprites).
3. **Haze and the film path.** Haze in `fs_mesh_film` changed 18 bytes of the wave 1 demo (a single bright spark, by
   shader compilation, not by maths: the haze is 0 without fog). So the film path has a second entry,
   `fs_mesh_film_haze`, and a second pipeline that is chosen only when the film has `atmosphere.fog > 0`. Films without
   fog use the unchanged entry: the 300 battle hashes and the 300 wave 1 demo hashes are byte-identical (below).
4. **Scripts with `simulate` through `export` and `movie`.** `open_script` builds a stage with its own shots as it is;
   simulations had no keys then (the ball was not drawn). The cli now bakes them once, as `new --from` does. The app's
   "apply script" in the Script tab does not bake: use the World tab's Run (simplification, listed below).

## Tests

| | Test functions in the tree | Run result |
|---|---|---|
| kore-studio 8035954 | 179 | |
| wave 1 (41acf7c) | 358 | 346 passed, 0 failed, 6 ignored |
| studio-p5-world | 222 (= 179 + 43) | 218 passed, 4 ignored on its branch |
| merged tree | 402 (358 + 43 + `wave2_demo`) | 387 passed, 0 failed, 9 ignored |

The sum is exact (358 + 43 + 1 = 402), so no test was dropped. Runs: the first full run stopped at the first failing
crate (`studio-import`, the import overlap above); the second full run (`--no-fail-fast`) had 386 passed, 1 failed (the
double emitter test), 9 ignored. After that fix and the later changes (separate haze entry, baking in the cli, the
rustfmt of the changed crates) only the affected crates were run again, all with 0 failures: studio-core, -import,
-killer, -render, -world, -cli, -app. No third full run was made (limit of two). 9 ignored = 6 of wave 1 + the 3 time
measurements the world branch added (its 4th ignored test is the one wave 1 already had).
Clippy `-D warnings --no-deps --all-targets` is clean for studio-core, -killer, -import, -render, -app, -cli, -world.
`cargo fmt -p` was run for those only; killer-* crates keep their formatting.

## Invariants

- The 6 old `.killer` examples run as before: `compat_examples` passes (both tests, `c7_*`).
- Battle film, 300 frames (`new --from fruit_wars_battle10s.killer`, `movie --hash --size 320x180 --fps 30`): the 300 SHA-256
  lines of the merged build are byte-identical to a build made before wave 1 (the `target-kore-studio` build of
  `kore-studio`, made after 8035954 and before the wave 1 merges; wave 1 had shown the same for 8035954).
- Wave 1 demo (`examples/wave1_demo.killer`, `movie --hash --size 320x180 --fps 30`): all 300 hashes byte-identical to a
  build of 41acf7c. (The first try was not: see overlap 3.)
- World branch acceptance tests (W1 to W18 of its `P5_world_RESULTS.md`) pass in the full run; its W12 timing misses
  (under load) are as reported there and were not measured again.
- Every other branch's tests pass in the full run.

## Demo

`examples/wave2_demo.killer`: one 10 s shot, 640x360, 30 fps. A biped rig walks (walk cycle plus a position clip) on a
generated terrain ("Valley": meadow recipe, two hills, a flat middle) under a spot lamp and a fill light; the sky is the
"sunset" recipe; a rubber ball falls from 4 m and bounces (`body`, `simulate "Fall"`, 118 keys baked, overlap at the end
0.0 mm); a caption fades in; a generated tone plays (sound, audio track, mix).
`kore-studio-cli export examples/wave2_demo.killer out/wave2_demo.mp4`: 300 frames, 10.00 s, with sound, 0.41 MB.
Test `wave2_demo_exports_and_its_frames_decode` (320x180): decodes the MP4: 300 pictures, about 10 s of sound with an
audible tone, content at frames 0, 100, 200, 299, different pictures over time, and the ball seen: 990 to 1,082 bright
red pixels at frames 20 to 299 (3 at frame 0, where it is still above the picture).

## Disabled or simplified

- Nothing disabled.
- The Script tab of the app (apply script) does not run simulations; the World tab's Run does. The cli does it.
- Weather is drawn as particle sprites (no strips with exact width); `weather::mesh` is not used for drawing any more.
- Wave 1 simplification stays: importing a script into an existing project does not bring its sound.
- Rain and snow sprites are not lit by the lamps beyond the fixed `lit` factor and do not cast shadows (as all particles).

## Measured (release build, Intel Arc 140V iGPU, 8 cores; machine load not measured, other work of the owner's agents may have run)

- wave 2 demo, `export` 640x360: render 0.157 and 0.183 s, encode 0.024 and 0.030 s, mix 0.001 s per second of film
  (30 frames: about 5 to 6 ms per whole frame: pose, rig, terrain, lamps, particles, draw, readback). Two runs.
- wave 1 demo, same size: render 0.143 s, encode 0.035 s per second of film.
- wave 2 demo 1920x1080, 60 frames: render 0.787 s, encode 0.435 s per second of film (about 26 ms per whole frame, within
  the 33.3 ms of 30 fps; the real-time targets of the window are in the branch results).
- The numbers of the branches (P5_world W1 to W18, P5_light R1) were not repeated on the merged build.
