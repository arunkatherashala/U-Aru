# ClickNMix Animator

Type moves (jump, punch, spin, kick) and a 3D watermelon hero performs them. Record a vertical video.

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
