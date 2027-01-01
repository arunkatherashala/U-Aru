# KORE Studio

Movie-making software: one app, one project, one scene. Movie content is written in **Killer**; Rust is the
engine room (window, GPU, files, video, maths, the Killer VM).

State: milestone M1, work packages P1 (app shell, project), P2 (viewport), P3 (timeline) and P4a (sound, export), P4b (shots, effects,
captions). Targets are in `docs/M1_P1_P2.md`, `docs/M1_P3.md` and `docs/M1_P4b.md`, results in the files `..._RESULTS.md`.

## Use

```
cargo run --release -p studio-app                     # the desktop app
cargo run --release -p studio-cli                     # help of the command-line version

kore-studio-cli new film
kore-studio-cli new battle --from examples/fruit_wars_battle10s.killer
kore-studio-cli movie battle --avi battle.avi --size 1280x720
kore-studio-cli export examples/fruit_wars_battle_sound.killer battle.mp4 --size 1280x720
kore-studio-cli export film film.avi --audio voice.wav
kore-studio-cli import film model.glb
kore-studio-cli render film --out frames --frames 48 --orbit 360 --avi turn.avi
kore-studio-cli script film film.killer
```

In the viewport: middle or right drag turns, with Shift it pans, the wheel zooms, a click selects.
`W` `E` `R` choose move, rotate, scale; Ctrl snaps; `F` frames; `C` looks through the film camera; `1` `3` `7`
are front, side and top. The *Killer script* tab shows the scene as text and applies edits as one undo step.

## Timeline

`Space` plays, the arrow keys step one frame, `K` sets keys for the selection, `Del` deletes chosen keys. With
*Auto-key* on, every change of an object, light, camera or material becomes a key at the playhead. *Keys* shows the
keys of the current shot (of the selection, or all): drag a diamond to retime it, double-click a line to add one.
*Curves* edits the values and bezier handles of one track. The shot strip selects shots; drag an edge to change the
length; the *Shot* menu has name, camera, dissolve and order. Ctrl + wheel zooms, Shift + wheel moves.

The same in Killer (the *Killer script* tab, or a `.killer` file):

```
clip "Hop" {
  duration 1.2
  track position of 3 {
    key 0, [0, 0, 0], ease_out
    key 0.6, [0, 1, 0], bezier(0.4, 0, 0.8, 1)
    key 1.2, [0, 0, 0]
  }
}
shot "Hello" {
  duration 4
  camera 7
  play "Hop", loop
}
movie {
  shot "Hello"
}
```

## Sound and export

Sound is Killer text too: `sound` makes one from tones and noise, `audio` is a track that plays sounds and files,
`mix` sets the loudness of the three buses and of the whole.

```
sound "Zap" {
  duration 0.4
  tone 1800, to = 200, wave = "saw", gain = -6, release = 0.3
  noise "white", for = 0.1, below = 6000, gain = -10, release = 0.1
}
audio "Effects" {
  bus effects
  play "Zap", shot = "Hello", at = 1.5, pan = 0.4
  play "whoosh", at = 3
}
audio "Score" {
  bus music
  play "music/theme.ogg", loop, fade_in = 1, fade_out = 3, gain = -3
}
mix {
  music -6
  master -1
}
```

Times are seconds, from the start of the film or of `shot`; loudness is in decibels. Files (WAV, MP3, OGG Vorbis,
FLAC, M4A; mono or stereo) lie below the project folder. Ready-made sounds are in `killer/studio/sounds.killer`.

`kore-studio-cli export` writes the film with its sound:

| Format | Pictures | Sound | Use |
|---|---|---|---|
| `.mp4` | H.264 (Constrained Baseline) | AAC-LC, 192 kbit/s | to show and to upload |
| `.avi` | Motion-JPEG | 16-bit PCM | to edit further: every picture is complete, the sound is not packed. Large; at most 2 GB |
| `.wav` | none | 16-bit PCM | sound only |

