# K-Studios — Concept & Characters (Mana Concept, Mana Characters)

Owner: Sai Arun Kumar Katherashala. Channel: ClickNMix (@ClickNMix-x3w).
This file is the single saved record of the concept and every character,
so nothing is lost. Content lives in `.killer`; Rust is only the engine.

## The Concept

- **Killer** is Sai's own programming language: simple, easy, fastest to
  author, with advanced-AI-language ambition — built to beat all languages.
- **K-Studios** is Sai's own studio built in Killer. It exists to prove and
  popularize Killer by dogfooding it for real studio work (ClickNMix kids'
  fruit songs/videos: Songs•Fun•Family / Sing•Dance•Learn•Grow).
  It is not a small side project.
- **Killer-only rule:** characters, animations, scenes, movies and studio
  logic in `.killer` via the `studio.*` / `hero.*` API. Rust crates
  (`killer-core`, `killer-vm`, `killer-render`, `killer-cli`) are only the
  engine mechanism. No JS/Python content. Everything maintained on `main`.
- **Quality bar:** always rich and good range; a cheap look is not
  acceptable. Judge every render against its reference image, honest
  score, screenshot/video evidence before claiming a fix. Watch a full
  video before judging it.
- **Reference rule:** a shared reference image is the actual target to
  equal (100% match goal), not loose inspiration.
- **Fix discipline (learned the hard way):** one lever per step,
  `scale_clamp = [0.80, 1.30]`, `change_per_step <= 0.10`, screenshot
  after each step (body → face → hands/legs → dress), clay render before
  final (texture must not hide a bad mesh), rig bones must stay on mesh.
  Rebuild wrong parts (delete + new), do not endlessly tweak them.
- **Planning Engine:** Identity Cards (pin-to-pin must-haves/must-nots),
  planner with clamp rules, proof renderer, critic/quality gate with
  regression rollback, memory ledger, optional AI finish pass where the
  Killer scene stays the truth (3D structure lock, AI polish last).
  Full design: `docs/PLANNING_ENGINE_3D_AI.md`.
- **Future users must get the best, not bad models:** engine improvements
  lift every character and every future user, not one-off hacks.
- **Breakdown passes:** `studio.breakdown(...)` renders
  RIG / ANIMATION / CLAY / NORMALS / TEXTURES / FINAL labelled sheets
  (see `docs/KILLER_BREAKDOWN.md`).

## Fruit Heroes (original four — identity lock)

Style DNA: huge body, thick limbs, oversized fists/shoes, inset eyes,
angry/confident brows, D-smile/grin, glossy vinyl, saturated cyclorama
background, soft shadow. Common: big hands, big shoes, wide stance,
angry face, roughness ~0.22.

### Watermelon Fighter — identity: MUSCLES + KOPAM (anger)
- Round spherical body, dark green wavy stripes (`#0E6B2E`, count 9).
- Huge muscular green arms/biceps, round fists beside face (fist y above
  eye line = power), red wristbands.
- Big eyes, angry brows, wide open grin with teeth + tongue.
- Thick red belt (`#E02020`), centre knot + ribbons.
- Muscular green legs, wide stance, big red sneakers, white sole.
- Role: power hero (Hulk-like), powerful but fearful/comic.
- File: `killer/characters/watermelon_fighter.killer`

### Grapes Hero — identity: LEAF ON TOP + SUNGLASSES + THUMBS UP
- Large round green leaf on top of head, angled left, stem visible.
  No veins. Leaf parented to head bone (turns with head).
- Many tightly packed round purple grapes (`#7B2DCE`), triangle body
  (wide top, narrow bottom), no empty gaps.
- Rebuilt sunglasses: rounded-rect lenses smaller than face, thick frame
  behind lens, visible bridge, curve wrap. Not flat plates.
- Rebuilt mouth: half-sphere cavity (hole going inside), teeth top,
  tongue bottom, gap below sunglasses.
- Purple arms, white gloves, both thumbs straight up.
- Short purple legs (mirrored identical), big purple sneakers, white sole.
- Role: cool tech/gadgets/comedy. Line: "Cool ga undu mama!"
- File: `killer/characters/grapes_hero.killer`

### Banana Ninja — identity: NINJA DRESS + BLACK PANT + POSE
- Tall curved banana body, small tip angled right (tip above headband
  only ~20% of body), headband around head (not a cap) with two long
  tails flying.
- Angry brows, big eyes, confident grin (not O mouth, not cute baby).
- Black ninja gi fully covering torso, small yellow chest V only,
  black belt with side knot. No crossed V-strap swords.
- Left open palm forward, right fist back, black wristbands on wrists.
- Wide kung-fu stance, baggy BLACK pants (not yellow legs),
  black sneakers with yellow stripe.
- Role: karate speed/kicks, hot-headed, good-hearted, jumps in first.
- File: `killer/characters/banana_ninja.killer`

### Strawberry Hero — identity: POINT AT BOTTOM + CAPE IN AIR
- Strawberry shape: wide top tapering to a point at bottom (not tomato),
  cream seeds all over (`#FFE8C8`).
