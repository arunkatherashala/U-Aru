# K Studios — Heroes Reference Quality Push

Target: Sai's reference fruit heroes (watermelon/strawberry/banana/grapes)
and Bablu animation quality. Original characters only; reference is a
quality benchmark, not copied.

## What changed
- Watermelon Fighter redesigned in Killer: round wide body, baked dynamic
  flex pose (upper arm out, forearm vertical, fist at head height with
  finger bumps), wide power-stance legs, big sneakers, red sash on body,
  wristbands, bigger eyes/mouth, thick angled brows.
- Dynamic pose system: idle/flex/poster clips add bounce/arm-pump/stance
  on top of the sculpted flex instead of rotating straight arms.
- Materials: new `cloth` finish (sash/shoes/bands, no plastic glare),
  fruit-skin pattern finishes (`melon_rind` etc. via part_finish),
  stronger melon stripe pattern, matte whites (less eye/teeth bloom).
- Soft studio lighting: bigger softbox key area, gentle fill, weak rim,
  higher ambient; floor tinted from backdrop center + lower-backdrop
  floor blend for seamless cyclorama; hero posters render CINEMATIC
  surface detail with full-silhouette framing.

## Evidence
- `output/heroes_side_by_side_reference.png` — reference | before | now
- `output/poster_watermelon.png`, `output/fruit_heroes.png`

## Honest gap (still not reference range)
- Stripes read faint vs reference bold rind bands; netting grid visible.
- Mouth is flat black shape; reference has sculpted open mouth depth.
- Wristbands read as red tabs; shoes mushroom-like, laces weak.
- Horizon line still visible; eyes still glow white.
- Characters are procedural sphere assemblies, not sculpted anatomy;
  no soft-body/muscle deformation, CPU renderer, no GPU in VM.
Next: sculpted mesh proportions + pose-space correctives, painted
textures, GPU renderer on Sai's machine.

## Iteration 2 (stripes/mouth/wristbands/shoes/horizon/eyes)
- Bold rind bands: sharpened 9-band melon pattern, netting grid
  removed, geometry stripe pillars removed, darker melon_dark.
- Mouth: smaller maroon cavity, rounded cream teeth inside,
  bigger tongue (no flat black shape / white bar).
- Wristbands: chunky double torus cuffs wrapping forearms.
- Shoes: bigger rounded sneakers forward, thick cream sole.
- Horizon: earlier/full backdrop-to-floor melt, saturated floor
  emissive, AO/specular off on studio floor.
- Eyes: off-white eye_white, bigger iris, smaller catchlights.
- Iterated 4 renders visually (teeth/belt/wristband orientation
  fixed after inspection). Tests 177 pass.
- Honest gap: still procedural sphere anatomy, stiff pose, faint
  horizon line, sash tails oval, shoes simple vs reference.

## Iteration 3 (muscular anatomy review)
- Arms 30-40% thicker: deltoid + bicep + tricep + thick forearm
  masses; five-finger fists (4 curled fingers + thumb).
- Thick striped thighs + calves; wider sneakers, heel, toe cap,
  front laces; sash lowered to waist with knot + wide tails.
- Rind: per-stripe width/phase jitter, stronger wobble, pale
  groove highlight, fine pores. Melon/backdrop greens deepened.
- Face: smaller iris, teeth inside mouth top; poster camera
  widened so fists are not cropped. Tests 177 pass.
- Honest gap: still procedural sphere masses (no sculpted muscle
  anatomy), sash band partly occluded by body, shoes still
  mushroom-like from low camera, horizon line visible, mouth
  smaller than reference. Not reference range yet.
