# K-Studios Planning Engine P0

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