- Large green leaf crown raised up + stem.
- Red cape flowing to the left in the air.
- Angry brows, big eyes, wide grin. Red arms, white round fists.
- Muscular red legs, wide stance, big red sneakers, white sole.
- Role: smart cape captain/leader with shield.
- File: `killer/characters/strawberry_hero.killer`

### Durian Villain
- Dark spiky body, red eyes, jagged teeth, arms down with fists.
- Reason: angry because his smell excludes him from every party.
- Episode 1 wins by including him, not only by hitting.
- File: `killer/characters/durian_villain.killer`

## Fruit Fight — Episode 1: "Durian Vachadu!" (45s)

Marvel bar = villain + danger + each hero's power + final team moment,
a story kids rewatch, villain has a reason. Not a poster dance.

1. Party 0–5s: dance, music stops, shadow.
2. Entry 5–10s: Durian drops, ground cracks, "Nannu pilavakunda party aa?!"
3. First fight 10–20s: heroes lose (banana kick caught, watermelon
   shockwave fails, grapes bombs eaten, strawberry punch hurts on spikes).
4. Heart 20–28s: Durian excluded from parties for his smell;
   "Pilisthe... nenu kuda dance chestha."
5. Team 28–38s: heroes include him; grapes removes sunglasses,
   "Cool ga undu... anna"; watermelon offers hand.
6. Dance + hook 38–45s: all dance, balloons on spikes,
   "Idhe naa first party!", title FRUIT FIGHT, Rotten Mango Part 2 hook.

Message: victory by including. Telugu-script dialogue exists for AI voice
(separate voice per character; voice tool still to finalize).

## The 17 Fruit Warriors (series roster)

Shared by Sai on 2026-12-29 (17 reference images, kept by the assistant;
reference images themselves are not in this repo). Intent: a series at
original-image quality in K-Studios without stopping the ClickNMix
channel. Names/roles/order still to confirm with Sai — do not invent
canonical names. Visible subjects include: Fruit Warriors poster,
Fruit Fight poster, Pineapple king/knight, Kiwi Blade, Cherry,
Dragon Fruit, Coconut snow warrior, Mango muscular, Apple knight,
Orange wrestler, Banana ninja sword, Grapes tech goggles,
Strawberry warrior sword/shield, Watermelon cape.

Full roster table, status and series/world-fruits plan:
`docs/FRUIT_WARRIORS_17_ROSTER.md`.

Implemented character files so far include `apple_king.killer`,
`apple_king2.killer`, `dark_king.killer`, `dark_king2.killer`,
`watermelon_hero.killer`, `grapes_hero2.killer` alongside the original
four and Durian. Not all 17 warriors are implemented yet.

## Human Characters

- **Sai Arun Hero** (`sai_arun_hero.killer`): Sai himself as superhero,
  height 1.75m, navy `#142B55` / gold `#D6A52A`, lightning symbol emblem
  (no name text on suit), cape. Short black hair, beard, mustache,
  warm brown skin. User-rated 7/10 (2026-12-29).
- **NOVA / Girl** (`nova.killer`): star symbol emblem, long hair.
  User-rated ~6–6.2/10.
- **PremiumBoy / red boy** (`premium_boy.killer`): separate cartoon mode,
  age_look 16, grey beanie, open red plaid + white tee, jeans.
  User-rated 4.5/10.
- **TitanX** (`titanx.killer`): mech hero, received all engine systems.
- Human direction (2026-12-29): real human over cartoon for Sai/Girl/NOVA
  (head 1/7.5 of height, face in three equal parts, hair strand cards,
  muscle groups not balloon capsules). Photoreal honestly 2/10 then;
  proportions first, then watertight ring mesh, face topology, materials.
  No Marvel-range claims until the render proves it.
- Reference gang (cat / philosopher-thatha / robot / crystal): equal the
  reference, no names. User scores: Cat 8.5, Thatha 7, Robot 6.5,
  Crystal 6, overall 7 vs reference 9.5.

## Channel / Published

- ClickNMix YouTube (@ClickNMix-x3w), Instagram @clickn.mix.
- Fruit Fight poster posted to channel Posts (English caption),
  2026-12-30, with Sai's approval.
- "Happy New Year 2027 Fruit Heroes ClickNMix" Short scheduled for
  Sydney, Australia midnight 2027-01-01 00:00 AEDT
  (= 2026-12-31 08:00 EST): https://youtube.com/shorts/D_w72KlHhHw
- Outside-K-Studios generated videos are diagnostic/quality reference
  only; the deliverable is the same quality inside K-Studios.

## Honest Status (2026-12-30)

- Fruit heroes ~76–85% of original references depending on character
  (grapes clay ~75–79%, final ~81–85% after sunglasses/mouth rebuild).
  100% match not yet reached — keep fixing step by step.
- Next: grapes Step 2+ approval flow, then same rig/clay discipline for
  watermelon/banana/strawberry, 17-warrior series planning, Episode 1
  voice + 45s in-studio build.
