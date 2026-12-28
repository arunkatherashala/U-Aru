# K Studios SDF Heroes — 1000% Quality Push

Sai: "really good but 1000% improve avali". Six render iterations,
each visually checked and fixed before the next (Luna self-test rule).

## Root causes found
1. Proportions: small bodies, long noodle legs, tiny eyes/mouths vs
   the reference (huge round body, short thick limbs, oversized
   fists/shoes, very large brown eyes, thick angled brows, big grin).
2. RoundedBox SDF extent is half + radius — shoes, teeth and gi
   panels were far bigger/blockier than authored.
3. Material blending across wide smooth-union bands washed cuffs
   and gi legs into rainbow gradients.
4. Dull purple checker studio; heroes filled ~47% of frame height.

## Changes (native Killer engine, no external code)
- Heroes rebuilt: huge bodies, trapezius shelf, deltoid/bicep/
  forearm/quad/calf bellies, oversized knuckled fists, chunky
  yawed sneakers with laces, depth-staggered team-poster layout.
- Faces: large brown iris + limbal ring + double catchlight,
  pressing upper lids, thick separated angled brows, carved mouth
  cavity (SDF subtract) with recessed back wall, teeth band, tongue.
- Sash hugs the belly as a capsule arc; cuffs run to the fist.
- Renderer: saturated teal cyclorama with halo, glossy floor with
  light pools + reflections (checker removed), cyan rim light,
  front fill, brighter hemisphere, poster vibrance + vignette,
  bolder melon rind, subtler strawberry seeds / grape bloom.
- New solo watermelon poster scene (`--sdf-pbr W H S solo`) on a
  green cyclorama, reference framing.

## Honest limits
Still CPU sphere-traced SDF masses, not sculpted meshes or painted
textures; no GPU in this VM; faces/proportions are stylized and
remain short of the reference/Pixar range. Next: GPU port on Sai's
machine, sculpted mesh authoring, painted texture detail.
