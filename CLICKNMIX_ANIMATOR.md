# ClickNMix Animator

Type moves and a cute 3D fruit character performs them — with faces, magic,
places, camera moves, sound and captions. Record a vertical video, or play
the built-in Bablu movie. Everything is original and toddler-safe: friendly
action only, nobody gets hurt.

## Phase 1: 3D fruit characters

Pick a character from the **Character** dropdown. The cast (all original,
built in code with Three.js shapes — no model files needed):

- **Wizard Banana** — curved banana hero with a tiny purple wizard hat
- **Apple**, **Orange**, **Strawberry**, **Mango** — fruit friends with leaves
- **Watermelon** — the original hero, now part of the cast
- **Bablu Mango Bear** — round golden-brown bear with a mango-leaf hat

Every character shares the same rig (eyes, smile, arms, fists, legs, shoes),
so all moves, keyframe editing and video recording work with whichever
character is selected.

## Phase 2: Facial expressions + body movements

Pick a face from the **Face** dropdown, or type it: `happy`, `surprised`,
`laughing`, `sleepy`, `determined`, `love`, `blink`. Characters also
auto-blink and breathe gently when idle.

New body moves: `dance`, `wave`, `run`, `bow`, `clap`, `wiggle`
(plus the originals `jump`, `punch`, `spin`, `kick`, `smash`).

## Phase 3: Flying kicks + martial arts

Friendly show-off moves with motion trails: `flying kick`, `roundhouse`
(spin kick), `karate chop`, `block`, `backflip`, `superhero landing`.

## Phase 4: Superpowers + explosions

Magic effects with sound: `sparkles` (magic wand), `power blast` (rainbow
beam), `rainbow` (confetti explosion), `shield` (bubble), `fruit rain`
(falling mini fruits — try `mango rain`), `power up` (glowing aura).

## Phase 5: Cinematic environments + camera

Pick a **Place**: Magic Forest, Fruit City, Candy Clouds, Underwater Party,
Magic Stage — or type it (`magic forest`, `underwater`, `stage`…).

Pick a **Camera** move and press *Move camera*, or type it: `zoom in`,
`zoom out`, `pan left`, `pan right`, `orbit`, `camera shake` (gentle),
`close up`, `reset camera`.

## Phase 6: Professional sound + editing

All sound is generated in code (WebAudio, no audio files): boing, pop,
sparkle chime, whoosh, cheer and blast effects play automatically with the
moves. **Music** toggles a cheerful arpeggio loop; **Mute** and **Volume**
control everything, including recordings.

Editing in one line — character, place, camera, moves and a caption:

    Bablu in magic forest, zoom in, dance, happy "Yummy yummy mango!"

Captions are drawn into the video (big kid-friendly text), so recordings
include them. There is also a caption box, title/end cards, the keyframe
editor (frame slider + part sliders), and **Record video** exports a
vertical MP4/WebM with sound.

## Phase 7: Bablu Mango Bear movie (3–5 minutes)

Press **▶ Bablu Movie** to play *Bablu Mango Bear — The Magic Mango Chase*
end-to-end (about 4 min 54 s): title card, 13 scenes across all five
places with expressions, martial arts, superpowers, camera moves, captions
and music, then an end card. Press again to stop. Record while it plays to
export the whole movie.

Scenes are editable data in `src/movie.js` — change characters, places,
moves, captions or durations and the player follows. `validateMovie()`
checks the script (known names, total 180–300 s) and runs in the tests.

## Run (desktop app)
Install Node.js LTS, then:

    npm install
    npm start       # opens the app
    npm run dist    # builds an installer in dist/
    npm test

Internet is needed only for npm install and the first build.

## Your own 3D model
Choose a .glb file. Whole-body moves (jump, spin, smash jump) apply to it; arm and leg moves need a rigged model, which is not supported yet.

## Upload to YouTube
    cd tools
    python3 upload.py ../video.mp4 --title "Fruit fight"

See the top of tools/upload.py for one-time setup.
