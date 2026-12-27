# Notes: how to tell a different story

File: `kore-studio/examples/fruit_wars_collapse.killer`. Render: `kore-studio-cli movie examples/fruit_wars_collapse.killer --avi out/film.avi --size 480x270 --fps 12`.

1. **Cast**: the list `fruit` near the top. Each row is id, name, place, colour, body shape, size. Add a row to add a friend. The extras (crown, cape, horns) are the lines after the loops.
2. **Place**: Meadow, River, Banks, planks 41-47, castle and trees are the plain `studio.object` lines under "the place".
3. **Shots**: each shot has a clip `S1 ...` to `S11 ...` with tracks and keys: `key time, value, ease`. Change a key to change the action. Time is local to the clip.
4. **Order and length**: the `movie { ... }` block at the end. `cut` is a hard cut, `dissolve 0.5` a fade. Keep the `duration` sum equal.
5. **Mood**: each `shot` has `backdrop` (sky colours) and `world_light`. The Sun is light id 20 (tracks change its intensity and colour).
6. **Effects**: `studio.effect(...)` lines. `start` is in movie time (seconds from the start of the film), so move them when you move shots.
7. **Title**: letters are lists like `let F = [[col, row], ...]`. Change the lines `line_a`, `line_b`, `line_c` to write other words (letters A C E F H I L O P R S T U W exist; add more lists for others).
8. **Next**: every shot has a `// FUTURE:` line. When audio, rigging, terrain, lights and captions land, add those at that line.
