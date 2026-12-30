# K-Studios Planning Engine + 3D → AI Workflow — Design Report

Concept only. No code imported from the reel or any outside stack.
Every idea below is translated into Killer (`.killer` content) +
Rust engine mechanism, mapped onto systems already in the tree.

## 1. Why mama asked for this

Two statements drive the whole design:

- "Manam edi ina chustha proper ga cheyadaniki planning engine kuda
  undali kada manatho to make best"
- "Manam product future lo uses use chestha they should get best
  not bad models"

And today's evidence: fruit match passes kept thrashing — one scale
up, another part breaks (match17 went backwards). The user's own
rule came out of that pain:

```
scale_clamp       = [0.80, 1.30]   // bayata vellaku
change_per_step   = 0.10           // okka sari 0.10 matrame
Step 1 body → screenshot. Step 2 face → screenshot. ...
```

A planning engine is that rule, made into software, so future users
get the discipline automatically instead of learning it by breaking
models for a week.

## 2. The 3D → AI idea, translated to K-Studios

The reel's workflow (3D blocking → AI final look) has one good core
idea: **lock structure in 3D first, let AI polish the surface last.**
Copied literally it would hurt us: an AI image is pixels, not a
reusable animated character, and identity drifts every generation.
Our version keeps the strength and removes the weakness:

```
Killer scene (TRUTH)                AI layer (ADVISOR / FINISH)
─────────────────────               ───────────────────────────
character identity, pose,     →     look variants, material/light
camera, timing, story beats         suggestions, grade ideas
        ↑                                   │
        └──── learnings back-ported ────────┘
              into engine + .killer values
```

Rules that never break:

1. The `.killer` character is the source of truth. AI output is
   never shipped as "the character".
2. AI receives guides from our own renderer (beauty + depth +
   normal + part segmentation + identity card), so it polishes
   *our* pose/composition instead of inventing a new one.
3. Every AI suggestion returns as a **structured, range-checked
   instruction** (the existing `ai_assist.rs` allowlist pattern:
   parse → allowlist → range check → Killer script; no free code).
4. What the AI look does better (gloss, rim light, softness) gets
   back-ported into engine material/light/shape systems, so the
   native K-Studios render itself climbs. That is how the studio
   reaches that range, not by renting it per frame.
5. Any external AI service is a replaceable adapter behind the
   planner. Killer content and the engine never depend on it;
   offline, the studio still works at native quality.

## 3. Planning Engine architecture (7 layers)

### L1 — Identity Card (reference spec, per character)
The pin-to-pin tables the user dictated become data, authored in
Killer, one card per hero/warrior:
- pins: part → x/y/z, scale, angle, color (banana tip y 0.92 vs
  band y 0.62; fist y above eye y; shoe x ±0.46…)
- identity must-haves (watermelon = muscles + kopam; grapes = leaf
  on top + sunglasses + thumbs up; banana = ninja gi + black pant;
  strawberry = bottom point + cape in air)
- must-nots (no stem on watermelon, no tongue out on grapes,
  no name text on hero suits — symbol only)
- proportion locks, palette, finish target (roughness ~0.22 vinyl)

