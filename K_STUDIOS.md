# K-Studios: one studio

K-Studios is one program for making films. This page says what works, what is still missing and what was tested.
It is updated with every change that is pushed.

## The goal

K-Studios is a studio for everybody in the world: story, characters, movement, light, effects, sound and the finished film in one
program, with the best quality we can reach. The fruit heroes are the first show made with it, not what it is for. So a feature counts
as done when any user can use it with any character, in the window and in a script.

What a new user still misses:

| Missing | Why it matters |
|---|---|
| a test of the app window by a person | everything else is tested by programs |
| an installer and an app icon | today the program has to be built from its source |
| a first start that helps: ready films to open, a short guide | a new user sees an empty stage |
| ready characters, sets and moves for any kind of story | most of what is there is fruit heroes |
| a licence and terms of use | nobody knows what they may do with it |

## The plan

There used to be two programs, KORE Studio and ClickNMix Studio, each with features the other did not have. They are becoming one:

1. **One engine.** Done. Both use the same `killer-core`.
2. **All ClickNMix films open in KORE Studio.** Done: 78 of 78 that are films and work.
3. **They look the same there.** In progress: the table below is the list of what is missing.
4. **One program.** When the table is empty, the ClickNMix program is removed. Its engine, films and tools stay. The folder `kore-studio` is never removed: it is K-Studios.

The program is called K-Studios now; its folder is still `kore-studio`. New features go there, or into the shared engine. Nothing new is added to the ClickNMix program.

## ClickNMix films in KORE Studio

There are 81 script files in `clicknmix-studio/examples`. 78 open as films in KORE Studio. The others:

| File | Why not |
|---|---|
| `quantum_bell`, `quantum_grover` | quantum programs, not films |
| `k_studios_mansion` | has a mistake in its own text and does not open in ClickNMix Studio either |

### What is not shown yet

KORE Studio names everything it leaves out (`not shown: ...`) when it opens a film. Most common first:

| Missing | Films that use it |
|---|---|
| sparks and trails on clips | 4 |
| light bending in glass; spoken lines | 3 |
| woven borders | 2 |
| driving vehicles, foot locks, shadow spots and camera beat of a dance, pinned capes, heroes of the `sdf_pbr` renderer | 1 |

## The target pictures

`clicknmix-studio/reference/warriors17` holds 17 pictures of the Fruit Warriors: how our heroes must look. The steps:

1. Light. Done.
2. Bodies with real muscles in one smooth skin that bends. Done.
3. First hero, Watermelon with the red cape: `kore-studio/examples/watermelon_cape.killer`. Its first version is close to the picture
   (`1000853338_59_b5db.jpg`). Still different: the fists and the collar are simpler, the cape has fewer small folds, muscles are softer.
   He breathes, winds up and strikes; boots bend at the ankle; the cape moves in the wind. His face does not move yet.
4. Fire, glow, smoke and light beams.
5. The other 16 heroes, one by one.

## Tests

| Part | Passed | Failed | Left out |
|---|---|---|---|
| ClickNMix Studio and the engine | 631 | 0 | 0 |
| K-Studios | 437 | 0 | 9 |

The 9 left out are not missing checks: they measure speed, or are helpers that other tests start.
Not tested by a person yet: the window of the desktop app.

## Changes

- **Cinema finish for everybody.** Black bars (`letterbox`), contrast and full motion blur (`blur_steps`) are film settings now. Every
  shot can come out of black and go into it (`fade_in`, `fade_out`; "From black" and "To black" on the Shot panel).
- **Camera moves of the old films.** Push in, orbit, low angle, close-up and crane come along as keys of the camera, and so do colour
  grade, bars, motion blur, sharpness and fades. 4 more lines are gone from the list of missing things.
- **Posters for everybody.** Any moment of any film can be saved as a picture, in any size up to 8192 x 8192: in the window
  (File menu, "Poster" on the Shot panel, a row of posters on the Shots tab), on the command line (`posters`, `picture`) and in a
  script (`picture 1080, 1350` in a shot). The posters of the old films open as such shots and can be changed. Of a breakdown sheet
  only the final picture is made.
- **Fixed:** the breach, ASCII and sound effects stopped the picture code, so no film could be drawn; and they stood still unless film
  grain was on. A test now draws all of them.
- **Bending skin.** Elbows, knees and bodies of the human heroes bend in one smooth skin. 22 ClickNMix films use it. Before, sleeves and
  trouser legs stayed straight. About 24 more films were listed as "solid parts" by mistake: they move as in ClickNMix.
