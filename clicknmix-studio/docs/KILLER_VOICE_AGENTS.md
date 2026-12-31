# Killer Voice Agents — Plan

Goal: voice becomes a first-class citizen of Killer, the same way
quantum circuits and movie scenes already are. One simple language to
**listen, think, speak, and act** — for K-Studio movie voice acting,
a speaking reviewer, and general voice agents people can build.

Honest position up front: Killer will not magically contain a
world-class speech model. Speech recognition (STT), large language
models (LLM), and neural text-to-speech (TTS) are large trained
models. Killer's advantage is the **language + orchestration layer**:
simple syntax, typed pipelines, deterministic fallbacks, local-first
execution, and direct wiring into K-Studio, the reviewer engine, and
Killer Quantum — instead of gluing five Python libraries together.

## Why this is an advantage for Killer

1. **Movie voice acting built in.** Fruit heroes speak their lines in
   the same `.killer` script that animates them. No separate dubbing
   tool, no manual sync: `melon.say("Never give up!")` renders voice,
   lip-sync keys, and captions together.
2. **Reviewer that talks.** The reviewer engine already scores frames
   (crop, sound, captions, reference gap). A voice reviewer reads the
   score aloud and answers "enti fix cheyyali?" in conversation.
3. **Voice-controlled studio.** "Banana, dance cheyyi, camera zoom"
   becomes a parsed command, not a mouse hunt. Sai directs by voice.
4. **Agents for everyone.** If `agent` is a Killer keyword with
   listen/think/speak built in, a beginner writes a voice agent in
   ~10 lines instead of a framework tutorial.
5. **Local + private.** Small on-device STT/TTS for commands; cloud
   models only when the script asks. Kids' content stays safe.

## Killer voice syntax (proposed)

Design rule, same as quantum: the program reads like the idea.
Named voices, no index numbers, no boilerplate objects.

```killer
// 1) A character speaks in a movie
voice melon_voice = voice("hero", pitch: 0.9, energy: 1.2)
melon.say("Watermelon Fighter! Never give up!", voice: melon_voice)

// 2) Listen once, act on it
let heard = listen(lang: "te-en")          // Telugu + English mix
if heard.contains("dance") { banana.play("dance") }

// 3) A full voice agent
agent Reviewer {
    voice: voice("calm", lang: "te-en")
    brain: llm("local-small")              // or llm("cloud") explicitly
    tools: [review_movie, fix_camera, render]
    on_speak(text) {
        let answer = think(text)           // LLM + tools
        speak(answer)
    }
}
run Reviewer
```

Keywords: `voice`, `say`, `speak`, `listen`, `agent`, `think`,
`on_speak`. Everything else (wake word, streaming, interruption)
is options with sane defaults, not required ceremony:

```killer
agent Director {
    wake: "mama"
    interrupt: true        // user can barge in while it speaks
    memory: session        // none | session | saved
    ...
}
```

## Architecture

```
 microphone ──► VAD + wake word ──► STT ──► text
                                              │
                              Killer agent runtime (typed pipeline)
                              intent / command parser (deterministic)
                                              │
                              LLM brain (local or cloud, explicit)
                              tools: studio, reviewer, quantum, files
                                              │
 speaker ◄── audio mixer ◄── TTS ◄── reply text + emotion tags
```

Layers, owned by Killer where it matters:

| Layer | Killer owns | External model (pluggable) |
|---|---|---|
| Syntax + types | `voice/agent/listen/speak`, compile-time checks (voice exists, lang valid, tools declared) | — |
| Command parser | Deterministic intent grammar for studio commands; works offline, testable | — |
| Pipeline runtime | Streaming, barge-in, latency budget, fallback when a model fails | — |
| STT | Interface `SttEngine`, Telugu-English code-switch handling, confidence + alternatives | Whisper-class / Vosk-class models |
| LLM brain | Interface `Brain`, tool-calling contract, memory policy | Local small model or cloud API |
| TTS | Interface `TtsEngine`, emotion/pitch/energy tags, lip-sync timing output | Neural TTS; built-in formant synth as offline fallback |
| Audio | WAV/PCM mixing, ducking music under dialogue, loudness | — |

Key rule: **deterministic first**. Studio commands ("play dance",
"camera zoom in", "render") parse through the grammar — instant,
offline, unit-tested. The LLM only handles open conversation. If
the LLM is down, the studio still obeys voice commands.

## Movie voice acting for fruit heroes

Each hero gets a voice profile in Killer, next to its character file:

```killer
// killer/characters/watermelon_fighter.killer (addition)
voice melon = voice("hero", pitch: 0.85, energy: 1.25, lang: "en")
```

During `render_movie`, every `studio.play(hero, clip, secs, caption)`
line also produces: TTS audio for the caption, word timings for
lip-sync (mouth open/close keys from phoneme timing), caption text
burned in, and dialogue mixed over music with ducking. One script →
picture + voice + captions, already in sync. Telugu/Hindi/English
versions = same script, `lang:` changed, re-render.

