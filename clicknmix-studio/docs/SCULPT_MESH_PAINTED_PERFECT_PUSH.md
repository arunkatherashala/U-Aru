# K Studios Perfect Push — Sculpt Mesh + Painted Detail

Sai: "We need to be perfect kada". Three render iterations, each
visually checked and fixed (Luna self-test rule). Original work,
reference used as quality benchmark only.

## Why we were not matching the reference
1. Faces: googly protruding eyes, floating stick brows, mouths were
   a floating white teeth bar + pink oval (grimace, not a smile).
2. Costume colors wrong vs reference: banana gi/belt/headband were
   blue/red (reference: black ninja gi), strawberry pink (reference:
   deep red), grapes blue TV sunglasses + purple hands (reference:
   black shades, white gloves).
3. Flat plastic diffuse: one solid color per part, glossy shell,
   no painted variation or surface micro-relief.
4. No mesh asset: the sculpt existed only as an SDF field.

## Changes (native Killer engine)
- **Sculpt-mesh authoring** (`crates/killer-core/src/sculpt_mesh.rs`):
  surface-nets extraction from the smooth-union SDF, field-gradient
  smooth normals, painted vertex colors, validation (degenerate /
  bounds / color variance), OBJ export with vertex colors.
  CLI: `--sculpt-mesh [resolution]`. Watermelon at res 72:
  13,713 vertices, 27,328 triangles, 0 degenerate, gate PASS.
- **Painted texture layer** (renderer): two-octave fbm tonal patches,
  fine grain, warm/cool paint shift, roughness variation over every
  hero surface; bump-perturbed normals for fruit-skin micro-relief;
  strawberry seed pits now have shadow rings.
- **Faces**: inset flatter eyes, smaller catchlights, curved
  two-segment brows close to the eyes, D-smile carved mouth with a
  recessed curved teeth band and smaller tongue.
- **Costume to reference**: black banana gi/belt/headband/shoes,
  deep-red strawberry + red cape/shoes + pointed leaf crown, black
  grape sunglasses + white glove thumbs-up, solid red watermelon
  cuffs, fruit roughness raised (less plastic).

## Iteration notes (honest)
- Iter 1 bump was too strong: heroes looked like lumpy clay, lip rim
  read as a red worm, cheek mounds as green balls — all removed/
  softened in iter 2. Banana headband slanted across the eyes —
  straightened in iter 3.

## Measured
- Tests: 193 -> **195 pass** (154 core + 23 render + 18 vm).
- Heroes 960x540, 2x2 samples, gate PASS, clipped white ~0.00%.
- Sculpt mesh gate PASS (above).

## Honest limits
Still not perfect and not reference/Pixar range: characters are
authored SDF masses (sculpt mesh is extracted from them, not
hand-sculpted), paint is procedural/vertex-color (no UV texture
maps), mouths still read as determined grimace more than smile,
CPU renderer (no GPU in VM), mesh not yet rigged/skinned.
Next: UV unwrap + painted texture maps, hand-tuned facial sculpt,
rig/skin the extracted mesh, GPU port on Sai's machine.
