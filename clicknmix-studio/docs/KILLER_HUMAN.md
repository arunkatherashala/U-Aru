# Human Generator 1.0 — K Studios Visual Quality Gate 1

One Killer call builds a complete human: realistic proportions
(hero ~6.2 heads stylized, kid ~4.5), lofted V-taper torso with
pec/ab relief, lofted skull/jaw, human face (almond eyes,
tapered brows, nose, smile/grin), swept hair, SSS skin finish,
form-system muscle limbs and fists, and a superhero suit.

```killer
let nova = studio.character("NOVA")
nova.human(1.9, 0.85, "#B87A59", "#102B65", "#D9A72E", "#1A1210", "hero", "determined")
```

`hero.human(height, muscle, skin, suit, accent, hair [, style [, expression]])`

- `height` 0.8..=2.6, `muscle` 0..=1 (validated; bad values are
  script errors). Colors are palette names or `#RRGGBB` hex.
- Styles: `hero` (armor panels, glowing emblem, belt, cape),
  `kid` (shirt, shorts, skin limbs, big head), `jacket`
  (neon-trim jacket, inner shirt, pants), `armor` (orange-style
  plates, abs panel, glow lines, gauntlets).
- Expressions: `determined`, `happy`, `confident`, `calm`
  (brow angle + smile vs open grin).
- Standard part names — `Hips`, `Torso`, `Head`, `Skull`,
  `Hair`, `LeftArm`/`RightArm`, `LeftLeg`/`RightLeg`, `Cape`,
  `Emblem` — so clips, `hero.breathe`, `hero.blink`, costume
  and rig authoring compose without new wiring.
- Finishes: `part_finish(name, "skin")` (SSS wrap + pores) and
  `"hair"` (sheen strands) are available for any part.
- Prop shape: `hero.part(parent, name, "serpent", length, ...)`
  builds an S-curve serpent staff (head, jaw, forked tongue).

Examples: `killer/characters/nova.killer` (NOVA + idle/flight
clips), `examples/human_demo.killer` (NOVA + Scratch kid +
Python hero + Java hero first-shot test).

Honest limits (Gate 1): stylized humans, not photoreal;
no skinning/muscle deformation yet (rigid pivots — A10
direction: multi-bone rig with smooth skinning weights);
hair is sculpted strands, not simulated; face is a rich
preset, not identity morphs.
