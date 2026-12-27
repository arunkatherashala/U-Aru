# Merge wave 1

Five finished branches on top of `kore-studio` 8035954, one at a time with `git merge --no-ff`.
Not in this wave: studio-p5-world (still running) and studio-story-previs (docs and the story example, merged last;
`examples/fruit_wars_collapse.killer` is not here).

## Order and conflicts

| # | Branch | Conflicts | How they were resolved |
|---|--------|-----------|------------------------|
| 1 | studio-killer-l2 | 0 | clean |
| 2 | studio-p4a-audio-mp4 | 2 | `killer-vm/lib.rs`: both module lines (`commands`, `audio`). `KILLER_LANGUAGE_CHANGES.md`: sections concatenated |
| 3 | studio-p4b-layers-ui | 9 | README state line (P4a and P4b). `content.rs`: `sounds()` and `preset_names()` both kept. `lib.rs` block opener: `movie` and `mix`. `timeline.rs`: BLOCKS, NAMED, WORDS, allowed words now hold caption/card/effect/empty and sound/audio/mix. `app.rs`: Killer panel plus overview and shot panel. `testkit.rs`: `random_audio` and `random_effect` both. `studio-import/killer.rs`: p4b `import_stage`. Import tests: both sets. Docs concatenated |
| 4 | studio-p5-rig | 13 | `Cargo.lock` took ours and cargo regenerated it. `content.rs` (`rigs/biped.killer`), `lib.rs`, `timeline.rs` (BLOCKS 12, NAMED 8, WORDS 35, top-level words, `rigging::run` hook). `app.rs`/`lib.rs` (rig panel; it sits in the object side tab, because above the shot panel it pushed that panel out of view and failed `d10_the_shot_panel_edits_layers_backdrop_and_captions`). `command.rs` (`SetAudio` and `PutRig`), `studio-core/lib.rs` (audio and skeleton re-exports). `studio-import` `killer.rs`/`lib.rs`. `film.rs`: `posed_at` solves rigs first, then film effects, then shot effects. `studio-render/lib.rs` (`text` and `skin`). Docs concatenated |
| 5 | studio-p5-light | 18 | killer-core `timeline.rs` (audio and recipes). `content.rs` (sounds and recipes). `stage.rs` (`effect()` takes `emitter` or `particles`; error message names `particles` first so the p4b test text holds). `editor.rs`: only the spot/area `add_light` is kept, the other adders stay Killer library entries. `app.rs` Add menu: library entries, then spot, area light and particles. `shot_panel.rs`: emitter effects are editable. `studio-cli` `main.rs` (export, bench-light, p4a script opener kept). `animation.rs` imports. `command.rs` (`SetAudio`, `PutRig`, `PutRecipe`). `project.rs` (`rigs` and `shown`). `testkit.rs` (recipe commands, emitter effects). `studio-render` (`shadows`, `skin`, `text`; `set_skins` and `render_linear`; `skins.bend` then `collect` with balls). Docs concatenated |

Semantic overlap found by the tests, not by git: p4b (`stage_timeline`) and p5-rig (`rigs::add_motion`) both imported
clips, shots, cuts and effects, so a script's film was counted and written twice (`a_stage_script_brings_its_film`).
`add_motion` now only brings rigs; `stage_timeline::add` does the timeline for both import paths.

## Tests

| | Test functions in the tree | Run result |
|---|---|---|
| kore-studio 8035954 | 179 | |
| + killer-l2 / p4a / p4b / p5-rig / p5-light | +41 / +34 / +35 / +29 / +39 = +178 | |
| merged tree | 357 (+1 new `wave1_demo`) | 346 passed, 0 failed, 6 ignored (full workspace run) |

The sum of the branches' own tests equals the merged count (179 + 178 = 357), so no test was dropped. The first full run had
2 failures (the error-message text and the double import above), both fixed. Clippy (`-D warnings`, `--no-deps`) is clean for
the studio crates changed; `cargo fmt -p` was run for them only. killer-* crates keep their formatting.

## Invariants

- The 6 old `.killer` examples run as before: `compat_examples` passes.
- Battle film, 300 frames (`new --from fruit_wars_battle10s.killer`, then `movie --hash --size 320x180 --fps 30`), same
  machine and adapter: the 300 SHA-256 lines of the merged build are byte-identical to a build of 8035954.
- Each branch's acceptance tests pass in the full run (no failures).
- `fruit_wars_collapse.killer` is not in the merge.

## Demo (integration smoke test)

`examples/wave1_demo.killer`: one 10 s shot, 640x360, 30 fps: a skeleton character walks (biped rig, walk cycle), a spot
lamp, fire and smoke emitters, a caption and a generated tone (sound, audio track, mix).
`kore-studio-cli export examples/wave1_demo.killer out/wave1_demo.mp4` gives 300 frames, 10.00 s, with sound, 0.69 MB.
The test `wave1_demo_exports_and_its_frames_decode` exports at 320x180 and decodes the MP4: 300 pictures, about 10 s of
sound with an audible tone, pictures with content at frames 0, 100, 200 and 299, and different pictures over time.

## Disabled or simplified

Nothing disabled. One simplification: importing a script into an existing project (`import`) does not bring its sound
(a skip note says so); `new --from` and `export` do. This was already so on the p4a branch.

## Measured (release build, Intel Arc iGPU, machine shared with other builds running, load not measured)

- battle frame 1920x1080, 4x MSAA, shadow, 179,896 triangles: median 13.6 ms, p95 18.9 ms
- 100k-triangle frame 1080p: median 9.7 ms, p95 11.7 ms; scrub 100k triangles with 42 moving objects: median 12.8 ms
- battle film pose and effects: median 2.6 ms
- demo export at 640x360 (release): render 0.225 s, encode 0.031 s, mix 0.001 s per second of film
- P5_light R1 (100,000 particles, 8 lamps, 100k triangles, 1080p): median 83.5 ms, p95 118 ms, a miss against the 33.3 ms
  target (without particles 56.5 ms, without shadows 20.3 ms); the p5-light branch has no results doc yet to compare with (this bench uses its own scene, not the merge)
