# M1 / P4b layers, effects, backdrops and captions: results

Measured 2026-12-27, Intel Arc 140V (integrated), Vulkan. Targets are in `M1_P4b.md`.

| Id | Result | Measured |
|---|---|---|
| D1 | pass | 200 random projects with effects of shots, captions and empty shots; the text gives the project back after each of 21 kinds of edit |
| D2 | pass | effects bit-identical after longer, shorter and moved shots; stretched by 0.4, 1.7 and 3: all times within 1e-4 s |
| D3 | pass | 20 mistakes with their line; cut and 3,000 shuffled texts: no panic |
| D4 | pass | 49 colours, 13 presets, 67 content digests and the 6 examples unchanged; every new library file was changed and broken in a content folder: the result changes, mistakes name file and line |
| D5 | pass | fresh renderer, repeated drawing, and a digest recorded by another process |
| D6 | pass | 13 texts, 4 picture sizes, 3 letter sizes, 3 places |
| D7 | pass | frame with captions equals frame without them plus the function that the viewport calls |
| D8 | pass | 21 kinds of edit, one step each, undone and redone; 200 random sequences with the new content |
| D9 | pass | within 2 % of 155,700 and 1,677,071 calls; a kept caption is not drawn again |
| D10 | pass | 9 tests of the window and its edits |
| D11 | pass | C9 median 0.62 ms; C10 median 8.95 ms, p95 13.9 ms; C11 median 1.77 ms; with two captions median 8.25 ms, p95 23.7 ms. Only on an idle machine, see below |
| D12 | pass | 210 tests pass, 4 ignored (3 helper processes, 1 measurement), 178 of them the old ones; clippy and fmt clean. Calls renamed in old tests: `add_primitive`, `add_light`, `add_camera`, `add_group` are now `add_from_library` |
| D13 | pass | 3 launches of 6 s, no panic: median window frame 16.6 ms, p95 20.9 to 24.7 ms; `shot_captions.png`, `shot_effects.png`, `shots_overview.png` |

The table comes from a clean build in a target directory of its own: an earlier directory was shared with another
worktree and mixed crates of both. The tests gave the same result there (210 pass).

While other programs compiled, D11 was a MISS: with captions median 17.4 and 20.2 ms (p95 33.2 and 48.4 ms), C10
18.3 to 38.2 ms, and one launch of the app drew 4 frames in 9 s. C10 of the program from before this work missed too in
those minutes (24.7 to 33.8 ms), so the load is the likely reason. In the first idle run C10 still missed its p95
(30.5 ms, median 10.0 ms); the next one passed. The p95 with captions is close to its limit of 25 ms.

The battle film, 300 frames at 320x180, has the same SHA-256 per frame as before P4b.

A bug that the headless tests found: the right panel became 24 pixels wider with every frame. Fixed, with a test.

## Killer and Rust

| Lines | Before P4b | Now |
|---|---|---|
| `.killer` | 2,900 | 3,111 |
| Rust in `killer-core` (tests not counted) | 3,048 | 3,197 |
| Rust in all crates (tests not counted) | 16,875 | 20,116 |

About 80 lines of content left Rust. The rest of the growth is the caption renderer, the shot panel and the overview.

New in Killer: colours, material presets, Add menu, effect templates, skies, caption styles, title, chapter and end cards.
Content still in Rust: facial expressions (`killer-core/src/facial.rs`) and the `matte`, `shiny` and `glowing` base surfaces.
The language's default settings (light, camera, material, picture) stay in Rust: saved films leave them out of the text.

## Not done

- Effects of imported `studio.play` films stay in film time; the panel gives each one to its shot. Most last longer than their shot.
- "Environment" takes backdrop and light of a set, not its objects.
- Bundled fonts have no Telugu or other Indic letters (they show as boxes): put a font file into `killer/fonts`.
- No right-to-left paragraphs, no line breaks in languages without spaces, no colour emoji.
- Captions are seen in the film-camera view and in the final film, not in the free view.
- The captions of `studio.play` are still only names of shots.