### L2 — Planner (the brain before the hands)
Input: goal ("banana identity lock", "Episode 1, 45s", "warrior #5
poster"). Output: an ordered plan, not edits.
- Decomposes into steps with dependencies: body → face → limbs →
  dress/cape/leaf → material/light → pose/camera.
- One quality lever per step; each step names its target pins,
  allowed value range, and its screenshot gate.
- Enforces the clamp `[0.80, 1.30]` and delta `≤ 0.10` per step;
  half-strength corrections by default, full values only when the
  user explicitly gives exact values.
- Knows engine-vs-content: a missing capability (gi front panel,
  leaf cup) becomes an engine step first, content steps after.
- Parallelism: independent characters/tracks plan in parallel;
  same-tree steps serialize. This is the "parallel ga implement"
  rule, encoded.

### L3 — Executor (structured instructions only)
Reuses the existing `ai_assist.rs` pattern. The planner emits
allowlisted instructions; the executor turns them into `.killer`
diffs (content) or flags a missing Rust mechanism. One authoritative
source per value — duplicate assignments are a planner error, caught
before render, not after a wasted screenshot.

### L4 — Proof Renderer
Every step renders its evidence automatically:
- compare sheet (original top, ours bottom), solo front, dance
  stopped, standing still for shape checks
- grey/plain pass when judging form, rich pass when judging finish
- for video: frames across the whole timeline, watched in full —
  a screenshot is never a video verdict

### L5 — Critic / Quality Gate (reject bad models automatically)
This is the "future users get best, not bad" layer:
- Mesh gate: existing `validate.rs` (degenerate/non-manifold/
  boundary/normals) must pass.
- Pin gate: measured part positions vs Identity Card pins.
- Identity gate: must-haves present, must-nots absent, face reads
  confident/angry not cute/scared at small size (first-look gate).
- Regression gate: new render scored against previous best;
  **worse = auto-reject + rollback**, with the reason recorded.
  Match17-style backwards passes become impossible to ship.
- Rich gate: material/light/detail vs reference; cheap look fails
  even if shapes are right.
- The user's score is final and stored; the critic never scores
  above the user.

### L6 — Memory / Ledger
Every step logs: plan, values changed, before/after renders, gate
results, user verdict. Failed values are remembered ("hand 0.40 was
too small, 0.95 correct") so the planner never repeats a known-bad
move. This ledger is also the training signal for better defaults
for future users.

### L7 — AI Finish Pass (the 3D → AI layer)
- Export guides from our renderer: beauty, depth, normal,
  segmentation, plus the Identity Card as the style lock.
- AI proposes look variants; planner converts the winning look into
  structured instructions (material, light, grade, small shape
  deltas within clamp) and re-renders natively.
- Optional final grade on a finished video only with explicit user
  approval; identity, pose and timing stay native.
- Cost/latency guard: AI pass is per-poster/per-shot-keyframe, never
  per-frame dependency for the channel pipeline.

## 4. How it runs the real work

**Character pass (today's pain, fixed):** Identity Card → planner
orders body/face/limbs/dress → each step ≤0.10, screenshot, gate →
regression check → user verdict → ledger. No more thrash.

**17 Warriors series:** one Identity Card per warrior (from the 17
reference images already saved), shared engine systems (face, hands,
costume, gloss) lift all of them; planner schedules characters in
parallel tracks, episodes from templates so the channel never stops
while quality climbs.

**Episode (Fruit Fight Ep.1):** existing `production.rs`
(screenplay/animatic/continuity) feeds the planner: story beats →
shots → per-shot character/camera/VFX steps → voice lines →
full-video watch gate → publish gate (explicit approval only).

**Future users:** Beginner mode = pick warrior + episode template +
look preset; planner + gates guarantee a floor quality. Expert mode
= edit pins and values directly, still clamp- and gate-checked.
Quality profiles already in `quality.rs` (FAST/STYLIZED/CINEMATIC/
ULTRA) become planner presets.

## 5. Killer-facing API sketch (proposal, not existing code)

Mapped onto the current `studio.*` / `hero.*` style:

```killer
let banana = studio.character("BananaNinja")
banana.identity("ninja_gi", "black_pant", "headband_tails")
banana.pin("Tip", 0.18, 0.92, 0, 0.42)
banana.pin("Headband", 0, 0.62, -0.06, 0.92)
banana.forbid("tongue_out")

let plan = studio.plan("banana_identity_lock")
plan.step("body").lever("shape").max_delta(0.10).gate("compare")
plan.step("face").after("body").gate("identity")
plan.run()   // renders proof + gate report per step
```

Rust side stays mechanism: planner graph, clamp/delta checker,
pin measurement, gate scoring, ledger storage, guide export.
All character/episode content stays in `.killer`.

## 6. Roadmap (each phase proven by render + tests)

- **P0 Ledger + clamp checker:** record steps/values/verdicts;
  reject out-of-clamp or >0.10 changes. Prove on banana Step 1
  (body only) — the exact step already queued.
- **P1 Identity Cards:** 4 fruit heroes first, pins from the user's
  tables; pin gate on compare sheets.
- **P2 Critic gates:** regression reject/rollback + first-look +
  rich gate wired into every pass; match-style backwards pass must
  fail the gate in a test.
- **P3 Planner decomposition:** goal → ordered steps with
  dependencies and parallel tracks; episode template for Ep.1.
- **P4 Guide export + AI finish adapter:** depth/normal/segmentation
  from our renderer; one poster look-variant loop, back-ported
  natively; identity drift measured, not assumed.
- **P5 Warrior factory:** Identity Cards for all 17, series
  scheduling, beginner presets — the future-user product surface.

## 7. Risks, stated plainly

- AI identity drift: mitigated by guides + Identity Card + native
  re-render; AI never owns the character.
- Planner overfitting one poster: gates include turntable/frames
  and small-size first look, not one hero angle.
- Cost/latency of external AI: adapter is optional and keyframe-
  only; native path always shippable.
- Channel stopping while building: episode templates + parallel
  tracks; quality work and publishing are separate queues.
- Scope creep into imported stacks: concept only, as always —
  no Blender/Python/JS content, no foreign API names in Killer.

## 8. Success metrics

Identity % vs reference (honest, per character), user score trend,
regression passes shipped = 0, steps-to-pass per character falling,
17 warriors all above the identity gate, episode render time, and
native render closing on the AI-finish look each cycle.

**Bottom line mama:** 3D truth in Killer, AI as polish advisor,
planner enforcing order + clamp + gates, ledger remembering every
lesson. That is how K-Studios reaches that range itself — and how
future users get best models by default, not bad ones.
