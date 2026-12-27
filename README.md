# ClickNMix Animator

Type moves (jump, punch, spin, kick) and a cute 3D fruit character performs them. Record a vertical video.

## Phase 1: 3D fruit characters

Pick a character from the **Character** dropdown above the moves box. The cast
(all original, built in code with Three.js shapes — no model files needed):

- **Wizard Banana** — curved banana hero with a tiny purple wizard hat
- **Apple**, **Orange**, **Strawberry**, **Mango** — fruit friends with leaves
- **Watermelon** — the original hero, now part of the cast
- **Bablu Mango Bear** — round golden-brown bear with a mango-leaf hat

Every character shares the same rig (eyes, smile, arms, fists, legs, shoes),
so all moves (`jump`, `punch`, `spin`, `kick`, `smash`), keyframe editing and
video recording work with whichever character is selected. Switching character
clears the current animation tracks.

## Run (desktop app)
Install Node.js LTS, then:

    npm install
    npm start       # opens the app
    npm run dist    # builds an installer in dist/
    npm test

Internet is needed only for npm install and the first build.

Moves also include `smash` (blast and sound).

## Your own 3D model
Choose a .glb file. Whole-body moves (jump, spin, smash jump) apply to it; arm and leg moves need a rigged model, which is not supported yet.

## Upload to YouTube
    cd tools
    python3 upload.py ../video.mp4 --title "Fruit fight"

See the top of tools/upload.py for one-time setup.
