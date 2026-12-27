# M1 / P3 timeline: results

Measured 2026-12-27, release build, Intel Arc 140V (integrated), Vulkan. Targets are in `M1_P3.md`.

| Id | Result | Measured |
|---|---|---|
| C1 | pass | formulas, 1,000 random beziers against bisection, constant turning speed |
| C2 | pass | 200 random projects (more than 20 with a movie) and the battle film byte-stable |
| C3 | pass | about 30 mistakes with their line; text cut at every place and 3,000 shuffled texts: no panic |
| C4 | pass | 60 random projects; simulations continued from kept states equal fresh ones; the 10 s film rendered by 4 processes: the same 300 hashes |
| C5 | pass | 200 sequences of 60 edits |
| C6 | pass | layers, fades, loops, dissolve pixels |
| C7 | pass | all 300 frames: worst part 2.2e-6, camera place 1.0e-4, direction 1.2e-5, view angle 0. The other 5 examples pass too (every 7th frame) |
| C8 | pass | 6 tests with simulated mouse and keys |
| C9 | pass | median 0.82 ms, p95 1.41 ms |
| C10 | pass | median 3.3 ms, p95 5.9 ms (42 moving objects) |
| C11 | pass | median 2.2 ms, p95 4.6 ms. First measured as a MISS (68 ms): every frame simulated from zero |
| C12 | pass | 0.097 s per frame, 53 MB. Decoded frames 35.7, 31.0 and 32.0 dB. At 320x180 one frame gave 25.3 dB: 4:2:0 colour loses small coloured details, so the test compares at the size of the film |
| C13 | pass | 67 digests and the 6 examples unchanged; a changed set, a new set and a broken one through a content folder |
| C14 | pass | 178 tests pass, 1 ignored (helper process of A5): the 132 old ones, 13 of them moved to `killer-vm` with their content, and 46 new ones; clippy and fmt clean for all `studio-*` crates |
| C15 | pass | 3 launches of 5 to 9 s with the battle film, playing in one of them: median window frame 16.5 to 16.9 ms, p95 17.5 to 23.2 ms |

The battle film: 6 shots, 9 clips, 71 tracks, 688 keys, 17 effects.

## Killer and Rust

| Lines | Before P3 | Now |
|---|---|---|
| `.killer` | 2,299 | 2,900 |
| Rust in `killer-core` (tests not counted) | 3,537 | 3,048 |
| Rust in all crates (tests not counted) | 12,720 | 16,537 |

About 1,000 lines of content left Rust; the timeline model, its editor and evaluation are new engine code.
Content still in Rust: colour names (`color_named`), material presets (`Material::preset`), start values of the Add menu.

## Not done

- Effects run in movie time: they do not move along when shots are reordered or retimed.
- A cape hangs from where its character stands; the swing of a character that walks is not simulated.
- Not in the window, only as text: clip layers (weight, fades, speed, offset), effects, backdrop per shot.
- Turning with auto-key under an added layer of rotation is not corrected for that layer.
- Characters are solid parts on bones: no skinning. No captions, compositor or depth of field.
- `studio.play` movies are converted once; the source script is not kept in step with later edits.
- No sound and no MP4 (P4).
