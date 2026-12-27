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
| D11 | OPEN | not measured |
| D12 | pass | 209 tests pass, 3 ignored (2 helper processes, 1 measurement); clippy and fmt clean. Calls renamed in old tests: `add_primitive`, `add_light`, `add_camera`, `add_group` are now `add_from_library` |
| D13 | pass | 3 launches of 7 s, no panic: median window frame 16.5 to 16.7 ms, p95 17.2 to 21.2 ms; `shot_captions.png`, `shot_effects.png`, `shots_overview.png` |

D11 and D13 are open because the disk of the development machine fell below the limit of 15 GB free space.
Before the change C10 measured 24.7 ms (p95 46.3 ms), a MISS, while other builds ran: repeat it on an idle machine.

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
