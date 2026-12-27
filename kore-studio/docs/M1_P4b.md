# M1 / P4b layers, effects, backdrops and captions: pre-registered acceptance tests

Written and committed BEFORE the code. Targets are not changed afterwards; a missed target is reported as missed.
Speed is measured with a release build on the development machine, on the default GPU adapter.
Sound, MP4 and the export command are work package P4a (another branch).

| Id | Test | Pass condition |
|---|---|---|
| D1 | Text round trip | Killer text -> model -> Killer text is byte-identical and the model bit-identical for 200 random projects that hold effects of shots, captions and empty shots; a saved project loads equal and saves to the same bytes. After every kind of edit made in the new panels the project's text gives the project back |
| D2 | Effects follow their shot | an effect of a shot keeps its place in the shot (start within the shot, picture bit-identical at the same local time) when (a) an earlier shot is made longer or shorter, (b) the shot is moved in the film; (c) when the shot is stretched by a factor, start and length of its effects, times of its captions and the time of every key seen in it grow by that factor (<= 1e-4 s). The effect is not seen in other shots |
| D3 | Captions | the syntax `caption "text" at time for seconds { ... }` in a shot and `at "Shot"/time` outside; every mistake names its line, misspelt words get a suggestion; cut and shuffled text never panics |
| D4 | Killer content | colour names, material presets, Add-menu entries, effect templates, skies, caption styles and title cards are `.killer` files read at run time (changing a file changes the result, without a build). Digests of 49 colours and 13 presets, recorded before the move (`killer-vm/tests/library.rs`), do not change; a broken file is reported with file name and line; the 6 old examples and the 67 content digests do not change |
| D5 | Caption pictures | the same caption gives bit-identical pixels when drawn twice, by a fresh renderer and by another process; captions are drawn by the CPU on top of the finished frame, so their pixels do not depend on the graphics card. A digest of a drawn caption is kept in the test |
| D6 | Unicode | Latin with accents, Greek, Cyrillic, emoji, characters without a glyph, combining marks, control characters, an empty text, one word wider than the picture, picture sizes from 1x1: no panic, no pixel outside the picture; a missing glyph shows as a box |
| D7 | Film and viewport agree | captions go through one function for the final frame and for the film-camera view; in a dissolve the captions of both shots are mixed like the pictures |
| D8 | Undo | every new edit (layers, effects, backdrop, captions, cards, stretch, paste of keys) is one undo step, a drag too; undo all gives the initial project and redo all the final one (also 200 random sequences with the new content) |
| D9 | No allocation regression | `studio-import/tests/allocations.rs`: posing the 300 frames of the battle film asks the allocator at most 2 % more often than before (155,700 calls; with effects 1,677,071). A caption that is shown again unchanged is not drawn from its outlines again |
| D10 | Window, headless | with simulated input in the real window: add, reorder, change and remove a layer; add, drag and trim an effect; set a backdrop; add a caption and a title card; shots overview selects a shot; copy and paste keys; snap on and off |
| D11 | Speed | C9, C10 and C11 of `M1_P3.md` keep their targets (median 8 ms; 16.7 ms and p95 25 ms; 33.3 ms). C10 with two captions on screen in 1920x1080: pose + draw + captions median <= 16.7 ms, p95 <= 25 ms |
| D12 | Quality gate | the 178 existing tests pass (calls may be renamed where content moved to a library file, with the same assertions); clippy `-D warnings` and fmt clean for `studio-*` |
| D13 | App | started at least 3 times for >= 5 s without panic; window screenshots in `docs/screens/` |

Out of scope: right-to-left paragraphs and line breaking of languages without spaces, colour emoji, moving captions
along paths, compositor, sound.
