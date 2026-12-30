# Fruit Fight — 17 Warriors Roster (Mana 17, Mana Channel)

Owner: Sai Arun Kumar Katherashala. Channel: ClickNMix (@ClickNMix-x3w).
Serious plan (2026-12-30): Fruit Fight series with the 17 fruit warriors,
then fruits from all over the world — a fruit channel that does not stop.
Every warrior is built in K-Studios (`.killer` content, Rust engine only),
at original-reference quality. Reference image = 100% target, not inspiration.

Related: `docs/K_STUDIOS_CONCEPT_CHARACTERS.md` (concept + original four
identity lock), `docs/PLANNING_ENGINE_3D_AI.md` (Identity Cards, clamp
rules, quality gate), `docs/KILLER_BREAKDOWN.md` (rig/clay/final proof).

## Rules for every warrior

- One warrior at a time. Identity Card first (pin-to-pin must-haves /
  must-nots), then rig → clay → final. Clay must pass before colour.
- `scale_clamp = [0.80, 1.30]`, `change_per_step <= 0.10`, screenshot
  after each step. Rebuild wrong parts (delete + new), do not tweak forever.
- Common DNA: huge body, thick limbs, oversized fists/shoes, wide stance,
  angry/confident brows, big grin, glossy vinyl, saturated background,
  soft shadow. Identity parts big, support parts small.
- Names/roles/order below are **working labels from the reference images**,
  not final canon — Sai confirms each name/role before an episode ships.
  Do not invent canonical names without Sai.
- Reference images (17, shared 2026-12-29) are kept by the assistant in
  `workspace/user/files/`; they are not in this repo yet. Character code
  (`.killer`) is what lives in the repo.

## The 17 reference entries

Status key: ✅ implemented in Killer · 🟡 partial/variant exists ·
⬜ not implemented yet · 🖼 poster/reference only.

| # | Working label | Reference file | Killer file | Status |
|---|---------------|----------------|-------------|--------|
| 1 | Fruit Warriors poster (full team) | `1000853352_45_s9bc.png` | — | 🖼 team target |
| 2 | Fruit Fight poster | `1000853351_46_ucos.png` | — | 🖼 series target |
| 3 | Pineapple King | `1000853350_47_9ni5.png` | `pineapple_king.killer` | 🟡 identity-skin pass ~65% |
| 4 | Kiwi Blade | `1000853349_48_004d.jpg` | `kiwi_blade.killer` | 🟡 identity-skin pass ~60% |
| 5 | Cherry warrior | `1000853348_49_l26w.jpg` | `cherry_warrior.killer` | 🟡 identity-skin pass ~68% |
| 6 | Dragon Fruit warrior | `1000853347_50_nu6m.jpg` | `dark_king.killer`, `dark_king2.killer` (villain variant) | 🟡 |
| 7 | Coconut snow warrior | `1000853346_51_kggh.jpg` | `coconut_snow.killer` | 🟡 identity-skin pass ~62% |
| 8 | Mango muscular | `1000853345_52_w89p.jpg` | `mango_muscular.killer` | 🟡 identity-skin pass ~65% |
| 9 | Apple Knight | `1000853344_53_z68l.jpg` | `apple_king.killer`, `apple_king2.killer` | 🟡 |
| 10 | Orange Wrestler | `1000853343_54_5c2t.jpg` | `orange_wrestler.killer` | 🟡 identity-skin pass ~68% |
| 11 | Banana Ninja (sword) | `1000853339_55_7nx6.jpg` | `banana_ninja.killer` (original four) | ✅ improving |
| 12 | Pineapple Knight | `1000853342_56_232n.jpg` | `pineapple_knight.killer` | 🟡 first build ~62% |
| 13 | Grapes tech goggles | `1000853341_57_ytsi.jpg` | `grapes_hero.killer`, `grapes_hero2.killer` | ✅ improving |
| 14 | Strawberry warrior (sword/shield) | `1000853340_58_8heg.jpg` | `strawberry_hero.killer` (cape captain) | ✅ improving |
| 15 | Watermelon cape | `1000853338_59_b5db.jpg` | `watermelon_fighter.killer`, `watermelon_hero.killer` | ✅ improving |
| 16 | Orange Wrestler (repeat ref) | `1000853343_60_2pwb.jpg` | — | ⬜ same as #10 |
| 17 | Apple Knight (repeat ref) | `1000853344_61_tgrd.jpg` | `apple_king.killer` | 🟡 same as #9 |

Honest count: 17 reference images = 2 posters + 13 unique warrior
subjects + 2 repeats. Implemented today: original four (watermelon,
grapes, banana, strawberry) + Durian villain + Apple King + Dragon
Fruit Dark King variants. Identity-skin pass 2026-12-30: engine patterns pineapple
diamond / citrus slice / fiber fuzz / mango blush / cherry
gloss + costume identity parts for Pineapple, Kiwi, Cherry,
Coconut, Mango, Orange and new Pineapple Knight (sword+shield)
(~60-68% reference, clay+final compare sheets in output/).
Still to build: warrior variants (sword/goggles/shield/cape)
of the original four. Equal-to-reference is NOT reached yet:
bodies are still sphere-based, faces generic, poses stiff.

## Core team (locked roles)

- **Watermelon** — power, muscular, fearful/comic. Identity: muscles + kopam.
- **Banana** — karate speed/kicks, hot-headed, jumps in first.
  Identity: ninja gi + black pant + kung-fu pose.
- **Strawberry** — smart cape captain/leader, shield.
  Identity: point at bottom + cape in air.
- **Grapes** — cool tech/gadgets/comedy, "Cool ga undu mama!"
  Identity: leaf on top + sunglasses + thumbs up.
- **Durian** — villain with a reason (excluded for his smell);
  Episode 1 "Durian Vachadu!" wins by including him.
  File: `killer/characters/durian_villain.killer`.
- **Rotten Mango** — Part 2 hook villain (voice tease at Ep.1 end).

## World fruits expansion (proposed, Sai to confirm order)

After the 17: every fruit in the world gets a warrior, one per episode
arc — papaya, guava, lychee, pomegranate, peach, pear, plum, fig,
passion fruit, rambutan, mangosteen, avocado, lemon, lime, blueberry,
raspberry, blackberry, muskmelon, jackfruit, sapota (chikoo), custard
apple, jamun, tamarind, dates, apricot, persimmon, star fruit, guava,
mulberry, cranberry, olive, kiwi gold, blood orange, green apple,
pear nashi, dragon fruit yellow, pineapple queen, coconut king.
Each new fruit: Identity Card → rig → clay → final → poster → episode.
No fruit ships below the quality gate; future K-Studios users must get
the best models, not bad ones.

## Series plan (channel must not stop)

1. Finish original four to reference quality (rig/clay discipline,
   one step at a time, Sai approves each step).
2. Episode 1 "Durian Vachadu!" 45s in K-Studios (story + Telugu dialogue
   ready; separate AI voice per character; Rotten Mango hook).
3. Introduce warriors in waves (3–4 per arc): Pineapple, Mango, Orange,
   Apple first (big, colourful, kid favourites), then Kiwi, Cherry,
   Coconut, Dragon Fruit.
4. Weekly rhythm: 1 Fruit Fight episode/short + 1 song + 1 poster post.
   Multi-language titles/captions (English first, Telugu/Hindi next).
5. Every engine improvement lifts all warriors at once — planning
   engine + quality gate before volume.

## Push / save rule

Concept, roster and every character `.killer` file are saved in this
repo on `main`. When a warrior changes, push the character file + any
roster/status update together so git always holds the latest truth.
