# K Studios — Heroes Push (all 4 fruit heroes)

Sai: "keep pushing mama" toward fruit-hero + epic cinematic references.

## What changed
- Strawberry/Banana/Grapes rebuilt as baked sculpted-pose characters
  (like Watermelon iteration 3): anatomy masses (deltoid/bicep/
  forearm/thigh/calf), 5-finger fists, detailed sneakers, cloth
  costume, fruit-skin pattern finishes. Poster clips now add life
  motion only instead of rotating straight arms into blobs.
  - Strawberry: tapered seeded body, layered flowing cape, leaf
    crown, white-glove guard fist + low fist, stance legs.
  - Banana: curved body, gi wrap panels + belt tails, headband +
    flying tails, open palm forward + chambered fist, wide stance.
  - Grapes: layered cluster (varied tone/size, grape bloom),
    leaf + curly stem, sunglasses, double thumbs-up, stance legs.
- Engine: `part_finish` now accepts grape_skin/orange_skin/
  dragon_skin/leaf (was unknown-finish error); `glove_cream`
  palette below bloom threshold (white gloves/toe caps blew out).
- Studio backdrop: floor emissive solved to backdrop floor tone,
  disc enlarged, soft radial contact blob grounds heroes, solo
  poster camera tightened (8.6, target 1.52).

## Visual iteration (4 renders checked)
1. Poses fixed; white glow, banana gi blob, horizon line remained.
2. Gloves cream/matte, cape darker/wider, seeds gold, banana legs
   wider, grapes face forward — headband became a black ring.
3. Headband flat brim, gloves still glowing — palette darkened,
   floor tone retuned.
4. Belt-shape headband, glove_cream 0.62, thumbs matte — accepted.

## Evidence
- output/heroes_push_before_after.png (before top, after bottom)
- output/heroes_side_by_side_reference.png (reference top, ours bottom)
- output/poster_{watermelon,banana,grapes,strawberry}.png
- Tests: 183 pass (146+19+18), incl. new sculpted-part/pattern/
  glove-cream assertions in advanced_fruit_heroes_team.

## Honest limits
Still stylized CPU prototype, far from reference/Pixar range:
procedural sphere masses (not sculpted mesh), horizon line reduced
but still visible, banana headband reads flat, gloves now grey-cream
(bloom tradeoff), no GPU in VM. Next: sculpted mesh + painted
textures + GPU renderer on Sai's machine.
