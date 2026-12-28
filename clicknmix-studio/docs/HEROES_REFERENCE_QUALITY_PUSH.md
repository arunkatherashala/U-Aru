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