- **A rigged human walks in.** Importing a `.gltf` or `.glb` character now brings its animations with it,
  not just the body and skin: every animation becomes an editable clip (position, rotation and scale
  tracks on the joints it moves), and a shot after the project's film plays the walk clip — the first
  whose name says walk, else the first clip — looped, so a realistic human model walks as soon as it is
  imported. Linear and step keys land as they are; cubic-spline keys are baked to linear keys at about
  30 a second, because a studio key holds no tangents. Morph-target weight animation has no track to
  land on yet and is named in the import report instead of being dropped silently. No model is bundled:
  the character is the file you import, and the walk test builds its own human from our numbers.

- **Dimensional breach, in 3D, 4D and 5D.** A glowing cube tears into the picture and turns through itself
  frame by frame, with a rippling torn ring and colour split at the tear. `breach_dims` picks the engine:
  3 is a cube (8 corners, 12 edges), 4 a tesseract (16 corners, 32 edges), 5 a penteract (32 corners,
  80 edges), each turned in its own planes and projected down dimension by dimension. Any film can set it
  with `studio.film_look(breach = 0.8, breach_dims = 5, breach_size = 0.5, breach_color = [0.2, 0.9, 1])`,
  or with the "Dimensional breach" rows in the film settings. Films without it keep their bits, and films
  that set a breach without `breach_dims` keep the 4D tesseract. Inspired by the dimensional-breach
  math-art films; built from our own projection maths.

- **ASCII code art and sound-reactive visuals.** A film can be redrawn character by character
  (` .:-=+*#@`, brighter places earn denser characters) with
  `studio.film_look(ascii = 0.9, ascii_cell = 8, ascii_color = [0.5, 1, 0.75])`, and rings, bass/mid/high
  bars and a glow can follow the film's own soundtrack with `studio.film_look(pulse = 0.7)`. The pulse
  reads the soundtrack itself: generated sounds count exactly from their envelopes and pitches, played
  files by their gains and fades (an estimate, and the code says so). Together, a loud moment thickens
  the characters. "ASCII code art" and "Sound pulse" rows are in the film settings. Films without them
  keep their bits. Inspired by code-art and audiovisual films; built from our own glyphs and envelopes.
- **Gloss and backdrop glow.** Films with `studio.rich` show glossy fruit and a glow behind the heroes.
- **Fog and light streaks.** Things far away fade into coloured air, and very bright lights draw thin streaks as in a film lens. 78 ClickNMix
  films set them and now show them. Any film can use them: "Fog" and "Light streaks" in the film settings.
- **Captions of ClickNMix films** stand in the picture, and can be edited on the timeline like any other caption.
- **Broken scripts** give a message: `range()` without numbers stopped the program, and a huge start number never ended. Real films, damaged at
  random (400 and 600 times), are now part of the tests.
- **A hero that moves.** The Watermelon has bones in arms, legs, boots and cape. Capes can be carried by a grid of bones.
- **Sculptures.** Bodies are made of round forms that melt into one smooth skin, as muscles do. Colour can be painted on the skin with
  sharp or soft edges. Smooth tubes make stems, brows and laces; sheets make capes and leaves. First hero made this way: Watermelon with the red cape.
- **Fine light.** Corners, folds and the ground under feet are darker; the sun's shadow is sharp where things touch and soft further
  away; light goes into skin; lacquer shows a studio light box. ClickNMix films use it, with their own glow, colours, grain and camera
  blur. Any film can turn it on: "Fine light" in the film settings, or `studio.film_look(fine_light = true)`.
- **Studio floor.** Floor and backdrop are one smooth wall, without a horizon line, and the cast throws a shadow on it.
- **Living characters.** Breathing, blinking, changing faces, dance and soft changes between moves, as keys that can be edited.
- **Skins and cloth.** 20 surface patterns (melon stripes, orange peel, denim, knit, stone, ...), worn metal, cloth folds and curls.
  22 new surfaces in the Surface menu of the app.
- **Real mouths.** Mouths, eye sockets and panels of ClickNMix films are holes in the model, with teeth and tongue inside,
  not a trick of the picture: shadows and other camera angles are right too.
- **See-through surfaces.** Materials have an `opacity`. Glass, crystals and energy fields show what is behind them. They do not bend light yet.
- **ClickNMix language in KORE Studio.** A script is read in KORE's language first, and in the ClickNMix language if that fails.
- **Fixed:** `studio.muscle` could break a model that has a point exactly at the end of the muscle.
