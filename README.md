# K-Studios

Movie-making software where the movie is written in **Killer**, a small language made for it: characters,
moves, cameras, lights, worlds and sound are text files, and the studio turns them into pictures and video.

The two programs below are becoming one. [K_STUDIOS.md](K_STUDIOS.md) says what works, what is missing and what was tested.

| Folder | What it is |
|---|---|
| [`kore-studio`](kore-studio) | **KORE Studio**, the desktop app and its command line: GPU viewport, timeline, rigs, physics, worlds, sound, MP4 export |
| [`clicknmix-studio`](clicknmix-studio) | the engine (`killer-core`) that both use, and ClickNMix Studio: the fruit heroes, character tools and a CPU renderer |
| `clicknmix-project_0_g3bs.zip` | ClickNMix Animator, the first version, made with Three.js. See [its own page](CLICKNMIX_ANIMATOR.md) |

## Start

You need [Rust](https://rustup.rs). The first build takes a few minutes.

```sh
cd kore-studio
cargo run --release -p studio-app                                                   # the desktop app
cargo run --release -p studio-cli -- export examples/fruit_wars_battle_sound.killer battle.mp4   # a film with sound
```

```sh
cd clicknmix-studio
cargo run --release -- examples/watermelon_hero.killer                              # pictures in output/
```

## Tests

Run `cargo test --workspace` in each of the two folders. Renderer tests in `kore-studio` need a graphics adapter.