H.264 comes from OpenH264, whose C++ source is compiled into the program (a C++ compiler is needed to build);
AAC and everything else is Rust. H.264 and AAC are patented in some countries: who sells or widely distributes the
program or films made with it has to check whether a licence is needed. AVI and WAV do not have this question.

Sets, character bodies, clips and effects are files in `killer/`; see `docs/KILLER_LANGUAGE_CHANGES.md`, number 6.

## Shots, effects and captions

*Shot* in the right panel holds everything in the shot under the playhead: layers (clips over each other, with weight,
blend, time and speed), effects, captions and the backdrop. A chosen layer receives the new keys. The same things are
bars on the timeline: drag them, or their ends. Effects and captions of a shot move along with it. Drag the end of a
shot to cut or lengthen it, with Shift to stretch everything in it. *Shots* in the bottom panel shows the whole film.
Ctrl + C and Ctrl + V copy keys to the playhead, for another object when one is selected.
Captions are seen through the film camera (`C`).

```
shot "Hello" {
  duration 4
  effect "Rocks", debris = 20, at = [0, 1, 0], start = 0.5, for = 3
  caption "Long ago..." at 0.5 for 2 { style "subtitle"  color "gold"  enter "rise", 0.4 }
}
movie {
  card "title", "FRUIT WARS", "Episode 1"
  shot "Hello"
}
```

New colours, surfaces, Add-menu entries, effects, skies, caption styles, cards and fonts are new lines or files in
`killer/libs`, `killer/cards` and `killer/fonts`. A whole example is `examples/captions_and_cards.killer`.
## World and physics

The *World* tab makes ground from a recipe, sets the sky, scatters or places props and gives bodies to the selection.
*Break* turns a cube (stretched to a wall) into pieces. *Run* simulates once and writes the movement as keys, so playing,
scrubbing and rendering never simulate. In Killer:

```
world {
  terrain "Valley" { from "meadow"  seed 7  hill [0, -20], radius = 25, height = 9 }
  sky "sunset"
  scatter "Trees" { prop "tree"  density 0.01  avoid [0, 0, 12] }
  weather "rain"
}
body ball { bounce 0.3  velocity [0, 0, 4] }
simulate "Fall" { duration 6 }
shot "One" { duration 6  play "Fall" }
```

`examples/rolling_fruit.killer` is a whole film of it; `kore-studio-cli world film.killer` shows what it consists of.
Results are in `docs/P5_world_RESULTS.md`.

## Crates

| Crate | Job |
|---|---|
| `killer-core` | the engine, shared with ClickNMix Studio: `../clicknmix-studio/crates/killer-core` |
| `killer-vm` | the Killer language (imported, see `docs/PROVENANCE.md`; changes in `docs/KILLER_LANGUAGE_CHANGES.md`) |
| `studio-core` | scene graph, assets, undoable commands, animation, camera, picking and gizmo maths |
| `studio-killer` | projects to and from Killer text; the starter scene; film frames with simulated effects |
| `studio-world` | terrain, sky, props, scatter, weather from the world recipe; physics baked into keys |
| `studio-physics` | rigid bodies, joints, terrain contacts, breaking boxes; deterministic |
| `studio-project` | project files, atomic saves, autosave; `ProjectStore` is the seam for the KORE engine |
| `studio-import` | OBJ, glTF, Killer scenes |
| `studio-render` | wgpu renderer, the same for viewport and final frames |
| `studio-audio` | generated sounds, sound files, resampling, the mix |
| `studio-media` | MP4 and AVI writers |
| `studio-app` | desktop app `kore-studio` |
| `studio-cli` | command line `kore-studio-cli`, film export, benchmarks |

## Checks

```
S="-p studio-core -p studio-killer -p studio-project -p studio-import -p studio-render -p studio-app -p studio-cli -p studio-audio -p studio-media -p studio-rig -p studio-world -p studio-physics"
cargo test --workspace
cargo clippy $S --all-targets --no-deps -- -D warnings
cargo fmt $S --check
```

The `killer-*` crates keep their original formatting so that changes can be cherry-picked back.
Renderer tests need a graphics adapter.