Voice casting targets: Melon deep-hero, Banana quick-ninja,
Strawberry bright, Grapes cool. Distinct pitch/energy/formant per
hero so kids recognise who speaks with eyes closed.

## Reviewer voice

`--review` already emits a score + fix list. Voice reviewer wraps it:

- Speaks the verdict: "Score 53. Sound ledu, caption text ledu."
- Answers follow-ups using the report as ground truth (LLM may only
  cite measured checks — no invented scores).
- Accepts fix commands by voice and re-scores after the fix.

This is the "AI reviewer" Sai asked for, with ears and a mouth.

## Phases

- **Phase 0 (done, prototype):** `crates/killer-voice` — deterministic
  voice-command parser for studio commands (play/dance/camera/render/
  review, English + Roman Telugu keywords) and a simple formant
  speech synth writing WAV (offline fallback voice, clearly robotic).
  Unit tests. No models, no network.
- **Phase 1:** `voice/say/listen` syntax in killer-vm wired to the
  prototype synth + a real TTS engine interface; hero voice profiles;
  dialogue in soundtrack mix; lip-sync timing from TTS word marks.
- **Phase 2:** STT interface + one local model; wake word; voice
  control of studio end-to-end ("mama, banana dance cheyyi").
- **Phase 3:** `agent` keyword + LLM brain interface (local first),
  tool calling into reviewer/studio/quantum, session memory,
  barge-in.
- **Phase 4:** Neural TTS voices per hero (trained/licensed voices
  only), Telugu/Hindi/English dubbing pipeline, emotion tags.
- **Phase 5:** Agent packaging: share a `.killer` voice agent like a
  script; permissions model (mic, files, network) per agent.

## Honest limits

- Phase 0 synth is a formant robot voice — intelligible-ish vowels,
  not a singer, not a character actor. Real quality needs neural TTS.
- STT for Roman Telugu / code-switching is harder than English;
  expect errors, design confirm-before-act for destructive commands.
- LLM brains cost money/latency when cloud; local models are weaker.
  Killer syntax cannot change that tradeoff, only make it explicit.
- Voice cloning of real people: only with consent; hero voices are
  synthetic profiles, not copies of actors/singers.
- Latency: listen→think→speak under ~1s needs streaming everywhere;
  batch pipeline will feel slow. Budget it in the runtime design.
- No claim of "world best" until benchmarked: command accuracy,
  STT word-error rate on Telugu-English, TTS intelligibility,
  end-to-end latency — measured, published in the repo.

## Status update (2026-12-31, local, not pushed)

Voice mixing is done: `hero.speak()` / `studio.say()` lines are
synthesized to PCM (`MoviePlan::voice_clips_pcm`), mixed into
`soundtrack.wav` / `movie.mp4` by the killer-render audio mixer
with sidechain ducking of the music bed, alternating stereo pan,
and resampling from any clip rate. Individual `voice/NN_hero.wav`
files and `voice_manifest.txt` are still written for editing.
The reviewer now measures the actual WAV (peak, RMS dBFS, silence
%, clipping %) instead of scoring file existence, scores voice
timing (overlaps / lines past the end) from the manifest, and no
longer scores burned captions without a dark bar as missing.
Still honest limits: formant voice is robotic, not neural TTS or
singing; no lip-sync; overlapping lines sum rather than queue.

## Status update 2 (2026-12-31, local, not pushed)

Sai judged the first voice demo bad (360x640, plain background,
one hero). Fixed demo: `examples/voice_demo_fixed.killer` —
castle arena, 4 heroes incl. Grape 2.0, ultra/vinyl, each hero
speaks a short line, caption text matches the spoken words,
720x1280. Formant synth clarity pass: consonant classes now
sound different (sibilant noise, plosive burst, nasal hum,
liquid tone), sharper vowel formants, envelope floor so words
stop pulsing. Still robotic — clearer, not human.

Neural TTS interface is now real code, not just a plan:
`killer_voice::TtsEngine` trait with `FormantTts` (offline
fallback) and `NeuralTts` stub. Set `KILLER_NEURAL_TTS_CMD` to a
program that reads text on stdin and writes PCM16 mono WAV on
stdout (sample rate in `KILLER_TTS_SAMPLE_RATE`); output is
validated (WAV/PCM16/mono/rate, non-silent, 50ms-120s,
untruncated) before use; empty/over-long text and absurd
sample rates are rejected up front. Unconfigured or failing
backend falls back to formant via `synthesize_best`, which
reports the engine actually used; `synthesize_best_report`
also returns *why* a configured backend fell back (including
its stderr), so broken neural setup is visible instead of
silently robotic. No model is bundled and
no network call is made — neural quality arrives only when a
real backend is configured.
