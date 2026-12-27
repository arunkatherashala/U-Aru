# M1 / P4a sound and video export: pre-registered acceptance tests

Written and committed BEFORE the code. Targets are not changed afterwards; a missed target is reported as missed.
Numbers are measured with a release build on the development machine, on the default GPU adapter unless stated.
S(N) is the sample where frame N starts: `N * rate / fps`, rounded to the nearest sample, in whole-number arithmetic.

| Id | Test | Pass condition |
|---|---|---|
| D1 | Killer text | sounds, audio tracks and the mix are written in `.killer`; text -> model -> text is byte-identical and the model bit-identical for 200 random projects with sound; project files keep the A2 rule; every mistake names its line; cut and shuffled text never panics; the 6 old examples and the 67 content digests are unchanged |
| D2 | Generated sounds | sine, square, saw and triangle, pitch sweep and envelope agree with their formulas (error <= 1e-5); noise depends only on its seed |
| D3 | Files | WAV (16, 24 and 32 bit whole numbers, 32 bit float) is read exactly; FLAC exactly; MP3 and OGG Vorbis give the tone that was encoded (length within 1 codec frame, 1 kHz found within 1 Hz); a broken or missing file is an error with its name, never a panic |
| D4 | Resampling | 1 kHz at 44.1 kHz -> 48 kHz: length exact, delay 0, error <= -80 dB of the tone |
| D5 | Mixing | gain, pan, fades, loop, buses, master, a sound bound to a shot (with a dissolve before it): equal to hand-computed values (<= 1e-6) |
| D6 | Determinism | two processes give the same PCM SHA-256, and byte-identical WAV, AVI and MP4 files |
| D7 | Sync | a 1 kHz tone at frame N starts at S(N) +/- 0 samples, for 24, 25, 30, 60 and 7 fps, 44.1 and 48 kHz, N from 0 to one hour; sound length = S(frame count): 0 samples of drift at the start and the end, also for a film rendered from the middle |
| D8 | AVI | Motion-JPEG + 16-bit PCM: structure and index are checked, the PCM taken out of the file is identical to the mix |
| D9 | MP4 | H.264 + AAC-LC: an independent Rust box parser reads it; both tracks have the exact length; every frame decodes; three frames of the battle film at 1280x720 have PSNR >= 32 dB against the render; decoded sound, trimmed as the file says, has delay 0 samples against the mix and an error <= -20 dB |
| D10 | Speed | battle film, 300 frames, 1280x720, with sound, to MP4: <= 0.25 s per frame in total; H.264 + AAC encoding <= 1.0 s per second of film; mixing 10 tracks >= 20 times faster than real time |
| D11 | Size | that MP4 is <= 25 % of the AVI |
| D12 | Command line | `export --format mp4, avi or wav`, `--audio` with another sound file or `none`; mistakes give one clear line and leave no half-written file |
| D13 | Quality gate | the 178 existing tests pass; clippy `-D warnings` and fmt clean for `studio-*` |
| D14 | Real player | the MP4 plays in a player that is not ours (the installed Chrome, headless): size, length, sound and seeking to the middle; if it cannot run here, this is reported as not tested |

Killer-first: which sounds exist, when they play and how they are mixed is `.killer`; oscillators, decoders, the mixer
and the file writers are Rust. A library of sound effects is a content file, `killer/studio/sounds.killer`.
All test audio is generated in code. No recorded or copyrighted sound is added.

Out of scope: recording, sound in the app window, lip-sync, volume curves, ducking, reverb.
