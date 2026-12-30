# K-Studios Planning Engine P0+P1

Sai's anti-thrash rule, in software: future users get best
models, not bad ones, because the discipline is automatic.

## Rules (enforced, not advice)
- `scale_clamp = [0.80, 1.30]` — outside values clamp/reject.
- `change_per_step <= 0.10` — one step moves at most 0.10.
- One lever per step, ordered: body -> face -> limbs -> dress.
- Gate before the next step; regression (score below ledger
  best) rejects + rolls back. The user's score is final.
- Ledger remembers failed values; they are never repeated.

## Killer API (content in .killer, mechanism in Rust)
```killer
banana.identity("ninja_gi", "black_pant", "headband_tails")
banana.forbid("tongue_out")
banana.pin("Tip", 0.18, 0.92, 0, 0.92)

let plan = studio.plan("banana_identity_lock")
plan.step("body", "shape", "compare", 0.10)
plan.step("face", "expression", "identity", 0.10)

let next = studio.plan_step(1.0, 0.40)   // -> 0.90, not 0.40
studio.ledger(banana, "body", "body.scale_x", 0.88, 0.84, "pass", 0.78)
let gate = studio.gate(banana, 0.80)     // 1 pass / 0 fail
```

Demo: `examples/planning_demo.killer`
Engine: `crates/killer-core/src/planning.rs`
Design: `docs/PLANNING_ENGINE_3D_AI.md` (P0 done; P1 identity
cards for all heroes, P2 critic gates, P3 planner decomposition,
P4 AI finish adapter, P5 warrior factory next).

## P1 (2026-12-30): identity cards + compare gate
All 4 heroes have Identity Cards (must-haves/must-nots/pins)
in `examples/planning_p1_demo.killer`. Compare gate adds a
coverage floor (default 0.90) on top of identity/pin/regression:
```killer
let score = studio.compare_gate(melon, 0.80)  // identity 0..1, 0 = fail
let report = studio.gate_report(melon, 0.80)  // COMPARE PASS coverage..
```
Missing identity parts fail even at a high score; pin drift
lowers the identity score. Next: P2 measured pins from render.

## Episode pipeline
`studio.episode(title, secs)`, `studio.episode_scene(name,
start, end)`, `studio.voice(character, line, at)`,
`studio.episode_manifest()`, `studio.episode_srt()` — timeline
validated (no gaps/overlaps), voice files named 01_character.wav,
SRT subtitles + ffmpeg stitch command in the manifest.
Demo: `examples/episode1_pipeline.killer` (45s, 6 scenes).
