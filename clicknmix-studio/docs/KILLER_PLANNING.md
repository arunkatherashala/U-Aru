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

## P2 (2026-12-30): measured pins + presence + rollback, drape/taper
Gate no longer trusts the authored card. Pins are measured
from built part mesh centres (relative Body centre, /2 hero
units); identity terms are proven by mapped parts existing
in the built character; regression rolls back in the ledger.
```killer
pineapple.identity_part("diamond_skin", "Body")
pineapple.pin("LeftHand", -0.76, 0.24, 0.24, 1.00)
let score = studio.measured_gate(pineapple, 0.68)
let report = studio.measured_report(pineapple, 0.68)
let decision = studio.rollback(pineapple, 0.68)  // SHIP/ROLLBACK
```
Heroes drape/taper lever (vest/armor slabs + ball bodies):
```killer
pineapple.drape("VestL", 0.75)   // wrap + hem taper + folds
pineapple.taper("Body", 0.55)    // waist/crown silhouette
pineapple.finish(0.45)
```
Demo: `examples/heroes_p2_demo.killer` (7 warriors, all
measured gates pass). Next: P3 planner decomposition.

## P3 (2027-01-02): pre-build character plan + scorecard
The plan is written BEFORE the character is built: reference
target, proportions, weighted visual checks and locked parts.
A plan without a reference, proportions or at least 3 checks
is not buildable (`plan_text` errors). After the render,
every check must be scored — missing/unknown checks error
instead of inflating the score — and the scorecard queues
exactly ONE biggest next fix (largest weighted gap).
```killer
let cp = studio.character_plan("BananaNinja", "original banana reference")
cp.proportion("body_scale", "0.84,1.25,0.92 taller narrower")
cp.check("face", "angry brows, confident grin", 0.30)
cp.lock("headband_tails")
let plan_text = studio.plan_text("BananaNinja")   // before include/build
include("../killer/characters/banana_ninja.killer")
// ... render ...
let card = studio.score_render(banana, "face", 0.58, "silhouette", 0.60,
                               "costume", 0.72, "limbs_finish", 0.68)
```
Proof: `examples/planning_gate_proof.killer` — Banana Ninja
plan written before include, poster rendered, scorecard
64% overall, one next fix: face. Scores stay at/below the
user's verdict; the gate never raises them.
