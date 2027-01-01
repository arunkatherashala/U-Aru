# Limitations found while writing the film

What the story needed, what Killer or Studio did not have, and who should add it.
No language features were added. Everything below was worked around in the script.

| # | Story needed | What is missing (tested on kore-studio 8035954) | Work-around used | Who adds it |
|---|--------------|-----------------------------------------------|------------------|-------------|
| 1 | Real Fruit Wars characters and the dark castle set inside `shot`s | Stage text may not `include` files. A script that mixes `studio.character` / `studio.play` with `shot` and `movie` blocks keeps only the `studio.play` shots (checked: 1 shot, 1.00 s, the explicit shot was dropped). | Fruit rebuilt from spheres and cubes. Castle from cubes. | Rigging agent (characters as stage nodes) and the import code |
| 2 | Cone, cylinder, capsule, torus (crowns, horns, trees, castle roofs) | Only `cube`, `sphere`, `plane`, `stored` shapes. | Stretched cubes and spheres. | Rigging or terrain agent |
| 3 | Spot light for the Dark King and for faces | Lights are only `sun` or `point`. | Point light with a colour and an intensity track. | Lights/particles agent |
| 4 | Words on screen (title, captions) | No text in the stage. | Title built from 190 small cubes. | Captions agent |
| 5 | Music, thunder, crash, voices | No audio in a stage movie. | Only ideas in the shot list. | Audio agent |
| 6 | Walk, throw, leap, bow, blinking | No skeleton or face for stage nodes. Characters move as one rigid block. | Moves and tilts of whole groups. | Rigging agent |
| 7 | Planks and stones that fall and bounce for real | Physics exists only as `studio.effect(debris = ...)`: random pieces, no link to the bridge. | Planks and stones keyed by hand with tracks. | Terrain/physics agent |
| 8 | Beam that aims at a target, effects that follow a node | Particle presets have a fixed direction (`energy_beam` always goes +x). Only `of =` follows a node. | A glowing cube grows as the beam. | Lights/particles agent |
| 9 | Rack focus, bloom, glare, camera shake | No depth of field, no compositor, no shake in the stage. | Shake keyed by hand on the camera position. | Lights/particles agent (post effects) |
| 10 | A spinning melon (more than half a turn) | Rotation keys are turns (quaternions), so one key can not hold a full spin. | Several keys each under 180 degrees. | Language owner |
| 11 | The same cast in many shots without repeating | No functions in Killer. Shots start from the base pose, so a state like the broken bridge must be written again as clip `Ruin`. | Loops, a shared `Ruin` clip. | Language owner |
| 12 | Effects placed by shot time | `studio.effect` start is in movie time, so it must be added up by hand when shots change length. | Comment with start time. | Language owner |
