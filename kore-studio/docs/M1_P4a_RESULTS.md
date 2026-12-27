# M1 / P4a sound and video export: results

Measured 2026-12-27, release build, Intel Arc 140V (integrated), Vulkan, while other builds ran on the machine.
Targets are in `M1_P4a.md`. The film is `examples/fruit_wars_battle_sound.killer`: the battle with 5 generated audio tracks.

| Id | Result | Measured |
|---|---|---|
| D1 | pass | 200 random projects, more than 100 of them with audio tracks; about 25 mistakes with their line; the 6 examples and 67 digests unchanged |
| D2 | pass | waves, sweep, envelope, seeds |
| D3 | pass | WAV and FLAC exact; the MP3 and OGG tones have 22,050 of 22,050 samples and are within 0.003 Hz; 480 cut or changed files: no panic |
| D4 | pass | 5 pairs of rates, exact length, at least 80 dB |
| D5 | pass | hand-computed values |
| D6 | pass | two processes: the same sound, WAV, AVI and MP4, byte for byte |
| D7 | pass | 0 samples off for 5 frame rates, 2 sample rates and frames up to one hour; 400 shots in a row start on their sample; length exact |
| D8 | pass | index walked; the PCM in the file is the mix |
| D9 | **pictures missed**, rest pass | Pictures (target 32 dB), two at each of three moments: 35.7 and 34.7, **31.0 and 30.7**, 32.1 and 32.0 dB. Sound: delay 0 samples, error -36.3 dB; lengths exact; every frame decodes |
| D10 | pass | 0.04 to 0.07 s per frame in total; H.264 + AAC 0.44 s per second of film; 10 tracks mixed about 280 times faster than real time |
| D11 | pass | 12.9 MB against 55.2 MB: 23 % |
| D12 | pass | 15 mistakes, one line each, no file left; an older file survives a failed export |
| D13 | pass | 211 tests pass: the 178 old ones and 33 new ones; 2 ignored (a helper process, the speed measurement of D10); clippy and fmt clean for all `studio-*` crates |
| D14 | pass | Chrome 159, headless: 1280x720, 10 s, jump to 5 s, played to the end, 0 frames dropped, sound decoded |

At 1920x1080 the film takes 0.10 s per frame and 21 MB.

## The missed target

H.264 as players support it keeps colour at half size. For frame 105 that alone, without any compression, leaves
32.0 dB, so 32 dB was not in reach there. Brightness, which keeps its size, is above 40 dB. The AVI has the same limit
(31.0 dB at that moment). The regression test guards 30 dB, as the one of the AVI does, not the target.

First measurements missed two more targets: encoding took 2.2 s per second of film and the MP4 was 29 % of the AVI.
Then the quantizer went from 22 to 24, which cost 0.3 dB in frame 105 (31.3 before), and the seconds of the film are now coded at the same time, each by its own
encoder. The number of processors has no influence on the file.

## What plays the files

- MP4 (H.264 Baseline, AAC-LC, index at the end): tested in Chrome only. It uses nothing unusual, so other browsers,
  phones, Windows Media Player, QuickTime and VLC should play it; that was not tried.
- AVI (Motion-JPEG, PCM): checked by structure and by decoding, not in a player. VLC and video editors read this kind.

## Found on the way

- M4A and MP4 sound files came 1,024 samples late, because the decoder library ignores their edit list. It is read now.
- `movie` and `new --from` lost the shots of scripts made of `shot` and `movie` blocks. They are kept now.

## Not done

- No sound in the app window, neither playback nor editing; the *Killer script* tab can edit it.
- `import` of a script made of `shot` blocks into an existing project leaves out its timeline and sound, and says so.
- Mono and stereo only. No volume curves, ducking, reverb, lip-sync or recording.
- Square and saw waves are the plain formulas: high ones sound harsh (aliasing).
- MP4: even sizes up to 3840x2160 and 60 pictures per second. OpenH264 runs without its assembly code, because the
  assembler NASM is not installed; with it encoding would be faster.
- H.264 and AAC licences: see the README.
- The same bytes are proven on one machine. The mix uses no maths of the operating system; the AAC encoder and the
  graphics card may round differently on another machine.
